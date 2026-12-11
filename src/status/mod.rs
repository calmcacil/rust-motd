pub mod containers;
pub mod drives;

// The general timestamp parser also accepts annotations, short offsets and
// leap seconds. Both v1 protocols require a plain RFC3339 instant.
fn observation(raw: &str) -> Option<jiff::Timestamp> {
    let bytes = raw.as_bytes();
    if bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || bytes.get(17..19) == Some(b"60")
    {
        return None;
    }
    let suffix = bytes.get(19..)?;
    let fraction = match suffix {
        [fraction @ .., b'Z'] => fraction,
        [fraction @ .., b'+' | b'-', _, _, b':', _, _] => fraction,
        _ => return None,
    };
    if !fraction.is_empty()
        && (!fraction.starts_with(b".")
            || fraction.len() < 2
            || !fraction[1..].iter().all(u8::is_ascii_digit))
    {
        return None;
    }
    // Go accepts finer precision on the wire, truncating to nanoseconds.
    if fraction.len() > 10 {
        let zone = raw.get(19 + fraction.len()..)?;
        return format!("{}{zone}", raw.get(..29)?).parse().ok();
    }
    raw.parse().ok()
}
