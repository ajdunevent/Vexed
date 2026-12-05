use super::{Pack, Section};

pub(super) fn read_sections(text: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push(Section {
                name: name.trim().to_string(),
                props: Vec::new(),
            });
            continue;
        }
        if let (Some(section), Some((k, v))) = (sections.last_mut(), line.split_once('=')) {
            section
                .props
                .push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    sections
}

pub fn write_ini(pack: &Pack) -> String {
    let mut out = String::from("[General]\n");
    for (key, value) in [
        ("Author", &pack.author),
        ("URL", &pack.url),
        ("Description", &pack.description),
    ] {
        if let Some(v) = value {
            out.push_str(&format!("{key}={v}\n"));
        }
    }
    for (i, level) in pack.levels.iter().enumerate() {
        out.push_str(&format!(
            "\n; {i}\n[Level]\nboard={}\n",
            level.board.to_notation()
        ));
        if let Some(s) = &level.solution {
            out.push_str(&format!("solution={s}\n"));
        }
        if let Some(t) = &level.title {
            out.push_str(&format!("title={t}\n"));
        }
    }
    out
}
