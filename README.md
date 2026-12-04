# Addedami

_Pronounced uh-DEAD-uh-me._

A customizable launcher for Windows games and the programs you use most. Add a
program or import a desktop shortcut, and Addedami picks up the program, its
launch options, and its icon for you.

## Features

- **+ button:** pick any `.exe` or `.lnk`.
- **From Desktop:** opens on your Desktop. Select one or many shortcuts; their
  arguments and start folders carry over.
- **Drag and drop:** drop programs or shortcuts onto the window to add them.
- Launch from a grid of tiles. Remove a tile without touching the program.
- Pick an accent color in Settings; the whole interface re-tints to match.

Your library is saved to `%APPDATA%\Addedami\library.json`.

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
