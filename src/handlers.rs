use std::{
    collections::HashMap,
    convert::Infallible,
    ffi::OsStr,
    io,
    net::SocketAddr,
    path::{Path as FsPath, PathBuf},
};

use axum::{
    body::Body,
    extract::{ConnectInfo, DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tokio::{fs::File, io::AsyncWriteExt};
use tokio_stream::{wrappers::BroadcastStream, Stream, StreamExt};

use crate::{
    auth, i18n,
    serve::{self, Mode},
    state::{file_pin_key, is_temp_name, now_secs, text_pin_key, FileInfo, SharedState, SystemEvent, TextItem},
    zip::Crc32,
};

// Giao diện được nhúng thẳng vào file thực thi, không cần đọc đĩa hay Internet.
const INDEX_HTML: &str = include_str!("../assets/index.html");
const STYLE_CSS: &str = include_str!("../assets/style.css");
const APP_JS: &str = include_str!("../assets/app.js");
const LOGO_SVG: &str = include_str!("../assets/logo.svg");
const PATTERN_SVG: &str = include_str!("../assets/pattern.svg");
const FAVICON_PNG: &[u8] = include_bytes!("../assets/favicon.png");
const APPLE_ICON_PNG: &[u8] = include_bytes!("../assets/apple-touch-icon.png");

const MAX_TEXT_CHARS: usize = 20_000;
const MAX_NAME_BYTES: usize = 200;

pub fn router(state: SharedState) -> Router {
    // Mọi route dữ liệu đều đi qua `require_auth` (không làm gì nếu không đặt PIN).
    let protected = Router::new()
        .route("/api/init", get(init))
        // Chỉ route upload được bỏ giới hạn kích thước body (mặc định axum là 2MB).
        .route("/api/upload", post(upload).layer(DefaultBodyLimit::disable()))
        .route("/api/download/:name", get(download))
        .route("/api/download-all", get(serve::download_all))
        .route("/api/download-selected", post(serve::download_selected))
        .route("/api/preview/:name", get(preview))
        .route("/api/files/:name", delete(delete_file))
        .route("/api/text", post(add_text))
        .route("/api/text/:id", delete(delete_text))
        .route("/api/pins/:key", put(pin).delete(unpin))
        .route("/api/events", get(events))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth::require_auth));

    // Giao diện, ngôn ngữ và đăng nhập là công khai: chúng không chứa dữ liệu của người dùng.
    Router::new()
        .route("/", get(index))
        .route("/style.css", get(|| asset("text/css; charset=utf-8", STYLE_CSS)))
        .route("/logo.svg", get(|| asset("image/svg+xml", LOGO_SVG)))
        .route("/pattern.svg", get(|| asset("image/svg+xml", PATTERN_SVG)))
        .route("/favicon.png", get(|| asset("image/png", FAVICON_PNG)))
        .route("/apple-touch-icon.png", get(|| asset("image/png", APPLE_ICON_PNG)))
        .route(
            "/app.js",
            get(|| asset("application/javascript; charset=utf-8", APP_JS)),
        )
        .route("/api/locales", get(|| async { Json(i18n::list()) }))
        .route("/i18n/:code", get(locale))
        .route("/api/session", get(auth::session))
        .route("/api/login", post(auth::login))
        .merge(protected)
        .with_state(state)
}

// ───────────────────────────── Lỗi ─────────────────────────────

/// Lỗi trả về cho trình duyệt: `code` để giao diện tự dịch, `message` (tiếng Anh) cho curl/log.
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
    retry_after: Option<u64>,
}

impl ApiError {
    pub(crate) fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            retry_after: None,
        }
    }

    pub(crate) fn with_retry_after(mut self, secs: u64) -> Self {
        self.retry_after = Some(secs);
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = serde_json::json!({ "code": self.code, "error": self.message });
        if let Some(secs) = self.retry_after {
            body["retry_after"] = secs.into();
        }
        let mut res = (self.status, Json(body)).into_response();
        if let Some(secs) = self.retry_after {
            res.headers_mut().insert(header::RETRY_AFTER, secs.into());
        }
        res
    }
}

