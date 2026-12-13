//! Ghi file ZIP dạng "stored" (không nén) theo luồng, không cần thư viện ngoài.
//!
//! Lý do chọn stored: ảnh, video, tài liệu Office, file nén... vốn đã nén sẵn, nén thêm chỉ tốn CPU.
//! Nhờ biết trước CRC32 và kích thước của từng file nên không cần "data descriptor", và tính được
//! chính xác tổng độ dài ZIP trước khi gửi byte đầu tiên (trình duyệt hiện được thanh tiến trình).
//! File hoặc tổng dung lượng từ 4 GiB trở lên tự động dùng ZIP64.

// ───────────────────────────── CRC32 (IEEE, slice-by-8) ─────────────────────────────

const fn make_tables() -> [[u32; 256]; 8] {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut i = 0;
    while i < 256 {
        let mut j = 1;
        while j < 8 {
            let prev = t[j - 1][i];
            t[j][i] = (prev >> 8) ^ t[0][(prev & 0xFF) as usize];
            j += 1;
        }
        i += 1;
    }
    t
}

static TABLES: [[u32; 256]; 8] = make_tables();

#[derive(Clone)]
pub struct Crc32(u32);

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32 {
    pub fn new() -> Self {
        Self(!0)
    }

    pub fn update(&mut self, data: &[u8]) {
        let mut c = self.0;
        let mut chunks = data.chunks_exact(8);
        for ch in &mut chunks {
            let lo = u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]) ^ c;
            let hi = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]);
            c = TABLES[7][(lo & 0xFF) as usize]
                ^ TABLES[6][((lo >> 8) & 0xFF) as usize]
                ^ TABLES[5][((lo >> 16) & 0xFF) as usize]
                ^ TABLES[4][(lo >> 24) as usize]
                ^ TABLES[3][(hi & 0xFF) as usize]
                ^ TABLES[2][((hi >> 8) & 0xFF) as usize]
                ^ TABLES[1][((hi >> 16) & 0xFF) as usize]
                ^ TABLES[0][(hi >> 24) as usize];
        }
        for &b in chunks.remainder() {
            c = TABLES[0][((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
        self.0 = c;
    }

    pub fn finish(&self) -> u32 {
        !self.0
    }
}

// ───────────────────────────── Ngày giờ DOS ─────────────────────────────

/// Số ngày kể từ 1970-01-01 -> (năm, tháng, ngày). Thuật toán của Howard Hinnant.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// (time, date) theo định dạng MS-DOS. Giờ UTC; ngoài khoảng 1980..2107 thì kẹp lại.
fn dos_datetime(unix: u64) -> (u16, u16) {
    let (y, m, d) = civil_from_days((unix / 86_400) as i64);
    let secs = unix % 86_400;
    if y < 1980 {
        return (0, (1 << 5) | 1);
    }
    let year = ((y - 1980) as u16).min(127);
    let date = (year << 9) | ((m as u16) << 5) | d as u16;
    let time = (((secs / 3600) as u16) << 11) | ((((secs / 60) % 60) as u16) << 5) | (((secs % 60) / 2) as u16);
    (time, date)
}

// ───────────────────────────── Bố cục ZIP ─────────────────────────────

/// Từ ngưỡng này trở lên phải dùng ZIP64 (0xFFFFFFFF là giá trị đánh dấu "xem phần mở rộng").
pub const ZIP64_LIMIT: u64 = 0xFFFF_FFFF;

pub struct ZipEntry {
    pub name: String,
    pub size: u64,
    /// Giây kể từ 1970-01-01 (UTC).
    pub mtime: u64,
    pub crc: u32,
}

struct Planned {
    e: ZipEntry,
    offset: u64,
    big_sizes: bool,
    big_offset: bool,
}

pub struct ZipPlan {
    items: Vec<Planned>,
    trailer: Vec<u8>,
    total: u64,
}

fn p16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn p32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn p64(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

const FLAG_UTF8: u16 = 0x0800;

impl ZipPlan {
    /// `limit` là ngưỡng bật ZIP64; production luôn truyền `ZIP64_LIMIT`, test truyền số nhỏ để thử nhánh ZIP64.
    pub fn new(entries: Vec<ZipEntry>, limit: u64) -> Self {
        let mut items = Vec::with_capacity(entries.len());
        let mut offset = 0u64;
        for e in entries {
            let big_sizes = e.size >= limit;
            let big_offset = offset >= limit;
            let header_len = 30 + e.name.len() as u64 + if big_sizes { 20 } else { 0 };
            let next = offset + header_len + e.size;
            items.push(Planned {
                e,
                offset,
                big_sizes,
                big_offset,
            });
            offset = next;
        }
        let cd_offset = offset;

        let mut cd = Vec::new();
        for p in &items {
            central_header(&mut cd, p);
        }
        let n = items.len() as u64;
        let cd_size = cd.len() as u64;
        let zip64_end = cd_offset >= limit || cd_size >= limit || n >= 0xFFFF;

        let mut trailer = cd;
        if zip64_end {
            p32(&mut trailer, 0x0606_4b50); // ZIP64 end of central directory
            p64(&mut trailer, 44);
            p16(&mut trailer, 45);
            p16(&mut trailer, 45);
            p32(&mut trailer, 0);
            p32(&mut trailer, 0);
            p64(&mut trailer, n);
            p64(&mut trailer, n);
            p64(&mut trailer, cd_size);
            p64(&mut trailer, cd_offset);
            p32(&mut trailer, 0x0706_4b50); // ZIP64 end of central directory locator
            p32(&mut trailer, 0);
            p64(&mut trailer, cd_offset + cd_size);
            p32(&mut trailer, 1);
        }
        p32(&mut trailer, 0x0605_4b50); // end of central directory
        p16(&mut trailer, 0);
        p16(&mut trailer, 0);
        let count16 = if zip64_end { 0xFFFF } else { n as u16 };
        p16(&mut trailer, count16);
        p16(&mut trailer, count16);
        p32(&mut trailer, if zip64_end { 0xFFFF_FFFF } else { cd_size as u32 });
        p32(&mut trailer, if zip64_end { 0xFFFF_FFFF } else { cd_offset as u32 });
        p16(&mut trailer, 0);

        let total = cd_offset + trailer.len() as u64;
        Self { items, trailer, total }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn entry(&self, i: usize) -> &ZipEntry {
        &self.items[i].e
    }

    /// Tổng số byte của file ZIP, tính được trước khi gửi.
    pub fn content_length(&self) -> u64 {
        self.total
    }

    /// Phần trailer: thư mục trung tâm + bản ghi kết thúc.
    pub fn trailer(&self) -> &[u8] {
        &self.trailer
    }

    pub fn local_header(&self, i: usize) -> Vec<u8> {
        let p = &self.items[i];
        let (time, date) = dos_datetime(p.e.mtime);
        let mut v = Vec::with_capacity(50 + p.e.name.len());
        p32(&mut v, 0x0403_4b50);
        p16(&mut v, if p.big_sizes { 45 } else { 20 });
        p16(&mut v, FLAG_UTF8);
        p16(&mut v, 0); // stored
        p16(&mut v, time);
        p16(&mut v, date);
        p32(&mut v, p.e.crc);
        let sz32 = if p.big_sizes { 0xFFFF_FFFF } else { p.e.size as u32 };
        p32(&mut v, sz32);
        p32(&mut v, sz32);
        p16(&mut v, p.e.name.len() as u16);
        p16(&mut v, if p.big_sizes { 20 } else { 0 });
        v.extend_from_slice(p.e.name.as_bytes());
        if p.big_sizes {
            p16(&mut v, 0x0001);
            p16(&mut v, 16);
            p64(&mut v, p.e.size);
            p64(&mut v, p.e.size);
        }
        v
    }
}

fn central_header(v: &mut Vec<u8>, p: &Planned) {
    let (time, date) = dos_datetime(p.e.mtime);
    let mut extra = Vec::new();
    if p.big_sizes {
        p64(&mut extra, p.e.size);
        p64(&mut extra, p.e.size);
    }
    if p.big_offset {
        p64(&mut extra, p.offset);
    }
    let zip64 = !extra.is_empty();

    p32(v, 0x0201_4b50);
    p16(v, 45); // phiên bản tạo, host = MS-DOS để không bị hiểu nhầm quyền Unix
    p16(v, if zip64 { 45 } else { 20 });
    p16(v, FLAG_UTF8);
    p16(v, 0);
    p16(v, time);
    p16(v, date);
    p32(v, p.e.crc);
    let sz32 = if p.big_sizes { 0xFFFF_FFFF } else { p.e.size as u32 };
    p32(v, sz32);
    p32(v, sz32);
    p16(v, p.e.name.len() as u16);
    p16(v, if zip64 { extra.len() as u16 + 4 } else { 0 });
    p16(v, 0); // chú thích
    p16(v, 0); // số đĩa
    p16(v, 0); // thuộc tính nội bộ
    p32(v, 0); // thuộc tính ngoài
    p32(v, if p.big_offset { 0xFFFF_FFFF } else { p.offset as u32 });
    v.extend_from_slice(p.e.name.as_bytes());
    if zip64 {
        p16(v, 0x0001);
        p16(v, extra.len() as u16);
        v.extend_from_slice(&extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_vector() {
        let mut c = Crc32::new();
        c.update(b"123456789");
        assert_eq!(c.finish(), 0xCBF4_3926);
    }

    #[test]
    fn crc32_chunking_does_not_matter_and_matches_bitwise_reference() {
        fn reference(data: &[u8]) -> u32 {
            let mut c = !0u32;
            for &b in data {
                c ^= b as u32;
                for _ in 0..8 {
                    c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        let data: Vec<u8> = (0..5003u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let mut whole = Crc32::new();
        whole.update(&data);
        let mut parts = Crc32::new();
        for piece in data.chunks(7) {
            parts.update(piece);
        }
        assert_eq!(whole.finish(), reference(&data));
        assert_eq!(parts.finish(), reference(&data));
    }

    #[test]
    fn dos_datetime_matches_known_dates() {
        // 2026-12-10 09:30:44 UTC
        let (time, date) = dos_datetime(1_796_895_044);
        assert_eq!(date >> 9, 2026 - 1980);
        assert_eq!((date >> 5) & 0xF, 12);
        assert_eq!(date & 0x1F, 10);
        assert_eq!(time >> 11, 9);
        assert_eq!((time >> 5) & 0x3F, 30);
        assert_eq!((time & 0x1F) * 2, 44);
        // Trước 1980 bị kẹp về 1980-01-01.
        assert_eq!(dos_datetime(0), (0, 0x21));
    }

    fn sample() -> Vec<(ZipEntry, Vec<u8>)> {
        ["héllo.txt", "empty.bin", "data.bin"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let data: Vec<u8> = (0..(i * 1000) as u32).map(|x| (x % 251) as u8).collect();
                let mut c = Crc32::new();
                c.update(&data);
                (
                    ZipEntry {
                        name: (*name).into(),
                        size: data.len() as u64,
                        mtime: 1_796_895_044,
                        crc: c.finish(),
                    },
                    data,
                )
            })
            .collect()
    }

    fn build(limit: u64) -> (Vec<u8>, ZipPlan) {
        let items = sample();
        let datas: Vec<Vec<u8>> = items.iter().map(|(_, d)| d.clone()).collect();
        let plan = ZipPlan::new(items.into_iter().map(|(e, _)| e).collect(), limit);
        let mut out = Vec::new();
        for (i, d) in datas.iter().enumerate() {
            out.extend_from_slice(&plan.local_header(i));
            out.extend_from_slice(d);
        }
        out.extend_from_slice(plan.trailer());
        (out, plan)
    }

    #[test]
    fn declared_length_equals_real_length_with_and_without_zip64() {
        for limit in [ZIP64_LIMIT, 0, 1500] {
            let (bytes, plan) = build(limit);
            assert_eq!(bytes.len() as u64, plan.content_length(), "limit = {limit}");
        }
    }

    #[test]
    fn plain_zip_has_no_zip64_records_and_zip64_zip_has_them() {
        let (plain, _) = build(ZIP64_LIMIT);
        let (big, _) = build(0);
        let has = |hay: &[u8], sig: u32| hay.windows(4).any(|w| w == sig.to_le_bytes());
        assert!(!has(&plain, 0x0606_4b50) && !has(&plain, 0x0706_4b50));
        assert!(has(&big, 0x0606_4b50) && has(&big, 0x0706_4b50));
        assert!(has(&plain, 0x0605_4b50) && has(&big, 0x0605_4b50));
    }

    /// Ghi ZIP ra đĩa để đối chiếu bằng công cụ bên ngoài (unzip, python): `TELEPORT_TEST_OUT=/tmp/x cargo test`.
    #[test]
    fn write_samples_for_external_validation() {
        let Ok(dir) = std::env::var("TELEPORT_TEST_OUT") else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        for (name, limit) in [("plain.zip", ZIP64_LIMIT), ("zip64.zip", 0), ("mixed.zip", 1500)] {
            std::fs::write(format!("{dir}/{name}"), build(limit).0).unwrap();
        }
    }
}
