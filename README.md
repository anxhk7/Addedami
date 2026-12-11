<p align="center">
  <img src="docs/readme/banner.png" alt="Addedami" width="640">
</p>

<p align="center">
  A launcher for your Windows games, emulators and everyday programs.<br>
  <sub>Pronounced uh-DEAD-uh-me (/əˈdɛdəmi/)</sub>
</p>

<p align="center">
  <a href="https://github.com/anxhk7/Addedami/releases/latest"><b>Download the latest release</b></a>
  &nbsp;·&nbsp;
  <a href="#consoles-and-emulators">Consoles and emulators</a>
  &nbsp;·&nbsp;
  <a href="#development">Development</a>
</p>

Development is moving to an [emulator-only Rust preview](native/README.md).
The download and instructions below are for Addedami 0.3.0.

![Cover flow of GameCube and Wii games on a shallow arch, with Super Mario Sunshine in the center and Play under it](docs/readme/coverflow.webp)

Add a program, a desktop shortcut or a game file, and Addedami fills in the
rest: the program to run, its launch options and start folder, its icon, and
for games, the emulator and the box art. After that, everything you use is one
click away.

## Highlights

- **One library for everything.** Games and programs sit side by side, on
  pages you name, order and give icons. A console page gathers one console's
  games under its logo.
- **Emulator games start straight into the game.** Tell Addedami where an
  emulator is, add a games folder, and every game in it is ready to play.
- **Box art finds itself.** Addedami reads each game's ID from its file and
  downloads the cover once. Steam games use the art Steam already keeps on
  your PC, Riot games the art the Riot Client shows, and Epic games the store
  art the Epic Games Launcher lists.
- **Cover flow or grid.** Browse cases on an arch with the mouse, keyboard or
  touch, or switch to a grid of tiles.
- **Your colors.** Pick an accent color and the whole window re-tints to
  match, in light or dark.
- **Updates itself.** New versions download in the background and start the
  next time you open Addedami.

## Get started

