use super::board::{Board, Direction, WALL};

/// Letters 1, 2, 3, 5, 6, 7 are V, E, X, D, T, O. Both Es share a value, so
/// they must never touch. Column 0 is padding that centres the final word.
pub fn board() -> Board {
    const W: u8 = WALL;
    Board::from_rows(&[
        &[0, 2, 0, 0, W, 3, 0],
        &[0, 6, 0, 2, 0, W, 6],
        &[0, W, 0, W, 0, 0, 7],
        &[0, 1, 0, 7, 0, 5, W],
    ])
}

pub const MOVES: &[(usize, usize, Direction, u32)] = &[
    (6, 2, Direction::Left, 1),
    (5, 2, Direction::Left, 1),
    (1, 1, Direction::Right, 1),
    (6, 2, Direction::Left, 2),
    (4, 3, Direction::Left, 1),
    (1, 1, Direction::Right, 1),
    (5, 0, Direction::Right, 1),
    (6, 2, Direction::Left, 2),
    (4, 3, Direction::Left, 1),
    (3, 1, Direction::Right, 1),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::board::Event;

    #[test]
    fn intro_spells_vexed_centred() {
        let mut b = board();
        for &(x, y, d, n) in MOVES {
            let out = b.make_move(x, y, d, n);
            assert_eq!(out.steps, n);
            for e in &out.events {
                if let Event::Erase(cells) = e {
                    assert!(
                        cells.iter().all(|(_, v)| *v == 6 || *v == 7),
                        "letter erased: {cells:?}"
                    );
                }
            }
        }
        let bottom: Vec<u8> = (0..7).map(|x| b.get(x, 3)).collect();
        assert_eq!(bottom, [0, 1, 2, 3, 2, 5, WALL]);
        assert_eq!(b.blocks_remaining(), 5);
    }
}
