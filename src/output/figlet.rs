use crate::domain::HeaderFont;

const ALPHABET: &str = "-.0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

// All four hostname fonts use FIGlet's first four horizontal smushing rules.
fn merge(left: u8, right: u8) -> Option<u8> {
    if left == b' ' {
        return Some(right);
    }
    if right == b' ' {
        return Some(left);
    }
    if left == b'$' || right == b'$' {
        return None;
    }
    if left == right {
        return Some(left);
    }
    let rank = |ch| {
        ["_", "|", "/\\", "[]", "{}", "()", "<>"]
            .iter()
            .position(|group| group.contains(char::from(ch)))
    };
    match (rank(left)?, rank(right)?) {
        (a, b) if a > b => Some(left),
        (a, b) if a < b => Some(right),
        (3..=5, _) => Some(b'|'),
        _ => None,
    }
}

fn overlap(row: &[u8], glyph: &[u8]) -> usize {
    let Some(start) = glyph.iter().position(|&b| b != b' ') else {
        return glyph.len();
    };
    let Some(end) = row.iter().rposition(|&b| b != b' ') else {
        return row.len() + start;
    };
    let shared = merge(row[end], glyph[start]).is_some();
    row.len() - end - 1 + start + usize::from(shared)
}

pub(super) fn render(host: &str, font: HeaderFont) -> Option<String> {
    if host.starts_with('-') || host.is_empty() {
        return None;
    }
    let data = match font {
        HeaderFont::Standard => include_str!("../../assets/figlet/standard.txt"),
        HeaderFont::Small => include_str!("../../assets/figlet/small.txt"),
        HeaderFont::Slant => include_str!("../../assets/figlet/slant.txt"),
        HeaderFont::Big => include_str!("../../assets/figlet/big.txt"),
    };
    let glyphs: Vec<_> = data.lines().collect();
    let height = glyphs.first()?.matches('@').count();
    let mut rows = vec![Vec::new(); height];
    let mut output = Vec::new();
    for ch in host.chars() {
        let glyph = glyphs.get(ALPHABET.find(ch)?)?;
        let parts = glyph.split_terminator('@').map(str::as_bytes);
        let width = glyph.find('@')?;
        let used = rows[0].len();
        let mut shared = rows
            .iter()
            .zip(parts.clone())
            .map(|(r, g)| overlap(r, g))
            .fold(width, usize::min);
        // FIGlet reserves one column for the newline at its default width of 80.
        if used + width - shared > 79 {
            output.append(&mut rows);
            rows.resize_with(height, Vec::new);
            shared = parts.clone().map(|g| overlap(&[], g)).min()?;
        }
        for (row, part) in rows.iter_mut().zip(parts) {
            let start = row.len().saturating_sub(shared);
            for (cell, &next) in row[start..].iter_mut().zip(part) {
                *cell = merge(*cell, next)?;
            }
            row.extend_from_slice(&part[shared..]);
        }
    }
    output.extend(rows);
    Some(
        String::from_utf8(output.join(&b'\n'))
            .ok()?
            .replace('$', " "),
    )
}
