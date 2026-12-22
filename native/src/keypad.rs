//! The on-screen keyboard a controller types a search with. A grid of 16
//! columns by 6 rows: a column of three buttons either side, the characters
//! in the middle, an empty row, then Backspace and Space.

use crate::navigation::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Space,
    /// Moves the caret.
    Left,
    Right,
    Symbols,
    Accents,
    Caps,
    Done,
}

/// What the character rows hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Letters,
    Symbols,
    Accents,
}

/// The page shown while LT (symbols) or RT (accents) is held; LT wins.
pub fn page((left, right): (bool, bool)) -> Page {
    match (left, right) {
        (true, _) => Page::Symbols,
        (_, true) => Page::Accents,
        _ => Page::Letters,
    }
}

/// Collapses runs of spaces and trims the ends, so spaces alone are no
/// search. True when it changed `query`.
pub fn normalize(query: &mut String) -> bool {
    let normal = query.split_whitespace().collect::<Vec<_>>().join(" ");
    let changed = normal != *query;
    *query = normal;
    changed
}

/// Where a key sits on the grid, in character-key units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub column: usize,
    pub row: usize,
    pub width: usize,
    pub height: usize,
}

impl Cell {
    fn contains(&self, column: usize, row: usize) -> bool {
        (self.column..self.column + self.width).contains(&column)
            && (self.row..self.row + self.height).contains(&row)
    }
}

pub const COLUMNS: usize = 16;
pub const ROWS: usize = 6;
/// The first column of characters.
const CENTER: usize = 3;
const DIGITS: &str = "1234567890";
const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl-", "zxcvbnm_@."];
const SYMBOLS: [&str; 3] = ["!?&#$%+=*/", "()[]{}<>'\"", ":;,~^|\\`€£"];
const ACCENTS: [&str; 3] = ["àáâäãåæçèé", "êëìíîïñòóô", "öõøœùúûüýß"];

/// Every key on `page` and where it sits.
pub fn keys(page: Page) -> Vec<(Key, Cell)> {
    let side = |column, row| Cell {
        column,
        row,
        width: 3,
        height: 2,
    };
    let mut keys = vec![
        (Key::Left, side(0, 0)),
        (Key::Symbols, side(0, 2)),
        (Key::Caps, side(0, 4)),
        (Key::Right, side(13, 0)),
        (Key::Accents, side(13, 2)),
        (Key::Done, side(13, 4)),
    ];
    let rows = match page {
        Page::Letters => LETTERS,
        Page::Symbols => SYMBOLS,
        Page::Accents => ACCENTS,
    };
    for (row, chars) in [DIGITS].into_iter().chain(rows).enumerate() {
        for (index, c) in chars.chars().enumerate() {
            let cell = Cell {
                column: CENTER + index,
                row,
                width: 1,
                height: 1,
            };
            keys.push((Key::Char(c), cell));
        }
    }
    // Row 4 stays empty.
    for (key, column) in [(Key::Backspace, CENTER), (Key::Space, CENTER + 5)] {
        let cell = Cell {
            column,
            row: 5,
            width: 5,
            height: 1,
        };
        keys.push((key, cell));
    }
    keys
}

fn key_at(page: Page, column: usize, row: usize) -> Option<Key> {
    keys(page)
        .into_iter()
        .find(|(_, cell)| cell.contains(column, row))
        .map(|(key, _)| key)
}

/// The key a controller button presses wherever the selection is.
pub fn button(action: Action) -> Option<Key> {
    Some(match action {
        Action::Favorite => Key::Backspace,
        Action::Search => Key::Space,
        Action::Previous => Key::Left,
        Action::Next => Key::Right,
        Action::LeftStick => Key::Caps,
        Action::Menu => Key::Done,
        _ => return None,
    })
}

/// What pressing a key did to the search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    /// The text changed; the caret is now here.
    Typed(usize),
    /// Only the caret moved.
    Caret(usize),
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keypad {
    /// The grid cell the selection is in. Moving keeps the other axis, so a
    /// trip through a wide or tall key returns to where it started.
    column: usize,
    row: usize,
    pub page: Page,
    pub caps: bool,
    /// Opened or last used by touch: keys are tapped, and Symbols and
    /// Accents switch the page, as there is no trigger to hold.
    pub touch: bool,
}

impl Default for Keypad {
    /// On Q, the first letter.
    fn default() -> Self {
        Self {
            column: CENTER,
            row: 1,
            page: Page::Letters,
            caps: false,
            touch: false,
        }
    }
}

impl Keypad {
    pub fn selected(&self) -> Key {
        key_at(self.page, self.column, self.row).unwrap_or(Key::Done)
    }

