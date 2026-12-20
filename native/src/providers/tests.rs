use super::*;
use tempfile::tempdir;

const SAMPLE: &[u8] = include_bytes!("../../../src/assets/branding/Addedami-Pearl.png");
const DAT: &str = "\ngame (\n name \"Title, The (Europe)\"\n rom ( crc 1234abcd )\n)\ngame (\n name \"Title, The (USA)\"\n rom ( crc 1234ABCD )\n)";

#[test]
fn local_matches_use_crc_serial_and_corrected_article_order() {
    let map = index(DAT);
    let lookup = game("snes", "snes-1234ABCD");
    assert_eq!(
        titles(&map, &lookup),
        ["Title, The (USA)", "Title, The (Europe)"]
    );
    let named = Lookup {
        system: "snes",
        key: None,
        name: words("The_Title"),
        url: None,
    };
    assert_eq!(titles(&map, &named), titles(&map, &lookup));
    let map = index("\ngame (\nname \"Test\"\nserial \"SLES-12345/P\"\n)");
    assert_eq!(titles(&map, &game("ps1", "ps1-SLES-12345")), ["Test"]);
}

#[test]
fn catalog_and_cover_are_reusable_offline_and_links_stay_in_repo() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("native");
    let legacy = dir.path().join("legacy");
    let mut dl = Downloader::new(root.clone(), legacy.clone());
    let lookup = game("snes", "snes-1234ABCD");
    let png = dl
        .download(&lookup, false, &|url, limit| {
            assert!(url.starts_with(RAW));
            if url.ends_with(".dat") {
                assert_eq!(limit, DAT_LIMIT);
                return Ok(Some(DAT.as_bytes().to_owned()));
            }
            assert_eq!(limit, IMAGE_LIMIT);
            if url.ends_with("Title%2C%20The%20%28USA%29.png") {
                return Ok(Some(b"Alt #2.png".to_vec()));
            }
            assert!(url.ends_with("Named_Boxarts/Alt%20%232.png"));
            Ok(Some(SAMPLE.to_vec()))
        })
        .unwrap()
        .unwrap();
    assert!(art::decode(&png).is_some());
    assert!(!legacy.exists());
    let mut offline = Downloader::new(root.clone(), legacy);
    assert!(
        offline
            .download(&lookup, false, &|_, _| panic!("unexpected network request"))
            .unwrap()
            .is_some()
    );
    assert!(root.join("dats/snes.dat").is_file());
    assert!(lookup.file(&root).unwrap().is_file());
}

#[test]
fn unsafe_or_invalid_responses_never_create_a_cover() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let lookup = game("snes", "snes-1234ABCD");
    let result = dl
        .download(&lookup, false, &|url, _| {
            assert!(!url.contains("outside"));
            Ok(Some(if url.ends_with(".dat") {
                DAT.as_bytes().to_vec()
            } else {
                b"../outside.png".to_vec()
            }))
        })
        .unwrap();
    assert!(result.is_none());
    assert!(!lookup.file(dir.path()).unwrap().exists());
    assert!(
        dl.download(&lookup, false, &|_, _| panic!("repeated miss"))
            .unwrap()
            .is_none()
    );
    assert!(game("wii", "../outside").file(dir.path()).is_none());
    assert!(
        fetch(
            &client(),
            "https://raw.githubusercontent.com.example.org/cover.png",
            100
        )
        .is_err()
    );
}

#[test]
fn slow_full_case_uses_front_cover_then_prefers_small_requests() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let requests = std::cell::RefCell::new(Vec::new());
    let slow = |url: &str, _: u64| {
        requests.borrow_mut().push(url.to_owned());
        assert!(url.starts_with(TDB));
        if url.contains("/coverfullHQ/") {
            Err(Failure::Timeout)
        } else {
            Ok(Some(SAMPLE.to_vec()))
        }
    };
    for key in ["GALE01", "GAMJ02"] {
        let lookup = game("gamecube", key);
        let png = dl.download(&lookup, false, &slow).unwrap().unwrap();
        assert!(art::decode(&png).is_some());
        assert!(lookup.file(dir.path()).unwrap().is_file());
    }
    assert_eq!(
        requests.into_inner(),
        [
            format!("{TDB}wii/coverfullHQ/US/GALE01.png"),
            format!("{TDB}wii/cover/US/GALE01.png"),
            format!("{TDB}wii/cover/JA/GAMJ02.png"),
        ]
    );
}

