# Addedami

_Pronounced uh-DEAD-uh-me (/əˈdɛdəmi/)._

A customizable launcher for Windows games and the programs you use most. Add a
program or import a desktop shortcut, and Addedami picks up the program, its
launch options, and its icon for you.

## Features

- **Pages:** the library starts as two pages, each a tab at the top left:
  Games (emulator and Steam games) and Apps (everything else). Settings is
  the gear at the top right. In Settings, add, rename, reorder and remove
  pages, give each an icon, choose where games and programs go, or turn pages off for
  one Library. Add console page makes a page for one console, such as
  GameCube or Wii, that holds that console's emulator games, including ones
  added later; Addedami reads each disc to tell GameCube from Wii. Its tab
  shows the console's logo, with the page's name beside it if you rename
  it. Anything
  else added while a page is open goes on that page, except on a console
  page: there, other games and programs go where Settings sends them, and
  move to their own console's page once it's made. Move
  one with its ⋯ menu, or several with Select. Each page keeps its own grid
  or cover flow view, and the game it had selected and where it was
  scrolled while you're on another page. Addedami opens on the last page
  you had open.
- **Add** (in each page's toolbar, beside the count): on Games, choose an
  emulated game, a Steam game (its desktop shortcut) or a PC game (its
  `.exe` or shortcut); on Apps, pick programs and shortcuts, opening on your
  Desktop; other pages offer all of these. A shortcut's arguments and start
  folder carry over. Anything already in the library isn't added twice, and
  the result says how many were added and how many were already there.
- **Emulator games:** Add game, Emulated game offers a game file or a games
  folder for the emulator set up, with a choice when there are several. The
  first time, it asks for the console and where its emulator is installed.
  Emulators can also be set up in Settings, which shows each one's consoles
  and path and adds a whole games folder at once. Games launch straight into
  the game; Dolphin closes when the game stops. A GameCube or Wii game you've
  saved in Dolphin shows its own save icon, read from Dolphin's save data;
  until then it shows Dolphin's icon. A PS1 game saved on one of
  DuckStation's memory cards shows its save icon the same way. DS, PSP and
  PS3 games, 3DS games dumped decrypted, and Wii U games kept as folders,
  show the icon they carry; other games show their emulator's icon.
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
  add those as a games folder of the right emulator. CD-i isn't supported.

- **Drag and drop:** drop programs, shortcuts or games onto the window to add
  them.
- Launch from a grid of tiles. Each tile's ⋯ menu renames it, shows the
  program in File Explorer (for a Steam game, the folder Steam installed it
  in), moves it to another page, or removes it from the
  library after asking; the program itself stays installed. A double-click or
  a held Enter starts it once. If a program, game file or emulator has moved,
  the error offers to locate it, then starts it again.
- **Rearrange:** drag a tile to a new place, or press Alt and an arrow key
  (Up and Down move it a row).
  In cover flow, hold a small icon under the cases until it lifts, then drag
  it; hold it at either end of the strip to scroll further.
- **Select several:** click Select, or Ctrl+click and Shift+click tiles, then
  move them to another page or remove them all at once. Ctrl+A selects all;
  Esc stops selecting.
- **Cover flow:** switch the Library to a row of cases on a shallow arch.
  Rest the mouse on a case to bring it to the center, or use the arrow keys,
  the mouse wheel or a click; on a touch screen, swipe the cases or tap one.
  A strip of small icons under the cases shows
  the whole library: click one to jump to it, or drag the strip to scrub.
  A wider window shows more cases. The name, Play and ⋯ sit right under the
  center case: Enter, Play or a click on the center case launches; ⋯ renames,
  shows or removes it. Steam games show the cover art Steam already keeps on
  your PC, or the one you set with Set Custom Artwork in Steam;
  GameCube, Wii, DS, 3DS and PS3 games get theirs from GameTDB, downloaded
  once and kept, and so do Wii U games kept as folders or as WUD or WUX
  disc images (or libretro's, when GameTDB lacks it). PS1 and PS2 games
  get theirs by serial from the cover collections PCSX2 and DuckStation
  use, or from libretro's when those lack it. GBA, N64, PSP, Saturn,
  Dreamcast and Xbox games get theirs from libretro's thumbnails, found
  through libretro's game database, which is downloaded once per console;
  so do NES, SNES, Game Boy, Game Boy Color, Genesis, Atari and Jaguar
  games, found by their ROM's checksum. When a game's ID can't be read (a
  CHD or other compressed image, a Dreamcast `.cdi`) or finds nothing, its
  file name is looked up instead, so name files after their game:
  `Crash Bandicoot (USA).chd` or just `Crash Bandicoot.chd`. Xbox 360
  games get the box art Microsoft's marketplace shows. An emulator game's
  case takes the shape of its box.
  A program's case shows its icon at full size (the 256px one most programs
  carry), in a case colored from the icon.
  Change cover in any ⋯ menu sets your own image (PNG, JPEG or BMP) as the
  cover, for games and programs alike; Addedami keeps a copy, so the original
  can move. Use the original goes back.
- Pick an accent color in Settings; the whole interface re-tints to match.
- Settings can have Windows open Addedami when you sign in. It's off until
  you turn it on, and uninstalling turns it off.

Your library is saved to `%APPDATA%\Addedami\library.json`, your emulator
settings to `emulators.json` in the same folder, and the rest (accent, pages,
views and the open page) to `settings.json`.

Each time it opens, the installed app looks for a newer release on GitHub
and downloads it in the background. The new version starts the next time
Addedami opens, or right away with Restart now under Updates in Settings,
where Check for updates looks again.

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
license.
