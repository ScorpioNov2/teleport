//! Bảo vệ bằng mã PIN (tùy chọn, bật bằng `--pin`).
//!
//! Luồng: nhập PIN -> `POST /api/login` -> máy chủ cấp cookie phiên ngẫu nhiên 256 bit
//! (HttpOnly, SameSite=Strict) -> mọi `/api/*` còn lại yêu cầu cookie đó.
//! Mã QR in ở terminal có kèm `?pin=...`, nên quét QR là vào thẳng, không phải gõ.
//! Mỗi địa chỉ IP chỉ được thử sai 5 lần rồi bị khóa 60 giây.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

use crate::{handlers::ApiError, state::SharedState};

const COOKIE_PREFIX: &str = "ld_session=";
const SESSION_MAX_AGE_SECS: u64 = 7 * 24 * 3600;
const MAX_SESSIONS: usize = 256;
const MAX_FAILS: u32 = 5;
const LOCK_FOR: Duration = Duration::from_secs(60);

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).expect("không đọc được bộ sinh số ngẫu nhiên của hệ điều hành");
    buf
}

/// 6 chữ số ngẫu nhiên, không lệch phân phối (loại bỏ phần dư khi chia).
pub fn generate_pin() -> String {
    loop {
        let v = u32::from_le_bytes(random_bytes::<4>());
        if v < 4_000_000_000 {
            return format!("{:06}", v % 1_000_000);
        }
    }
}

fn new_token() -> String {
    random_bytes::<32>().iter().map(|b| format!("{b:02x}")).collect()
}

/// So sánh không phụ thuộc vị trí byte khác nhau đầu tiên (chống dò PIN qua thời gian phản hồi).
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= (a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0)) as usize;
    }
    diff == 0
}

#[derive(Default)]
struct Failure {
    count: u32,
    locked_until: Option<Instant>,
}

pub enum LoginError {
    Wrong,
    /// Số giây còn phải chờ.
    Locked(u64),
}

impl From<LoginError> for ApiError {
    fn from(e: LoginError) -> Self {
        match e {
            LoginError::Wrong => ApiError::new(StatusCode::UNAUTHORIZED, "pin_wrong", "Wrong PIN"),
            LoginError::Locked(secs) => {
                ApiError::new(StatusCode::TOO_MANY_REQUESTS, "too_many_attempts", "Too many attempts")
                    .with_retry_after(secs)
            }
        }
    }
}

pub struct Auth {
    pin: String,
    sessions: Mutex<Vec<String>>,
    failures: Mutex<HashMap<IpAddr, Failure>>,
}

impl Auth {
    pub fn new(pin: String) -> Self {
        Self {
            pin: pin.trim().to_owned(),
            sessions: Mutex::new(Vec::new()),
            failures: Mutex::new(HashMap::new()),
        }
    }

    /// Giao diện dùng bàn phím số khi PIN toàn chữ số.
    pub fn is_numeric(&self) -> bool {
        self.pin.chars().all(|c| c.is_ascii_digit())
    }

    /// Thành công trả về token phiên mới.
    pub fn login(&self, ip: IpAddr, attempt: &str) -> Result<String, LoginError> {
        let now = Instant::now();
        let mut failures = self.failures.lock().unwrap();

        if let Some(f) = failures.get_mut(&ip) {
            match f.locked_until {
                Some(until) if until > now => return Err(LoginError::Locked((until - now).as_secs() + 1)),
                Some(_) => *f = Failure::default(), // hết hạn khóa
                None => {}
            }
        }

        if ct_eq(attempt.as_bytes(), self.pin.as_bytes()) {
            failures.remove(&ip);
            drop(failures);
            let token = new_token();
            let mut sessions = self.sessions.lock().unwrap();
            sessions.push(token.clone());
            if sessions.len() > MAX_SESSIONS {
                sessions.remove(0);
            }
            return Ok(token);
        }

        if failures.len() > 1024 {
            failures.retain(|_, f| f.locked_until.is_some_and(|u| u > now));
        }
        let f = failures.entry(ip).or_default();
        f.count += 1;
        if f.count >= MAX_FAILS {
            f.locked_until = Some(now + LOCK_FOR);
            return Err(LoginError::Locked(LOCK_FOR.as_secs()));
        }
        Err(LoginError::Wrong)
    }

