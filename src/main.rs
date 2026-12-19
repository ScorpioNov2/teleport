mod auth;
mod cleanup;
mod config;
mod handlers;
mod i18n;
mod mime;
mod network;
mod serve;
mod state;
mod zip;

use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
};

use config::Config;
use state::{is_temp_name, AppState};
use tokio::net::TcpListener;

/// Thử lần lượt từ `start` đến `start + 99` cho tới khi gặp cổng còn trống.
async fn bind_free_port(host: &str, start: u16) -> io::Result<(TcpListener, u16)> {
    let mut last_err = None;
    for port in start..=start.saturating_add(99) {
        match TcpListener::bind((host, port)).await {
            Ok(listener) => return Ok((listener, port)),
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => last_err = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "Không còn cổng trống")))
}

/// Dọn các file tạm còn sót lại từ lần chạy trước (nếu máy bị tắt đột ngột).
async fn remove_stale_temp_files(dir: &std::path::Path) {
    let Ok(mut rd) = tokio::fs::read_dir(dir).await else {
        return;
    };
    while let Ok(Some(entry)) = rd.next_entry().await {
        if let Some(name) = entry.file_name().to_str() {
            if is_temp_name(name) {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let cfg = Config::from_args();

    if let Err(e) = tokio::fs::create_dir_all(&cfg.storage_dir).await {
        eprintln!("Không tạo được thư mục {}: {e}", cfg.storage_dir.display());
        std::process::exit(1);
    }
    let storage = std::path::absolute(&cfg.storage_dir).unwrap_or_else(|_| cfg.storage_dir.clone());
    remove_stale_temp_files(&storage).await;

    let pin = cfg.pin.as_deref().map(|p| {
        if p.trim() == "auto" {
            auth::generate_pin()
        } else {
            p.trim().to_owned()
        }
    });
    let state = AppState::new(
        storage.clone(),
        cfg.max_text_history,
        pin.clone().map(auth::Auth::new),
        cfg.max_age_hours,
    );
    if let Some(hours) = cfg.max_age_hours {
        cleanup::spawn(state.clone(), hours);
    }
    let app = handlers::router(state);

    let (listener, port) = match bind_free_port(&cfg.host, cfg.port).await {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Không mở được cổng mạng: {e}");
            std::process::exit(1);
        }
    };

    let ip = cfg.ip.unwrap_or_else(network::detect_lan_ip);
    let url = format!("http://{ip}:{port}");
    // Mã QR kèm PIN để quét là vào thẳng; địa chỉ in ra cho người đọc thì không kèm PIN.
    let qr_url = match &pin {
        Some(p) => format!("{url}/?pin={}", handlers::percent_encode(p)),
        None => url.clone(),
    };

    println!();
    println!("  Teleport đang chạy");
    println!("  Thư mục lưu file : {}", storage.display());
    if port != cfg.port {
        println!("  Cổng {} đang bận, dùng cổng {port}", cfg.port);
    }
    println!();
    match network::render_qr(&qr_url, cfg.light_terminal) {
        Some(qr) => println!("{qr}"),
        None => println!("  (Không vẽ được mã QR)"),
    }
    println!("  Quét mã QR hoặc mở: {url}");
    // Máy có nhiều card mạng (Wi-Fi + dây, VPN...) thì in thêm các địa chỉ khác để thử khi địa chỉ chính không vào được.
    if cfg.ip.is_none() {
        let others: Vec<_> = network::lan_candidates().into_iter().filter(|c| c.ip != ip).collect();
        if !others.is_empty() {
            println!("  Nếu địa chỉ trên không vào được, thử:");
            for c in &others {
                println!("    http://{}:{port}   ({})", c.ip, c.name);
            }
        }
    }
    if let Some(p) = &pin {
        println!("  Mã PIN: {p}   (mã QR đã kèm PIN)");
    }
    if let Some(h) = cfg.max_age_hours {
        println!("  Tự động xóa file sau {h} giờ.");
    }
    if ip == Ipv4Addr::LOCALHOST {
        println!("  Không tìm thấy mạng LAN. Chỉ truy cập được trên chính máy này.");
    } else {
        if !network::is_private(ip) {
            println!("  Lưu ý: địa chỉ này không thuộc dải mạng nội bộ (thường gặp ở Wi-Fi trường học, công cộng).");
        }
        println!("  Điện thoại không vào được? Xem mục Troubleshooting trong README.");
    }
    println!("  Nhấn Ctrl+C để dừng.\n");

    // Các kết nối SSE không bao giờ tự đóng, nên thoát thẳng khi nhận Ctrl+C
    // thay vì chờ graceful shutdown.
    tokio::select! {
        res = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()) => {
            if let Err(e) = res {
                eprintln!("Server dừng do lỗi: {e}");
                std::process::exit(1);
            }
        }
        _ = tokio::signal::ctrl_c() => println!("  Đã dừng."),
    }
}
