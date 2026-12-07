use reqwest::Url;
use std::net::IpAddr;

/// `localhost`, a `.localhost` name, or a loopback IP (IPv6 may be bracketed).
pub fn is_loopback_host(host: &str) -> bool {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The warning to confirm before a password or token goes to `address`, when it is plain
/// `http://` to anything but this machine.
pub fn cleartext_warning(address: &str) -> Option<String> {
    let url = Url::parse(address.trim()).ok()?;
    if url.scheme() != "http" || url.host_str().is_none_or(is_loopback_host) {
        return None;
    }
    Some(format!(
        "{} uses plain http://, so your password and login token would travel unencrypted. \
         Anyone who can see the traffic between here and the server could read them. \
         Use https:// if the server has it. Press Y to continue over http:// anyway, \
         or any other key to change the address.",
        url.host_str().unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_hosts_are_recognized() {
        for host in ["localhost", "LOCALHOST", "abs.localhost", "127.0.0.1", "127.4.5.6", "::1", "[::1]"] {
            assert!(is_loopback_host(host), "{host}");
        }
        for host in ["192.168.1.10", "10.0.0.2", "abs.example.com", "0.0.0.0", "localhost.example.com", ""] {
            assert!(!is_loopback_host(host), "{host}");
        }
    }

    #[test]
    fn only_plain_http_to_another_machine_warns() {
        assert!(cleartext_warning("http://192.168.1.10:13378").is_some());
        assert!(cleartext_warning(" HTTP://abs.example.com/ ").is_some());
        assert!(cleartext_warning("http://localhost:13378").is_none());
        assert!(cleartext_warning("http://127.0.0.1").is_none());
        assert!(cleartext_warning("http://[::1]:13378").is_none());
        assert!(cleartext_warning("https://abs.example.com").is_none());
        assert!(cleartext_warning("not a url").is_none());
    }
}
