<p align="center">
  <img src="docs/readme/banner.png" alt="Addedami" width="640">
</p>

<p align="center">
  A Windows launcher for your games and emulators.<br>
  <sub>Pronounced uh-DEAD-uh-me (/əˈdɛdəmi/)</sub>
</p>

<p align="center">
  <a href="https://github.com/anxhk7/Addedami/releases"><b>Releases</b></a>
  &nbsp;·&nbsp;
  <a href="#consoles-and-emulators">Consoles and emulators</a>
  &nbsp;·&nbsp;
  <a href="native/README.md">Guide</a>
</p>

Addedami finds your emulators and their games, along with games from
Steam, Epic Games, GOG, Riot Games and the Microsoft Store. It shows
their box art and launches a game from its cover. Browse by console or
store, search with **Ctrl+F**, or use an XInput controller. The Windows
x64 app is written in Rust.

![Addedami showing a sample library as a grid of covers, with the console bar along the bottom](docs/readme/native-grid.png)

## Try it

1. Download the **x64 Setup** executable and its `.sha256` file from the
   [latest release](https://github.com/anxhk7/Addedami/releases).
   [Verify the checksum](native/README.md#install) and run setup. The
   installer is unsigned. Open **Addedami** from Start. It checks for
   updates when it starts and offers to restart into a new version.
2. Bring your own emulators and games. Addedami checks common install
   locations, emulator settings and nearby game folders. Open **Settings →
   Library** to add games and programs or resolve uncertain matches, and
   **Settings → Emulators** to add an emulator or its games folder.
3. Choose a console in the bottom bar or search by title. Click a cover, press
   **Enter** or press **A** to play. Verify the detected emulator path before
   trusting it. Right-click a cover to inspect the launch, choose artwork or
   edit the title.

**Coming from the preview or 0.3.0?** Uninstall **Addedami Native
Preview** first; its library carries over. A 0.3.0 library can be
imported. See [moving over](native/README.md#install) and
[import and recovery](native/README.md#bringing-over-a-030-library).

**Artwork** downloads automatically for visible games. Requests may
include a public game ID, serial or catalog title. File paths and game
contents stay local. You can [turn downloads off](native/README.md#covers-and-icons)
and use your own PNGs or JPEGs.

## Consoles and emulators

The native catalog includes 32 standalone emulator profiles and RetroArch
for 24 consoles.
These are recognized file types. Gameplay compatibility depends on
the game and emulator. For shared formats such as `.iso`, use **Review
matches** to resolve an uncertain match.

**Multi-disc games** share one card when their filenames have matching disc
numbers in sequence. You can also drop an existing `.m3u` playlist onto the
library. See [disc naming and playlist
examples](native/README.md#play-multi-disc-games).

**Compressed ROMs** appear as individual game cards when you
drop a ZIP or 7z onto the library or scan a games folder. See
[archive support and limits](native/README.md#play-compressed-roms).

**[Launch settings](native/README.md#set-launch-options-for-a-game)**
remember display and boot preferences on supported emulators and custom
arguments for each game and emulator or RetroArch core.

**RetroArch** support detects installed cores and uses compatible
system playlist defaults. Right-click a game and select **Manage →
Choose console & emulator** to save a specific core. See
[RetroArch setup and matching](native/README.md#use-retroarch-cores).

### Nintendo

|                                                                  | Console          | Emulators                                                                                                                                                    | Game files                                         |
| :--------------------------------------------------------------: | ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------- |
|   <img src="docs/readme/consoles/nes.png" alt="" width="100">    | NES              | [FCEUX](https://fceux.com/), [Nestopia UE](https://github.com/0ldsk00l/nestopia), [puNES](https://github.com/punesemu/puNES), [Mesen](https://www.mesen.ca/) | `.nes` `.fds` `.unf` `.unif`                       |
|   <img src="docs/readme/consoles/snes.png" alt="" width="100">   | Super Nintendo   | [Snes9x](https://www.snes9x.com/), [bsnes](https://github.com/bsnes-emu/bsnes), [Mesen](https://www.mesen.ca/)                                               | `.sfc` `.smc`                                      |
|   <img src="docs/readme/consoles/n64.png" alt="" width="100">    | Nintendo 64      | [Project64](https://www.pj64-emu.com/), [gopher64](https://github.com/gopher64/gopher64), [Rosalie's Mupen GUI](https://github.com/Rosalie241/RMG)           | `.z64` `.n64` `.v64`                               |
| <img src="docs/readme/consoles/gamecube.png" alt="" width="100"> | GameCube         | [Dolphin](https://dolphin-emu.org/)                                                                                                                          | `.iso` `.gcm` `.gcz` `.ciso` `.rvz` `.wia`         |
|   <img src="docs/readme/consoles/wii.png" alt="" width="100">    | Wii              | [Dolphin](https://dolphin-emu.org/)                                                                                                                          | `.iso` `.wbfs` `.gcz` `.ciso` `.rvz` `.wia` `.wad` |
|   <img src="docs/readme/consoles/wiiu.png" alt="" width="100">   | Wii U            | [Cemu](https://cemu.info/)                                                                                                                                   | `.wud` `.wux` `.wua` `.rpx`                        |
|    <img src="docs/readme/consoles/gb.png" alt="" width="100">    | Game Boy         | [mGBA](https://mgba.io/), [SameBoy](https://sameboy.github.io/), [VisualBoyAdvance-M](https://visualboyadvance-m.org/), [Mesen](https://www.mesen.ca/)       | `.gb`                                              |
|   <img src="docs/readme/consoles/gbc.png" alt="" width="100">    | Game Boy Color   | [mGBA](https://mgba.io/), [SameBoy](https://sameboy.github.io/), [VisualBoyAdvance-M](https://visualboyadvance-m.org/), [Mesen](https://www.mesen.ca/)       | `.gbc`                                             |
|   <img src="docs/readme/consoles/gba.png" alt="" width="100">    | Game Boy Advance | [mGBA](https://mgba.io/), [VisualBoyAdvance-M](https://visualboyadvance-m.org/)                                                                              | `.gba`                                             |
|   <img src="docs/readme/consoles/nds.png" alt="" width="100">    | Nintendo DS      | [melonDS](https://melonds.kuribo64.net/)                                                                                                                     | `.nds`                                             |
|   <img src="docs/readme/consoles/n3ds.png" alt="" width="100">   | Nintendo 3DS     | [Azahar](https://azahar-emu.org/)                                                                                                                            | `.3ds` `.cci` `.cxi` `.3dsx`                       |

### PlayStation

|                                                             | Console       | Emulators                                   | Game files                                |
| :---------------------------------------------------------: | ------------- | ------------------------------------------- | ----------------------------------------- |
| <img src="docs/readme/consoles/ps1.png" alt="" width="100"> | PlayStation   | [DuckStation](https://www.duckstation.org/) | `.cue` `.bin` `.img` `.iso` `.chd` `.pbp` |
| <img src="docs/readme/consoles/ps2.png" alt="" width="100"> | PlayStation 2 | [PCSX2](https://pcsx2.net/)                 | `.iso` `.chd` `.cso` `.cue`               |
| <img src="docs/readme/consoles/psp.png" alt="" width="100"> | PSP           | [PPSSPP](https://www.ppsspp.org/)           | `.iso` `.cso` `.pbp` `.chd`               |
| <img src="docs/readme/consoles/ps3.png" alt="" width="100"> | PlayStation 3 | [RPCS3](https://rpcs3.net/)                 | the game's `EBOOT.BIN`                    |

### Sega

|                                                                   | Console   | Emulators                                                                           | Game files                         |
| :---------------------------------------------------------------: | --------- | ----------------------------------------------------------------------------------- | ---------------------------------- |
|  <img src="docs/readme/consoles/genesis.png" alt="" width="100">  | Genesis   | [ares](https://ares-emu.net/)                                                       | `.md` `.gen` `.smd`                |
|  <img src="docs/readme/consoles/saturn.png" alt="" width="100">   | Saturn    | [Kronos](https://github.com/FCare/Kronos), [Ymir](https://github.com/ymir-emu/Ymir) | `.cue` `.chd` `.iso` `.ccd` `.mds` |
| <img src="docs/readme/consoles/dreamcast.png" alt="" width="100"> | Dreamcast | [Flycast](https://github.com/flyinghead/flycast), [Redream](https://redream.io/)    | `.gdi` `.cdi` `.chd` `.cue`        |

### Xbox

|                                                                 | Console  | Emulators                                                                                | Game files     |
| :-------------------------------------------------------------: | -------- | ---------------------------------------------------------------------------------------- | -------------- |
|  <img src="docs/readme/consoles/xbox.png" alt="" width="100">   | Xbox     | [xemu](https://xemu.app/)                                                                | `.iso` `.xiso` |
| <img src="docs/readme/consoles/xbox360.png" alt="" width="100"> | Xbox 360 | [Xenia](https://xenia.jp/), [Xenia Canary](https://github.com/xenia-canary/xenia-canary) | `.iso` `.zar`  |

### Atari

|                                                                   | Console      | Emulators                                          | Game files    |
| :---------------------------------------------------------------: | ------------ | -------------------------------------------------- | ------------- |
| <img src="docs/readme/consoles/atari2600.png" alt="" width="100"> | Atari 2600   | [Stella](https://stella-emu.github.io/)            | `.a26`        |
| <img src="docs/readme/consoles/atari5200.png" alt="" width="100"> | Atari 5200   | [Altirra](https://www.virtualdub.org/altirra.html) | `.a52`        |
| <img src="docs/readme/consoles/atari7800.png" alt="" width="100"> | Atari 7800   | [A7800](https://github.com/7800-devtools/a7800)    | `.a78`        |
|  <img src="docs/readme/consoles/jaguar.png" alt="" width="100">   | Atari Jaguar | [BigPEmu](https://www.richwhitehouse.com/jaguar/)  | `.j64` `.jag` |

## Development

Use Windows x64, stable Rust (MSVC), the Visual Studio C++ build tools
and a Windows SDK. From the repository root, run

```powershell
cargo run --manifest-path native/Cargo.toml --release --locked
```

See the [guide](native/README.md) for tests, performance checks,
installer builds and the [roadmap](native/README.md#roadmap).

## License

[MIT](LICENSE). The Addedami name, logo and icon are excluded from the
license. Game artwork and [console logos](src/assets/systems/SOURCES.md)
belong to their respective owners.