impl From<io::Error> for ApiError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound => Self::new(StatusCode::NOT_FOUND, "not_found", "File not found"),
            _ => Self::new(StatusCode::INTERNAL_SERVER_ERROR, "disk", format!("Disk error: {e}")),
        }
    }
}

pub(crate) type ApiResult<T> = Result<T, ApiError>;

// ───────────────────────── Tài nguyên tĩnh ─────────────────────────

async fn asset<B: IntoResponse>(content_type: &'static str, body: B) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

async fn locale(Path(code): Path<String>) -> ApiResult<Response> {
    let json = i18n::get(&code).ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "Unknown language"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        json,
    )
        .into_response())
}

/// Trang chủ. Mã QR có dạng `/?pin=...`: nếu PIN đúng thì cấp cookie rồi chuyển về `/` để PIN không nằm lại trên thanh địa chỉ.
async fn index(
    State(s): State<SharedState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if let (Some(auth), Some(pin)) = (&s.auth, q.get("pin")) {
        let mut res = Response::builder()
            .status(StatusCode::SEE_OTHER)
            .header(header::LOCATION, "/")
            .header(header::CACHE_CONTROL, "no-store")
            .header("Referrer-Policy", "no-referrer");
        if let Ok(token) = auth.login(addr.ip(), pin.trim()) {
            res = res.header(header::SET_COOKIE, auth::session_cookie(&token));
        }
        return res.body(Body::empty()).expect("header hợp lệ");
    }
    asset("text/html; charset=utf-8", INDEX_HTML).await
}

// ───────────────────────────── /api/init ─────────────────────────────

#[derive(Serialize)]
struct InitResponse {
    files: Vec<FileInfo>,
    texts: Vec<TextItem>,
    /// Khóa các mục đã ghim (`f:<tên file>` / `t:<id>`), theo thứ tự ghim.
    pins: Vec<String>,
    /// Số giờ file được giữ trước khi tự xóa, `null` nếu không bật.
    max_age_hours: Option<f64>,
}

async fn init(State(s): State<SharedState>) -> ApiResult<Json<InitResponse>> {
    let files = list_files(&s.storage_path).await?;
    // Mới nhất lên đầu.
    let texts = s.text_history.read().unwrap().iter().rev().cloned().collect();
    Ok(Json(InitResponse {
        files,
        texts,
        pins: s.pins(),
        max_age_hours: s.max_age_hours,
    }))
}

pub(crate) fn mtime_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) async fn list_files(dir: &FsPath) -> io::Result<Vec<FileInfo>> {
    let mut rd = tokio::fs::read_dir(dir).await?;
    let mut out = Vec::new();
    while let Some(entry) = rd.next_entry().await? {
        let Ok(meta) = entry.metadata().await else { continue };
        if !meta.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if is_temp_name(&name) {
            continue;
        }
        let timestamp = mtime_secs(&meta);
        out.push(FileInfo {
            name,
            size: meta.len(),
            timestamp,
        });
    }
    out.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

// ───────────────────────────── Tên file ─────────────────────────────

fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// Làm sạch tên file do client gửi lên: chỉ giữ thành phần cuối cùng,
/// bỏ ký tự điều khiển/ký tự cấm và các tên đặc biệt của Windows.
fn sanitize_filename(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut name = cleaned.trim_matches([' ', '.']).to_owned();

    if name.len() > MAX_NAME_BYTES {
        let (stem, ext) = split_ext(&name);
        let ext = if ext.len() <= 16 { ext } else { "" };
        let mut cut = MAX_NAME_BYTES - ext.len();
        while !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        name = format!("{}{}", stem[..cut].trim_end_matches([' ', '.']), ext);
    }
    if name.is_empty() {
        return "file".into();
    }

    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
        "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem_upper = name.split('.').next().unwrap_or("").to_uppercase();
    if RESERVED.contains(&stem_upper.as_str()) {
        name.insert(0, '_');
    }
    name
}

/// Kiểm tra tên file trong URL (tải/xóa) và ghép với thư mục lưu trữ.
/// Chặn Path Traversal: tên phải là đúng một thành phần, không chứa `/`, `\`, `..`.
pub(crate) fn resolve(storage: &FsPath, name: &str) -> ApiResult<PathBuf> {
    let single_component = FsPath::new(name).file_name() == Some(OsStr::new(name));
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', '\0'])
        || is_temp_name(name)
        || !single_component;
    if bad {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_name",
            "Invalid file name",
        ));
    }
    Ok(storage.join(name))
}

