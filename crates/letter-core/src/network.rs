//! Which addresses lie in the internet, for requests that a message causes.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether an address belongs to a server in the internet. A message must not
/// reach this computer, the user's router or a printer.
pub fn is_public_address(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    // 100.64.0.0/10 belongs to providers and VPNs, 0.0.0.0/8 to this host.
    let is_shared = first == 100 && (64..128).contains(&second);
    // 198.18.0.0/15 is for measuring networks, 192.0.0.0/24 for protocols.
    let is_special =
        (first == 198 && (18..20).contains(&second)) || (first == 192 && second == 0 && third == 0);
    !(address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_multicast()
        || first == 0
        || first >= 240
        || is_shared
        || is_special)
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let [first, second, third, .., high, low] = address.segments();
    let embedded = |high: u16, low: u16| {
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    match (first, second) {
        // An IPv4 address that a gateway translates.
        (0x64, 0xff9b) => third == 0 && embedded(high, low),
        // The same for a tunnel (6to4).
        (0x2002, _) => embedded(second, third),
        // Everything that was given out so far. The rest holds this computer,
        // local networks and groups.
        _ => first & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_in_the_local_network_is_known_in_every_spelling() {
        let is_public = |text: &str| is_public_address(text.parse().expect("an address"));

        for server in ["93.184.216.34", "2606:4700::1111", "64:ff9b::5db8:d822"] {
            assert!(is_public(server), "{server}");
        }
        for local in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "198.18.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:c0a8:101::1",
            "fc00::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!is_public(local), "{local}");
        }
    }
}
