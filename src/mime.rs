//! Xác định loại file được phép xem trước (inline) theo đuôi file.
//!
//! Chủ đích: KHÔNG bao giờ phục vụ HTML/JS/XML với kiểu gốc. File do người khác trong LAN gửi lên
//! mà chạy được script trong trang này thì họ có thể đọc/xóa dữ liệu của người xem. Các định dạng
//! đó chỉ được xem dưới dạng văn bản thuần; SVG thì kèm CSP `sandbox` để script không chạy được.

pub struct Preview {
    pub mime: &'static str,
    /// Thêm `Content-Security-Policy: sandbox` (dùng cho SVG).
    pub sandbox: bool,
}

const fn p(mime: &'static str) -> Option<Preview> {
    Some(Preview { mime, sandbox: false })
}

const TEXT: &str = "text/plain; charset=utf-8";

pub fn preview_for(name: &str) -> Option<Preview> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        // ảnh
        "jpg" | "jpeg" | "jpe" => p("image/jpeg"),
        "png" => p("image/png"),
        "gif" => p("image/gif"),
        "webp" => p("image/webp"),
        "avif" => p("image/avif"),
        "bmp" => p("image/bmp"),
        "ico" => p("image/x-icon"),
        "heic" => p("image/heic"),
        "heif" => p("image/heif"),
        "svg" => Some(Preview {
            mime: "image/svg+xml",
            sandbox: true,
        }),
        // video
        "mp4" | "m4v" => p("video/mp4"),
        "mov" => p("video/quicktime"),
        "webm" => p("video/webm"),
        "ogv" => p("video/ogg"),
        // âm thanh
        "mp3" => p("audio/mpeg"),
        "m4a" => p("audio/mp4"),
        "aac" => p("audio/aac"),
        "wav" => p("audio/wav"),
        "ogg" | "oga" | "opus" => p("audio/ogg"),
        "flac" => p("audio/flac"),
        "weba" => p("audio/webm"),
        "caf" => p("audio/x-caf"),
        // tài liệu
        "pdf" => p("application/pdf"),
        // văn bản và mã nguồn, luôn trả về text/plain
        "txt" | "md" | "markdown" | "json" | "csv" | "tsv" | "log" | "xml" | "html" | "htm" | "css" | "js" | "mjs"
        | "ts" | "tsx" | "jsx" | "rs" | "py" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "go" | "rb" | "php"
        | "sh" | "bat" | "ps1" | "yml" | "yaml" | "toml" | "ini" | "conf" | "cfg" | "sql" | "tex" | "srt" | "vtt"
        | "diff" | "patch" | "env" | "gitignore" | "kt" | "swift" | "lua" => p(TEXT),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_content_is_never_served_with_its_native_type() {
        for name in ["a.html", "a.HTM", "a.js", "a.xml", "a.css", "a.mjs"] {
            assert_eq!(preview_for(name).unwrap().mime, TEXT, "{name}");
        }
        let svg = preview_for("logo.SVG").unwrap();
        assert!(svg.sandbox && svg.mime == "image/svg+xml");
    }

    #[test]
    fn unknown_and_extensionless_files_are_not_previewable() {
        assert!(preview_for("README").is_none());
        assert!(preview_for("archive.zip").is_none());
        assert!(preview_for("setup.exe").is_none());
        assert_eq!(preview_for("IMG_1.HEIC").unwrap().mime, "image/heic");
    }
}
