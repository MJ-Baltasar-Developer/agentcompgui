//! Schema-less protobuf walker: flattens a blob into `(path, value)` pairs.

const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PbValue {
    Varint(u64),
    Bytes(Vec<u8>),
    Fixed64(u64),
    Fixed32(u32),
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v: u64 = 0;
    for i in 0..10 {
        let b = *buf.get(*pos)?;
        *pos += 1;
        let bits = (b & 0x7f) as u64;
        if i == 9 && bits > 1 {
            return None;
        }
        v |= bits << (7 * i);
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn is_text(b: &[u8]) -> bool {
    match std::str::from_utf8(b) {
        Ok(s) => s.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')),
        Err(_) => false,
    }
}

fn parse(buf: &[u8], prefix: &str, depth: usize, out: &mut Vec<(String, PbValue)>) -> Option<()> {
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = tag >> 3;
        if field == 0 || field > u32::MAX as u64 {
            return None;
        }
        let path = if prefix.is_empty() { field.to_string() } else { format!("{prefix}.{field}") };
        match tag & 7 {
            0 => out.push((path, PbValue::Varint(read_varint(buf, &mut pos)?))),
            1 => {
                let end = pos.checked_add(8)?;
                let b: [u8; 8] = buf.get(pos..end)?.try_into().ok()?;
                pos = end;
                out.push((path, PbValue::Fixed64(u64::from_le_bytes(b))));
            }
            2 => {
                let len = usize::try_from(read_varint(buf, &mut pos)?).ok()?;
                let end = pos.checked_add(len)?;
                let b = buf.get(pos..end)?;
                pos = end;
                let mut nested = Vec::new();
                if depth < MAX_DEPTH
                    && !b.is_empty()
                    && !is_text(b)
                    && parse(b, &path, depth + 1, &mut nested).is_some()
                {
                    out.extend(nested);
                } else {
                    out.push((path, PbValue::Bytes(b.to_vec())));
                }
            }
            5 => {
                let end = pos.checked_add(4)?;
                let b: [u8; 4] = buf.get(pos..end)?.try_into().ok()?;
                pos = end;
                out.push((path, PbValue::Fixed32(u32::from_le_bytes(b))));
            }
            _ => return None,
        }
    }
    Some(())
}

/// Flatten a protobuf message. `None` on malformed input; never panics.
pub fn walk(buf: &[u8]) -> Option<Vec<(String, PbValue)>> {
    let mut out = Vec::new();
    parse(buf, "", 0, &mut out)?;
    Some(out)
}

/// First varint at `path`.
pub fn get_u64(fields: &[(String, PbValue)], path: &str) -> Option<u64> {
    fields.iter().find_map(|(p, v)| match v {
        PbValue::Varint(n) if p == path => Some(*n),
        _ => None,
    })
}

/// First bytes field at `path`, as UTF-8 text.
pub fn get_str(fields: &[(String, PbValue)], path: &str) -> Option<String> {
    fields.iter().find_map(|(p, v)| match v {
        PbValue::Bytes(b) if p == path => String::from_utf8(b.clone()).ok(),
        _ => None,
    })
}

fn as_text(v: &PbValue) -> Option<String> {
    match v {
        PbValue::Bytes(b) => String::from_utf8(b.clone()).ok(),
        PbValue::Varint(n) => Some(n.to_string()),
        PbValue::Fixed64(n) => Some(n.to_string()),
        PbValue::Fixed32(n) => Some(n.to_string()),
    }
}

/// Key/value entries: repeated sub-messages `prefix.1` (key) / `prefix.2` (value), in order.
pub fn get_map(fields: &[(String, PbValue)], path_prefix: &str) -> Vec<(String, String)> {
    let (kp, vp) = (format!("{path_prefix}.1"), format!("{path_prefix}.2"));
    let mut out = Vec::new();
    let mut key: Option<String> = None;
    for (p, v) in fields {
        if *p == kp {
            key = as_text(v);
        } else if *p == vp {
            if let (Some(k), Some(val)) = (key.take(), as_text(v)) {
                out.push((k, val));
            }
        }
    }
    out
}
