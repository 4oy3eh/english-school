//! Who sent a request, for the logs and the limit on wrong test links
//! ([`crate::link_throttle`]): the client's address and its User-Agent.
//!
//! The address is the socket's peer. Behind the Caddy reverse proxy of the
//! exam server every peer is loopback, so then the right-most address of
//! `X-Forwarded-For` (the one Caddy saw) counts instead. The header is never
//! trusted from any other peer: on the teacher's PC students reach the
//! server directly over the classroom network and could write anything in
//! it.

use std::{
    convert::Infallible,
    fmt,
    net::{IpAddr, SocketAddr},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderMap, header, request::Parts},
};

/// Longest User-Agent written to the log, in characters.
const MAX_USER_AGENT: usize = 200;

/// The header a reverse proxy adds the client's address to.
const X_FORWARDED_FOR: &str = "x-forwarded-for";

/// The client's address, `None` when the server was not started with the
/// peer's address (the router called directly, as the tests do).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientAddr(pub Option<IpAddr>);

impl fmt::Display for ClientAddr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(ip) => ip.fmt(formatter),
            None => formatter.write_str("unknown"),
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for ClientAddr {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let peer = (parts.extensions.get::<ConnectInfo<SocketAddr>>()).map(|info| info.0);
        let forwarded = (parts.headers.get_all(X_FORWARDED_FOR).iter().next_back())
            .and_then(|value| value.to_str().ok());
        std::future::ready(Ok(Self(client_ip(peer, forwarded))))
    }
}

/// The client's address from the socket's `peer` and the last
/// `X-Forwarded-For` header: the header's right-most address when the peer
/// is loopback (the reverse proxy) and it holds one, else the peer's.
#[must_use]
pub fn client_ip(peer: Option<SocketAddr>, forwarded: Option<&str>) -> Option<IpAddr> {
    let peer = peer?.ip().to_canonical();
    if !peer.is_loopback() {
        return Some(peer);
    }
    let proxied = forwarded
        .and_then(|header| header.rsplit(',').next())
        .map(str::trim)
        .and_then(|last| {
            (last.parse::<IpAddr>().ok())
                .or_else(|| last.parse::<SocketAddr>().ok().map(|addr| addr.ip()))
        });
    Some(proxied.map_or(peer, |ip| ip.to_canonical()))
}

/// The request's User-Agent for the log, cut to [`MAX_USER_AGENT`]
/// characters; `unknown` without one.
#[must_use]
pub fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map_or_else(
            || "unknown".to_owned(),
            |agent| agent.chars().take(MAX_USER_AGENT).collect(),
        )
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, SocketAddr};

    use super::client_ip;

    /// `text` as a socket address; the tests write only valid ones.
    fn addr(text: &str) -> Option<SocketAddr> {
        text.parse().ok()
    }

    /// `text` as an IP address.
    fn ip(text: &str) -> Option<IpAddr> {
        text.parse().ok()
    }

    #[test]
    fn a_direct_client_is_its_peer_whatever_the_header_says() {
        let peer = addr("192.168.1.20:50000");
        assert_eq!(client_ip(peer, None), ip("192.168.1.20"));
        assert_eq!(client_ip(peer, Some("10.0.0.1")), ip("192.168.1.20"));
    }

    #[test]
    fn behind_the_proxy_the_right_most_forwarded_address_counts() {
        let proxy = addr("127.0.0.1:41000");
        assert_eq!(
            client_ip(proxy, Some("1.2.3.4, 203.0.113.7")),
            ip("203.0.113.7")
        );
        assert_eq!(client_ip(proxy, Some(" 2001:db8::1 ")), ip("2001:db8::1"));
        assert_eq!(
            client_ip(addr("[::1]:41000"), Some("203.0.113.7:5000")),
            ip("203.0.113.7")
        );
        assert_eq!(
            client_ip(addr("[::ffff:127.0.0.1]:41000"), Some("203.0.113.7")),
            ip("203.0.113.7")
        );
    }

    #[test]
    fn behind_the_proxy_without_a_usable_header_the_peer_counts() {
        let proxy = addr("127.0.0.1:41000");
        assert_eq!(client_ip(proxy, None), ip("127.0.0.1"));
        assert_eq!(client_ip(proxy, Some("not an address")), ip("127.0.0.1"));
    }

    #[test]
    fn without_a_peer_the_client_is_unknown() {
        assert_eq!(client_ip(None, Some("203.0.113.7")), None);
    }
}