#[test]
fn outages_are_isolated_and_never_turn_into_cached_misses() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let cube = game("gamecube", "GALE01");
    let ps = game("ps1", "ps1-SCUS-94163");
    let offline = |url: &str, _: u64| {
        if url.starts_with(TDB) {
            Err(Failure::Temporary("offline".into()))
        } else {
            assert!(url.ends_with(".dat"));
            Ok(Some(DAT.as_bytes().to_vec()))
        }
    };
    assert!(dl.download(&cube, false, &offline).is_err());
    assert!(
        dl.download(&cube, false, &|_, _| panic!("paused host"))
            .is_err()
    );
    assert!(dl.missed.is_empty());
    assert!(
        dl.download(&ps, false, &|url, _| {
            assert!(url.starts_with(RAW));
            Ok(Some(SAMPLE.to_vec()))
        })
        .unwrap()
        .is_some()
    );
    dl.tdb_retry = None;
    dl.github_retry = Some(Instant::now() + Duration::from_secs(30));
    assert!(
        dl.download(&cube, false, &|url, _| {
            assert!(url.starts_with(TDB));
            Ok(Some(SAMPLE.to_vec()))
        })
        .unwrap()
        .is_some()
    );
}

#[test]
fn manual_retry_rechecks_only_the_requested_miss() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let a = game("ps1", "ps1-SCUS-94163");
    let b = game("ps1", "ps1-SCUS-94164");
    for lookup in [&a, &b] {
        assert!(
            dl.download(lookup, false, &|url, _| {
                Ok(url.ends_with(".dat").then(|| DAT.as_bytes().to_vec()))
            })
            .unwrap()
            .is_none()
        );
    }
    assert!(
        dl.download(&a, true, &|_, _| Ok(Some(SAMPLE.to_vec())))
            .unwrap()
            .is_some()
    );
    assert!(
        dl.download(&b, false, &|_, _| panic!("retried another game"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn stale_catalog_survives_invalid_refresh_and_unwritable_cover_cache() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let dat = dir.path().join("dats/snes.dat");
    fs::create_dir(dat.parent().unwrap()).unwrap();
    fs::write(&dat, DAT).unwrap();
    fs::File::options()
        .write(true)
        .open(&dat)
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    fs::write(dir.path().join("covers"), b"occupied").unwrap();
    let fetched = std::cell::Cell::new(false);
    let result = dl
        .download(&game("snes", "snes-1234ABCD"), false, &|url, _| {
            if url.ends_with(".dat") {
                fetched.set(true);
                Ok(Some(b"\ngame (\ncorrupt".to_vec()))
            } else {
                assert!(url.contains("Title%2C"));
                Ok(Some(SAMPLE.to_vec()))
            }
        })
        .unwrap()
        .unwrap();
    assert!(fetched.get());
    assert!(art::decode(&result).is_some());
    assert_eq!(fs::read_to_string(dat).unwrap(), DAT);
}

#[test]
fn extracts_only_the_front_of_a_full_case() {
    let mut image = image::RgbImage::new(160, 100);
    for (x, _, pixel) in image.enumerate_pixels_mut() {
        *pixel = if x < 90 {
            image::Rgb([0, 0, 255])
        } else {
            image::Rgb([255, 0, 0])
        };
    }
    let mut buffer = std::io::Cursor::new(vec![]);
    image
        .write_to(&mut buffer, image::ImageFormat::Png)
        .unwrap();
    let bytes = art::normalized(buffer.get_ref(), true).unwrap();
    let front = art::decode(&bytes).unwrap();
    assert_eq!(front.size, [70, 100]);
    assert!(
        front
            .pixels
            .iter()
            .all(|pixel| *pixel == eframe::egui::Color32::RED)
    );
}

fn game(system: &'static str, key: &str) -> Lookup {
    Lookup {
        system,
        key: Some(key.into()),
        name: "private local filename".into(),
        url: None,
    }
}

#[test]
#[ignore = "contacts public artwork providers using fixed test IDs"]
fn live_providers() {
    let dir = tempdir().unwrap();
    let agent = client();
    let mut successful = 0;
    for lookup in [
        game("snes", "snes-B19ED489"),
        game("gamecube", "GALE01"),
        game("ps1", "ps1-SCUS-94163"),
    ] {
        let mut downloader = Downloader::new(dir.path().into(), dir.path().into());
        let result = downloader.download(&lookup, false, &|url, limit| {
            println!("GET {url}");
            fetch(&agent, url, limit)
        });
        match result {
            Ok(Some(png)) => {
                assert!(art::decode(&png).is_some());
                successful += 1;
            }
            Ok(None) => println!("No match"),
            Err(e) => println!("Provider failed: {e}"),
        }
    }
    assert_eq!(successful, 3);
}

#[test]
fn store_art_is_fetched_only_from_its_catalog_url() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().join("native"), dir.path().join("legacy"));
    let url = format!("{EPIC}item/fn/tall");
    let lookup = Lookup {
        system: "epic",
        key: Some("epic-a1".into()),
        name: String::new(),
        url: Some(url.clone()),
    };
    let png = dl.download(&lookup, false, &|asked, _| {
        assert_eq!(asked, url);
        Ok(Some(SAMPLE.to_vec()))
    });
    assert!(png.unwrap().is_some());
    assert!(dir.path().join(r"native\covers\epic-a1.png").is_file());
    // An outage pauses the CDN for every Epic game, not only this one.
    let other = Lookup {
        key: Some("epic-b2".into()),
        ..lookup
    };
    let down = |_: &str, _| Err(Failure::Temporary("down".into()));
    assert!(dl.download(&other, false, &down).is_err());
    assert!(
        dl.download(&other, false, &|_, _| panic!("paused host"))
            .is_err()
    );
    assert!(matches!(
        fetch(&client(), "https://example.com/cover.png", IMAGE_LIMIT),
        Err(Failure::Permanent(_))
    ));
}

