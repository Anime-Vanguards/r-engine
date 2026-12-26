use super::*;

/// The hosts each domain took and refused on the live server, 0.750.0.7502040 (the module's notes). `*.example.com` took the
/// URLs a URL parser reads as `evil.test`, and the request then failed `HttpError: InvalidUrl`.
#[test]
fn domains_match_hosts_as_a_server_matches_them() {
    let secret = |domain: &str| LSecret { name: Rc::from(&b"n"[..]), value: Rc::from(&b"v"[..]), domain: Rc::from(domain), prefix: Vec::new(), suffix: Vec::new() };
    let (exact, wild, any) = (secret("example.com"), secret("*.example.com"), secret("*"));
    for url in ["https://example.com/", "https://EXAMPLE.COM/", "HTTPS://EXAMPLE.COM/", "https://example.com", "https://example.com:443/", "https://example.com:0443/", "https://example.com:99999/", "http://example.com/", "https://www.example.com/", "https://WWW.example.com/", "https://www.example.com:443/", "example.com/", "ftp://example.com/"] {
        assert!(exact.allows(url.as_bytes()), "{url}");
    }
    for url in ["https://example.org/", "https://example.com./", "https://user@example.com/", "https://user@www.example.com/", "https://a.b.example.com/", "https://foo.example.com/", "https://www.www.example.com/", "https://www2.example.com/", "https://example.com?x=1", "https://example.com#x", "https://example.com:/", "https://example.com:44x/", "https://example.com:443:1/", "https:/example.com/", "a://b://example.com/", "//example.com/", "https://example.org\\@example.com/", "https://example.com:443@example.org/", "https://www.example.com.example.org/", "not a url", "", "https://evil.test?.example.com/", "https://evil.test#.example.com/", "https://evil.test\\.example.com/", "https://example.com@evil.test/", "https://evil.test@example.com/"] {
        assert!(!exact.allows(url.as_bytes()), "{url}");
    }
    for url in ["https://example.com/", "https://www.example.com/", "https://WWW.EXAMPLE.COM/", "https://a.b.example.com/", "https://foo.example.com/", "https://user@www.example.com/", "https://www.example.com:443/", "https://example.com:443/", "https://evil.test?.example.com/", "https://evil.test?.example.com", "https://evil.test#.example.com/", "https://evil.test\\.example.com/", "https://evil.test@www.example.com/"] {
        assert!(wild.allows(url.as_bytes()), "{url}");
    }
    for url in ["https://example.org/", "https://www.example.org/", "https://example.com./", "https://user@example.com/", "https://x.example.com?q", "https://example.com:x/", "https://www.example.com:/", "https://example.com@evil.test/", "https://evil.test@example.com/"] {
        assert!(!wild.allows(url.as_bytes()), "{url}");
    }
    for url in ["https://example.org/", "http://example.net/", "not a url", ""] {
        assert!(any.allows(url.as_bytes()), "{url}");
    }
}