    pub fn is_authed(&self, headers: &HeaderMap) -> bool {
        let Some(raw) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) else {
            return false;
        };
        let Some(token) = raw.split(';').find_map(|kv| kv.trim().strip_prefix(COOKIE_PREFIX)) else {
            return false;
        };
        self.sessions
            .lock()
            .unwrap()
            .iter()
            .any(|t| ct_eq(t.as_bytes(), token.as_bytes()))
    }
}

pub fn session_cookie(token: &str) -> HeaderValue {
    HeaderValue::from_str(&format!(
        "{COOKIE_PREFIX}{token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION_MAX_AGE_SECS}"
    ))
    .expect("token chỉ gồm chữ số hex")
}

/// Middleware: chặn mọi route được bọc nếu chưa đăng nhập (khi đã bật PIN).
pub async fn require_auth(State(s): State<SharedState>, req: Request, next: Next) -> Response {
    if let Some(auth) = &s.auth {
        if !auth.is_authed(req.headers()) {
            return ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "PIN required").into_response();
        }
    }
    next.run(req).await
}

/// `GET /api/session`: giao diện hỏi xem có cần nhập PIN không.
pub async fn session(State(s): State<SharedState>, headers: HeaderMap) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "auth_required": s.auth.is_some(),
        "authed": s.auth.as_ref().is_none_or(|a| a.is_authed(&headers)),
        "numeric": s.auth.as_ref().is_some_and(|a| a.is_numeric()),
    }))
}

#[derive(Deserialize)]
pub struct LoginBody {
    pin: String,
}

/// `POST /api/login` {"pin": "..."}
pub async fn login(
    State(s): State<SharedState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginBody>,
) -> Result<Response, ApiError> {
    let Some(auth) = &s.auth else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let token = auth.login(addr.ip(), body.pin.trim())?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, session_cookie(&token))]).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    #[test]
    fn correct_pin_gives_a_token_and_wrong_pin_does_not() {
        let a = Auth::new("4821".into());
        assert!(matches!(a.login(ip(1), "0000"), Err(LoginError::Wrong)));
        let token = a.login(ip(1), "4821").ok().expect("PIN đúng phải đăng nhập được");
        assert_eq!(token.len(), 64);

        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, format!("a=b; ld_session={token}; c=d").parse().unwrap());
        assert!(a.is_authed(&h));
        h.insert(header::COOKIE, "ld_session=deadbeef".parse().unwrap());
        assert!(!a.is_authed(&h));
        assert!(!a.is_authed(&HeaderMap::new()));
    }

    #[test]
    fn locks_an_ip_after_five_failures_even_for_the_right_pin() {
        let a = Auth::new("4821".into());
        for _ in 0..4 {
            assert!(matches!(a.login(ip(2), "x"), Err(LoginError::Wrong)));
        }
        assert!(matches!(a.login(ip(2), "x"), Err(LoginError::Locked(_))));
        assert!(matches!(a.login(ip(2), "4821"), Err(LoginError::Locked(_))));
        // IP khác không bị ảnh hưởng.
        assert!(a.login(ip(3), "4821").is_ok());
    }

    #[test]
    fn generated_pin_is_six_digits() {
        for _ in 0..50 {
            let p = generate_pin();
            assert_eq!(p.len(), 6);
            assert!(p.chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[test]
    fn constant_time_compare_behaves_like_equality() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"abcd"));
        assert!(!ct_eq(b"", b"a"));
    }
}
