# Addedami

_Pronounced uh-DEAD-uh-me (/əˈdɛdəmi/)._

A customizable launcher for Windows games and the programs you use most. Add a
program or import a desktop shortcut, and Addedami picks up the program, its
launch options, and its icon for you.

## Features

- **Pages:** the library starts as two pages, each a blade of its own:
  Games (emulator and Steam games) and Apps (everything else). In Settings,
  add, rename and remove pages, give each an icon, choose where games and
  programs go, or turn pages off for one Library. Anything added while a
  page is open goes on that page; move one with its ⋯ menu, or several with
  Select. Each page keeps its own grid or cover flow view.
- **+ button** (in each page's header): opens on your Desktop. Pick one or many `.exe` files or
  shortcuts; a shortcut's arguments and start folder carry over. Steam game
  shortcuts work too, and launch through Steam.
- **Emulator games:** set up an emulator in Settings, then add a whole games
  folder at once, or single games like programs. They launch straight into
  the game; Dolphin closes when the game stops. A GameCube or Wii game you've
  saved in Dolphin shows its own save icon, read from Dolphin's save data;
  until then it shows Dolphin's icon.
  - GameCube and Wii: Dolphin
  - NES: FCEUX, Nestopia UE, puNES, Mesen
  - Super Nintendo: Snes9x, bsnes, Mesen
  - Nintendo 64: Project64, gopher64, Rosalie's Mupen GUI
  - Game Boy and Game Boy Color: mGBA, SameBoy, VisualBoyAdvance-M, Mesen
  - Game Boy Advance: mGBA, VisualBoyAdvance-M
  - Nintendo DS: melonDS; Nintendo 3DS: Azahar
  - Genesis: ares; Atari 2600: Stella; Atari 5200: Altirra; Atari 7800:
    A7800; Atari Jaguar: BigPEmu
  - Wii U: Cemu
  - PlayStation: DuckStation; PlayStation 2: PCSX2; PSP: PPSSPP;
    PlayStation 3: RPCS3 (add the game's `EBOOT.BIN`)
  - Saturn: Kronos, Ymir; Dreamcast: Flycast, Redream
  - Xbox: xemu; Xbox 360: Xenia, Xenia Canary

  When several emulators play a system, a game goes to the first one set up
  in that order. A disc image that several consoles use, like an `.iso`, goes
  to the console the disc says it's for. A `.chd` can't be read that way, so
  add those with Add games folder on the right emulator. CD-i isn't supported.

- **Drag and drop:** drop programs, shortcuts or games onto the window to add
  them.
- Launch from a grid of tiles. Each tile's ⋯ menu renames it, shows the
  program in File Explorer, moves it to another page, or removes it from the
  library after asking; the program itself stays installed.
- **Rearrange:** drag a tile to a new place, or press Alt+Left and Alt+Right.
  In cover flow, hold a small icon under the cases until it lifts, then drag
  it.
- **Select several:** click Select, or Ctrl+click and Shift+click tiles, then
  move them to another page or remove them all at once. Ctrl+A selects all;
  Esc stops selecting.
- **Cover flow:** switch the Library to a row of cases on a shallow arch.
  Rest the mouse on a case to bring it to the center, or use the arrow keys,
  the mouse wheel or a click. A strip of small icons under the cases shows
  the whole library: click one to jump to it, or drag the strip to scrub.
  A wider window shows more cases. Enter or a
  click on the center case launches; the ⋯ under its name renames, shows or
  removes it. Steam games show the cover art Steam already keeps on your PC;
  GameCube and Wii games get theirs from GameTDB, downloaded once and kept.
- Pick an accent color in Settings; the whole interface re-tints to match.

Your library is saved to `%APPDATA%\Addedami\library.json`, and your emulator
settings to `emulators.json` in the same folder.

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
