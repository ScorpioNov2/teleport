use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use qrcode::{render::unicode, QrCode};

/// Tên card mạng ảo (VPN, Docker, máy ảo...) cần bỏ qua.
fn is_virtual_name(name: &str) -> bool {
    let n = name.to_lowercase();
    const PREFIX: &[&str] = &[
        "lo", "tun", "tap", "utun", "wg", "zt", "veth", "br-", "docker", "virbr", "vmnet", "vboxnet", "ppp", "awdl",
        "llw", "ham",
    ];
    const CONTAINS: &[&str] = &[
        "docker",
        "vethernet",
        "vmware",
        "virtualbox",
        "vbox",
        "hyper-v",
        "wsl",
        "tailscale",
        "zerotier",
        "wireguard",
        "openvpn",
        "tap-windows",
        "nordlynx",
        "loopback",
        "pseudo",
        "vpn",
        "tunnel",
    ];
    PREFIX.iter().any(|p| n.starts_with(p)) || CONTAINS.iter().any(|c| n.contains(c))
}

/// Điểm ưu tiên của một địa chỉ. 0 = loại bỏ.
///
/// Dải riêng (192.168.x.x, 10.x, 172.16-31.x) được ưu tiên nhất. Địa chỉ khác (IP công cộng, hoặc dải
/// 100.64.0.0/10) vẫn được giữ với điểm thấp: Wi-Fi của nhiều trường học, công ty cấp thẳng các địa chỉ
/// này cho thiết bị, và nếu loại bỏ hết thì Teleport sẽ rơi về 127.0.0.1, khiến mã QR không dùng được.
/// Card ảo (VPN, Tailscale...) đã bị loại từ trước theo tên card.
fn score(ip: Ipv4Addr) -> u8 {
    let o = ip.octets();
    if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
        return 0;
    }
    match o {
        [192, 168, ..] => 3,
        [10, ..] | [172, 16..=31, ..] => 2,
        _ => 1,
    }
}

/// `true` nếu địa chỉ thuộc dải mạng riêng (192.168.x.x, 10.x, 172.16-31.x).
pub fn is_private(ip: Ipv4Addr) -> bool {
    score(ip) >= 2
}

/// Một địa chỉ IPv4 của máy mà điện thoại có thể thử kết nối tới.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub ip: Ipv4Addr,
    /// Tên card mạng (ví dụ "Wi-Fi", "Ethernet", "wlan0").
    pub name: String,
    /// `true` nếu thuộc dải mạng riêng (192.168.x.x, 10.x, 172.16-31.x).
    pub private: bool,
}

/// Hỏi hệ điều hành xem gói tin đi ra ngoài sẽ dùng IP nguồn nào.
/// `connect` trên UDP chỉ chọn tuyến đường, không gửi gói tin nào.
fn route_ip() -> Option<Ipv4Addr> {
    for target in ["192.168.1.1:80", "10.255.255.255:1"] {
        let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
            continue;
        };
        if sock.connect(target).is_err() {
            continue;
        }
        if let Ok(addr) = sock.local_addr() {
            if let IpAddr::V4(v4) = addr.ip() {
                if !v4.is_unspecified() {
                    return Some(v4);
                }
            }
        }
    }
    None
}

/// Mọi địa chỉ IPv4 của các card mạng thật, tốt nhất trước. Rỗng nếu máy không nối mạng.
///
/// Điểm cao nhất thắng (dải riêng trước, 192.168.x.x trước 10.x); nếu hòa thì ưu tiên IP mà hệ điều hành
/// chọn làm tuyến mặc định. Card ảo (Docker, VPN, máy ảo...) bị bỏ qua.
pub fn lan_candidates() -> Vec<Candidate> {
    let route = route_ip();
    let mut found: Vec<(Candidate, u8)> = Vec::new();
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        if iface.is_loopback() || is_virtual_name(&iface.name) {
            continue;
        }
        let IpAddr::V4(ip) = iface.ip() else { continue };
        let s = score(ip);
        if s == 0 || found.iter().any(|(c, _)| c.ip == ip) {
            continue;
        }
        found.push((
            Candidate {
                ip,
                name: iface.name,
                private: is_private(ip),
            },
            s,
        ));
    }
    found.sort_by_key(|(c, s)| (std::cmp::Reverse(*s), Some(c.ip) != route));
    found.into_iter().map(|(c, _)| c).collect()
}

/// Tìm IP mạng nội bộ mà điện thoại có thể truy cập.
///
/// Thứ tự: (1) địa chỉ tốt nhất trong `lan_candidates`, (2) IP do bảng định tuyến chọn, (3) 127.0.0.1.
pub fn detect_lan_ip() -> Ipv4Addr {
    if let Some(c) = lan_candidates().first() {
        return c.ip;
    }
    match route_ip() {
        Some(ip) if score(ip) > 0 => ip,
        _ => Ipv4Addr::LOCALHOST,
    }
}

/// Vẽ mã QR bằng ký tự khối Unicode (▀ ▄ █).
pub fn render_qr(url: &str, light_terminal: bool) -> Option<String> {
    let code = QrCode::new(url.as_bytes()).ok()?;
    let mut r = code.render::<unicode::Dense1x2>();
    r.quiet_zone(true);
    // Terminal nền tối: module "tối" của QR phải hiển thị là khoảng trống để quét được.
    let (dark, light) = if light_terminal {
        (unicode::Dense1x2::Dark, unicode::Dense1x2::Light)
    } else {
        (unicode::Dense1x2::Light, unicode::Dense1x2::Dark)
    };
    Some(r.dark_color(dark).light_color(light).build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_ranges_beat_other_addresses() {
        assert_eq!(score(Ipv4Addr::new(192, 168, 1, 5)), 3);
        assert_eq!(score(Ipv4Addr::new(10, 0, 0, 5)), 2);
        assert_eq!(score(Ipv4Addr::new(172, 20, 0, 5)), 2);
        assert!(
            score(Ipv4Addr::new(172, 32, 0, 5)) < 2,
            "172.32.x.x không thuộc dải riêng"
        );
    }

    #[test]
    fn public_and_cgnat_addresses_are_kept_as_a_last_resort() {
        // Wi-Fi trường học thường cấp IP công cộng hoặc 100.64.0.0/10 thẳng cho thiết bị.
        assert_eq!(score(Ipv4Addr::new(195, 19, 40, 7)), 1);
        assert_eq!(score(Ipv4Addr::new(100, 72, 3, 9)), 1);
    }

    #[test]
    fn unusable_addresses_are_rejected() {
        for ip in [
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::new(169, 254, 3, 4),
            Ipv4Addr::new(224, 0, 0, 1),
            Ipv4Addr::BROADCAST,
        ] {
            assert_eq!(score(ip), 0, "{ip}");
        }
    }

    #[test]
    fn virtual_adapters_are_recognised_by_name() {
        for n in [
            "docker0",
            "vEthernet (WSL)",
            "Tailscale",
            "tun0",
            "VirtualBox Host-Only Network",
        ] {
            assert!(is_virtual_name(n), "{n}");
        }
        for n in ["Wi-Fi", "Ethernet", "wlan0", "en0", "eth0"] {
            assert!(!is_virtual_name(n), "{n}");
        }
    }
}
