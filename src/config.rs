use std::{net::Ipv4Addr, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    /// Địa chỉ lắng nghe. 0.0.0.0 = mọi card mạng.
    pub host: String,
    /// Cổng ưu tiên. Nếu bận sẽ thử cổng kế tiếp.
    pub port: u16,
    /// Thư mục lưu file chia sẻ.
    pub storage_dir: PathBuf,
    /// Số tin nhắn/link tối đa giữ trong RAM.
    pub max_text_history: usize,
    /// Đảo màu mã QR (dùng khi terminal nền sáng).
    pub light_terminal: bool,
    /// Ép dùng IP này cho địa chỉ/mã QR (hữu ích trong Docker hoặc khi máy có nhiều card mạng).
    pub ip: Option<Ipv4Addr>,
    /// Mã PIN truy cập. `Some("auto")` = tự sinh 6 chữ số. `None` = không đặt PIN.
    pub pin: Option<String>,
    /// Tự xóa file cũ hơn số giờ này. `None` = không tự xóa.
    pub max_age_hours: Option<f64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 8080,
            storage_dir: PathBuf::from("./shared_files"),
            max_text_history: 50,
            light_terminal: false,
            ip: None,
            pin: std::env::var("TELEPORT_PIN").ok().filter(|p| !p.trim().is_empty()),
            max_age_hours: None,
        }
    }
}

const USAGE: &str = "\
Teleport - chuyển file nội bộ qua trình duyệt

Cách dùng: teleport [TÙY CHỌN]

  -p, --port <PORT>     Cổng ưu tiên (mặc định 8080)
  -d, --dir <THƯ MỤC>   Thư mục lưu file (mặc định ./shared_files)
      --host <ĐỊA CHỈ>  Địa chỉ lắng nghe (mặc định 0.0.0.0)
      --pin <MÃ|auto>   Bật mã PIN (4-64 ký tự). auto = tự sinh 6 chữ số.
                        Cũng đọc được từ biến môi trường TELEPORT_PIN
      --max-age <GIỜ>   Tự động xóa file cũ hơn số giờ này (mặc định: tắt, vd. 24)
      --ip <IPv4>       Ép dùng IP này cho địa chỉ và mã QR (vd. khi chạy trong Docker)
      --light-terminal  Đảo màu mã QR cho terminal nền sáng
  -V, --version         Hiện số phiên bản
  -h, --help            Hiện hướng dẫn này";

impl Config {
    /// Đọc tham số dòng lệnh bằng std, không cần crate `clap`.
    /// Về sau có thể thay bằng clap mà không đổi phần còn lại của chương trình.
    pub fn from_args() -> Self {
        let mut cfg = Config::default();
        let mut args = std::env::args().skip(1);

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    println!("{USAGE}");
                    std::process::exit(0);
                }
                "-p" | "--port" => {
                    let v = next_value(&mut args, &arg);
                    cfg.port = v.parse().unwrap_or_else(|_| fail(&format!("Cổng không hợp lệ: {v}")));
                }
                "-d" | "--dir" => cfg.storage_dir = PathBuf::from(next_value(&mut args, &arg)),
                "--host" => cfg.host = next_value(&mut args, &arg),
                "--pin" => cfg.pin = Some(next_value(&mut args, &arg)),
                "--max-age" => {
                    let v = next_value(&mut args, &arg);
                    match v.parse::<f64>() {
                        Ok(h) if h.is_finite() && h > 0.0 && h < 1.0e6 => cfg.max_age_hours = Some(h),
                        _ => fail(&format!("Số giờ không hợp lệ: {v}")),
                    }
                }
                "--ip" => {
                    let v = next_value(&mut args, &arg);
                    cfg.ip = Some(
                        v.parse()
                            .unwrap_or_else(|_| fail(&format!("Địa chỉ IPv4 không hợp lệ: {v}"))),
                    );
                }
                "--light-terminal" => cfg.light_terminal = true,
                "-V" | "--version" => {
                    println!("teleport {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                other => fail(&format!("Tham số không nhận ra: {other}")),
            }
        }
        if let Some(pin) = cfg.pin.as_deref() {
            let len = pin.trim().chars().count();
            if !(4..=64).contains(&len) {
                fail("Mã PIN phải dài 4 đến 64 ký tự");
            }
        }
        cfg
    }
}

fn next_value(args: &mut impl Iterator<Item = String>, flag: &str) -> String {
    args.next()
        .unwrap_or_else(|| fail(&format!("Thiếu giá trị cho {flag}")))
}

fn fail(msg: &str) -> ! {
    eprintln!("Lỗi: {msg}\n\n{USAGE}");
    std::process::exit(2);
}
