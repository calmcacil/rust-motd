use crate::domain::MediaResult;
use quick_xml::{Reader, events::Event};

pub(super) fn sessions(body: &[u8]) -> Option<MediaResult> {
    let mut reader = Reader::from_str(std::str::from_utf8(body).ok()?);
    reader.config_mut().expand_empty_elements = true;
    reader.config_mut().enable_all_checks(true);
    let mut depth = 0usize;
    let mut seen_root = false;
    let mut video = false;
    let mut active = 0;
    let mut transcodes = 0;
    let mut bandwidth = 0i128;

    loop {
        match reader.read_event().ok()? {
            Event::Start(element) => {
                let tag = element.local_name();
                match depth {
                    0 if seen_root => return None,
                    0 => seen_root = true,
                    1 => video = tag.as_ref() == b"Video",
                    _ => {}
                }
                for attribute in element.attributes() {
                    let attribute = attribute.ok()?;
                    let value = attribute.unescape_value().ok()?;
                    match (depth, tag.as_ref(), attribute.key.local_name().as_ref()) {
                        (0, _, b"size") => active = value.trim().parse().ok()?,
                        (2, b"TranscodeSession", b"videoDecision")
                            if video && value == "transcode" =>
                        {
                            transcodes += 1
                        }
                        (2, b"Session", b"bandwidth") if video => {
                            bandwidth += i128::from(value.trim().parse::<i64>().ok()?);
                        }
                        _ => {}
                    }
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.checked_sub(1)?,
            Event::Text(text) if depth == 0 && !text.iter().all(u8::is_ascii_whitespace) => {
                return None;
            }
            Event::DocType(_) => return None,
            Event::CData(_) | Event::GeneralRef(_) if depth == 0 => return None,
            Event::GeneralRef(reference) => {
                if reference.resolve_char_ref().ok()?.is_none()
                    && !matches!(
                        reference.as_ref(),
                        b"lt" | b"gt" | b"amp" | b"apos" | b"quot"
                    )
                {
                    return None;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (seen_root && depth == 0).then_some(MediaResult::Streams {
        active,
        transcodes: if active == 0 { 0 } else { transcodes },
        mbps: (active != 0).then_some(bandwidth as f64 / 1000.0),
    })
}
