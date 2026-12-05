use std::fmt::Write;
use std::path::Path;

fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        // Installed as separate files; see BlockSetInfo::external.
        if path.ends_with("blocksets/supertuxkart") {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, out);
        } else if path
            .extension()
            .is_some_and(|e| ["ini", "svg", "png"].contains(&e.to_string_lossy().as_ref()))
        {
            out.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
}

fn main() {
    let root = Path::new("data");
    let mut files = Vec::new();
    for sub in ["packs", "blocksets", "icons/scalable"] {
        collect(root, &root.join(sub), &mut files);
    }
    files.push("style.css".to_string());
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gresources>\n  <gresource prefix=\"/net/dunevent/Vexed\">\n",
    );
    for f in &files {
        let attrs = if f.ends_with(".svg") {
            " preprocess=\"xml-stripblanks\""
        } else {
            ""
        };
        writeln!(xml, "    <file{attrs}>{}</file>", escape(f)).unwrap();
    }
    xml.push_str(
        "    <file alias=\"icons/scalable/apps/net.dunevent.Vexed.svg\">icons/hicolor/scalable/apps/net.dunevent.Vexed.svg</file>\n",
    );
    xml.push_str("  </gresource>\n</gresources>\n");
    let out = std::env::var("OUT_DIR").unwrap();
    let xml_path = Path::new(&out).join("vexed.gresource.xml");
    std::fs::write(&xml_path, xml).unwrap();
    println!("cargo:rerun-if-changed=data");
    glib_build_tools::compile_resources(&["data"], xml_path.to_str().unwrap(), "vexed.gresource");
}
