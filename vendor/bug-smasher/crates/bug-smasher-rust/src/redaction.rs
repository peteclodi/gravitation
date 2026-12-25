//! Deterministic, dependency-free PII and secret redaction utilities.

use std::collections::BTreeMap;

use crate::types::{AppLogEntry, AttributeValue};

const REDACTED: &str = "[REDACTED]";

const SENSITIVE_QUERY_KEYS: &[&str] = &[
    "password", "passwd", "secret", "token", "apikey", "api_key", "key", "code", "auth", "session",
];

const SENSITIVE_ATTR_KEYS: &[&str] = &[
    "token",
    "key",
    "apikey",
    "api_key",
    "secret",
    "password",
    "passwd",
    "auth",
    "authorization",
    "session",
    "cookie",
    "x-api-key",
    "x-bug-smasher-key",
];

/// Strips common secrets and PII from free-form text:
/// - `Bearer <token>` authorization tokens
/// - JWT-like three-segment `eyJ...` tokens
/// - Email addresses
/// - Sensitive query parameters (`key=`, `token=`, `secret=`, `password=`, `code=`, `auth=`, `session=`)
pub fn redact_pii(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let step1 = redact_bearer_tokens(text);
    let step2 = redact_jwts(&step1);
    let step3 = redact_query_params(&step2);
    redact_emails(&step3)
}

/// Redacts sensitive attribute keys and PII inside string values.
pub fn redact_attributes(
    attrs: &BTreeMap<String, AttributeValue>,
) -> BTreeMap<String, AttributeValue> {
    let mut sanitized = BTreeMap::new();
    for (key, value) in attrs {
        let lower = key.to_ascii_lowercase();
        if SENSITIVE_ATTR_KEYS.contains(&lower.as_str()) {
            sanitized.insert(key.clone(), AttributeValue::String(REDACTED.to_owned()));
        } else {
            let clean_value = match value {
                AttributeValue::String(s) => AttributeValue::String(redact_pii(s)),
                other => other.clone(),
            };
            sanitized.insert(key.clone(), clean_value);
        }
    }
    sanitized
}

/// Returns a redacted copy of an [`AppLogEntry`].
pub fn redact_log_entry(entry: &AppLogEntry) -> AppLogEntry {
    AppLogEntry {
        timestamp: entry.timestamp.clone(),
        level: entry.level,
        source: entry.source.clone(),
        message: redact_pii(&entry.message),
        stack: entry.stack.as_deref().map(redact_pii),
        attributes: entry.attributes.as_ref().map(redact_attributes),
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_bearer_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'+' | b'/' | b'=')
}

fn is_base64url_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')
}

fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn is_query_value_byte(b: u8) -> bool {
    !b.is_ascii_whitespace()
        && !matches!(
            b,
            b'&' | b'#' | b'"' | b'\'' | b')' | b']' | b'}' | b',' | b';' | b'<' | b'>'
        )
}