    /// Moves to the next key in that direction, past empty cells. Left and
    /// Right wrap around; Up and Down stop at the edges. A key more than one
    /// cell across looks along each of its lanes and takes the nearest key,
    /// so Caps goes right to Backspace, not over the empty row to Done.
    pub fn step(&mut self, action: Action) {
        let (dx, dy): (isize, isize) = match action {
            Action::Left => (-1, 0),
            Action::Right => (1, 0),
            Action::Up => (0, -1),
            Action::Down => (0, 1),
            _ => return,
        };
        let current = self.selected();
        let Some(&(_, cell)) = keys(self.page).iter().find(|(key, _)| *key == current) else {
            return;
        };
        let lanes: Vec<(usize, usize)> = if dx != 0 {
            let others = (cell.row..cell.row + cell.height).filter(|&r| r != self.row);
            [self.row]
                .into_iter()
                .chain(others)
                .map(|row| (self.column, row))
                .collect()
        } else {
            let others = (cell.column..cell.column + cell.width).filter(|&c| c != self.column);
            [self.column]
                .into_iter()
                .chain(others)
                .map(|column| (column, self.row))
                .collect()
        };
        let mut best: Option<(usize, usize, usize)> = None;
        for (column, row) in lanes {
            let (mut x, mut y) = (column as isize, row as isize);
            for distance in 1..COLUMNS.max(ROWS) {
                x += dx;
                y += dy;
                if dx != 0 {
                    x = x.rem_euclid(COLUMNS as isize);
                }
                if y < 0 || y >= ROWS as isize {
                    break;
                }
                let (x, y) = (x as usize, y as usize);
                match key_at(self.page, x, y) {
                    Some(key) if key != current => {
                        if best.is_none_or(|(_, _, nearest)| distance < nearest) {
                            best = Some((x, y, distance));
                        }
                        break;
                    }
                    _ => {}
                }
            }
        }
        if let Some((column, row, _)) = best {
            self.column = column;
            self.row = row;
        }
    }

    /// Presses `key` with the caret at `caret`, a character index into `query`.
    pub fn press(&mut self, key: Key, query: &mut String, caret: usize) -> Effect {
        match key {
            Key::Char(_) | Key::Space | Key::Backspace => {
                apply(key, self.caps, query, caret).map_or(Effect::Nothing, Effect::Typed)
            }
            Key::Left | Key::Right => Effect::Caret(move_caret(query, caret, key == Key::Right)),
            // On a controller only a held trigger shows these pages; see `page`.
            Key::Symbols | Key::Accents => {
                if self.touch {
                    let page = if key == Key::Symbols {
                        Page::Symbols
                    } else {
                        Page::Accents
                    };
                    self.page = if self.page == page {
                        Page::Letters
                    } else {
                        page
                    };
                }
                Effect::Nothing
            }
            Key::Caps => {
                self.caps = !self.caps;
                Effect::Nothing
            }
            Key::Done => Effect::Done,
        }
    }
}

/// What a character key shows and types.
pub fn text(c: char, caps: bool) -> String {
    if caps {
        c.to_uppercase().collect()
    } else {
        c.to_string()
    }
}

/// The byte offset of character `caret` in `query`.
pub fn byte(query: &str, caret: usize) -> usize {
    query
        .char_indices()
        .nth(caret)
        .map_or(query.len(), |(at, _)| at)
}

/// Types `key` at `caret`. Returns the caret after it, or None when nothing
/// changed.
fn apply(key: Key, caps: bool, query: &mut String, caret: usize) -> Option<usize> {
    let caret = caret.min(query.chars().count());
    let typed = match key {
        Key::Char(c) => text(c, caps),
        Key::Space => " ".into(),
        Key::Backspace => {
            let start = byte(query, caret.checked_sub(1)?);
            query.replace_range(start..byte(query, caret), "");
            return Some(caret - 1);
        }
        _ => return None,
    };
    query.insert_str(byte(query, caret), &typed);
    Some(caret + typed.chars().count())
}