/// "report.pdf" -> "report (1).pdf" -> "report (2).pdf" ...
async fn unique_name(dir: &FsPath, name: &str) -> String {
    let exists = |n: &str| {
        let p = dir.join(n);
        async move { tokio::fs::try_exists(p).await.unwrap_or(true) }
    };
    if !exists(name).await {
        return name.to_owned();
    }
    let (stem, ext) = split_ext(name);
    let mut n = 1u32;
    loop {
        let candidate = format!("{stem} ({n}){ext}");
        if !exists(&candidate).await {
            return candidate;
        }
        n += 1;
    }
}

// ───────────────────────────── Upload ─────────────────────────────

/// Xóa file tạm nếu upload bị hủy giữa chừng (mất kết nối, lỗi đĩa...).
struct TempGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[derive(Serialize)]
struct UploadResponse {
    files: Vec<FileInfo>,
}

async fn upload(State(s): State<SharedState>, mut multipart: Multipart) -> ApiResult<Json<UploadResponse>> {
    let mut saved = Vec::new();

    while let Some(mut field) = multipart.next_field().await.map_err(|e| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "bad_upload",
            format!("Invalid upload data: {e}"),
        )
    })? {
        let Some(raw_name) = field.file_name().map(str::to_owned) else {
            continue;
        };
        let wanted = sanitize_filename(&raw_name);

        // Ghi từng chunk xuống file tạm; RAM không phụ thuộc kích thước file.
        let tmp = s.next_temp_path();
        let mut guard = TempGuard {
            path: tmp.clone(),
            armed: true,
        };
        let mut file = File::create(&tmp).await?;
        let mut size = 0u64;
        let mut crc = Crc32::new();
        while let Some(chunk) = field.chunk().await.map_err(|e| {
            ApiError::new(
                StatusCode::BAD_REQUEST,
                "bad_upload",
                format!("Upload interrupted: {e}"),
            )
        })? {
            file.write_all(&chunk).await?;
            size += chunk.len() as u64;
            crc.update(&chunk);
        }
        file.flush().await?;
        drop(file); // đóng handle trước khi đổi tên (bắt buộc trên Windows)

        // Chọn tên cuối và đổi tên trong cùng một khóa để không ghi đè nhau.
        let final_name = {
            let _lock = s.finalize_lock.lock().await;
            let name = unique_name(&s.storage_path, &wanted).await;
            tokio::fs::rename(&tmp, s.storage_path.join(&name)).await?;
            name
        };
        guard.armed = false;

        // Nhớ CRC để lúc tải ZIP không phải đọc lại toàn bộ file.
        if let Ok(meta) = tokio::fs::metadata(s.storage_path.join(&final_name)).await {
            s.cache_crc(&final_name, size, mtime_secs(&meta), crc.finish());
        }

        let info = FileInfo {
            name: final_name,
            size,
            timestamp: now_secs(),
        };
        s.publish(SystemEvent::FileAdded {
            name: info.name.clone(),
            size: info.size,
            timestamp: info.timestamp,
        });
        saved.push(info);
    }

    if saved.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "no_files",
            "No file was uploaded",
        ));
    }
    Ok(Json(UploadResponse { files: saved }))
}

// ───────────────────────────── Download ─────────────────────────────

pub(crate) fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub(crate) fn content_disposition(name: &str, inline: bool) -> HeaderValue {
    let fallback: String = name
        .chars()
        .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '_' })
        .map(|c| if matches!(c, '"' | '\\' | '%') { '_' } else { c })
        .collect();
    let kind = if inline { "inline" } else { "attachment" };
    let value = format!(
        "{kind}; filename=\"{fallback}\"; filename*=UTF-8''{}",
        percent_encode(name)
    );
    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

async fn download(State(s): State<SharedState>, Path(name): Path<String>, headers: HeaderMap) -> ApiResult<Response> {
    serve::serve_file(&s, &name, &headers, Mode::Download).await
}

