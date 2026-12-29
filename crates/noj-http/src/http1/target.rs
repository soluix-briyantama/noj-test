//! Byte-exact HTTP/1.1 URL parser and request-target serializer (#487).

use noj_core::api::HttpTransportError;

/// Supported outbound URL schemes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Https,
}

impl Scheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// Parsed HTTP/HTTPS URL retaining raw path+query for byte-exact serialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: Scheme,
    /// Host without IPv6 brackets (suitable for TCP connect and TLS `ServerName`).
    pub host: String,
    /// Effective port (default 80/443 when omitted in URL).
    pub port: u16,
    /// Whether the port was explicitly present in the authority.
    pub explicit_port: bool,
    /// Whether `host` was an IPv6 literal (`[...]`).
    pub is_ipv6: bool,
    /// Exact path and query (starting with `/`, fragment stripped, no normalization).
    pub raw_target: String,
}

impl ParsedUrl {
    /// Parses an `http://` or `https://` URL without normalizing the path or query.
    pub fn parse(url: &str) -> Result<Self, HttpTransportError> {
        let (scheme, rest) = if let Some(r) = url.strip_prefix("http://") {
            (Scheme::Http, r)
        } else if let Some(r) = url.strip_prefix("https://") {
            (Scheme::Https, r)
        } else {
            return Err(HttpTransportError::InvalidUrl(format!(
                "URL must start with http:// or https://: {url}"
            )));
        };

        // Strip fragment (#...) — fragments are never sent on the wire.
        let without_fragment = match rest.find('#') {
            Some(pos) => &rest[..pos],
            None => rest,
        };

        let authority_end = without_fragment
            .find(['/', '?'])
            .unwrap_or(without_fragment.len());
        let authority = &without_fragment[..authority_end];
        let tail = &without_fragment[authority_end..];

        if authority.is_empty() {
            return Err(HttpTransportError::InvalidUrl("missing host".into()));
        }
        if authority.contains('@') {
            return Err(HttpTransportError::InvalidUrl(
                "userinfo in URL authority is not supported".into(),
            ));
        }

        let (host, port, explicit_port, is_ipv6) = parse_authority(authority, scheme)?;
        if host.is_empty() {
            return Err(HttpTransportError::InvalidUrl("empty host".into()));
        }

        let raw_target = if tail.is_empty() {
            "/".to_owned()
        } else if tail.starts_with('?') {
            let mut s = String::with_capacity(tail.len() + 1);
            s.push('/');
            s.push_str(tail);
            s
        } else {
            tail.to_owned()
        };

        Ok(Self {
            scheme,
            host,
            port,
            explicit_port,
            is_ipv6,
            raw_target,
        })
    }

    /// Formats the HTTP `Host` header / `:authority` pseudo-header value.
    pub fn authority(&self) -> String {
        let host_part = if self.is_ipv6 {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.explicit_port && self.port != self.scheme.default_port() {
            format!("{host_part}:{}", self.port)
        } else {
            host_part
        }
    }

    /// Returns the canonical origin tuple `(scheme, lowercase_host, effective_port)`.
    pub fn origin(&self) -> (Scheme, String, u16) {
        (self.scheme, self.host.to_ascii_lowercase(), self.port)
    }

    /// Serializes the request target according to `auto_encode_url`.
    ///
    /// - `auto_encode_url == false`: returns `raw_target` verbatim (no percent normalization,
    ///   no `/../` collapsing, no empty `?` stripping).
    /// - `auto_encode_url == true`: percent-encodes bytes not valid in RFC 3986 path/query
    ///   while leaving existing `%[0-9A-Fa-f]{2}` sequences untouched.
    pub fn serialize_target(&self, auto_encode_url: bool) -> String {
        if !auto_encode_url {
            return self.raw_target.clone();
        }
        encode_target_rfc3986(&self.raw_target)
    }
}

fn parse_authority(
    authority: &str,
    scheme: Scheme,
) -> Result<(String, u16, bool, bool), HttpTransportError> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let close = after_open.find(']').ok_or_else(|| {
            HttpTransportError::InvalidUrl("unclosed IPv6 bracket in host".into())
        })?;
        let host = &after_open[..close];
        let rest = &after_open[close + 1..];
        if rest.is_empty() {
            return Ok((host.to_owned(), scheme.default_port(), false, true));
        }
        let port_str = rest.strip_prefix(':').ok_or_else(|| {
            HttpTransportError::InvalidUrl(format!("invalid IPv6 authority: {authority}"))
        })?;
        let port = port_str
            .parse::<u16>()
            .map_err(|_| HttpTransportError::InvalidUrl(format!("invalid port: {port_str}")))?;
        return Ok((host.to_owned(), port, true, true));
    }

    if let Some((h, port_str)) = authority.rsplit_once(':') {
        if port_str.is_empty() {
            return Ok((h.to_owned(), scheme.default_port(), false, false));
        }
        let port = port_str
            .parse::<u16>()
            .map_err(|_| HttpTransportError::InvalidUrl(format!("invalid port: {port_str}")))?;
        Ok((h.to_owned(), port, true, false))
    } else {
        Ok((authority.to_owned(), scheme.default_port(), false, false))
    }
}

/// Percent-encodes invalid RFC 3986 bytes in a path+query string while leaving
/// existing `%[0-9A-Fa-f]{2}` sequences untouched.
pub fn encode_target_rfc3986(raw: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(bytes.len() + 16);
    let mut in_query = false;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'?' && !in_query {
            in_query = true;
            out.push('?');
            i += 1;
            continue;
        }
        if b == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push('%');
            out.push(bytes[i + 1] as char);
            out.push(bytes[i + 2] as char);
            i += 3;
            continue;
        }
        if is_valid_rfc3986_target_byte(b, in_query) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
        i += 1;
    }

    out
}

fn is_valid_rfc3986_target_byte(b: u8, in_query: bool) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b':'
                | b'@'
                | b'/'
        )
        || (in_query && b == b'?')
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn raw_mode_preserves_dot_segments_case_and_empty_query() {
        let url = ParsedUrl::parse("http://example.com:8080/a/../b?x=1%2f2&").unwrap();
        assert_eq!(url.scheme, Scheme::Http);
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, 8080);
        assert_eq!(url.authority(), "example.com:8080");
        assert_eq!(url.serialize_target(false), "/a/../b?x=1%2f2&");

        let empty_q = ParsedUrl::parse("https://example.com/path?").unwrap();
        assert_eq!(empty_q.serialize_target(false), "/path?");
    }

    #[test]
    fn auto_encode_encodes_invalid_bytes_and_preserves_existing_percent_hex() {
        let url =
            ParsedUrl::parse("http://example.com/hello world/%2Fkeep%2f?q=a b&k=%3D").unwrap();
        assert_eq!(
            url.serialize_target(true),
            "/hello%20world/%2Fkeep%2f?q=a%20b&k=%3D"
        );
    }
}
