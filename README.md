# Addedami

_Pronounced uh-DEAD-uh-me._

A customizable launcher for Windows games and the programs you use most. Add a
program or import a desktop shortcut, and Addedami picks up the program, its
launch options, and its icon for you.

## Features

- **+ button** (in the Library header): opens on your Desktop. Pick one or many `.exe` files or
  shortcuts; a shortcut's arguments and start folder carry over. Steam game
  shortcuts work too, and launch through Steam.
- **Emulator games:** set up Dolphin in Settings, then add a whole games
  folder at once, or single GameCube and Wii games (`.iso`, `.wbfs`, `.rvz` and
  more) like programs. They launch straight into the game, and Dolphin closes
  when the game stops. A game you've saved in Dolphin shows its own save icon,
  read from Dolphin's save data; until then it shows Dolphin's icon.
- **Drag and drop:** drop programs, shortcuts or games onto the window to add
  them.
- Launch from a grid of tiles. Each tile's ⋯ menu renames it, shows the
  program in File Explorer, or removes it from the library after asking; the
  program itself stays installed.
- **Rearrange:** drag a tile to a new place, or press Alt+Left and Alt+Right.
  In cover flow, hold a small icon under the cases until it lifts, then drag
  it.
- **Select several:** click Select, or Ctrl+click and Shift+click tiles, then
  remove them all at once. Ctrl+A selects all; Esc stops selecting.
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
