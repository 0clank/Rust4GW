//! Which squares of the world map can be uncovered at all. Not all can: some are behind mountains or in the sea.

use gw_core::{Continent, Square};

use crate::generated::cartography::MASKS;

/// What can be uncovered on one continent.
pub struct Mask {
    pub(crate) continent: Continent,
    pub(crate) first_column: i32,
    pub(crate) first_row: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// One bit for each square, row by row, the lowest first, in bytes of two hexadecimal digits.
    pub(crate) bits: &'static str,
}

/// Only the continents that have a cartographer title are known.
// Cartography-Data.au3: CartographyMaskData
pub fn mask(continent: Continent) -> Option<&'static Mask> {
    MASKS.iter().find(|mask| mask.continent == continent)
}

impl Mask {
    // Utils-Completion.au3: CartographyCanUncover
    pub fn contains(&self, square: Square) -> bool {
        let column = square.column - self.first_column;
        let row = square.row - self.first_row;
        if !(0..self.width).contains(&column) || !(0..self.height).contains(&row) {
            return false;
        }
        let bit = (row * self.width + column) as usize;
        // Of the two digits of a byte, the second one has the lower bits
        let digit = 2 * (bit / 8) + usize::from(bit % 8 < 4);
        let digit = self.bits.as_bytes().get(digit);
        let digit = digit.and_then(|digit| char::from(*digit).to_digit(16));
        digit.is_some_and(|digit| digit >> (bit % 4) & 1 != 0)
    }

    pub fn squares(&self) -> impl Iterator<Item = Square> {
        let columns = self.first_column..self.first_column + self.width;
        let rows = self.first_row..self.first_row + self.height;
        rows.flat_map(move |row| {
            let columns = columns.clone();
            columns.map(move |column| Square::new(column, row))
        })
        .filter(|square| self.contains(*square))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Worked out from the digits in Cartography-Data.au3
    #[test]
    fn finds_the_squares_of_the_digits() {
        // 0x1E is byte 22 of a row of 238 squares that begins at column 8: bits 177 to 180
        let kryta = mask(Continent::KRYTA).unwrap();
        let row: Vec<_> = kryta.squares().take_while(|s| s.row == 25).collect();
        assert_eq!(
            row,
            [185, 186, 187, 188].map(|column| Square::new(column, 25))
        );
        // 0x1E and 0xFE are bytes 11 and 30 of rows of 156 squares, so the second one is in the next row
        let cantha = mask(Continent::CANTHA).unwrap();
        let first: Vec<_> = cantha.squares().take(6).collect();
        let expected = [
            (106, 18),
            (107, 18),
            (108, 18),
            (109, 18),
            (102, 19),
            (103, 19),
        ];
        assert_eq!(
            first,
            expected.map(|(column, row)| Square::new(column, row))
        );
        for (column, row) in [
            (184, 25),
            (189, 25),
            (-1, 25),
            (185, 24),
            (246, 383),
            (185, 1_000),
        ] {
            assert!(!kryta.contains(Square::new(column, row)), "{column}, {row}");
        }
    }

    #[test]
    fn only_three_continents_are_known() {
        assert!(mask(Continent::KRYTA).is_some());
        assert!(mask(Continent::CANTHA).is_some());
        assert!(mask(Continent::ELONA).is_some());
        assert!(mask(Continent::BATTLE_ISLES).is_none());
    }
}
