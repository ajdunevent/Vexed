use serde::{Deserialize, Serialize};
use std::fmt;

pub const LEVEL_WIDTH: usize = 10;
pub const LEVEL_HEIGHT: usize = 8;

pub const AIR: u8 = 0;
pub const WALL: u8 = 9;
pub const BLOCK_TYPES: usize = 8;

pub type Pos = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Left,
    Right,
}

impl Direction {
    pub fn dx(self) -> isize {
        match self {
            Direction::Left => -1,
            Direction::Right => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fall {
    pub from: Pos,
    pub to: Pos,
    pub block: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Slide { from: Pos, to: Pos, block: u8 },
    Fall(Vec<Fall>),
    Erase(Vec<(Pos, u8)>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveOutcome {
    pub events: Vec<Event>,
    pub steps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    BadCharacter(char),
    RaggedRows,
    WrongSize { width: usize, height: usize },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::BadCharacter(c) => write!(f, "unexpected character “{c}” in board"),
            ParseError::RaggedRows => write!(f, "board rows have different lengths"),
            ParseError::WrongSize { width, height } => {
                write!(
                    f,
                    "board is {width}×{height}, expected {LEVEL_WIDTH}×{LEVEL_HEIGHT}"
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    width: usize,
    height: usize,
    cells: Vec<u8>,
}

impl Board {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![AIR; width * height],
        }
    }

    pub fn from_rows(rows: &[&[u8]]) -> Self {
        let height = rows.len();
        let width = rows.first().map_or(0, |r| r.len());
        let mut board = Self::new(width, height);
        for (y, row) in rows.iter().enumerate() {
            for (x, &c) in row.iter().enumerate() {
                board.set(x, y, c);
            }
        }
        board
    }

    pub fn parse_level(notation: &str) -> Result<Self, ParseError> {
        let board = Self::parse(notation)?;
        if board.width != LEVEL_WIDTH || board.height != LEVEL_HEIGHT {
            return Err(ParseError::WrongSize {
                width: board.width,
                height: board.height,
            });
        }
        Ok(board)
    }

    pub fn parse(notation: &str) -> Result<Self, ParseError> {
        let mut rows: Vec<Vec<u8>> = Vec::new();
        for row_text in notation.trim().split('/') {
            let mut row = Vec::new();
            let mut digits = 0usize;
            let mut in_number = false;
            for ch in row_text.chars() {
                if let Some(d) = ch.to_digit(10) {
                    digits = digits * 10 + d as usize;
                    in_number = true;
                    continue;
                }
                if in_number {
                    row.extend(std::iter::repeat_n(WALL, digits));
                    digits = 0;
                    in_number = false;
                }
                match ch {
                    '~' => row.push(AIR),
                    'a'..='h' => row.push(ch as u8 - b'a' + 1),
                    _ => return Err(ParseError::BadCharacter(ch)),
                }
            }
            if in_number {
                row.extend(std::iter::repeat_n(WALL, digits));
            }
            rows.push(row);
        }
        let width = rows[0].len();
        if rows.iter().any(|r| r.len() != width) {
            return Err(ParseError::RaggedRows);
        }
        let height = rows.len();
        Ok(Self {
            width,
            height,
            cells: rows.concat(),
        })
    }

    pub fn to_notation(&self) -> String {
        let mut out = String::new();
        for y in 0..self.height {
            if y > 0 {
                out.push('/');
            }
            let mut walls = 0;
            for x in 0..self.width {
                let c = self.get(x, y);
                if c == WALL {
                    walls += 1;
                    continue;
                }
                if walls > 0 {
                    out.push_str(&walls.to_string());
                    walls = 0;
                }
                out.push(if c == AIR {
                    '~'
                } else {
                    (b'a' + c - 1) as char
                });
            }
            if walls > 0 {
                out.push_str(&walls.to_string());
            }
        }
        out
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.cells[y * self.width + x]
    }

    pub fn set(&mut self, x: usize, y: usize, v: u8) {
        self.cells[y * self.width + x] = v;
    }

    pub fn is_block(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.height && is_block(self.get(x, y))
    }

    pub fn is_air(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.height && self.get(x, y) == AIR
    }

    pub fn blocks_remaining(&self) -> usize {
        self.cells.iter().filter(|&&c| is_block(c)).count()
    }

    pub fn block_counts(&self) -> [usize; BLOCK_TYPES] {
        let mut counts = [0; BLOCK_TYPES];
        for &c in &self.cells {
            if is_block(c) {
                counts[c as usize - 1] += 1;
            }
        }
        counts
    }

    pub fn is_solved(&self) -> bool {
        self.blocks_remaining() == 0
    }

    pub fn make_move(&mut self, x: usize, y: usize, dir: Direction, distance: u32) -> MoveOutcome {
        let mut outcome = MoveOutcome::default();
        let mut cx = x;
        for _ in 0..distance {
            if !self.is_block(cx, y) {
                break;
            }
            let Some(tx) = cx.checked_add_signed(dir.dx()) else {
                break;
            };
            if !self.is_air(tx, y) {
                break;
            }
            let block = self.get(cx, y);
            self.set(tx, y, block);
            self.set(cx, y, AIR);
            // Vexed 2.2 also counted a step blocked partway by a wall.
            outcome.steps += 1;
            outcome.events.push(Event::Slide {
                from: (cx, y),
                to: (tx, y),
                block,
            });
            if self.settle(&mut outcome.events) {
                break;
            }
            cx = tx;
        }
        outcome
    }

    /// Returns true if anything fell or was erased.
    pub fn settle(&mut self, events: &mut Vec<Event>) -> bool {
        let mut changed = false;
        loop {
            let falls = self.apply_gravity();
            let any_fell = !falls.is_empty();
            if any_fell {
                events.push(Event::Fall(falls));
            }
            let erased = self.apply_matches();
            let any_erased = !erased.is_empty();
            if any_erased {
                events.push(Event::Erase(erased));
            }
            changed |= any_fell || any_erased;
            if !any_erased {
                break;
            }
        }
        changed
    }

    fn apply_gravity(&mut self) -> Vec<Fall> {
        let mut origin: Vec<Option<Pos>> = (0..self.cells.len())
            .map(|i| Some((i % self.width, i / self.width)))
            .collect();
        loop {
            let mut moved = false;
            for y in (0..self.height.saturating_sub(1)).rev() {
                for x in (0..self.width).rev() {
                    if self.is_block(x, y) && self.get(x, y + 1) == AIR {
                        let below = (y + 1) * self.width + x;
                        let here = y * self.width + x;
                        self.cells[below] = self.cells[here];
                        self.cells[here] = AIR;
                        origin[below] = origin[here].take();
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
        let mut falls = Vec::new();
        for (i, o) in origin.iter().enumerate() {
            let to = (i % self.width, i / self.width);
            if let Some(from) = *o
                && from != to
                && is_block(self.cells[i])
            {
                falls.push(Fall {
                    from,
                    to,
                    block: self.cells[i],
                });
            }
        }
        falls
    }

    fn apply_matches(&mut self) -> Vec<(Pos, u8)> {
        let mut marked = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let c = self.get(x, y);
                if !is_block(c) {
                    continue;
                }
                let same = (y > 0 && self.get(x, y - 1) == c)
                    || (y + 1 < self.height && self.get(x, y + 1) == c)
                    || (x > 0 && self.get(x - 1, y) == c)
                    || (x + 1 < self.width && self.get(x + 1, y) == c);
                if same {
                    marked.push(((x, y), c));
                }
            }
        }
        for &((x, y), _) in &marked {
            self.set(x, y, AIR);
        }
        marked
    }
}

pub fn is_block(c: u8) -> bool {
    c != AIR && c != WALL
}

impl Serialize for Board {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_notation())
    }
}

impl<'de> Deserialize<'de> for Board {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Board::parse(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_round_trip() {
        let text = "10/3~~ba3/3c~a4/2da~c~a2/2ab~da3/2da~ad3/4a5/10";
        let board = Board::parse_level(text).unwrap();
        assert_eq!(board.to_notation(), text);
    }

    #[test]
    fn multi_digit_walls() {
        let board = Board::parse("12/1a~9").unwrap();
        assert_eq!(board.width(), 12);
        assert_eq!(board.get(1, 1), 1);
    }

    #[test]
    fn slide_stops_when_block_falls() {
        let mut b = Board::parse("5/1a~~1/1~~~1/5").unwrap();
        let out = b.make_move(1, 1, Direction::Right, 3);
        assert_eq!(out.steps, 1);
        assert_eq!(b.get(2, 2), 1);
    }

    #[test]
    fn slide_continues_across_flat_floor() {
        let mut b = Board::parse("6/1a~~~1/6").unwrap();
        let out = b.make_move(1, 1, Direction::Right, 3);
        assert_eq!(out.steps, 3);
        assert_eq!(b.get(4, 1), 1);
    }

    #[test]
    fn blocked_step_is_not_counted() {
        let mut b = Board::parse("5/1a1~1/5").unwrap();
        let out = b.make_move(1, 1, Direction::Right, 2);
        assert_eq!(out.steps, 0);
        assert!(out.events.is_empty());
    }

    #[test]
    fn matching_blocks_erase_and_cascade() {
        let mut b = Board::parse("6/1b~~~1/1a~~a1/6").unwrap();
        let out = b.make_move(1, 2, Direction::Right, 2);
        assert_eq!(out.steps, 1);
        assert_eq!(b.get(1, 2), 2);
        let out = b.make_move(2, 2, Direction::Right, 1);
        assert_eq!(out.steps, 1);
        assert_eq!(b.blocks_remaining(), 1);
    }
}
