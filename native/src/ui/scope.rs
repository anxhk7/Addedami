//! Which games the library shows: one destination at a time. All, Favorites
//! and Hidden span every platform; a platform is one page or one source.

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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Category(Category),
    /// A page or source name.
    Platform(String),
}

impl Default for Scope {
    fn default() -> Self {
        Self::Category(Category::All)
    }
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
    pub fn platform(&self) -> Option<&str> {
        match self {
            Self::Platform(platform) => Some(platform),
            Self::Category(_) => None,
        }
    }

    /// The saved view whose sort and order this scope uses. These are the
    /// names saved libraries already use, so nothing needs migrating.
    pub fn view(&self) -> &str {
        match self {
            Self::Platform(platform) => platform,
            Self::Category(Category::All) => VIEWS[0],
            Self::Category(Category::Favorites) => VIEWS[1],
            Self::Category(Category::Hidden) => VIEWS[2],
        }
    }

    pub fn shows(&self, card: &Card) -> bool {
        match self {
            Self::Category(Category::Hidden) => card.hidden,
            _ if card.hidden => false,
            // Added programs stay out of All games, as they always have.
            Self::Category(Category::All) => !card.program,
            Self::Category(Category::Favorites) => card.favorite,
            // A game moved to a page leaves its source.
            Self::Platform(platform) => card.page.unwrap_or(card.source) == platform,
        }
    }

    /// Favorites lead on a platform, each group in the platform's own sort.
    pub fn favorites_first(&self) -> bool {
        matches!(self, Self::Platform(_))
    }
}

/// The platform `step` places along `platforms` from `current`, wrapping at
/// either end. From All, Favorites or Hidden, the first step lands on the
/// first or last platform.
pub fn step_platform(platforms: &[&str], current: Option<&str>, step: isize) -> Option<String> {
    let len = platforms.len() as isize;
    if len == 0 {
        return None;
    }
    let next = match current.and_then(|current| platforms.iter().position(|&p| p == current)) {
        Some(at) => (at as isize + step).rem_euclid(len),
        None if step < 0 => len - 1,
        None => 0,
    };
    Some(platforms[next as usize].to_owned())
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

    fn platform(name: &str) -> Scope {
        Scope::Platform(name.into())
    }

    #[test]
    fn each_destination_shows_its_own_games() {
        let favorite = Card {
            favorite: true,
            ..card("GameCube")
        };
        let hidden = Card {
            hidden: true,
            favorite: true,
            ..card("Wii")
        };
        let plain = card("GameCube");
        let all = Scope::default();
        let favorites = Scope::Category(Category::Favorites);
        let hidden_games = Scope::Category(Category::Hidden);
        assert!(all.shows(&favorite) && all.shows(&plain) && !all.shows(&hidden));
        assert!(favorites.shows(&favorite) && !favorites.shows(&plain));
        assert!(
            !favorites.shows(&hidden),
            "a hidden favorite stays in Hidden"
        );
        assert!(hidden_games.shows(&hidden) && !hidden_games.shows(&plain));
        assert!(platform("GameCube").shows(&favorite) && platform("GameCube").shows(&plain));
        assert!(
            !platform("Wii").shows(&hidden),
            "platforms show visible games only"
        );
    }

    #[test]
    fn programs_stay_out_of_all_games_only() {
        let program = Card {
            program: true,
            favorite: true,
            ..card("Programs")
        };
        assert!(!Scope::default().shows(&program));
        assert!(Scope::Category(Category::Favorites).shows(&program));
        assert!(platform("Programs").shows(&program));
    }

    #[test]
    fn a_paged_game_leaves_its_source() {
        let paged = Card {
            page: Some("Party"),
            ..card("GameCube")
        };
        assert!(platform("Party").shows(&paged));
        assert!(!platform("GameCube").shows(&paged));
        assert!(Scope::default().shows(&paged));
    }

    #[test]
    fn views_keep_their_saved_names() {
        assert_eq!(Scope::default().view(), "All games");
        assert_eq!(Scope::Category(Category::Favorites).view(), "Favorites");
        assert_eq!(Scope::Category(Category::Hidden).view(), "Hidden");
        assert_eq!(platform("Wii").view(), "Wii");
        assert!(platform("Wii").favorites_first());
        assert!(!Scope::Category(Category::Favorites).favorites_first());
    }

    #[test]
    fn platforms_wrap_and_a_category_steps_to_either_end() {
        let platforms = ["Party", "GameCube", "Wii"];
        let step = |current, by| step_platform(&platforms, current, by);
        assert_eq!(step(None, 1).as_deref(), Some("Party"));
        assert_eq!(step(None, -1).as_deref(), Some("Wii"));
        assert_eq!(step(Some("Wii"), 1).as_deref(), Some("Party"));
        assert_eq!(step(Some("Party"), -1).as_deref(), Some("Wii"));
        assert_eq!(step(Some("Party"), 1).as_deref(), Some("GameCube"));
        // A platform that is gone starts over from the first.
        assert_eq!(step(Some("Saturn"), 1).as_deref(), Some("Party"));
        assert_eq!(step_platform(&[], None, 1), None);
    }
}