/// The caret one character to the left or right, within `query`.
fn move_caret(query: &str, caret: usize, right: bool) -> usize {
    let caret = caret.min(query.chars().count());
    if right {
        (caret + 1).min(query.chars().count())
    } else {
        caret.saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn keys_tile_the_grid_without_overlap_and_leave_row_four_empty() {
        for page in [Page::Letters, Page::Symbols, Page::Accents] {
            let keys = keys(page);
            for row in 0..ROWS {
                for column in 0..COLUMNS {
                    let covering = keys
                        .iter()
                        .filter(|(_, cell)| cell.contains(column, row))
                        .count();
                    let empty = row == 4 && (CENTER..CENTER + 10).contains(&column);
                    assert_eq!(covering, usize::from(!empty), "{page:?} {column},{row}");
                }
            }
        }
    }

    fn walk(keys: &mut Keypad, moves: &[Action]) -> Key {
        for &action in moves {
            keys.step(action);
        }
        keys.selected()
    }

    #[test]
    fn moves_wrap_sideways_and_stop_at_the_top_and_bottom() {
        let mut keys = Keypad::default();
        assert_eq!(keys.selected(), Key::Char('q'));
        assert_eq!(walk(&mut keys, &[Left]), Key::Left);
        assert_eq!(walk(&mut keys, &[Left]), Key::Right);
        assert_eq!(walk(&mut keys, &[Left]), Key::Char('p'));
        assert_eq!(walk(&mut keys, &[Up, Up]), Key::Char('0'));
        assert_eq!(walk(&mut keys, &[Right, Up]), Key::Right);
        assert_eq!(walk(&mut keys, &[Down, Down]), Key::Done);
        assert_eq!(walk(&mut keys, &[Down]), Key::Done);
    }

    #[test]
    fn up_and_down_skip_the_empty_row_and_return_to_the_same_character() {
        let mut keys = Keypad::default();
        assert_eq!(
            walk(&mut keys, &[Down, Down, Right, Right, Right]),
            Key::Char('v')
        );
        assert_eq!(walk(&mut keys, &[Down]), Key::Backspace);
        assert_eq!(walk(&mut keys, &[Up]), Key::Char('v'));
        assert_eq!(walk(&mut keys, &[Right, Right, Down]), Key::Space);
        assert_eq!(walk(&mut keys, &[Up]), Key::Char('n'));
    }

    #[test]
    fn tall_and_wide_keys_take_the_nearest_neighbour() {
        let mut keys = Keypad::default();
        // Caps reached from above still goes right to Backspace.
        assert_eq!(walk(&mut keys, &[Left, Down]), Key::Symbols);
        assert_eq!(walk(&mut keys, &[Down]), Key::Caps);
        assert_eq!(walk(&mut keys, &[Right]), Key::Backspace);
        assert_eq!(walk(&mut keys, &[Right]), Key::Space);
        assert_eq!(walk(&mut keys, &[Right]), Key::Done);
        assert_eq!(walk(&mut keys, &[Left]), Key::Space);
        assert_eq!(walk(&mut keys, &[Up, Right]), Key::Accents);
        assert_eq!(walk(&mut keys, &[Left]), Key::Char('.'));
    }

    #[test]
    fn held_triggers_show_pages_and_side_keys_change_caps_caret_and_close() {
        let mut keys = Keypad::default();
        let mut query = "ab".to_string();
        keys.page = page((true, false));
        assert_eq!(keys.selected(), Key::Char('!'));
        keys.page = page((true, true));
        assert_eq!(keys.selected(), Key::Char('!'));
        keys.page = page((false, true));
        assert_eq!(keys.selected(), Key::Char('à'));
        keys.page = page((false, false));
        assert_eq!(keys.selected(), Key::Char('q'));
        // Pressing the page keys themselves changes nothing: only holding does.
        assert_eq!(keys.press(Key::Symbols, &mut query, 2), Effect::Nothing);
        assert_eq!(keys.page, Page::Letters);
        assert_eq!(button(LibraryMenu), None);
        keys.press(Key::Caps, &mut query, 2);
        assert_eq!(keys.press(Key::Char('q'), &mut query, 1), Effect::Typed(2));
        assert_eq!(query, "aQb");
        assert_eq!(keys.press(Key::Left, &mut query, 2), Effect::Caret(1));
        assert_eq!(keys.press(Key::Right, &mut query, 3), Effect::Caret(3));
        assert_eq!(keys.press(Key::Done, &mut query, 3), Effect::Done);
        assert_eq!(button(Previous), Some(Key::Left));
        assert_eq!(button(Menu), Some(Key::Done));
        assert_eq!(button(Accept), None);
    }

    #[test]
    fn on_touch_the_page_keys_switch_pages() {
        let mut keys = Keypad {
            touch: true,
            ..Default::default()
        };
        let mut query = String::new();
        keys.press(Key::Symbols, &mut query, 0);
        assert_eq!(keys.page, Page::Symbols);
        keys.press(Key::Accents, &mut query, 0);
        assert_eq!(keys.page, Page::Accents);
        keys.press(Key::Accents, &mut query, 0);
        assert_eq!(keys.page, Page::Letters);
        assert!(query.is_empty());
    }

    #[test]
    fn spaces_alone_are_no_search() {
        for (typed, normal, changed) in [
            ("   ", "", true),
            ("", "", false),
            ("  mario   kart ", "mario kart", true),
            ("mario kart", "mario kart", false),
        ] {
            let mut query = typed.to_string();
            assert_eq!(normalize(&mut query), changed, "{typed:?}");
            assert_eq!(query, normal);
        }
    }

    #[test]
    fn keys_type_and_delete_at_the_caret() {
        let mut query = String::new();
        assert_eq!(apply(Key::Char('m'), false, &mut query, 0), Some(1));
        assert_eq!(apply(Key::Char('é'), true, &mut query, 1), Some(2));
        assert_eq!(apply(Key::Char('x'), false, &mut query, 1), Some(2));
        assert_eq!(query, "mxÉ");
        assert_eq!(apply(Key::Space, false, &mut query, 9), Some(4));
        assert_eq!(apply(Key::Backspace, false, &mut query, 3), Some(2));
        assert_eq!(query, "mx ");
        assert_eq!(apply(Key::Backspace, false, &mut query, 0), None);
        assert_eq!(apply(Key::Char('ß'), true, &mut query, 0), Some(2));
        assert_eq!(query, "SSmx ");
        assert_eq!(move_caret("ab", 0, false), 0);
        assert_eq!(move_caret("ab", 7, false), 1);
        assert_eq!(move_caret("ab", 2, true), 2);
    }
}
