//! Phục vụ nội dung file: tải về, xem trước (có hỗ trợ Range) và tải tất cả thành ZIP.

use std::{
    io::{self, SeekFrom},
    path::Path as FsPath,
};

use axum::{
    body::{Body, Bytes},
    extract::{Form, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
};
use bytes::BytesMut;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
    sync::mpsc,
};
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::io::ReaderStream;

use crate::{
    handlers::{content_disposition, list_files, resolve, ApiError, ApiResult},
    mime,
    state::SharedState,
    zip::{Crc32, ZipEntry, ZipPlan, ZIP64_LIMIT},
};

const CHUNK: usize = 256 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Luôn là file đính kèm, kiểu octet-stream.
    Download,
    /// Hiển thị trực tiếp, chỉ với các định dạng nằm trong bảng `mime`.
    Preview,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RangeSpec {
    Full,
    Partial(u64, u64),
    Unsatisfiable,
}

/// Đọc header `Range` (chỉ một khoảng `bytes=`). Cú pháp lạ hoặc nhiều khoảng thì trả cả file, theo RFC 9110.
pub fn parse_range(header: Option<&str>, size: u64) -> RangeSpec {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return RangeSpec::Full;
    };
    if spec.contains(',') || size == 0 {
        return RangeSpec::Full;
    }
    let Some((a, b)) = spec.split_once('-') else {
        return RangeSpec::Full;
    };
    let (a, b) = (a.trim(), b.trim());

    if a.is_empty() {
        // "-N": N byte cuối
        return match b.parse::<u64>() {
            Ok(0) => RangeSpec::Unsatisfiable,
            Ok(n) => RangeSpec::Partial(size.saturating_sub(n), size - 1),
            Err(_) => RangeSpec::Full,
        };
    }
    let Ok(start) = a.parse::<u64>() else {
        return RangeSpec::Full;
    };
    if start >= size {
        return RangeSpec::Unsatisfiable;
    }
    let end = if b.is_empty() {
        size - 1
    } else {
        match b.parse::<u64>() {
            Ok(e) if e >= start => e.min(size - 1),
            _ => return RangeSpec::Full,
        }
    };
    RangeSpec::Partial(start, end)
}

pub async fn serve_file(s: &SharedState, name: &str, headers: &HeaderMap, mode: Mode) -> ApiResult<Response> {
    let path = resolve(&s.storage_path, name)?;
    let (mime_type, sandbox) = match mode {
        Mode::Download => ("application/octet-stream", false),
        Mode::Preview => match mime::preview_for(name) {
            Some(p) => (p.mime, p.sandbox),
            None => {
                return Err(ApiError::new(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "not_previewable",
                    "This file type can't be previewed",
                ))
            }
        },
    };

    let mut file = File::open(&path).await?;
    let meta = file.metadata().await?;
    if !meta.is_file() {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "not_found", "File not found"));
    }
    let size = meta.len();
    let range = parse_range(headers.get(header::RANGE).and_then(|v| v.to_str().ok()), size);

    let mut res = Response::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_TYPE, mime_type)
        .header(
            header::CONTENT_DISPOSITION,
            content_disposition(name, mode == Mode::Preview),
        )
        .header(header::CACHE_CONTROL, "no-cache")
        .header("X-Content-Type-Options", "nosniff");
    if mode == Mode::Preview {
        res = res.header("Cross-Origin-Resource-Policy", "same-origin");
    }
    if sandbox {
        // Dù ai đó mở thẳng URL của file SVG, script trong đó cũng không chạy được.
        res = res.header(
            "Content-Security-Policy",
            "sandbox; default-src 'none'; style-src 'unsafe-inline'",
        );
    }

    let built = match range {
        RangeSpec::Full => res
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, size)
            .body(Body::from_stream(ReaderStream::with_capacity(file, CHUNK))),
        RangeSpec::Partial(start, end) => {
            file.seek(SeekFrom::Start(start)).await?;
            let len = end - start + 1;
            res.status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"))
                .header(header::CONTENT_LENGTH, len)
                .body(Body::from_stream(ReaderStream::with_capacity(file.take(len), CHUNK)))
        }
        RangeSpec::Unsatisfiable => res
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{size}"))
            .header(header::CONTENT_LENGTH, 0)
            .body(Body::empty()),
    };
    Ok(built.expect("header hợp lệ"))
}

// ───────────────────────────── ZIP tất cả ─────────────────────────────

async fn file_crc(path: &FsPath) -> io::Result<(u32, u64)> {
    let mut f = File::open(path).await?;
    let mut crc = Crc32::new();
    let mut total = 0u64;
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = f.read(&mut buf).await?;
        if n == 0 {
            return Ok((crc.finish(), total));
        }
        crc.update(&buf[..n]);
        total += n as u64;
    }
}

/// `GET /api/download-all`: gộp mọi file đang chia sẻ thành một ZIP, gửi theo luồng.
pub async fn download_all(State(s): State<SharedState>) -> ApiResult<Response> {
    let infos = list_files(&s.storage_path).await?;
    zip_response(&s, infos).await
}