1. Download `Addedami-<version>.Setup.exe` from the
   [latest release](https://github.com/anxhk7/Addedami/releases/latest) and
   run it. Addedami runs on Windows 10 and 11.
2. Windows SmartScreen may warn you, because the installer isn't signed yet.
   Choose **More info**, then **Run anyway**.
3. Add something: use **Add** in a page's toolbar, or click the Addedami
   logo at the bottom and choose **Scan this PC**, or drag programs,
   shortcuts or game files onto the window. The logo opens Welcome, which
   also checks for updates and links to this page.

![The Apps page in the Leaf accent: a grid of tiles for Firefox, Visual Studio Code, Steam, OBS Studio and other programs](docs/readme/apps.webp)

## Consoles and emulators

Set an emulator up once, in Settings or the first time you add a game for it,
and Addedami launches its games directly. When you've set up more than one
emulator for a console, its games go to the first of them in the order below.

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

A disc image that several consoles use, like an `.iso`, goes to the console
the disc says it's for. A `.chd` can't be read that way, so add those as a
games folder from the right emulator's row in Settings. CD-i isn't supported.

A Dreamcast game dumped as a `.cue` with its `.bin` tracks plays as it is,
with nothing to convert or merge: add the `.cue`, and Flycast or Redream
opens it with its tracks. This goes for any console's `.cue`, so keep every
track file it lists in the same folder. If one is missing, Addedami says
something's wrong with the dump and names the file, instead of adding or
starting the game.

![Settings: accent colors and library pages on the left, the Dolphin, FCEUX and Snes9x emulators with their console logos on the right](docs/readme/settings.webp)

### Box art

Each cover is downloaded once and kept.

| Consoles                                                              | Covers from                                                                                                                                                                                   |
| --------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| GameCube, Wii, Wii U, DS, 3DS, PlayStation 3                          | [GameTDB](https://www.gametdb.com/), or libretro's for Wii U games GameTDB lacks                                                                                                              |
| PlayStation, PlayStation 2                                            | the cover sets DuckStation and PCSX2 use ([PS1](https://github.com/xlenore/psx-covers), [PS2](https://github.com/xlenore/ps2-covers)), or libretro's when those lack one                      |
| Everything else except Xbox 360                                       | [libretro's thumbnails](https://github.com/libretro-thumbnails), found through [libretro's game database](https://github.com/libretro/libretro-database) (cartridges by their ROM's checksum) |
| Xbox 360                                                              | the box art Microsoft's marketplace shows                                                                                                                                                     |
| Steam games                                                           | the art Steam keeps on your PC, including art you set with Set Custom Artwork                                                                                                                 |
| Riot games (VALORANT, League of Legends and others)                   | the card the Riot Client shows in its game library, fetched again each month as Riot changes it with the seasons                                                                              |
| Epic games                                                            | the store art listed in the Epic Games Launcher's catalog                                                                                                                                     |
| PC ports of console games (recompilations, decompilations, fan ports) | the original game's box from the sources above, from the console with the sharpest art                                                                                                        |

Wii U games are found when kept as folders or as WUD or WUX disc images.
When a game's ID can't be read (a CHD or other compressed image, a Dreamcast
`.cdi`) or finds nothing, its file name is looked up instead, so name files
after their game: `Crash Bandicoot (USA).chd` or just `Crash Bandicoot.chd`.
A case takes the shape of its art, so a Riot card makes a wide one.

A program on a games page that's named after a console game gets that
game's box, from any console Addedami supports. Ports whose names don't say
the game are known by their program or name: Unleashed Recompiled, Marathon
Recompiled, Shadow Recompiled, Sonic 3 A.I.R., Sonic P-06, Ship of
Harkinian, 2 Ship 2 Harkinian, Zelda 64: Recompiled and sm64coopdx. A game
released on several consoles shows the sharpest box; **Change cover** in
its ⋯ menu shows the box from another.

Small icons come from the games themselves. A GameCube or Wii game you've
saved in Dolphin shows its save icon, and so does a PlayStation game saved on
one of DuckStation's memory cards. DS, PSP and PS3 games, 3DS games dumped
decrypted, and Wii U games kept as folders show the icon they carry. Other
games show their emulator's icon.

## Using Addedami

### Pages

- The library starts with two pages, shown as tabs at the top left: Games
  (emulator, Steam, Epic and PC games) and Apps (everything else). Settings
  is the gear at the top right.
- Right-click a tab, or use the ⋯ beside the gear for the open page, to
  rename the page where it stands, give it an icon, move it left or right,
  or remove it. A console or store page is named by its logo, so it has no
  Rename.
  Removing asks first and says which pages its games and programs go to.
  The menu key, Shift+F10 and a controller's X open it too.
- Drag a tab to reorder the pages (on a touch screen, hold it first).
- In Settings, add pages, choose where games and programs go, or turn pages
  off for one library. The choice is for everything not moved by hand,
  including what's already there, and Settings says how many that is.
- **Add console page** makes a page for one console, such as GameCube or Wii.
  It holds that console's emulator games, including ones added later;
  Addedami reads each disc to tell GameCube from Wii. Its tab shows the
  console's logo.
- **Add Steam page** and **Add Epic page** make a page for one store's games,
  including ones added later, so they sit apart from other PC games. Its tab
  shows the store's logo.
- Anything added while a page is open goes on that page. On a console or
  store page, other games and programs go where Settings sends them instead,
  and move to their own page once it's made.
- Move an entry to another page with its ⋯ menu, or several at once with
  Select.
- Each page keeps its own grid or cover flow view, and the game it had
  selected and where it was scrolled while you're on another page. Addedami
  opens on the last page you had open.

### Adding

- **Get started** opens on the first start. It offers the programs you use
  most, ranked from Windows' own count of how long each was in use, then the
  rest of your Start menu and desktop shortcuts and Microsoft Store apps,
  your installed Steam, Epic and GOG games, and the emulators on your PC,
  even ones you only unzipped and ran.
  For Dolphin, DuckStation, PCSX2 and Cemu it also brings the games folders
  you've already given them; any emulator's row can take another folder. The
  top 12 programs, every Steam, Epic and GOG game and every emulator come
  ticked;
  with pages on, each program can go to Apps or Games. **Scan this PC**,
  on Welcome (the logo at the bottom of the window) and in Settings, opens it again, offering
  only what isn't in your library, and says on that page what was added. It
  all happens on your PC: nothing is sent anywhere. **Skip** (or Cancel) is
  there while it looks, and **Stop** while it adds: what's already added
  stays, and nothing more is.
- **Add** sits in each page's toolbar. On Games, choose an emulated game or a
  PC game (its `.exe` or shortcut, Steam and Epic shortcuts included). On
  Apps, pick programs and shortcuts, starting on your Desktop. A console
  page adds that console's games, and a store page that store's shortcuts,
  with no menu. With pages off, choose a program or an emulated game.
- **Emulated game** takes game files or whole games folders, several at
  once, for an emulator you've set up, with a choice when there are several.
  The first time, it asks for the console and where its emulator is
  installed.
- Setting an emulator up makes the console pages it's missing, opens one and
  asks for its games there, offering the folders the emulator already lists
  where Addedami can read them.
- On a console page, Add is only about that console: choose its game files
  or games folders, and the first time, its emulator. Another console's
  files picked by mistake (a Wii disc on the GameCube page) are left out,
  and Addedami says how many. A folder is taken whole: if it also holds
  another console of the same emulator, those games go to that console's
  page, made if there isn't one.
- Games folders are remembered. Addedami looks through them each time it
  starts and adds the games that are new. A game you remove from the library
  stays out; its folder's row counts it, and **Bring back** adds it again,
  as does adding its file yourself.
- In Settings, open an emulator's row to see its folders with how many games
  each holds; a console page's Add shows that console's. **Rescan all
  folders** looks again now and says what it found, and which folders it
  couldn't look through. **Remove** stops using a folder and asks whether to
  keep its games; nothing is deleted from your PC.
- A folder is looked through three folders down. Addedami says when it sees
  games further down; add the folder they're in as well.
- If a folder moves, choose **Locate** and select its new location to keep names, covers and pages.
- **Disconnect** on an emulator's row asks first and says how many games use
  it. They stay in the library, and its folders stay listed with **Set up
  again**, but they won't start or be looked through until it's set up.
- Drag programs, shortcuts or games onto the window to add them, up to 200
  at a time; a bigger drop says how many were left out.
- A shortcut's arguments and start folder carry over. A program added from
  its `.exe` takes the name Task Manager shows for it. Shortcuts that start
  one program with different arguments or start folders are kept apart, by
  Scan this PC too.
- Scan this PC leaves out Steam and Epic games whose folder is gone, such as
  one on a drive that isn't plugged in.
- Microsoft Store shortcuts open their app through Windows. GOG games use their installed executable and launch options.
- Anything already in the library isn't added twice, and the result says how
  many were added and how many were already there.

### Launching

- Click a tile. In cover flow, press Enter, click Play or click the center
  case. A double-click or a held Enter starts it once.
- Steam and Epic games start through their launcher, and Store apps through Windows. For these handoffs Addedami sends the
  request and Play says Requested.
- A program that closes with an error within a second shows the error
  instead of Started. One Addedami started that's still open isn't started
  twice by accident; the notice offers **Start another**.
- A program Windows won't start without administrator rights offers **Run
  as administrator**, which asks Windows for them; canceling that prompt
  says so.
- Emulator games start straight into the game, and Dolphin closes when the
  game stops.
- If a program, game file or emulator has moved, the error offers to locate
  it, then starts it again. A program located takes its new file's icon, and
  a file another entry already starts is offered as a merge.
- Each ⋯ menu renames the entry, shows it in File Explorer (for a Steam or
  Epic game, the folder its launcher installed it in), changes its cover,
  moves it to another page, or removes it from the library after asking. The
  program itself stays installed. Right-click an entry, or press Shift+F10
  or the menu key, to open the same menu.

### Arranging and selecting

- Drag a tile to a new place, or press Alt and an arrow key (Up and Down move
  it a row).
- In cover flow, drag a case to a new place, or hold a small icon under the
  cases until it lifts, then drag it. On a touch screen, hold a case first.
  Hold either one at the edge to scroll further.
- Sort a page A to Z, or by source: Steam games, Epic games, then other
  programs, then emulated games console by console (not on console or store
  pages). Each page keeps its own sort. Pick Your order to arrange
  it by hand again.
- Click Select, or Ctrl+click and Shift+click tiles, then move or remove them
  all at once. Ctrl+A selects all; Esc stops selecting.
- Search a page by name (Ctrl+F), or use the choices beside the count to see
  only favorites, one store, emulated games or programs. Star a game from its
  ⋯ menu to make it a favorite. Hide keeps it in the library but off the
  page; choose Hidden beside the count to find it again.

### Cover flow

- Click a case to bring it to the center, or use the mouse wheel, the arrow
  keys or a controller. On a touch screen, swipe the cases or tap one.
- The strip of small icons under the cases shows the whole page: click one to
  jump to it, or drag the strip to scrub. A wider window shows more cases.
- A program's case shows its icon at full size (most programs carry a 256px
  one), in a case colored from the icon.
- **Change cover** in any ⋯ menu sets your own image (PNG, JPEG or BMP) for a
  game or a program. Addedami keeps a copy, so the original can move. **Use
  the original** goes back.

### Settings

- **Accent color** re-tints the whole interface.
- **Theme** is light or dark, or the same as Windows (the default).
- **Startup** has Windows open Addedami when you sign in. It's off until you
  turn it on, and uninstalling turns it off.
- **Updates:** each time it opens, the installed app looks for a newer release
  on GitHub and downloads it in the background. The new version starts the
  next time Addedami opens, or right away with Restart now. Check for updates,
  here and on Welcome, looks again.

### Your data

Everything stays in `%APPDATA%\Addedami`: your library in `library.json`,
your emulators in `emulators.json`, your games folders in
`gamefolders.json`, the rest (accent, theme, pages, views and the open page) in
`settings.json`, and where the window was, size and all, in `window.json`.
The window opens there again, or at its usual place if that screen is gone.

Only one Addedami runs at a time: opening it again brings the open window
forward. A change shows once it's saved; one that can't be saved says so
and can be tried again. Each start keeps a copy of every file it read
(`library.last-good.json` and so on). A file that won't read is kept aside
as `.bad.json` and its copy used; in the library, only the entries that
won't read are left out, and Addedami says where the file was kept.

## Development

Requires Node.js 22 on Windows.

```sh
npm install
npm start           # run the app in development
npm test            # unit tests
npm run typecheck
npm run lint        # oxlint + oxfmt; `npm run lint:fix` to fix
npm run make        # build the Windows installer into out/
```

Built with Electron, Electron Forge, Vite, React, and TypeScript.

## License

[MIT](LICENSE). The Addedami name, logo and icon are not covered by the
license. Console and store logos are trademarks of their owners and appear
only to name the console or store they belong to; see
[console logos](src/assets/systems/SOURCES.md) and
[store logos](src/assets/stores/SOURCES.md).
