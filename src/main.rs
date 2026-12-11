mod config;
mod handlers;
mod i18n;
mod network;
mod state;

use std::{io, net::Ipv4Addr};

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
    let Ok(mut rd) = tokio::fs::read_dir(dir).await else { return };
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

    let state = AppState::new(storage.clone(), cfg.max_text_history);
    let app = handlers::router(state);

    let (listener, port) = match bind_free_port(&cfg.host, cfg.port).await {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Không mở được cổng mạng: {e}");
            std::process::exit(1);
        }
    };

    let ip = network::detect_lan_ip();
    let url = format!("http://{ip}:{port}");

    println!();
    println!("  Teleport đang chạy");
    println!("  Thư mục lưu file : {}", storage.display());
    if port != cfg.port {
        println!("  Cổng {} đang bận, dùng cổng {port}", cfg.port);
    }
    println!();
    match network::render_qr(&url, cfg.light_terminal) {
        Some(qr) => println!("{qr}"),
        None => println!("  (Không vẽ được mã QR)"),
    }
    println!("  Quét mã QR hoặc mở: {url}");
    if ip == Ipv4Addr::LOCALHOST {
        println!("  Không tìm thấy mạng LAN. Chỉ truy cập được trên chính máy này.");
    }
    println!("  Nhấn Ctrl+C để dừng.\n");

    // Các kết nối SSE không bao giờ tự đóng, nên thoát thẳng khi nhận Ctrl+C
    // thay vì chờ graceful shutdown.
    tokio::select! {
        res = axum::serve(listener, app) => {
            if let Err(e) = res {
                eprintln!("Server dừng do lỗi: {e}");
                std::process::exit(1);
            }
        }
        _ = tokio::signal::ctrl_c() => println!("  Đã dừng."),
    }
}