#[test]
fn microsoft_posters_follow_the_stores_catalog() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().join("native"), dir.path().join("legacy"));
    let poster = format!("{}apps.1.a-b", microsoft::IMAGES);
    let product = serde_json::json!({"Product": {"LocalizedProperties": [
        {"Images": [{"ImagePurpose": "Poster", "Uri": poster}]}]}});
    let lookup = Lookup {
        system: "microsoft",
        key: Some("microsoft-9PGW18NPBZV5".into()),
        name: String::new(),
        url: None,
    };
    let png = dl.download(&lookup, false, &|url, _| {
        Ok(Some(if url == microsoft::product("9PGW18NPBZV5") {
            product.to_string().into_bytes()
        } else {
            assert_eq!(url, format!("{poster}?w=320"));
            SAMPLE.to_vec()
        }))
    });
    assert!(png.unwrap().is_some());
    let file = r"native\covers\microsoft-9PGW18NPBZV5.png";
    assert!(dir.path().join(file).is_file());
}

#[test]
#[ignore = "contacts the Microsoft Store's public catalog using fixed product IDs"]
fn live_microsoft_posters() {
    let dir = tempdir().unwrap();
    let agent = client();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    for id in ["9PGW18NPBZV5", "9NKX70BBCDRN"] {
        let lookup = game("microsoft", &format!("microsoft-{id}"));
        let png = dl.download(&lookup, false, &|url, limit| fetch(&agent, url, limit));
        let size = art::decode(&png.unwrap().unwrap()).unwrap().size;
        // A 2:3 poster, not the square box art.
        assert!(size[1] > size[0], "{size:?}");
    }
}

#[test]
fn riot_cards_follow_the_config_and_manifest_and_refresh_after_30_days() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().join("native"), dir.path().join("legacy"));
    let manifest = "https://valorant.secure.dyn.riotcdn.net/theme/03/manifest.json";
    let card = "https://valorant.secure.dyn.riotcdn.net/theme/card.png";
    let config = serde_json::json!({"keystone.products.valorant.patchlines.live":
        {"metadata": {"default": {"theme_manifest": manifest}}}});
    let serve = |url: &str, _| {
        Ok(Some(if url == riot::CONFIG {
            config.to_string().into_bytes()
        } else if url == manifest {
            br#"{"game_library": {"game_card_image": "../card.png"}}"#.to_vec()
        } else {
            assert_eq!(url, card);
            SAMPLE.to_vec()
        }))
    };
    let lookup = Lookup {
        system: "riot",
        key: Some("riot-valorant-live".into()),
        name: String::new(),
        url: None,
    };
    assert!(dl.download(&lookup, false, &serve).unwrap().is_some());
    let path = dir.path().join(r"native\covers\riot-valorant-live.png");
    assert!(path.is_file() && !lookup.stale(&path));
    assert!(
        dl.download(&lookup, false, &|_, _| panic!("fresh card"))
            .unwrap()
            .is_some()
    );
    // A month on, Riot is asked again; while it can't answer, the old card stays.
    let month = std::time::SystemTime::now() - Duration::from_secs(31 * 86400);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(month)
        .unwrap();
    assert!(lookup.stale(&path));
    let down = |_: &str, _| Err(Failure::Temporary("down".into()));
    assert!(dl.download(&lookup, false, &down).unwrap().is_some());
    let mut fresh = Downloader::new(dir.path().join("native"), dir.path().join("legacy"));
    assert!(fresh.download(&lookup, false, &serve).unwrap().is_some());
    assert!(!lookup.stale(&path));
}

