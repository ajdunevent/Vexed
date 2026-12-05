mod ini;
mod pdb;

use crate::core::board::{Board, ParseError};
use crate::core::game::{parse_solution, solution_par};
use std::fmt;

pub use ini::write_ini;

#[derive(Clone, Debug)]
pub struct Level {
    pub board: Board,
    pub solution: Option<String>,
    pub title: Option<String>,
}

impl Level {
    pub fn par(&self) -> Option<u32> {
        self.solution.as_deref().map(solution_par)
    }

    pub fn has_valid_solution(&self) -> bool {
        self.solution.as_deref().and_then(parse_solution).is_some()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Pack {
    pub name: String,
    pub author: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
    pub levels: Vec<Level>,
}

impl Pack {
    pub fn pars(&self) -> Vec<Option<u32>> {
        self.levels.iter().map(Level::par).collect()
    }

    pub fn parse(name: &str, bytes: &[u8]) -> Result<Self, PackError> {
        if pdb::looks_like_pdb(bytes) {
            Self::from_sections(name, pdb::read_sections(bytes)?)
        } else {
            let text = String::from_utf8_lossy(bytes);
            Self::from_sections(name, ini::read_sections(&text))
        }
    }

    fn from_sections(name: &str, sections: Vec<Section>) -> Result<Self, PackError> {
        let mut pack = Pack {
            name: name.to_string(),
            ..Default::default()
        };
        for section in sections {
            if section.name.eq_ignore_ascii_case("General") {
                pack.author = section.get("Author");
                pack.url = section.get("URL");
                pack.description = section.get("Description");
            } else if section.name.len() >= 5 && section.name[..5].eq_ignore_ascii_case("Level") {
                let number = pack.levels.len();
                let board_text = section
                    .get("board")
                    .ok_or(PackError::MissingBoard(number))?;
                let board =
                    Board::parse_level(&board_text).map_err(|e| PackError::BadBoard(number, e))?;
                pack.levels.push(Level {
                    board,
                    solution: section.get("solution").filter(|s| !s.is_empty()),
                    title: section.get("title").filter(|s| !s.is_empty()),
                });
            }
        }
        if pack.levels.is_empty() {
            return Err(PackError::NoLevels);
        }
        Ok(pack)
    }
}

#[derive(Debug)]
pub enum PackError {
    NoLevels,
    MissingBoard(usize),
    BadBoard(usize, ParseError),
    BadPdb(&'static str),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::NoLevels => write!(f, "The file contains no levels"),
            PackError::MissingBoard(n) => write!(f, "Level {} has no board", n + 1),
            PackError::BadBoard(n, e) => write!(f, "Level {}: {e}", n + 1),
            PackError::BadPdb(why) => write!(f, "Not a Vexed level pack database: {why}"),
        }
    }
}

impl std::error::Error for PackError {}

#[derive(Debug, Default)]
struct Section {
    name: String,
    props: Vec<(String, String)>,
}

impl Section {
    fn get(&self, key: &str) -> Option<String> {
        self.props
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::game::LevelPlay;
    use std::path::Path;

    fn bundled() -> Vec<(String, Pack)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/packs");
        let mut packs = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "ini") {
                let name = path.file_stem().unwrap().to_string_lossy().to_string();
                let pack = Pack::parse(&name, &std::fs::read(&path).unwrap()).unwrap();
                packs.push((name, pack));
            }
        }
        assert!(!packs.is_empty());
        packs
    }

    #[test]
    fn every_bundled_solution_solves_its_level() {
        for (name, pack) in bundled() {
            for (i, level) in pack.levels.iter().enumerate() {
                let moves = parse_solution(level.solution.as_deref().unwrap())
                    .unwrap_or_else(|| panic!("{name} level {i}: bad solution"));
                let mut play = LevelPlay::new(level.board.clone());
                for m in &moves {
                    let out = play.apply(m.x as usize, m.y as usize, m.dir, 1);
                    assert_eq!(out.steps, 1, "{name} level {i}: move {m:?} did nothing");
                }
                assert!(play.is_solved(), "{name} level {i}: not solved");
                assert_eq!(play.move_count(), level.par().unwrap());
            }
        }
    }

    #[test]
    fn ini_round_trip() {
        for (name, pack) in bundled() {
            let text = write_ini(&pack);
            let again = Pack::parse(&name, text.as_bytes()).unwrap();
            assert_eq!(again.levels.len(), pack.levels.len());
            for (a, b) in again.levels.iter().zip(&pack.levels) {
                assert_eq!(a.board, b.board);
                assert_eq!(a.solution, b.solution);
                assert_eq!(a.title, b.title);
            }
        }
    }
}
