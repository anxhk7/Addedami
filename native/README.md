# Addedami for emulators

This Windows preview is the first stage of the Rust rewrite. The main screen
puts game covers, console filters and search together. The launcher runs as
a single native process using Rust and egui through eframe. The 0.3.0
installer, updater and Electron app remain separate.

## Try it

Use Windows x64, stable Rust (MSVC), the Visual Studio C++ build tools and a
Windows SDK. From the repository root run

```powershell
cargo run --manifest-path native/Cargo.toml --release --locked
```

The app reads emulator entries, folder exclusions, favorites, custom titles,
icons and covers from `%APPDATA%\Addedami`. It leaves those files alone.
General programs and store entries are outside the new library.

- Choose a console, or press **Ctrl+F** to search the current view.
- Click a card to play. For an automatically detected executable, verify
  its path the first time you use it each session. A matching filename
  alone cannot establish that a file is trustworthy.
- Open **Emulators & folders** to choose a recognized executable, attach a
  games folder to it or review scan notes. Added paths last for this session.
  **Scan again** picks up files that moved or changed.
- Place a PNG or JPEG with the same stem beside a game to supply local art.
  For example, `Race.png` goes beside `Race.sfc`. Custom covers saved by
  0.3.0 take priority, followed by local images and the existing art cache.

## Discovery and launch

The catalog lists 32 emulator profiles and 24 consoles. Each profile defines
executable names, compatible systems and fixed launch arguments. Saved paths
and session choices take precedence over Windows uninstall records and
common install folders. The scanner checks Program Files, local Programs,
and `Emulators` and `Games\Emulators` under the user profile and on fixed
drive roots.

Dolphin, DuckStation, PCSX2 and Cemu also supply game directories through
their settings. All profiles use remembered folders and look for `roms` and
`games` beside the executable. Each recursive search goes up to three
directories deep and examines up to 20,000 entries per root. Program Files
searches go one level deep. The scanner skips nested junctions and symlinks.
Use a more specific games folder for deeper collections.

A card selects a game by index in the current library. The launcher
rechecks the files, verifies disc tracks, sets the emulator's working
directory and passes the game path as a separate argument. It ignores
legacy command lines. Several consoles share disc extensions, so keep
mixed disc collections in separate emulator folders for now.

## Performance and checks

A background scan builds a sorted library. Search uses precomputed lowercase
titles. The grid draws visible rows and requests their artwork through
bounded queues. A worker decodes thumbnails up to 320 × 440 pixels, and the
UI retains up to 128 sets of textures.

Run from `native` on Windows

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked large_scan -- --ignored --nocapture
cargo test --release --locked local_scan -- --ignored --nocapture
```

The last two checks are opt-in. `large_scan` measures discovery, sorting
and a title lookup over 10,000 empty cartridge files in a temporary directory.
It excludes file creation, Windows registry searches and artwork.
`local_scan` reads your Windows profile, counts available art and validates
launch commands without starting an emulator. Its timer covers discovery
through sorting. Neither test measures time to the first rendered frame.

## Roadmap

1. **Playable preview (here).** Verify the scan, grid and direct launch on
   real libraries. Keep the stable release available during the rewrite.
2. **Persistent library.** Store emulator overrides, roots, hidden games,
   favorites and corrections in a separate SQLite database. Add a
   reviewable import from 0.3.0. Test restart, moved folders, unplugged
   drives and rollback. Cache file identity and modification times so
   unchanged games can skip repeated header reads.
3. **Compatibility and artwork.** Port the remaining disc identification,
   compressed formats, save icons and allow-listed cover providers. Add
   selection for ambiguous matches and editing for missing art. Verify
   actual launches on representative emulators for each console family.
4. **Navigation and release.** Restore controller and keyboard navigation,
   measure cold launch, warm launch, scrolling and memory on large libraries,
   then test a separate Windows installer and an upgrade path from 0.3.0.
   Switch the release workflow only after migration and rollback tests pass.
