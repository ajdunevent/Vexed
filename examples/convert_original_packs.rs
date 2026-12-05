use std::collections::BTreeMap;
use std::path::Path;
use vexed::packs::{Pack, write_ini};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (src, dst) = (Path::new(&args[1]), Path::new(&args[2]));
    let mut packs: BTreeMap<String, (Option<Pack>, Option<Pack>)> = BTreeMap::new();
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase());
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let slot = packs.entry(name.clone()).or_default();
        match ext.as_deref() {
            Some("ini") => {
                slot.0 = Some(Pack::parse(&name, &std::fs::read(&path).unwrap()).unwrap())
            }
            Some("pdb") => {
                slot.1 = Some(Pack::parse(&name, &std::fs::read(&path).unwrap()).unwrap())
            }
            _ => {}
        }
    }
    for (name, (ini, pdb)) in packs {
        if let (Some(a), Some(b)) = (&ini, &pdb) {
            let same = a.levels.len() == b.levels.len()
                && a.levels.iter().zip(&b.levels).all(|(x, y)| {
                    x.board == y.board && x.solution == y.solution && x.title == y.title
                })
                && a.author == b.author
                && a.description == b.description;
            println!(
                "{name}: ini and pdb {}",
                if same { "match" } else { "DIFFER" }
            );
            if !same {
                diff(a, b);
            }
        }
        let Some(pack) = ini.or(pdb) else { continue };
        std::fs::write(dst.join(format!("{name}.ini")), write_ini(&pack)).unwrap();
        println!("{name}: {} levels", pack.levels.len());
    }
}

#[allow(dead_code)]
fn diff(a: &Pack, b: &Pack) {
    println!(
        "author {:?} vs {:?}; desc {:?} vs {:?}",
        a.author, b.author, a.description, b.description
    );
    for (i, (x, y)) in a.levels.iter().zip(&b.levels).enumerate() {
        if x.board != y.board || x.solution != y.solution || x.title != y.title {
            println!(
                "level {i}: {:?}/{:?} vs {:?}/{:?}",
                x.title, x.solution, y.title, y.solution
            );
        }
    }
}
