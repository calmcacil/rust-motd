use jiff::SignedDuration;

// Go durations are sums of decimal components, truncated to nanoseconds per unit.
pub(super) fn parse(value: &str) -> Option<SignedDuration> {
    let mut rest = value.strip_prefix('+').unwrap_or(value);
    let mut total = 0i64;
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let (number, suffix) = rest.split_at(end);
        let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
        if (whole.is_empty() && fraction.is_empty()) || fraction.contains('.') {
            return None;
        }
        let whole = if whole.is_empty() {
            0
        } else {
            whole.parse::<i64>().ok()?
        };
        let unit_end = suffix
            .find(|c: char| c.is_ascii_digit() || c == '.')
            .unwrap_or(suffix.len());
        let (unit, next) = suffix.split_at(unit_end);
        let nanos = match unit {
            "ns" => 1,
            "us" | "\u{b5}s" | "\u{3bc}s" => 1_000,
            "ms" => 1_000_000,
            "s" => 1_000_000_000,
            "m" => 60_000_000_000,
            "h" => 3_600_000_000_000,
            _ => return None,
        };
        total = total.checked_add(whole.checked_mul(nanos)?)?;
        total = total.checked_add(fractional_nanos(fraction, nanos))?;
        rest = next;
    }
    (total > 0).then(|| SignedDuration::from_nanos(total))
}

fn fractional_nanos(digits: &str, nanos: i64) -> i64 {
    // Match time.ParseDuration's precision limit and conversion order.
    let mut value = 0u64;
    let mut scale = 1.0;
    for digit in digits.bytes() {
        if value > i64::MAX as u64 / 10 {
            break;
        }
        let next = value * 10 + u64::from(digit - b'0');
        if next > 1 << 63 {
            break;
        }
        value = next;
        scale *= 10.0;
    }
    (value as f64 * (nanos as f64 / scale)) as i64
}