/// `POST /api/download-selected` (form, nhiều trường `name`): ZIP chỉ gồm các file được chọn.
/// Dùng POST thay vì GET để chọn hàng trăm file cũng không vướng giới hạn độ dài URL.
pub async fn download_selected(
    State(s): State<SharedState>,
    Form(fields): Form<Vec<(String, String)>>,
) -> ApiResult<Response> {
    let wanted: std::collections::HashSet<&str> = fields
        .iter()
        .filter(|(k, _)| k == "name")
        .map(|(_, v)| v.as_str())
        .collect();
    let infos: Vec<_> = list_files(&s.storage_path)
        .await?
        .into_iter()
        .filter(|f| wanted.contains(f.name.as_str())) // tên lạ bị bỏ qua, nên không thể trỏ ra ngoài thư mục
        .collect();
    zip_response(&s, infos).await
}

async fn zip_response(s: &SharedState, infos: Vec<crate::state::FileInfo>) -> ApiResult<Response> {
    let mut entries = Vec::with_capacity(infos.len());
    for f in &infos {
        // File vừa upload đã có CRC trong bộ nhớ đệm; file chép tay vào thư mục thì tính một lần rồi nhớ lại.
        let (crc, size) = match s.cached_crc(&f.name, f.size, f.timestamp) {
            Some(crc) => (crc, f.size),
            None => match file_crc(&s.storage_path.join(&f.name)).await {
                Ok((crc, size)) => {
                    s.cache_crc(&f.name, size, f.timestamp, crc);
                    (crc, size)
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue, // vừa bị xóa
                Err(e) => return Err(e.into()),
            },
        };
        entries.push(ZipEntry {
            name: f.name.clone(),
            size,
            mtime: f.timestamp,
            crc,
        });
    }
    if entries.is_empty() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "No files to download",
        ));
    }

    let plan = ZipPlan::new(entries, ZIP64_LIMIT);
    let length = plan.content_length();
    // Kênh có giới hạn: trình duyệt đọc chậm thì tác vụ ghi tự chậm theo, RAM không phình ra.
    let (tx, rx) = mpsc::channel::<io::Result<Bytes>>(4);
    let dir = s.storage_path.clone();
    tokio::spawn(async move {
        if let Err(e) = write_zip(&plan, &dir, &tx).await {
            let _ = tx.send(Err(e)).await; // làm đứt kết nối để trình duyệt biết file ZIP không hoàn chỉnh
        }
    });

    Ok(Response::builder()
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::CONTENT_LENGTH, length)
        .header(header::CONTENT_DISPOSITION, "attachment; filename=\"teleport.zip\"")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(ReceiverStream::new(rx)))
        .expect("header hợp lệ"))
}

async fn write_zip(plan: &ZipPlan, dir: &FsPath, tx: &mpsc::Sender<io::Result<Bytes>>) -> io::Result<()> {
    for i in 0..plan.len() {
        let e = plan.entry(i);
        if tx.send(Ok(Bytes::from(plan.local_header(i)))).await.is_err() {
            return Ok(()); // người dùng đã hủy tải
        }
        let mut file = File::open(dir.join(&e.name)).await?;
        let mut crc = Crc32::new();
        let mut sent = 0u64;
        loop {
            let mut buf = BytesMut::with_capacity(CHUNK);
            let n = file.read_buf(&mut buf).await?;
            if n == 0 {
                break;
            }
            crc.update(&buf);
            sent += n as u64;
            if sent > e.size {
                return Err(io::Error::other("file changed while zipping"));
            }
            if tx.send(Ok(buf.freeze())).await.is_err() {
                return Ok(());
            }
        }
        // Đã khai báo kích thước và CRC trong header, nên file đổi giữa chừng thì phải báo lỗi chứ không gửi ZIP hỏng.
        if sent != e.size || crc.finish() != e.crc {
            return Err(io::Error::other("file changed while zipping"));
        }
    }
    let _ = tx.send(Ok(Bytes::copy_from_slice(plan.trailer()))).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use RangeSpec::*;

    #[test]
    fn range_parsing_follows_rfc() {
        assert_eq!(parse_range(None, 100), Full);
        assert_eq!(parse_range(Some("bytes=0-9"), 100), Partial(0, 9));
        assert_eq!(parse_range(Some("bytes=90-"), 100), Partial(90, 99));
        assert_eq!(parse_range(Some("bytes=-10"), 100), Partial(90, 99));
        assert_eq!(parse_range(Some("bytes=-500"), 100), Partial(0, 99)); // suffix lớn hơn file
        assert_eq!(parse_range(Some("bytes=50-5000"), 100), Partial(50, 99)); // end bị kẹp
        assert_eq!(parse_range(Some("bytes=100-"), 100), Unsatisfiable);
        assert_eq!(parse_range(Some("bytes=-0"), 100), Unsatisfiable);
        // Không hợp lệ hoặc không hỗ trợ -> bỏ qua Range, trả cả file
        assert_eq!(parse_range(Some("bytes=0-1,5-9"), 100), Full);
        assert_eq!(parse_range(Some("bytes=9-3"), 100), Full);
        assert_eq!(parse_range(Some("items=0-9"), 100), Full);
        assert_eq!(parse_range(Some("bytes=abc-"), 100), Full);
        assert_eq!(parse_range(Some("bytes=0-9"), 0), Full); // file rỗng
    }
}