#[test]
#[ignore = "contacts GameTDB and Libretro for every known port's cover"]
fn live_port_covers() {
    let dir = tempdir().unwrap();
    let agent = client();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    for port in crate::ports::PORTS {
        let lookup = port.lookup();
        let png = dl.download(&lookup, false, &|url, limit| {
            println!("GET {url}");
            fetch(&agent, url, limit)
        });
        let png = png.unwrap().unwrap_or_else(|| panic!("{}", lookup.name));
        assert!(art::decode(&png).is_some());
    }
}

fn steam_game(name: &str) -> Lookup {
    Lookup {
        system: "steam",
        key: None,
        name: steam::title(name),
        url: None,
    }
}

#[test]
fn steam_covers_need_the_exact_game() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().join("native"), dir.path().join("legacy"));
    let results = serde_json::json!({"items": [
        {"type": "app", "id": 1, "name": "Baldur's Gate 3 - Soundtrack"},
        {"type": "sub", "id": 2, "name": "Baldur's Gate 3"},
        {"type": "app", "id": 3, "name": "Baldur’s Gate™ 3"},
        {"type": "app", "id": 4, "name": "BALDUR'S GATE 3"}]});
    let cover = |id| format!("{}{id}/library_600x900.jpg", steam::COVERS);
    let serve = |url: &str, _| {
        Ok(if let Some(term) = url.strip_prefix(steam::SEARCH) {
            assert!(term.starts_with("baldurs%20gate"), "{term}");
            Some(results.to_string().into_bytes())
        } else if url == cover(3) {
            // No tall cover, so the other app with this name is tried.
            None
        } else {
            assert_eq!(url, cover(4));
            Some(SAMPLE.to_vec())
        })
    };
    let png = dl.download(&steam_game("Baldur's Gate 3"), false, &serve);
    assert!(png.unwrap().is_some());
    let file = r"native\covers\steam-~baldurs gate 3.png";
    assert!(dir.path().join(file).is_file());
    let png = dl.download(&steam_game("Baldur's Gate"), false, &serve);
    assert!(png.unwrap().is_none());
    // An outage pauses Steam and isn't remembered as a miss.
    let other = steam_game("Baldurs Gate III");
    let down = |_: &str, _| Err(Failure::Temporary("down".into()));
    assert!(dl.download(&other, false, &down).is_err());
    assert!(
        dl.download(&other, false, &|_, _| panic!("paused host"))
            .is_err()
    );
    assert!(!dl.missed.contains(&other.file(&dl.root).unwrap()));
}

#[test]
fn steam_titles_ignore_spaces_accents_and_punctuation() {
    let matches = |listed: &str, name: &str| {
        let results = serde_json::json!({"items": [{"type": "app", "id": 1, "name": listed}]});
        !steam::covers(&results, &steam::title(name)).is_empty()
    };
    for (listed, name) in [
        ("Sonic Forces", "SonicForces"),
        ("God of War Ragnarök", "God of War - Ragnarok"),
        // The accent stored apart from its letter.
        ("God of War Ragnarök", "God of War Ragnaro\u{308}k"),
        ("OKAMI HD", "Ōkami HD"),
    ] {
        assert!(matches(listed, name), "{name}");
    }
    assert_eq!(steam::title("Ragnaro\u{308}k"), "ragnarok");
    assert!(!matches("Hades II", "Hades"));
    // Two names without Latin letters aren't the same game.
    assert!(!matches("影廊", "夜廻"));
    // Only the store's search is allowed, not its pages.
    for url in [
        "https://store.steampowered.com/app/620",
        "https://store.steampowered.com.example.org/api/storesearch/",
    ] {
        let result = fetch(&client(), url, JSON_LIMIT);
        assert!(matches!(result, Err(Failure::Permanent(_))), "{url}");
    }
}

#[test]
#[ignore = "contacts Steam's public store search using fixed names"]
fn live_steam_covers() {
    let dir = tempdir().unwrap();
    let agent = client();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    for (name, listed) in [
        ("SonicForces", true),
        ("Baldurs Gate 3", true),
        ("God of War Ragnarök", true),
        ("Discord", false),
    ] {
        let png = dl.download(&steam_game(name), false, &|url, limit| {
            println!("GET {url}");
            fetch(&agent, url, limit)
        });
        let size = png.unwrap().map(|png| art::decode(&png).unwrap().size);
        // A 2:3 poster capped at 540x720.
        assert_eq!(size, listed.then_some([480, 720]), "{name}");
    }
}

