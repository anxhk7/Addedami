//! PC ports and recomps of console games. They are added as programs and
//! show the cover of the game they came from.
use crate::{
    library::Game,
    providers::{Lookup, words},
};

pub struct Port {
    /// Whole words in the program's or file's name, as `words` writes them.
    names: &'static [&'static str],
    system: &'static str,
    /// GameTDB's ID, for the consoles it covers.
    id: Option<&'static str>,
    game: &'static str,
}

#[rustfmt::skip]
pub static PORTS: &[Port] = &[
    Port { names: &["unleashedrecomp", "unleashed recomp", "unleashed recompiled"], system: "ps3", id: Some("ps3-BLUS30244"), game: "Sonic Unleashed" },
    Port { names: &["marathonrecomp", "marathon recomp", "marathon recompiled", "project 06", "project06", "p 06", "p06"], system: "ps3", id: Some("ps3-BLUS30008"), game: "Sonic the Hedgehog" },
    Port { names: &["shadowrecomp", "shadow recomp", "shadow recompiled"], system: "gamecube", id: Some("GUPE8P"), game: "Shadow the Hedgehog" },
    Port { names: &["sonic3air", "sonic 3 air", "sonic 3 a i r"], system: "genesis", id: None, game: "Sonic the Hedgehog 3" },
    Port { names: &["2ship", "2 ship 2 harkinian", "2ship2harkinian", "zelda64recompiled", "zelda 64 recompiled"], system: "n64", id: None, game: "The Legend of Zelda: Majora's Mask" },
    Port { names: &["soh", "ship of harkinian"], system: "n64", id: None, game: "The Legend of Zelda: Ocarina of Time" },
    Port { names: &["sm64coopdx"], system: "n64", id: None, game: "Super Mario 64" },
];

impl Port {
    pub fn lookup(&self) -> Lookup {
        Lookup {
            system: self.system,
            key: self.id.map(str::to_owned),
            name: words(self.game),
            url: None,
        }
    }
}

/// The cover to look up for an added program that is a known port. The card's
/// name decides first, then the added file's, then its target's.
pub fn lookup(game: &Game) -> Option<Lookup> {
    let target = &game.program()?.target;
    let stem = |path: &std::path::Path| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let called = [game.name.clone(), stem(&game.path), stem(target)]
        .map(|name| format!(" {} ", words(&name)));
    called.iter().find_map(|called| {
        PORTS
            .iter()
            .find(|port| {
                port.names
                    .iter()
                    .any(|name| called.contains(&format!(" {name} ")))
            })
            .map(Port::lookup)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // A name `words` would write differently could never match.
    #[test]
    fn every_port_can_match_and_cache_its_cover() {
        for port in PORTS {
            assert!(!port.names.is_empty());
            for name in port.names {
                assert!(!name.is_empty() && words(name) == *name, "{name}");
            }
            let file = port.lookup().file(std::path::Path::new("root"));
            assert!(file.is_some(), "{}", port.game);
        }
    }
}
