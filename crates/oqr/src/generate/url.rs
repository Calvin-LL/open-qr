//! The parts of a web address that mean the same in either case.

/// `text` with the scheme and host of an `http` or `https` URL in upper
/// case, which lets them go in the denser Alphanumeric mode. Both are case
/// insensitive (RFC 3986 section 6.2.2.1), so the address still leads to the
/// same place. The user info, path, query and fragment are case sensitive
/// and stay as they are. `None` when `text` is not such a URL or has nothing
/// to change.
pub(crate) fn with_uppercase_scheme_and_host(text: &str) -> Option<String> {
    let scheme_len = ["https", "http"].into_iter().find_map(|scheme| {
        let head = text.get(..scheme.len())?;
        (head.eq_ignore_ascii_case(scheme) && text[scheme.len()..].starts_with("://"))
            .then_some(scheme.len())
    })?;
    let authority_start = scheme_len + "://".len();
    let authority_len = text[authority_start..]
        .find(['/', '?', '#'])
        .unwrap_or(text.len() - authority_start);
    let authority = &text[authority_start..authority_start + authority_len];
    let host_start = authority_start + authority.rfind('@').map_or(0, |at| at + 1);
    let host_end = authority_start + authority_len;

    let has_lowercase = |part: &str| part.bytes().any(|byte| byte.is_ascii_lowercase());
    if !has_lowercase(&text[..scheme_len]) && !has_lowercase(&text[host_start..host_end]) {
        return None;
    }
    let mut upper = String::with_capacity(text.len());
    upper.push_str(&text[..scheme_len].to_ascii_uppercase());
    upper.push_str(&text[scheme_len..host_start]);
    upper.push_str(&text[host_start..host_end].to_ascii_uppercase());
    upper.push_str(&text[host_end..]);
    Some(upper)
}

#[cfg(test)]
mod tests {
    use super::with_uppercase_scheme_and_host;

    #[test]
    fn uppercases_only_scheme_and_host() {
        let cases = [
            ("https://example.com", Some("HTTPS://EXAMPLE.COM")),
            (
                "http://example.com/Path?q=a#f",
                Some("HTTP://EXAMPLE.COM/Path?q=a#f"),
            ),
            (
                "https://User:pw@example.com:8080/a",
                Some("HTTPS://User:pw@EXAMPLE.COM:8080/a"),
            ),
            (
                "https://example.com?q=a@b",
                Some("HTTPS://EXAMPLE.COM?q=a@b"),
            ),
            ("HTTPS://example.com", Some("HTTPS://EXAMPLE.COM")),
            ("https://bücher.example/ä", Some("HTTPS://BüCHER.EXAMPLE/ä")),
            ("HTTPS://EXAMPLE.COM/a", None),
            ("https:/example.com", None),
            ("mailto:me@example.com", None),
            ("myapp://host/path", None),
            ("see https://example.com", None),
            ("http", None),
            ("", None),
        ];
        for (text, expected) in cases {
            assert_eq!(
                with_uppercase_scheme_and_host(text).as_deref(),
                expected,
                "{text}"
            );
        }
    }
}
