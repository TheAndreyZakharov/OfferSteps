//! Validate local wall-clock input without inventing a time zone.
pub(crate) fn day(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let number = |a: &[u8]| {
        a.iter()
            .all(u8::is_ascii_digit)
            .then(|| a.iter().fold(0u32, |n, v| n * 10 + u32::from(v - b'0')))
    };
    let (Some(y), Some(m), Some(d)) = (number(&b[..4]), number(&b[5..7]), number(&b[8..])) else {
        return false;
    };
    let days = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    y > 0 && (1..=days).contains(&d)
}
pub(crate) fn minute(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 16 || b[10] != b'T' || b[13] != b':' || !b.is_ascii() {
        return false;
    }
    day(&s[..10])
        && b[11..13].iter().all(u8::is_ascii_digit)
        && b[14..].iter().all(u8::is_ascii_digit)
        && &b[11..13] < b"24".as_slice()
        && &b[14..] < b"60".as_slice()
}
pub(crate) fn bounded(s: &str, limit: usize) -> bool {
    s.len() <= limit && !s.contains('\0')
}
pub(crate) fn label(s: &str, limit: usize) -> bool {
    // Match WebView input.maxLength, which counts UTF-16 code units, not UTF-8 bytes.
    s.len() <= limit.saturating_mul(4)
        && !s.trim().is_empty()
        && s.encode_utf16().count() <= limit
        && !s.chars().any(char::is_control)
}
pub(crate) fn tags(raw: &str) -> rusqlite::Result<String> {
    if !bounded(raw, 4096) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut seen = std::collections::HashSet::new();
    let mut list = Vec::new();
    for word in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if !label(word, 128) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if seen.insert(word.to_lowercase()) {
            list.push(word);
        }
    }
    if list.len() > 32 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(list.join(", "))
}

#[test]
fn strictly_validates_real_dates_and_wall_times() {
    for s in ["2000-02-29", "2028-02-29", "9999-12-31"] {
        assert!(day(s));
    }
    for s in [
        "1900-02-29",
        "2026-02-29",
        "2027-06-31",
        "0000-01-01",
        "tomorrow",
        "2027-01-00",
        "1234-１２",
    ] {
        assert!(!day(s));
    }
    for s in [
        "2026-01-02 12:01",
        "2026-01-02T24:00",
        "2026-01-02T09:60",
        "2026-01-02T0a:00",
        "2026-01-02T13:59:00Z",
    ] {
        assert!(!minute(s));
    }
    assert!(minute("2027-01-02T00:00"));
    assert!(label(&"Я".repeat(128), 128));
    assert!(!label(&"Я".repeat(129), 128));
    assert!(label(&"🌐".repeat(64), 128));
    assert!(!label(&"🌐".repeat(65), 128));
    assert_eq!(
        tags(" 🔖, Dev, ,DEV, Работа,работа ").unwrap(),
        "🔖, Dev, Работа"
    );
}
