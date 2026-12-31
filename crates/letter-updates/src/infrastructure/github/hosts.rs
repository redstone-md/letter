use reqwest::redirect::Policy;
use url::{Host, Url};

const MOST_REDIRECTS: usize = 5;

/// Where GitHub answers itself, and the two stores to which it sends for the
/// files of releases.
const HOSTS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Whether nothing between here and there can read or change what is sent.
pub(super) fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}

fn is_github(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|host| HOSTS.contains(&host))
}

/// GitHub answers with the address of a store. No answer leads anywhere else.
/// A server of a test, on this computer, may lead to itself.
pub(super) fn redirects(is_local: bool) -> Policy {
    Policy::custom(move |attempt| {
        let is_allowed = is_github(attempt.url()) || is_local && is_loopback(attempt.url());
        if !is_allowed {
            attempt.error("redirected to a server that is not one of GitHub")
        } else if attempt.previous().len() > MOST_REDIRECTS {
            attempt.error("redirected too often")
        } else {
            attempt.follow()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_over_https_is_followed() {
        let cases = [
            ("https://release-assets.githubusercontent.com/a?b=c", true),
            ("https://objects.githubusercontent.com/a", true),
            ("http://github.com/a", false),
            ("https://github.com:8443/a", false),
            ("https://github.com.example.com/a", false),
            ("https://raw.githubusercontent.com/a", false),
        ];
        for (url, is_allowed) in cases {
            let parsed = Url::parse(url).expect("an address");
            assert_eq!(is_github(&parsed), is_allowed, "{url}");
        }
    }
}
