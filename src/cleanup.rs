//! Tự động xóa file cũ (tùy chọn, bật bằng `--max-age <giờ>`).

use std::time::{Duration, SystemTime};

use crate::state::{file_pin_key, is_temp_name, AppState, SharedState, SystemEvent};

pub fn spawn(state: SharedState, max_age_hours: f64) {
    let max_age = Duration::from_secs_f64(max_age_hours * 3600.0);
    // Quét thường xuyên bằng 1/4 hạn dùng, nhưng không dưới 5 giây và không quá 10 phút.
    let every = (max_age / 4).clamp(Duration::from_secs(5), Duration::from_secs(600));
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(every);
        loop {
            tick.tick().await;
            let n = sweep(&state, max_age).await;
            if n > 0 {
                println!("  Đã tự động xóa {n} file quá hạn.");
            }
        }
    });
}

/// Xóa các file đã "đến" thư mục quá `max_age`. Trả về số file đã xóa.
///
/// Tuổi tính từ lúc file được tạo trong thư mục (không phải ngày sửa đổi gốc), vì Windows Explorer
/// giữ nguyên ngày sửa đổi khi chép file, nên file cũ chép vào sẽ bị xóa ngay nếu tính theo ngày đó.
pub async fn sweep(state: &AppState, max_age: Duration) -> usize {
    let Ok(mut rd) = tokio::fs::read_dir(&state.storage_path).await else {
        return 0;
    };
    let mut removed = 0;
    while let Ok(Some(entry)) = rd.next_entry().await {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if is_temp_name(&name) {
            continue; // upload đang diễn ra
        }
        if state.is_pinned(&file_pin_key(&name)) {
            continue; // file đã ghim thì được giữ lại
        }
        let Ok(meta) = entry.metadata().await else { continue };
        if !meta.is_file() {
            continue;
        }
        let Ok(arrived) = meta.created().or_else(|_| meta.modified()) else {
            continue;
        };
        let age = SystemTime::now().duration_since(arrived).unwrap_or_default();
        if age > max_age && tokio::fs::remove_file(entry.path()).await.is_ok() {
            state.forget_crc(&name);
            state.publish(SystemEvent::FileDeleted { name });
            removed += 1;
        }
        // Xóa thất bại (ví dụ Windows đang có người tải file đó) thì lần quét sau thử lại.
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn removes_only_files_older_than_the_limit() {
        let dir = std::env::temp_dir().join(format!("teleport-cleanup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(dir.join("old.txt"), "x").unwrap();
        std::fs::write(dir.join(".teleport-1-1.part"), "x").unwrap(); // file tạm cũ vẫn phải được giữ
        tokio::time::sleep(Duration::from_millis(400)).await;
        std::fs::write(dir.join("new.txt"), "x").unwrap();
        std::fs::write(dir.join("pinned.txt"), "x").unwrap(); // cũ nhưng đã ghim nên phải được giữ

        let state = AppState::new(dir.clone(), 10, None, None);
        state.pin(&file_pin_key("pinned.txt"));
        let mut rx = state.tx.subscribe();
        let n = sweep(&state, Duration::from_millis(200)).await;

        assert_eq!(n, 1);
        assert!(!dir.join("old.txt").exists());
        assert!(dir.join("new.txt").exists());
        assert!(dir.join("pinned.txt").exists());
        assert!(dir.join(".teleport-1-1.part").exists());
        assert!(matches!(rx.try_recv(), Ok(SystemEvent::FileDeleted { name }) if name == "old.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