async fn preview(State(s): State<SharedState>, Path(name): Path<String>, headers: HeaderMap) -> ApiResult<Response> {
    serve::serve_file(&s, &name, &headers, Mode::Preview).await
}

// ───────────────────────────── Delete ─────────────────────────────

async fn delete_file(State(s): State<SharedState>, Path(name): Path<String>) -> ApiResult<StatusCode> {
    let path = resolve(&s.storage_path, &name)?;
    tokio::fs::remove_file(&path).await?;
    s.forget_crc(&name);
    s.unpin(&file_pin_key(&name)); // trình duyệt tự bỏ ghim khi nhận FileDeleted
    s.publish(SystemEvent::FileDeleted { name });
    Ok(StatusCode::NO_CONTENT)
}

// ───────────────────────────── Text / link ─────────────────────────────

#[derive(Deserialize)]
struct NewText {
    content: String,
}

async fn add_text(State(s): State<SharedState>, Json(body): Json<NewText>) -> ApiResult<Json<TextItem>> {
    let content = body.content.trim();
    if content.is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "empty_text", "Text is empty"));
    }
    if content.chars().count() > MAX_TEXT_CHARS {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "text_too_long",
            format!("Text is too long (max {MAX_TEXT_CHARS} characters)"),
        ));
    }

    let item = TextItem {
        id: s.next_text_id(),
        content: content.to_owned(),
        timestamp: now_secs(),
    };
    {
        let mut history = s.text_history.write().unwrap();
        history.push_back(item.clone());
        while history.len() > s.max_text_history {
            history.pop_front();
        }
    }
    s.publish(SystemEvent::TextAdded {
        id: item.id,
        content: item.content.clone(),
        timestamp: item.timestamp,
    });
    Ok(Json(item))
}

async fn delete_text(State(s): State<SharedState>, Path(id): Path<u64>) -> ApiResult<StatusCode> {
    let removed = {
        let mut history = s.text_history.write().unwrap();
        let before = history.len();
        history.retain(|t| t.id != id);
        history.len() != before
    };
    if !removed {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "not_found", "Text not found"));
    }
    s.unpin(&text_pin_key(id));
    s.publish(SystemEvent::TextDeleted { id });
    Ok(StatusCode::NO_CONTENT)
}

// ───────────────────────────── Ghim ─────────────────────────────

fn not_found(what: &'static str) -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", what)
}

/// Ghim một file (`f:<tên>`) hoặc tin nhắn (`t:<id>`) đang tồn tại. Ghim lại mục đã ghim là hợp lệ.
async fn pin(State(s): State<SharedState>, Path(key): Path<String>) -> ApiResult<StatusCode> {
    if let Some(name) = key.strip_prefix("f:") {
        let path = resolve(&s.storage_path, name)?;
        let exists = tokio::fs::metadata(&path).await.map(|m| m.is_file()).unwrap_or(false);
        if !exists {
            return Err(not_found("File not found"));
        }
    } else if let Some(id) = key.strip_prefix("t:") {
        let id: u64 = id
            .parse()
            .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "invalid_pin", "Invalid pin key"))?;
        if !s.text_history.read().unwrap().iter().any(|t| t.id == id) {
            return Err(not_found("Text not found"));
        }
    } else {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "invalid_pin", "Invalid pin key"));
    }
    if s.pin(&key) {
        s.publish(SystemEvent::Pinned { key });
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Bỏ ghim. Mục không được ghim thì không có gì để làm nhưng vẫn trả về thành công.
async fn unpin(State(s): State<SharedState>, Path(key): Path<String>) -> StatusCode {
    if s.unpin(&key) {
        s.publish(SystemEvent::Unpinned { key });
    }
    StatusCode::NO_CONTENT
}

// ───────────────────────────── SSE ─────────────────────────────

async fn events(State(s): State<SharedState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(s.tx.subscribe()).map(|msg| {
        let event = match msg {
            Ok(ev) => Event::default()
                .json_data(&ev)
                .unwrap_or_else(|_| Event::default().data("{}")),
            // Client đọc quá chậm và bị lỡ sự kiện: yêu cầu nó tải lại toàn bộ.
            Err(_) => Event::default().data(r#"{"type":"Resync"}"#),
        };
        Ok(event)
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}
