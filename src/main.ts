import {
  app,
  BrowserWindow,
  dialog,
  ipcMain,
  nativeImage,
  net,
  protocol,
  session,
  shell,
  type IpcMainInvokeEvent,
  type OpenDialogOptions,
} from 'electron';
import { execFile, spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import started from 'electron-squirrel-startup';
import {
  cleanName,
  newEntry,
  newSteamEntry,
  parseLibrary,
  type AddResult,
  type Entry,
} from './library.ts';
import { findSteamCover, steamPathFromReg } from './steam.ts';

// Squirrel runs the app with install/uninstall flags to manage shortcuts.
if (started) {
  app.quit();
}

// Cover art reaches the page as cover://<entry id>, so the page never names a
// file; main looks the art up for that entry.
protocol.registerSchemesAsPrivileged([
  { scheme: 'cover', privileges: { standard: true, secure: true } },
]);

let library: Entry[] = [];
const libraryFile = () => path.join(app.getPath('userData'), 'library.json');

async function loadLibrary() {
  let text: string;
  try {
    text = await fs.readFile(libraryFile(), 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return;
    throw error;
  }
  try {
    library = parseLibrary(text);
  } catch {
    // Move the unreadable file aside instead of overwriting it on next save.
    const backup = libraryFile().replace(/\.json$/, `.${Date.now()}.bad.json`);
    await fs.rename(libraryFile(), backup);
    dialog.showErrorBox(
      'Addedami',
      `Your library file couldn't be read, so Addedami started a new one. The old file was kept at:\n${backup}`,
    );
  }
}

let saving = Promise.resolve();
function saveLibrary() {
  const json = JSON.stringify(library, null, 2);
  const file = libraryFile();
  // Queue writes so two saves never race on the temp file.
  saving = saving
    .catch(() => {})
    .then(async () => {
      await fs.writeFile(`${file}.tmp`, json);
      await fs.rename(`${file}.tmp`, file);
    });
  return saving;
}

async function addFromPaths(paths: string[]): Promise<AddResult> {
  const errors: string[] = [];
  const before = library.length;
  for (const source of paths) {
    try {
      if (source.toLowerCase().endsWith('.url')) {
        library.push(await steamFromPath(source));
        continue;
      }
      const shortcut = source.toLowerCase().endsWith('.lnk')
        ? shell.readShortcutLink(source)
        : undefined;
      const entry = newEntry(randomUUID(), source, shortcut);
      const stat = await fs.stat(entry.target).catch(() => null);
      if (!stat?.isFile()) throw new Error('the program file is missing.');
      const icon = await app.getFileIcon(entry.target, { size: 'large' });
      library.push({ ...entry, icon: icon.isEmpty() ? '' : icon.toDataURL() });
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      errors.push(`Couldn't add ${path.basename(source)}: ${reason}`);
    }
  }
  await saveLibrary();
  return { library, added: library.length - before, errors };
}

async function steamFromPath(source: string): Promise<Entry> {
  // A real shortcut is a few hundred bytes; don't read a huge file renamed.
  const stat = await fs.stat(source);
  if (stat.size > 64 * 1024) throw new Error("it isn't a shortcut.");
  const { entry, iconFile } = newSteamEntry(
    randomUUID(),
    source,
    await fs.readFile(source, 'utf8'),
  );
  // Steam's .ico holds sizes up to 256px; a data URL that big bloats the file.
  const image = iconFile
    ? nativeImage.createFromPath(iconFile)
    : nativeImage.createEmpty();
  const icon = image.getSize().width > 96 ? image.resize({ width: 96 }) : image;
  return { ...entry, icon: icon.isEmpty() ? '' : icon.toDataURL() };
}

async function pickAndAdd(
  event: IpcMainInvokeEvent,
  options: OpenDialogOptions,
): Promise<AddResult> {
  const window = BrowserWindow.fromWebContents(event.sender);
  const result = window
    ? await dialog.showOpenDialog(window, options)
    : await dialog.showOpenDialog(options);
  if (result.canceled) return { library, added: 0, errors: [] };
  return addFromPaths(result.filePaths);
}

function launch(id: unknown): Promise<string | null> {
  const entry = library.find((item) => item.id === id);
  if (!entry) {
    return Promise.resolve('That program is no longer in your library.');
  }
  if (entry.steamAppId) {
    // The ID was checked to be digits when the library was read.
    return shell.openExternal(`steam://rungameid/${entry.steamAppId}`).then(
      () => null,
      () => `Couldn't start ${entry.name}: Steam didn't open. Is it installed?`,
    );
  }
  return new Promise((resolve) => {
    // No shell: args go to the program as-is, exactly as the shortcut had them.
    const child = spawn(entry.target, entry.args ? [entry.args] : [], {
      argv0: `"${entry.target}"`,
      cwd: entry.cwd,
      detached: true,
      stdio: 'ignore',
      windowsVerbatimArguments: true,
    });
    child.once('spawn', () => {
      child.unref();
      resolve(null);
    });
    child.once('error', (error: NodeJS.ErrnoException) =>
      resolve(`Couldn't start ${entry.name}: ${launchProblem(error)}`),
    );
  });
}

function launchProblem(error: NodeJS.ErrnoException): string {
  if (error.code === 'ENOENT') {
    return 'its program file is missing. It may have been moved or uninstalled; remove it and add it again.';
  }
  if (error.code === 'EACCES' || error.code === 'EPERM') {
    return 'Windows denied permission.';
  }
  return error.message;
}

/** Steam's install folder, or null if Steam isn't installed. Read once. */
const steamPath = new Promise<string | null>((resolve) => {
  const reg = path.join(
    process.env.SystemRoot ?? 'C:\\Windows',
    'System32',
    'reg.exe',
  );
  execFile(
    reg,
    ['query', 'HKCU\\Software\\Valve\\Steam', '/v', 'SteamPath'],
    { windowsHide: true },
    (_error, stdout) => resolve(steamPathFromReg(stdout ?? '')),
  );
});

async function serveCover(request: Request): Promise<Response> {
  const id = new URL(request.url).hostname;
  const entry = library.find((item) => item.id === id);
  const steam = await steamPath;
  const file =
    entry?.steamAppId && steam
      ? await findSteamCover(steam, entry.steamAppId)
      : null;
  return file
    ? net.fetch(pathToFileURL(file).toString())
    : new Response(null, { status: 404 });
}

function registerIpc() {
  ipcMain.handle('library:list', () => library);
  ipcMain.handle('library:add-programs', (event) =>
    pickAndAdd(event, {
      title: 'Add Program',
      defaultPath: app.getPath('desktop'),
      properties: ['openFile', 'multiSelections'],
      filters: [
        { name: 'Programs and shortcuts', extensions: ['exe', 'lnk', 'url'] },
      ],
    }),
  );
  // Paths here come only from the preload's drop handler (real OS drops).
  ipcMain.handle('library:add-dropped', (_event, paths: unknown) => {
    const valid =
      Array.isArray(paths) &&
      paths.every((p) => typeof p === 'string' && path.win32.isAbsolute(p));
    if (!valid)
      return { library, added: 0, errors: ["That drop couldn't be read."] };
    return addFromPaths(paths.slice(0, 200));
  });
  ipcMain.handle('library:remove', async (_event, id: unknown) => {
    library = library.filter((item) => item.id !== id);
    await saveLibrary();
    return library;
  });
  ipcMain.handle('library:launch', (_event, id: unknown) => launch(id));
  ipcMain.handle(
    'library:rename',
    async (_event, id: unknown, name: unknown) => {
      const clean = cleanName(name);
      if (!clean) return library;
      library = library.map((item) =>
        item.id === id ? { ...item, name: clean } : item,
      );
      await saveLibrary();
      return library;
    },
  );
  ipcMain.handle('library:show', async (_event, id: unknown) => {
    const entry = library.find((item) => item.id === id);
    if (!entry) return 'That program is no longer in your library.';
    if (entry.steamAppId)
      return `${entry.name} is a Steam game; Steam knows its folder.`;
    try {
      await fs.access(entry.target);
    } catch {
      return `Couldn't find ${entry.name}'s program file. It may have been moved or uninstalled.`;
    }
    shell.showItemInFolder(entry.target);
    return null;
  });
}

const createWindow = () => {
  const mainWindow = new BrowserWindow({
    width: 1100,
    height: 720,
    minWidth: 760,
    minHeight: 520,
    backgroundColor: '#d4e1f2',
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
    },
  });

  // The app is one page. Never open other windows or navigate away from it.
  mainWindow.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  mainWindow.webContents.on('will-navigate', (event) => event.preventDefault());

  if (MAIN_WINDOW_VITE_DEV_SERVER_URL) {
    mainWindow.loadURL(MAIN_WINDOW_VITE_DEV_SERVER_URL);
  } else {
    mainWindow.loadFile(
      path.join(__dirname, `../renderer/${MAIN_WINDOW_VITE_NAME}/index.html`),
    );
  }

  if (!app.isPackaged) {
    mainWindow.webContents.openDevTools();
  }
};

app
  .whenReady()
  .then(async () => {
    session.defaultSession.setPermissionRequestHandler((_wc, _perm, done) =>
      done(false),
    );
    await loadLibrary();
    registerIpc();
    protocol.handle('cover', serveCover);
    createWindow();
  })
  .catch((error: unknown) => {
    // Quit rather than run with an empty library that would overwrite the file.
    dialog.showErrorBox('Addedami could not start', String(error));
    app.quit();
  });

app.on('window-all-closed', () => app.quit());
