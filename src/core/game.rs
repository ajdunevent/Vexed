use super::board::{Board, Direction, MoveOutcome};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub x: u8,
    pub y: u8,
    pub dir: Direction,
    pub distance: u8,
}

/// Each pair of characters is one single-cell move. An uppercase column letter
/// means left, an uppercase row letter means right.
pub fn parse_solution(text: &str) -> Option<Vec<Move>> {
    let chars: Vec<char> = text.trim().chars().collect();
    if chars.is_empty() || !chars.len().is_multiple_of(2) {
        return None;
    }
    let mut moves = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        let (cx, cy) = (pair[0], pair[1]);
        let mut dir = None;
        let x = if cx.is_ascii_uppercase() {
            dir = Some(Direction::Left);
            cx as u8 - b'A'
        } else {
            (cx as u8).checked_sub(b'a')?
        };
        let y = if cy.is_ascii_uppercase() {
            dir = Some(Direction::Right);
            cy as u8 - b'A'
        } else {
            (cy as u8).checked_sub(b'a')?
        };
        moves.push(Move {
            x,
            y,
            dir: dir?,
            distance: 1,
        });
    }
    Some(moves)
}

pub fn solution_par(text: &str) -> u32 {
    (text.trim().chars().count() / 2) as u32
}

#[derive(Clone, Debug)]
pub struct LevelPlay {
    start: Board,
    board: Board,
    moves: Vec<Move>,
    /// Undone moves, most recent last.
    redo: Vec<Move>,
}

