use super::{PackError, Section};

const HEADER_LEN: usize = 78;
const TYPE_OFFSET: usize = 60;

pub(super) fn looks_like_pdb(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER_LEN && !bytes.starts_with(b"[") && bytes[..32].contains(&0)
}

fn be16(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn be32(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn cstr(b: &[u8], at: &mut usize, end: usize) -> Option<String> {
    let rest = b.get(*at..end)?;
    let len = rest.iter().position(|&c| c == 0)?;
    let s = String::from_utf8_lossy(&rest[..len]).into_owned();
    *at += len + 1;
    Some(s)
}

/// Layout from vexpdb: sections of big-endian u16 offset to next section and
/// u16 property count, then NUL-terminated name and name/value pairs, padded
/// to even length. Offset 0 ends the pack.
pub(super) fn read_sections(bytes: &[u8]) -> Result<Vec<Section>, PackError> {
    let bad = PackError::BadPdb;
    if bytes.get(TYPE_OFFSET + 4..TYPE_OFFSET + 8) != Some(b"Vexd") {
        return Err(bad("wrong creator code"));
    }
    let count = be16(bytes, HEADER_LEN - 2).ok_or(bad("truncated header"))?;
    let mut offsets = Vec::with_capacity(count);
    for i in 0..count {
        offsets.push(be32(bytes, HEADER_LEN + i * 8).ok_or(bad("truncated record list"))?);
    }
    let mut sections = Vec::new();
    for (i, &start) in offsets.iter().enumerate() {
        let end = offsets
            .get(i + 1)
            .copied()
            .unwrap_or(bytes.len())
            .min(bytes.len());
        if start >= end {
            continue;
        }
        let mut at = start;
        while at + 4 <= end {
            let next = be16(bytes, at).ok_or(bad("truncated section"))?;
            let props = be16(bytes, at + 2).ok_or(bad("truncated section"))?;
            let mut p = at + 4;
            let name = cstr(bytes, &mut p, end).ok_or(bad("bad section name"))?;
            let mut section = Section {
                name,
                props: Vec::with_capacity(props),
            };
            for _ in 0..props {
                let k = cstr(bytes, &mut p, end).ok_or(bad("bad property"))?;
                let v = cstr(bytes, &mut p, end).ok_or(bad("bad property"))?;
                section.props.push((k, v));
            }
            sections.push(section);
            if next == 0 {
                return Ok(sections);
            }
            at += next;
        }
    }
    Ok(sections)
}
