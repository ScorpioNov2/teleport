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
fn score(ip: Ipv4Addr) -> u8 {
    let o = ip.octets();
    if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_multicast() {
        return 0;
    }
    // 100.64.0.0/10 (CGNAT, Tailscale...) không phải LAN thật.
    if o[0] == 100 && (64..=127).contains(&o[1]) {
        return 0;
    }
    match o {
        [192, 168, ..] => 3,
        [10, ..] | [172, 16..=31, ..] => 2,
        _ => 0,
    }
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

/// Tìm IP mạng nội bộ mà điện thoại có thể truy cập.
///
/// Thứ tự: (1) IP do bảng định tuyến chọn, (2) quét các card mạng thật,
/// ưu tiên dải 192.168.x.x, sau đó 10.x / 172.16-31.x, bỏ qua card ảo và dải VPN.
pub fn detect_lan_ip() -> Ipv4Addr {
    let route = route_ip();

    let mut candidates: Vec<(Ipv4Addr, u8)> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback() && !is_virtual_name(&i.name))
        .filter_map(|i| match i.ip() {
            IpAddr::V4(v4) => Some((v4, score(v4))),
            _ => None,
        })
        .filter(|(_, s)| *s > 0)
        .collect();

    // Điểm cao nhất thắng; nếu hòa thì ưu tiên IP mà hệ điều hành chọn làm tuyến mặc định.
    candidates.sort_by_key(|(ip, s)| (std::cmp::Reverse(*s), Some(*ip) != route));
    if let Some((ip, _)) = candidates.first() {
        return *ip;
    }

    match route {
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
