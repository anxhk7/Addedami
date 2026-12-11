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
        .download(&lookup, &|url, limit| {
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
            .download(&lookup, &|_, _| panic!("unexpected network request"))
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
        .download(&lookup, &|url, _| {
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
        dl.download(&lookup, &|_, _| panic!("repeated miss"))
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
        let result = downloader.download(&lookup, &|url, limit| {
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
