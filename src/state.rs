use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex as StdMutex, RwLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tokio::sync::{broadcast, Mutex};

use crate::auth::Auth;

pub type SharedState = Arc<AppState>;

/// Tiền tố của file tạm khi đang upload. Các file này bị ẩn khỏi danh sách.
pub const TEMP_PREFIX: &str = ".teleport-";

pub fn is_temp_name(name: &str) -> bool {
    name.starts_with(TEMP_PREFIX) && name.ends_with(".part")
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TextItem {
    pub id: u64,
    pub content: String,
    pub timestamp: u64,
}

/// Sự kiện phát tới mọi trình duyệt đang mở qua SSE.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum SystemEvent {
    FileAdded {
        name: String,
        size: u64,
        timestamp: u64,
    },
    FileDeleted {
        name: String,
    },
    TextAdded {
        id: u64,
        content: String,
        timestamp: u64,
    },
    TextDeleted {
        id: u64,
    },
    /// `key` có dạng `f:<tên file>` hoặc `t:<id>` (xem `file_pin_key`, `text_pin_key`).
    Pinned {
        key: String,
    },
    Unpinned {
        key: String,
    },
}

/// Khóa ghim của một file.
pub fn file_pin_key(name: &str) -> String {
    format!("f:{name}")
}

/// Khóa ghim của một tin nhắn văn bản.
pub fn text_pin_key(id: u64) -> String {
    format!("t:{id}")
}

/// CRC32 của một file, chỉ dùng được khi cả kích thước lẫn thời gian sửa đổi còn khớp.
#[derive(Clone, Copy)]
struct CrcEntry {
    size: u64,
    mtime: u64,
    crc: u32,
}

pub struct AppState {
    pub tx: broadcast::Sender<SystemEvent>,
    pub text_history: RwLock<VecDeque<TextItem>>,
    /// Các mục đã ghim, theo thứ tự ghim (cũ nhất trước). Chỉ lưu trong bộ nhớ, như lịch sử văn bản.
    pins: RwLock<Vec<String>>,
    pub storage_path: PathBuf,
    pub max_text_history: usize,
    /// Tuần tự hóa bước "chọn tên cuối + đổi tên" để hai upload trùng tên không ghi đè nhau.
    pub finalize_lock: Mutex<()>,
    /// `None` = không đặt PIN, ai trong LAN cũng dùng được.
    pub auth: Option<Auth>,
    /// `None` = không tự xóa file cũ.
    pub max_age_hours: Option<f64>,
    crc_cache: StdMutex<HashMap<String, CrcEntry>>,
    next_text_id: AtomicU64,
    next_temp_id: AtomicU64,
}

impl AppState {
    pub fn new(
        storage_path: PathBuf,
        max_text_history: usize,
        auth: Option<Auth>,
        max_age_hours: Option<f64>,
    ) -> SharedState {
        let (tx, _) = broadcast::channel(256);
        Arc::new(Self {
            tx,
            text_history: RwLock::new(VecDeque::new()),
            pins: RwLock::new(Vec::new()),
            storage_path,
            max_text_history,
            finalize_lock: Mutex::new(()),
            auth,
            max_age_hours,
            crc_cache: StdMutex::new(HashMap::new()),
            next_text_id: AtomicU64::new(1),
            next_temp_id: AtomicU64::new(1),
        })
    }

    pub fn publish(&self, event: SystemEvent) {
        // Lỗi nghĩa là chưa có ai đang lắng nghe, không cần xử lý.
        let _ = self.tx.send(event);
    }

    // ── Ghim ──

    pub fn pins(&self) -> Vec<String> {
        self.pins.read().unwrap().clone()
    }

    pub fn is_pinned(&self, key: &str) -> bool {
        self.pins.read().unwrap().iter().any(|k| k == key)
    }

    /// Trả về `true` nếu có thay đổi (ghim lại mục đã ghim thì không đổi gì).
    pub fn pin(&self, key: &str) -> bool {
        let mut pins = self.pins.write().unwrap();
        if pins.iter().any(|k| k == key) {
            return false;
        }
        pins.push(key.to_owned());
        true
    }

    /// Trả về `true` nếu mục đó đang được ghim và đã bị bỏ ghim.
    pub fn unpin(&self, key: &str) -> bool {
        let mut pins = self.pins.write().unwrap();
        let before = pins.len();
        pins.retain(|k| k != key);
        pins.len() != before
    }

    pub fn next_text_id(&self) -> u64 {
        self.next_text_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn next_temp_path(&self) -> PathBuf {
        let n = self.next_temp_id.fetch_add(1, Ordering::Relaxed);
        self.storage_path
            .join(format!("{TEMP_PREFIX}{}-{n}.part", std::process::id()))
    }

    // ── Bộ nhớ đệm CRC: upload tính sẵn CRC theo từng chunk, nên tải ZIP không phải đọc lại file ──

    pub fn cache_crc(&self, name: &str, size: u64, mtime: u64, crc: u32) {
        self.crc_cache
            .lock()
            .unwrap()
            .insert(name.to_owned(), CrcEntry { size, mtime, crc });
    }

    pub fn cached_crc(&self, name: &str, size: u64, mtime: u64) -> Option<u32> {
        let cache = self.crc_cache.lock().unwrap();
        let e = cache.get(name)?;
        (e.size == size && e.mtime == mtime).then_some(e.crc)
    }

    pub fn forget_crc(&self, name: &str) {
        self.crc_cache.lock().unwrap().remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_keep_order_and_ignore_duplicates() {
        let state = AppState::new(PathBuf::from("."), 10, None, None);
        assert!(state.pin(&file_pin_key("a.txt")));
        assert!(state.pin(&text_pin_key(7)));
        assert!(!state.pin(&file_pin_key("a.txt")), "ghim lại không được đổi gì");
        assert_eq!(state.pins(), vec!["f:a.txt".to_owned(), "t:7".to_owned()]);
        assert!(state.is_pinned("t:7"));
        assert!(state.unpin("t:7"));
        assert!(!state.unpin("t:7"), "bỏ ghim lần hai không đổi gì");
        assert_eq!(state.pins(), vec!["f:a.txt".to_owned()]);
    }
}
