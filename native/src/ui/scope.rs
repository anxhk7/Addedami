//! Which games the library shows: a category (All, Favorites or Hidden) and a
//! platform (every platform, a page or one source), chosen independently.

use crate::store::VIEWS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Category {
    #[default]
    All,
    Favorites,
    Hidden,
}

impl Category {
    pub const ALL: [Self; 3] = [Self::All, Self::Favorites, Self::Hidden];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Favorites => "Favorites",
            Self::Hidden => "Hidden",
        }
    }
}

/// A category on one platform. `platform` is a page or source name; `None` is
/// every platform.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Scope {
    pub category: Category,
    pub platform: Option<String>,
}

/// What `Scope::shows` needs to know about a game.
pub struct Card<'a> {
    pub hidden: bool,
    pub favorite: bool,
    pub program: bool,
    pub page: Option<&'a str>,
    pub source: &'a str,
}

impl Scope {
    /// The saved view whose sort and order this scope uses. A platform keeps one
    /// sort and order in every category, so saved libraries need no new views.
    pub fn view(&self) -> &str {
        match &self.platform {
            Some(platform) => platform,
            None => match self.category {
                Category::All => VIEWS[0],
                Category::Favorites => VIEWS[1],
                Category::Hidden => VIEWS[2],
            },
        }
    }

    pub fn shows(&self, card: &Card) -> bool {
        if card.hidden != (self.category == Category::Hidden) {
            return false;
        }
        if self.category == Category::Favorites && !card.favorite {
            return false;
        }
        match &self.platform {
            // Added programs stay out of All games, as they always have.
            None => self.category != Category::All || !card.program,
            // A game moved to a page leaves its source's tab.
            Some(platform) => match card.page {
                Some(page) => page == platform,
                None => card.source == platform,
            },
        }
    }
}

/// The platform `step` places along `platforms`, wrapping at either end, where
/// `None` (every platform) comes first.
pub fn step_platform(platforms: &[&str], current: Option<&str>, step: isize) -> Option<String> {
    let at = current
        .and_then(|current| platforms.iter().position(|&p| p == current))
        .map_or(0, |i| i + 1);
    let len = platforms.len() as isize + 1;
    let next = (at as isize + step).rem_euclid(len) as usize;
    next.checked_sub(1).map(|i| platforms[i].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(source: &str) -> Card<'_> {
        Card {
            hidden: false,
            favorite: false,
            program: false,
            page: None,
            source,
        }
    }

    fn scope(category: Category, platform: Option<&str>) -> Scope {
        Scope {
            category,
            platform: platform.map(Into::into),
        }
    }

    #[test]
    fn categories_and_platforms_combine() {
        let favorite = Card {
            favorite: true,
            ..card("GameCube")
        };
        let hidden = Card {
            hidden: true,
            ..card("Wii")
        };
        let plain = card("GameCube");
        let favorites_on_gamecube = scope(Category::Favorites, Some("GameCube"));
        assert!(favorites_on_gamecube.shows(&favorite));
        assert!(!favorites_on_gamecube.shows(&plain));
        let hidden_on_wii = scope(Category::Hidden, Some("Wii"));
        assert!(hidden_on_wii.shows(&hidden));
        assert!(!hidden_on_wii.shows(&card("Wii")));
        assert!(!scope(Category::Hidden, Some("GameCube")).shows(&hidden));
        assert!(scope(Category::Favorites, None).shows(&favorite));
        assert!(!scope(Category::All, None).shows(&hidden));
        assert!(scope(Category::Hidden, None).shows(&hidden));
    }

    #[test]
    fn programs_stay_out_of_all_games_only() {
        let program = Card {
            program: true,
            favorite: true,
            ..card("Programs")
        };
        assert!(!scope(Category::All, None).shows(&program));
        assert!(scope(Category::Favorites, None).shows(&program));
        assert!(scope(Category::All, Some("Programs")).shows(&program));
    }

    #[test]
    fn a_paged_game_leaves_its_source() {
        let paged = Card {
            page: Some("Party"),
            ..card("GameCube")
        };
        assert!(scope(Category::All, Some("Party")).shows(&paged));
        assert!(!scope(Category::All, Some("GameCube")).shows(&paged));
        assert!(scope(Category::All, None).shows(&paged));
    }

    #[test]
    fn views_keep_their_saved_names() {
        assert_eq!(scope(Category::All, None).view(), "All games");
        assert_eq!(scope(Category::Favorites, None).view(), "Favorites");
        assert_eq!(scope(Category::Hidden, None).view(), "Hidden");
        assert_eq!(scope(Category::Favorites, Some("Wii")).view(), "Wii");
    }

    #[test]
    fn platforms_wrap_through_every_platform() {
        let platforms = ["Party", "GameCube", "Wii"];
        let step = |current, by| step_platform(&platforms, current, by);
        assert_eq!(step(None, 1).as_deref(), Some("Party"));
        assert_eq!(step(Some("Wii"), 1), None);
        assert_eq!(step(None, -1).as_deref(), Some("Wii"));
        assert_eq!(step(Some("Party"), -1), None);
        // A platform that is gone starts from every platform.
        assert_eq!(step(Some("Saturn"), 1).as_deref(), Some("Party"));
        assert_eq!(step_platform(&[], None, 1), None);
    }
}