impl LevelPlay {
    pub fn new(start: Board) -> Self {
        Self {
            board: start.clone(),
            start,
            moves: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn with_moves(start: Board, moves: Vec<Move>) -> Self {
        let mut play = Self::new(start);
        play.set_moves(moves);
        play
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn start(&self) -> &Board {
        &self.start
    }

    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    pub fn move_count(&self) -> u32 {
        self.moves.iter().map(|m| m.distance as u32).sum()
    }

    pub fn redo_moves(&self) -> &[Move] {
        &self.redo
    }

    /// A move matching the next redo keeps the rest of the redo history.
    pub fn apply(&mut self, x: usize, y: usize, dir: Direction, distance: u32) -> MoveOutcome {
        let outcome = self.step(x, y, dir, distance);
        if let Some(&m) = self.moves.last().filter(|_| outcome.steps > 0) {
            if self.redo.last() == Some(&m) {
                self.redo.pop();
            } else {
                self.redo.clear();
            }
        }
        outcome
    }

    fn step(&mut self, x: usize, y: usize, dir: Direction, distance: u32) -> MoveOutcome {
        let outcome = self.board.make_move(x, y, dir, distance);
        if outcome.steps > 0 {
            self.moves.push(Move {
                x: x as u8,
                y: y as u8,
                dir,
                distance: outcome.steps as u8,
            });
        }
        outcome
    }

    pub fn undo(&mut self) -> bool {
        let Some(m) = self.moves.pop() else {
            return false;
        };
        let moves = std::mem::take(&mut self.moves);
        self.replay(moves);
        self.redo.push(m);
        true
    }

    pub fn redo(&mut self) -> Option<MoveOutcome> {
        let m = self.redo.pop()?;
        let outcome = self.step(m.x as usize, m.y as usize, m.dir, m.distance as u32);
        if outcome.steps == 0 {
            self.redo.clear();
            return None;
        }
        Some(outcome)
    }

    /// Clears the redo history.
    pub fn set_moves(&mut self, moves: Vec<Move>) {
        self.replay(moves);
        self.redo.clear();
    }

    pub fn set_redo(&mut self, redo: Vec<Move>) {
        self.redo = redo;
    }

    /// Stops at the first move that no longer applies.
    fn replay(&mut self, moves: Vec<Move>) {
        self.board = self.start.clone();
        self.moves.clear();
        for m in moves {
            let out = self.step(m.x as usize, m.y as usize, m.dir, m.distance as u32);
            if out.steps == 0 {
                break;
            }
        }
    }

    /// Every move stays available to redo.
    pub fn restart(&mut self) {
        let moves = std::mem::take(&mut self.moves);
        self.redo.extend(moves.into_iter().rev());
        self.board = self.start.clone();
    }

    pub fn is_solved(&self) -> bool {
        self.board.is_solved()
    }
}

pub const SOLUTION_PENALTY: i32 = 5;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedLevel {
    pub level: usize,
    pub moves: Vec<Move>,
    #[serde(default)]
    pub memorized: Option<Vec<Move>>,
    #[serde(default)]
    pub redo: Vec<Move>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedReplay {
    pub level: usize,
    pub moves: Vec<Move>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PackProgress {
    pub current_level: usize,
    pub solved_levels: i32,
    #[serde(default)]
    pub best: Vec<Option<u32>>,
    #[serde(default)]
    pub penalty: i32,
    #[serde(default)]
    pub in_progress: Option<SavedLevel>,
    #[serde(default)]
    pub best_moves: Vec<Option<Vec<Move>>>,
    /// Older files kept only the previous level's moves; see `migrate`.
    #[serde(default, skip_serializing)]
    previous: Option<SavedReplay>,
}

impl Default for PackProgress {
    fn default() -> Self {
        Self {
            current_level: 0,
            solved_levels: -1,
            best: Vec::new(),
            penalty: 0,
            in_progress: None,
            best_moves: Vec::new(),
            previous: None,
        }
    }
}

impl PackProgress {
    pub fn is_solved(&self, level: usize) -> bool {
        (level as i32) <= self.solved_levels
    }

    pub fn best(&self, level: usize) -> Option<u32> {
        self.best.get(level).copied().flatten()
    }

    pub fn is_unlocked(&self, level: usize) -> bool {
        (level as i32) <= self.solved_levels + 1
    }

    pub fn can_advance(&self) -> bool {
        self.is_solved(self.current_level)
    }

    pub fn last_playable(&self, level_count: usize) -> usize {
        ((self.solved_levels + 1).max(0) as usize).min(level_count.saturating_sub(1))
    }

    pub fn record_solve(&mut self, level: usize, moves: &[Move]) {
        let count: u32 = moves.iter().map(|m| m.distance as u32).sum();
        if self.best.len() <= level {
            self.best.resize(level + 1, None);
        }
        if self.best_moves.len() <= level {
            self.best_moves.resize(level + 1, None);
        }
        let already = self.is_solved(level);
        let improved = match self.best[level] {
            Some(b) if already => count < b,
            _ => true,
        };
        if improved || self.best_moves[level].is_none() {
            self.best_moves[level] = Some(moves.to_vec());
        }
        if improved {
            self.best[level] = Some(count);
        }
        self.solved_levels = self.solved_levels.max(level as i32);
    }

    pub fn best_moves(&self, level: usize) -> Option<&[Move]> {
        self.best_moves.get(level)?.as_deref()
    }

    pub fn migrate(&mut self) {
        let Some(prev) = self.previous.take() else {
            return;
        };
        let count: u32 = prev.moves.iter().map(|m| m.distance as u32).sum();
        if self.best(prev.level) == Some(count) && self.best_moves(prev.level).is_none() {
            if self.best_moves.len() <= prev.level {
                self.best_moves.resize(prev.level + 1, None);
            }
            self.best_moves[prev.level] = Some(prev.moves);
        }
    }

    pub fn solution_is_penalized(&self, level: usize, par: Option<u32>) -> bool {
        match (self.best(level), par) {
            (Some(best), Some(par)) if self.is_solved(level) => best > par,
            _ => true,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Levels skipped without a recorded score count as par. The current level
    /// adds only while unsolved and over par; Vexed 2.2 also added it when solved
    /// and over par, counting it twice.
    pub fn score(&self, pars: &[Option<u32>], current_moves: u32) -> i32 {
        let mut score = self.penalty;
        for (level, par) in pars.iter().enumerate() {
            if !self.is_solved(level) {
                break;
            }
            if let (Some(best), Some(par)) = (self.best(level), par) {
                score += best as i32 - *par as i32;
            }
        }
        let current = self.current_level;
        if !self.is_solved(current)
            && let Some(Some(par)) = pars.get(current)
        {
            score += (current_moves as i32 - *par as i32).max(0);
        }
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mv(n: u32) -> Vec<Move> {
        (0..n)
            .map(|i| Move {
                x: i as u8,
                y: 0,
                dir: Direction::Right,
                distance: 1,
            })
            .collect()
    }

    #[test]
    fn best_moves_follow_best_score() {
        let mut p = PackProgress::default();
        p.record_solve(0, &mv(6));
        p.record_solve(0, &mv(8));
        assert_eq!(p.best_moves(0).unwrap().len(), 6);
        p.record_solve(0, &mv(4));
        assert_eq!(p.best_moves(0).unwrap().len(), 4);
        assert_eq!(p.best(0), Some(4));
    }

    #[test]
    fn redo_after_undo_and_restart() {
        let start = Board::parse("6/1a~~~1/6").unwrap();
        let mut play = LevelPlay::new(start.clone());
        play.apply(1, 1, Direction::Right, 2);
        play.apply(3, 1, Direction::Right, 1);
        let end = play.board().clone();
        play.undo();
        play.undo();
        assert_eq!(play.board(), &start);
        assert!(play.redo().is_some());
        assert!(play.redo().is_some());
        assert_eq!(play.board(), &end);
        assert!(play.redo().is_none());
        play.restart();
        assert_eq!(play.redo_moves().len(), 2);
        play.redo();
        play.redo();
        assert_eq!(play.board(), &end);
        play.undo();
        play.apply(3, 1, Direction::Left, 1);
        assert!(play.redo_moves().is_empty());
    }

    #[test]
    fn solution_decoding() {
        let moves = parse_solution("dGGd").unwrap();
        assert_eq!(
            moves[0],
            Move {
                x: 3,
                y: 6,
                dir: Direction::Right,
                distance: 1
            }
        );
        assert_eq!(moves[1].dir, Direction::Left);
        assert_eq!((moves[1].x, moves[1].y), (6, 3));
        assert!(parse_solution("dg").is_none());
    }

    #[test]
    fn scoring() {
        let pars = [Some(5), Some(7), Some(4)];
        let mut p = PackProgress::default();
        p.record_solve(0, &mv(6));
        p.current_level = 1;
        assert_eq!(p.score(&pars, 3), 1);
        assert_eq!(p.score(&pars, 9), 3);
        p.record_solve(1, &mv(5));
        p.current_level = 2;
        assert_eq!(p.score(&pars, 0), -1);
        p.current_level = 0;
        p.record_solve(0, &mv(4));
        assert_eq!(p.score(&pars, 0), -3);
        p.record_solve(0, &mv(9));
        assert_eq!(p.best(0), Some(4));
    }

    #[test]
    fn solution_penalty_waived_at_or_under_par() {
        let mut p = PackProgress::default();
        assert!(p.solution_is_penalized(0, Some(5)));
        p.record_solve(0, &mv(5));
        assert!(!p.solution_is_penalized(0, Some(5)));
        p.record_solve(1, &mv(8));
        assert!(p.solution_is_penalized(1, Some(5)));
    }

    #[test]
    fn undo_replays_from_start() {
        let start = Board::parse("6/1a~~~1/6").unwrap();
        let mut play = LevelPlay::new(start.clone());
        play.apply(1, 1, Direction::Right, 2);
        play.apply(3, 1, Direction::Right, 1);
        assert_eq!(play.move_count(), 3);
        play.undo();
        assert_eq!(play.move_count(), 2);
        assert_eq!(play.board().get(3, 1), 1);
        play.undo();
        assert_eq!(play.board(), &start);
    }
}
