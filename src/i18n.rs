use serde_json::{json, Value};

/// Danh sách ngôn ngữ giao diện, nhúng thẳng vào file thực thi.
///
/// Thêm ngôn ngữ mới chỉ cần 2 bước:
///
/// 1. Tạo `assets/i18n/<mã>.json` (sao chép `en.json`, đổi `_name` và dịch các giá trị).
/// 2. Thêm một dòng vào bảng dưới đây.
///
/// Lệnh `cargo test` sẽ báo nếu file dịch thiếu hoặc thừa khóa so với `en.json`.
pub const LOCALES: &[(&str, &str)] = &[
    ("en", include_str!("../assets/i18n/en.json")),
    ("vi", include_str!("../assets/i18n/vi.json")),
    ("ru", include_str!("../assets/i18n/ru.json")),
];

pub fn get(code: &str) -> Option<&'static str> {
    LOCALES.iter().find(|(c, _)| *c == code).map(|(_, json)| *json)
}

/// [{ "code": "en", "name": "English" }, ...] để trình duyệt dựng menu chọn ngôn ngữ.
pub fn list() -> Value {
    let items: Vec<Value> = LOCALES
        .iter()
        .map(|(code, raw)| {
            let name = serde_json::from_str::<Value>(raw)
                .ok()
                .and_then(|v| v.get("_name").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_else(|| (*code).to_owned());
            json!({ "code": code, "name": name })
        })
        .collect();
    Value::Array(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(raw: &str) -> BTreeSet<String> {
        let v: Value = serde_json::from_str(raw).expect("file dịch phải là JSON hợp lệ");
        v.as_object().expect("gốc phải là object").keys().cloned().collect()
    }

    #[test]
    fn every_locale_has_the_same_keys_as_english() {
        let base = keys(get("en").unwrap());
        for (code, raw) in LOCALES {
            let k = keys(raw);
            let missing: Vec<_> = base.difference(&k).collect();
            let extra: Vec<_> = k.difference(&base).collect();
            assert!(missing.is_empty(), "[{code}] thiếu khóa: {missing:?}");
            assert!(extra.is_empty(), "[{code}] thừa khóa: {extra:?}");
        }
    }

    #[test]
    fn every_locale_has_a_name_and_no_empty_values() {
        for (code, raw) in LOCALES {
            let v: Value = serde_json::from_str(raw).unwrap();
            assert!(v.get("_name").and_then(Value::as_str).is_some(), "[{code}] thiếu _name");
            for (k, val) in v.as_object().unwrap() {
                assert!(
                    val.as_str().is_some_and(|s| !s.is_empty()),
                    "[{code}] giá trị rỗng: {k}"
                );
            }
        }
    }
}