fn solid_png(r: u8, g: u8, b: u8) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(40, 60, image::Rgb([r, g, b]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn candidates_collects_unique_covers_across_sources_without_touching_cache() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("native");
    let legacy = dir.path().join("legacy");
    let mut dl = Downloader::new(root.clone(), legacy);
    let lookup = game("ps1", "ps1-SLES-12345");
    let dat = "\ngame (\n name \"Game (USA)\"\n serial \"SLES-12345\"\n)\n\
               game (\n name \"Game (Europe)\"\n serial \"SLES-12345\"\n)";
    let a = solid_png(200, 10, 10);
    let b = solid_png(10, 200, 10);
    let c = solid_png(10, 10, 200);
    let results = dl
        .find_all(&lookup, &|url, _| {
            if url.ends_with(".dat") {
                return Ok(Some(dat.as_bytes().to_vec()));
            }
            if url.contains("xlenore") {
                return Ok(Some(a.clone()));
            }
            if url.ends_with("Game%20%28USA%29.png") {
                // Symlink to another file, returning a duplicate of `a`.
                return Ok(Some(b"Link.png".to_vec()));
            }
            if url.ends_with("Link.png") {
                return Ok(Some(a.clone()));
            }
            if url.ends_with("Game%20%28Europe%29.png") {
                return Ok(Some(b.clone()));
            }
            Ok(Some(c.clone()))
        })
        .unwrap();
    // xlenore (`a`) + Europe (`b`); USA symlink was an exact duplicate of `a`.
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|png| art::decode(png).is_some()));
    assert!(!root.join("covers").exists());
    assert!(dl.missed.is_empty());
}

#[test]
fn candidates_ignores_partial_failures_and_reports_total_failure() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let lookup = game("gamecube", "GALE01");
    let dat = "\ngame (\n name \"Melee (USA)\"\n serial \"GALE01\"\n)";
    let a = solid_png(50, 100, 150);
    // GameTDB fails, libretro succeeds -> returns the libretro image.
    let found = dl
        .find_all(&lookup, &|url, _| {
            if url.starts_with(TDB) {
                return Err(Failure::Timeout);
            }
            if url.ends_with(".dat") {
                return Ok(Some(dat.as_bytes().to_vec()));
            }
            Ok(Some(a.clone()))
        })
        .unwrap();
    assert_eq!(found.len(), 1);
    assert!(dl.missed.is_empty());

    // GameTDB fails and libretro finds nothing -> returns the failure.
    let err = dl
        .find_all(&lookup, &|url, _| {
            if url.starts_with(TDB) {
                return Err(Failure::Timeout);
            }
            if url.ends_with(".dat") {
                return Ok(Some(dat.as_bytes().to_vec()));
            }
            Ok(None)
        })
        .unwrap_err();
    assert!(matches!(err, Failure::Timeout));
}

#[test]
fn candidates_collects_all_steam_covers_and_caps_at_twelve() {
    let dir = tempdir().unwrap();
    let mut dl = Downloader::new(dir.path().into(), dir.path().into());
    let results = serde_json::json!({"items": [
        {"type": "app", "id": 1, "name": "Same Game"},
        {"type": "app", "id": 2, "name": "Same Game"},
        {"type": "app", "id": 3, "name": "Same Game"}
    ]});
    let found = dl
        .find_all(&steam_game("Same Game"), &|url, _| {
            if url.starts_with(steam::SEARCH) {
                return Ok(Some(results.to_string().into_bytes()));
            }
            let id: u8 = url
                .strip_prefix(steam::COVERS)
                .unwrap()
                .split('/')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            Ok(Some(solid_png(id * 60, 255 - id * 50, id * 40)))
        })
        .unwrap();
    assert_eq!(found.len(), 3);
    assert!(!dir.path().join("covers").exists());

    // Direct collection stops once MAX_CANDIDATES (12) unique covers are collected.
    let urls: Vec<_> = (1..=15)
        .map(|i| (format!("{TDB}wii/cover/US/G{i:05}.png"), false))
        .collect();
    let fetched = std::cell::Cell::new(0u8);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut failure = None;
    Downloader::collect_direct(
        &urls,
        &|_, _| {
            let n = fetched.get() + 1;
            fetched.set(n);
            Ok(Some(solid_png(n * 15, 255 - n * 10, n * 5)))
        },
        &mut out,
        &mut seen,
        &mut failure,
    );
    assert_eq!(out.len(), 12);
    assert_eq!(fetched.get(), 12);
}