fn redact_bearer_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        if i + 6 < len
            && (i == 0 || !is_word_byte(bytes[i - 1]))
            && bytes[i..i + 6].eq_ignore_ascii_case(b"bearer")
            && bytes[i + 6].is_ascii_whitespace()
        {
            let mut ws_end = i + 6;
            while ws_end < len && bytes[ws_end].is_ascii_whitespace() {
                ws_end += 1;
            }
            let mut tok_end = ws_end;
            while tok_end < len && is_bearer_token_byte(bytes[tok_end]) {
                tok_end += 1;
            }
            if tok_end > ws_end {
                out.push_str("Bearer ");
                out.push_str(REDACTED);
                i = tok_end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn redact_jwts(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        if i + 7 < len
            && (i == 0 || !is_base64url_byte(bytes[i - 1]))
            && &bytes[i..i + 3] == b"eyJ"
            && let Some(end) = match_jwt_at(bytes, i)
        {
            out.push_str(REDACTED);
            i = end;
            continue;
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn match_jwt_at(bytes: &[u8], start: usize) -> Option<usize> {
    let len = bytes.len();
    // Segment 1: eyJ + >= 4 base64url chars
    let mut pos = start + 3;
    let seg1_start = pos;
    while pos < len && is_base64url_byte(bytes[pos]) {
        pos += 1;
    }
    if pos - seg1_start < 4 || pos >= len || bytes[pos] != b'.' {
        return None;
    }
    pos += 1;

    // Segment 2: eyJ + >= 4 base64url chars
    if pos + 3 > len || &bytes[pos..pos + 3] != b"eyJ" {
        return None;
    }
    pos += 3;
    let seg2_start = pos;
    while pos < len && is_base64url_byte(bytes[pos]) {
        pos += 1;
    }
    if pos - seg2_start < 4 || pos >= len || bytes[pos] != b'.' {
        return None;
    }
    pos += 1;

    // Segment 3: >= 4 base64url chars
    let seg3_start = pos;
    while pos < len && is_base64url_byte(bytes[pos]) {
        pos += 1;
    }
    if pos - seg3_start < 4 {
        return None;
    }

    Some(pos)
}

fn redact_query_params(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        let mut matched = false;
        let boundary_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        if boundary_ok {
            for key in SENSITIVE_QUERY_KEYS {
                let klen = key.len();
                if i + klen < len
                    && bytes[i..i + klen].eq_ignore_ascii_case(key.as_bytes())
                    && bytes[i + klen] == b'='
                {
                    let val_start = i + klen + 1;
                    let mut val_end = val_start;
                    while val_end < len && is_query_value_byte(bytes[val_end]) {
                        val_end += 1;
                    }
                    out.push_str(&input[i..=i + klen]);
                    out.push_str(REDACTED);
                    i = val_end;
                    matched = true;
                    break;
                }
            }
        }
        if matched {
            continue;
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn redact_emails(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        if is_email_local_byte(bytes[i])
            && (i == 0 || !is_email_local_byte(bytes[i - 1]))
            && let Some(end) = match_email_at(bytes, i)
        {
            out.push_str(REDACTED);
            i = end;
            continue;
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn match_email_at(bytes: &[u8], start: usize) -> Option<usize> {
    let len = bytes.len();
    let mut pos = start;
    while pos < len && is_email_local_byte(bytes[pos]) {
        pos += 1;
    }
    if pos == start || pos >= len || bytes[pos] != b'@' {
        return None;
    }
    pos += 1;

    let domain_start = pos;
    while pos < len && is_email_domain_byte(bytes[pos]) {
        pos += 1;
    }
    if pos <= domain_start {
        return None;
    }

    // Trim trailing dots that belong to punctuation (e.g., "alice@example.com.")
    let mut domain_end = pos;
    while domain_end > domain_start && bytes[domain_end - 1] == b'.' {
        domain_end -= 1;
    }
    let domain = &bytes[domain_start..domain_end];
    let last_dot = domain.iter().rposition(|&b| b == b'.')?;
    if last_dot == 0 {
        return None;
    }
    let tld = &domain[last_dot + 1..];
    if tld.len() < 2 || !tld.iter().all(u8::is_ascii_alphabetic) {
        return None;
    }

    Some(domain_end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::LogLevel;

    #[test]
    fn redacts_bearer_tokens_case_insensitively() {
        let text = "Authorization: bearer abc123.DEF_456-+/= failed";
        assert_eq!(redact_pii(text), "Authorization: Bearer [REDACTED] failed");
    }

    #[test]
    fn redacts_jwt_tokens() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
        let text = format!("jwt={jwt} rejected");
        assert_eq!(redact_pii(&text), "jwt=[REDACTED] rejected");
    }

    #[test]
    fn redacts_emails_preserving_trailing_punctuation() {
        let text = "Contact user.name+tag@sub.example.com. Immediately!";
        assert_eq!(redact_pii(text), "Contact [REDACTED]. Immediately!");
    }

    #[test]
    fn redacts_sensitive_query_params() {
        let url = "https://api.example.com/v1?key=AIzaSecret123&token=tok_999&mode=fast&secret=s3cr3t&password=hunter2#frag";
        assert_eq!(
            redact_pii(url),
            "https://api.example.com/v1?key=[REDACTED]&token=[REDACTED]&mode=fast&secret=[REDACTED]&password=[REDACTED]#frag"
        );
    }

    #[test]
    fn preserves_clean_unicode_text() {
        let text = "Renderer initialized on Vulkan 1.3 — 120 FPS 🚀";
        assert_eq!(redact_pii(text), text);
    }

    #[test]
    fn redacts_sensitive_attribute_keys_and_values() {
        let mut attrs = BTreeMap::new();
        attrs.insert(
            "api_key".to_owned(),
            AttributeValue::from("super-secret-value"),
        );
        attrs.insert(
            "note".to_owned(),
            AttributeValue::from("sent by dev@example.org"),
        );
        attrs.insert("fps".to_owned(), AttributeValue::from(120));

        let clean = redact_attributes(&attrs);
        assert_eq!(clean["api_key"], AttributeValue::from("[REDACTED]"));
        assert_eq!(clean["note"], AttributeValue::from("sent by [REDACTED]"));
        assert_eq!(clean["fps"], AttributeValue::from(120));
    }

    #[test]
    fn redacts_log_entry_fields() {
        let entry = AppLogEntry {
            timestamp: "2026-12-23T00:00:00.000Z".to_owned(),
            level: LogLevel::Error,
            source: "net".to_owned(),
            message: "Bearer secret_tok failed for alice@corp.io".to_owned(),
            stack: Some("at fetch(https://host/x?token=abc123)".to_owned()),
            attributes: None,
        };
        let clean = redact_log_entry(&entry);
        assert_eq!(clean.message, "Bearer [REDACTED] failed for [REDACTED]");
        assert_eq!(
            clean.stack.as_deref(),
            Some("at fetch(https://host/x?token=[REDACTED])")
        );
    }
}
