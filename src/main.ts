import {
  app,
  autoUpdater,
  BrowserWindow,
  dialog,
  ipcMain,
  Menu,
  nativeImage,
  nativeTheme,
  net,
  protocol,
  screen,
  session,
  shell,
  type IpcMainInvokeEvent,
  type MessageBoxOptions,
  type NativeImage,
  type OpenDialogOptions,
} from 'electron';
import { execFile, spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import fs from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import started from 'electron-squirrel-startup';
import {
  coverLookup,
  coverUrls,
  dolphinConsole,
  dsGameCode,
  type CoverPlatform,
  isCoverPlatform,
  n3dsGameCode,
  readGameId,
  readHead,
  sfoString,
  wiiuGameId,
  wiiuProductCode,
} from './gametdb.ts';
import {
  cleanName,
  isInLibrary,
  moveEntry,
  newEntry,
  newGameEntry,
  startFolder,
  newEpicEntry,
  newSteamEntry,
  PAGE_ID,
  parseLibrary,
  type AddResult,
  type Entry,
  type LaunchProblem,
  type LaunchResult,
} from './library.ts';
import {
  BLOCK,
  cardEntries,
  ENTRY,
  gcSaveIcon,
  saveGameId,
  saveSpan,
  wiiSaveIcon,
  wiiTitleFolder,
  type Icon,
} from './saveicons.ts';
import {
  RIOT_CONFIG,
  riotCardUrl,
  riotInstall,
  riotProductOf,
  riotThemeManifest,
} from './riot.ts';
import {
  epicAppOf,
  epicBoxArt,
  epicCatalog,
  epicGameOf,
  epicInstall,
  epicInstallOf,
  epicItemOf,
  epicLaunchUrl,
  epicShortcutApp,
  type EpicInstall,
} from './epic.ts';
import {
  parseSettings,
  themeOf,
  withSetting,
  type Settings,
} from './settings.ts';
import type { UpdateState } from './preload.ts';
import {
  findSteamCover,
  findSteamGameFolder,
  installedSteamGames,
  steamLibraries,
  steamPathFromReg,
} from './steam.ts';
import {
  cemuGameFolders,
  dolphinGameFolders,
  gameListFolders,
  iniValue,
  regValue,
  type GameFolder,
} from './emulator-config.ts';
import {
  byUse,
  iconExe,
  isOffered,
  regExportStrings,
  regExportValues,
  userAssistUses,
  type FoundEmulator,
  type FoundFolder,
  type FoundProgram,
  type Use,
} from './discover.ts';
import { gogGames, isAppId, startApps, type GogGame } from './winapps.ts';
import { bodyUpTo, limiter } from './limit.ts';
import { parsePlacement, placeWindow, type Placement } from './placement.ts';
import { pageKind, pageOf, parsePages } from './pages.ts';
import { datSerials, portCoverKeys, portLookup } from './ports.ts';
import {
  chooseEmulators,
  consolesFor,
  EMULATORS,
  emulatorOfExe,
  emulatorsFor,
  findGames,
  gameExtensions,
  isEmulatorKind,
  isSystemId,
  launchArgs,
  otherConsoleNotes,
  parseEmulatorPaths,
  plays,
  SCAN_DEPTH,
  SYSTEMS,
  systemsOf,
  type EmulatorInfo,
  type EmulatorKind,
  type EmulatorPaths,
  type ScanStop,
  type SystemId,
} from './emulators.ts';
import {
  answering,
  folderCounts,
  folderOf,
  isRemoved,
  movedGames,
  parseGameFolders,
  reaches,
  sameFolder,
  withFolder,
  withRemoved,
  type FolderInfo,
  type RememberedFolder,
} from './folders.ts';
import {
  cueDataFile,
  cueProblem,
  discSystem,
  gdiDataFile,
  isoFile,
  playStationSerial,
  type Read,
  segaSerial,
  xboxTitleId,
} from './discs.ts';
import {
  dsIcon,
  n3dsIcon,
  MAX_ICON_BYTES,
  pbpIcon,
  pbpParams,
  ps1CardIcon,
  tgaImage,
} from './gameicons.ts';
import {
  datIndex,
  datUrl,
  gbaGameCode,
  isCartridge,
  isLibretroSystem,
  wiiuIds,
  isNameKey,
  type LibretroSystem,
  linkedThumbnail,
  n64GameCode,
  nameKey,
  namesToTry,
  pspSerial,
  romCrc,
  serialForms,
  thumbnailUrl,
  xboxSerial,
} from './libretro.ts';
import { catalogEdits } from './catalog.ts';
import { decodeText } from './text.ts';
import { mainColor } from './color.ts';
import { largestIcon, programDescription } from './peicon.ts';

// Squirrel keeps each version in its own folder and starts the newest
// through Update.exe, so that's what Windows runs at sign-in. Electron
// quotes the arguments itself; quoting the name too makes Update.exe fail.
const loginItem = {
  path: path.resolve(path.dirname(process.execPath), '..', 'Update.exe'),
  args: ['--processStart', path.basename(process.execPath)],
};

// Squirrel runs the app with install/uninstall flags to manage shortcuts.
if (started) {
  if (process.argv.includes('--squirrel-uninstall')) {
    app.setLoginItemSettings({ ...loginItem, openAtLogin: false });
  }
  app.quit();
}

// Cover art reaches the page as cover://<entry id>, and a game's save icon as
// cover://<entry id>/icon, so the page never names a file; main looks the art
// up for that entry.
protocol.registerSchemesAsPrivileged([
  { scheme: 'cover', privileges: { standard: true, secure: true } },
]);

// Two processes would each hold their own copy of the library and save it
// over the other's, so a second start only brings the first one forward.
if (!started && !app.requestSingleInstanceLock()) app.exit();

app.on('second-instance', () => {
  const window = BrowserWindow.getAllWindows()[0];
  if (!window) return;
  if (window.isMinimized()) window.restore();
  window.show();
  window.focus();
});

const profileFile = (name: string) => path.join(app.getPath('userData'), name);

/**
 * Writes JSON through a temp file of its own, so a failed write leaves the
 * old file whole and two writes never share a temp file.
 */
async function writeJson(file: string, value: unknown) {
  const temp = `${file}.${randomUUID()}.tmp`;
  try {
    await fs.writeFile(temp, JSON.stringify(value, null, 2));
    await fs.rename(temp, file);
  } catch (error) {
    await fs.rm(temp, { force: true }).catch(() => {});
    throw error;
  }
}

/**
 * Changes a value kept in a profile file, one change at a time: each is made
 * from the value as it is then, written, and kept only once it's on disk, so
 * nothing is served that the file doesn't hold. Resolves to the value after
 * the change; rejects, changing nothing, if it couldn't be written.
 */
function changer<T>(file: () => string, get: () => T, set: (value: T) => void) {
  let queue: Promise<unknown> = Promise.resolve();
  return (change: (now: T) => T): Promise<T> => {
    const run = queue.then(async () => {
      const next = change(get());
      if (next !== get()) {
        await writeJson(file(), next);
        set(next);
      }
      return get();
    });
    queue = run.catch(() => {});
    return run;
  };
}

/** What was wrong with the profile's files at start, told once it's open. */
const loadProblems: string[] = [];

/**
 * Reads a profile file: null if there's none yet. One that can't be read
 * throws, so the app stops rather than save over it. One that won't parse
 * is moved aside, and the copy kept at the last start that read it is used
 * instead, if there is one.
 */
async function readProfile<T>(
  name: string,
  parse: (text: string) => T,
  what: string,
  intact: (value: T) => boolean = () => true,
): Promise<T | null> {
  const file = profileFile(name);
  const copy = file.replace(/\.json$/, '.last-good.json');
  const text = await readIfThere(file);
  if (text === null) {
    const backup = await readIfThere(copy);
    if (backup === null) return null;
    const value = parse(backup);
    await writeJson(file, JSON.parse(backup));
    loadProblems.push(what + ' was missing. The saved backup was restored.');
    return value;
  }
  try {
    const value = parse(text);
    if (intact(value)) await writeJson(copy, JSON.parse(text)).catch(() => {});
    return value;
  } catch {
    const aside = await setAside(file);
    const kept = await readIfThere(copy).catch(() => null);
    let value: T | null = null;
    try {
      value = kept === null ? null : parse(kept);
    } catch {
      // The copy is damaged too: start over.
    }
    if (value !== null) await fs.copyFile(copy, file);
    loadProblems.push(
      `${what} couldn't be read, so ${value === null ? 'it starts over' : 'the copy from an earlier start is used'}. The damaged file was kept at ${aside}`,
    );
    return value;
  }
}

async function readIfThere(file: string): Promise<string | null> {
  try {
    return await fs.readFile(file, 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null;
    throw error;
  }
}

/** Moves a damaged file out of the way, keeping it; resolves to its new path. */
async function setAside(file: string) {
  const aside = file.replace(/\.json$/, `.${Date.now()}.bad.json`);
  await fs.rename(file, aside);
  return aside;
}

let library: Entry[] = [];
const libraryFile = () => profileFile('library.json');

async function loadLibrary() {
  const read = await readProfile(
    'library.json',
    parseLibrary,
    'Your library',
    (value) => value.invalid.length === 0,
  );
  if (!read) return;
  library = read.entries;
  if (read.invalid.length === 0) return;
  // The rest still opens; the rows that don't read are kept in a file of
  // their own, as the whole file was.
  const aside = libraryFile().replace(/\.json$/, `.${Date.now()}.bad.json`);
  await fs.copyFile(libraryFile(), aside);
  await writeJson(libraryFile(), library);
  const items = read.invalid.length === 1 ? 'item' : 'items';
  loadProblems.push(
    `${read.invalid.length} ${items} in your library couldn't be read and ${read.invalid.length === 1 ? 'was' : 'were'} left out. The file as it was is kept at ${aside}`,
  );
}

let emulatorPaths: EmulatorPaths = {};
const emulatorsFile = () => profileFile('emulators.json');

async function loadEmulators() {
  emulatorPaths =
    (await readProfile(
      'emulators.json',
      (text) => {
        const d = JSON.parse(text);
        if (!d || typeof d !== 'object' || Array.isArray(d))
          throw Error('Invalid emulators file');
        return parseEmulatorPaths(text);
      },
      'Your emulators',
    )) ?? {};
}

const changeEmulators = changer(
  emulatorsFile,
  () => emulatorPaths,
  (value) => (emulatorPaths = value),
);

let gameFolders: RememberedFolder[] = [];
const foldersFile = () => profileFile('gamefolders.json');

async function loadFolders() {
  gameFolders =
    (await readProfile(
      'gamefolders.json',
      (text) => {
        if (!Array.isArray(JSON.parse(text)))
          throw Error('Invalid games folder file');
        return parseGameFolders(text);
      },
      'Your games folders',
    )) ?? [];
}

const catalogJournal = () => profileFile('catalog-pending.json');
const finishCatalog = () => fs.rm(catalogJournal(), { force: true });
const changeCatalog = catalogEdits(
  () => ({ library, folders: gameFolders }),
  (next) => {
    library = next.library;
    gameFolders = next.folders;
  },
  (next) => writeJson(libraryFile(), next),
  (next) => writeJson(foldersFile(), next),
  (before) => writeJson(catalogJournal(), before),
  finishCatalog,
);
const changeLibrary = async (change: (now: Entry[]) => Entry[]) =>
  (await changeCatalog((now) => ({ ...now, library: change(now.library) })))
    .library;
const changeFolders = async (
  change: (now: RememberedFolder[]) => RememberedFolder[],
) =>
  (await changeCatalog((now) => ({ ...now, folders: change(now.folders) })))
    .folders;

async function recoverCatalog() {
  const text = await readIfThere(catalogJournal());
  if (text === null) return;
  const before = JSON.parse(text);
  if (!Array.isArray(before?.library) || !Array.isArray(before?.folders)) {
    throw new Error(
      'The interrupted library save could not be recovered. Your profile has been preserved.',
    );
  }
  for (const [file, value] of [
    [libraryFile(), before.library],
    [foldersFile(), before.folders],
  ] as const) {
    if ((await readIfThere(file)) !== JSON.stringify(value, null, 2))
      await writeJson(file, value);
  }
  await finishCatalog();
}

// Null until settings.json exists; the page then brings over what it kept in
// localStorage, where settings lived before.
let settings: Settings | null = null;
const settingsFile = () => profileFile('settings.json');

async function loadSettings() {
  settings = await readProfile('settings.json', parseSettings, 'Your settings');
  applyTheme();
}

// The page's prefers-color-scheme and the title bar both follow this.
const applyTheme = () => {
  nativeTheme.themeSource = themeOf(settings);
};

const changeSettings = changer(
  settingsFile,
  () => settings,
  (value) => (settings = value),
);

/**
 * What Settings shows: every known emulator and where it is, if set up. The
 * ones set up come first, so they don't get lost in the list.
 */
function emulatorList(): EmulatorInfo[] {
  return Object.entries(EMULATORS).map(([kind, emulator]) => ({
    kind: kind as EmulatorKind,
    name: emulator.name,
    systems: emulator.systems.map((id) => ({ id, name: SYSTEMS[id].name })),
    path: emulatorPaths[kind as EmulatorKind] ?? null,
  }));
}

/**
 * The console a game file is for, read from the disc, or null if it can't be
 * told. A .cue or .gdi is followed to its data track; a PS3 game is its
 * EBOOT.BIN.
 */
async function detectSystem(file: string): Promise<SystemId | null> {
  if (/^eboot\.bin$/i.test(path.basename(file))) return 'ps3';
  const image = await discImage(file);
  return image ? readFrom(image, discSystem) : null;
}

/**
 * The file a disc's data is in: a .cue sheet's first track, a Dreamcast
 * .gdi's track 3, else the file itself. Null if a sheet can't be read.
 */
async function discImage(file: string): Promise<string | null> {
  const sheet = path.extname(file).toLowerCase();
  if (sheet !== '.cue' && sheet !== '.gdi') return file;
  const stat = await fs.stat(file).catch(() => null);
  // A sheet is text a few lines long; don't read a big file renamed.
  if (!stat || stat.size > 64 * 1024) return null;
  const text = decodeText(await fs.readFile(file));
  const track = sheet === '.cue' ? cueDataFile(text) : gdiDataFile(text);
  return track && path.join(path.dirname(file), track);
}

/**
 * What's wrong with a .cue game's dump, as a reason, or null. Other game
 * files have no sheet to check, and a missing sheet is reported as missing.
 */
async function dumpProblem(file: string): Promise<string | null> {
  if (path.extname(file).toLowerCase() !== '.cue') return null;
  const stat = await fs.stat(file).catch(() => null);
  if (!stat?.isFile()) return null;
  // A sheet is text a few lines long; a big file renamed lists no tracks.
  const text =
    stat.size <= 64 * 1024 ? decodeText(await fs.readFile(file)) : '';
  const items = await fs
    .readdir(path.dirname(file), { withFileTypes: true })
    .catch(() => []);
  const beside = new Set(
    items
      .filter((item) => item.isFile())
      .map((item) => item.name.toLowerCase()),
  );
  return cueProblem(text, beside);
}

/** Runs `use` with reads from the file; null if it can't be opened. */
async function readFrom<T>(
  file: string,
  use: (read: Read) => Promise<T>,
): Promise<T | null> {
  const handle = await fs.open(file, 'r').catch(() => null);
  if (!handle) return null;
  try {
    return await use(async (offset, length) => {
      const bytes = Buffer.alloc(length);
      const { bytesRead } = await handle.read(bytes, 0, length, offset);
      return bytes.subarray(0, bytesRead);
    });
  } finally {
    await handle.close();
  }
}

/**
 * The name to give a program added from its .exe: its description, as Task
 * Manager shows it, else `fallback` (the file name).
 */
async function programName(exe: string, fallback: string): Promise<string> {
  const description = await readFrom(exe, programDescription).catch(() => null);
  return (description && cleanName(description)) || fallback;
}

/**
 * Programs' large icons, read from their .exe again only when it changes.
 * Map order is use order, so past ICON_CACHE bytes the least used go.
 */
const largeIcons = new Map<
  string,
  { stamp: string; bytes: number; icon: Promise<Buffer | null> }
>();
const ICON_CACHE = 32 * 1024 * 1024;

async function largeIcon(exe: string): Promise<Buffer | null> {
  const stat = await fs.stat(exe).catch(() => null);
  if (!stat?.isFile()) return null;
  const stamp = `${stat.size}:${stat.mtimeMs}`;
  let cached = largeIcons.get(exe);
  largeIcons.delete(exe);
  if (cached?.stamp !== stamp) {
    const fresh = {
      stamp,
      bytes: 0,
      icon: Promise.resolve<Buffer | null>(null),
    };
    fresh.icon = readFrom(exe, largestIcon)
      .then((png) =>
        png && !nativeImage.createFromBuffer(png).isEmpty() ? png : null,
      )
      .catch(() => null)
      .then((png) => {
        fresh.bytes = png?.length ?? 0;
        trimIcons();
        return png;
      });
    cached = fresh;
  }
  largeIcons.set(exe, cached);
  return cached.icon;
}

function trimIcons() {
  let total = 0;
  for (const [exe, { bytes }] of [...largeIcons].reverse()) {
    total += bytes;
    if (total > ICON_CACHE) largeIcons.delete(exe);
  }
}

/** A program's case color, from its large icon, else its small one. */
async function iconColorOf(entry: Entry): Promise<string | undefined> {
  const png = await largeIcon(entry.target);
  const image = png
    ? nativeImage.createFromBuffer(png)
    : nativeImage.createFromDataURL(entry.icon);
  return (image.isEmpty() ? null : mainColor(image.toBitmap())) ?? undefined;
}

/** Runs `work` on each item, at most `limit` at once. */
async function eachLimited<T>(
  items: T[],
  limit: number,
  work: (item: T) => Promise<void>,
) {
  let next = 0;
  const worker = async () => {
    while (next < items.length) await work(items[next++]);
  };
  await Promise.all(Array.from({ length: limit }, worker));
}

/**
 * Fills in what entries from older versions lack: a program's case color,
 * a game's console. Runs after the window opens, a few files at a time, and
 * passes over drives that don't answer; what can't be told is tried again
 * next start. Each value is only set where the entry still lacks it, so an
 * edit made meanwhile stays.
 */
async function fillInOldEntries() {
  const colors = new Map<string, string>();
  const consoles = new Map<string, SystemId>();
  const stale = library.filter(
    (entry) =>
      (entry.emulator && !entry.system) ||
      (!entry.emulator &&
        !entry.steamAppId &&
        !entry.epicApp &&
        !entry.appId &&
        !entry.iconColor),
  );
  const sources = new Map(stale.map((entry) => [entry.id, entry]));
  await eachLimited(stale, 4, async (entry) => {
    if (!(await answers(entry.target))) return;
    if (entry.emulator) {
      const system = await consoleOf(entry.target, entry.emulator);
      if (system) consoles.set(entry.id, system);
    } else {
      const color = await iconColorOf(entry);
      if (color) colors.set(entry.id, color);
    }
  });
  if (colors.size === 0 && consoles.size === 0) return;
  await changeLibrary((now) =>
    now.map((entry) => {
      const original = sources.get(entry.id);
      if (
        !original ||
        original.target !== entry.target ||
        original.icon !== entry.icon
      )
        return entry;
      const iconColor = entry.iconColor ?? colors.get(entry.id);
      const system = entry.system ?? consoles.get(entry.id);
      return iconColor === entry.iconColor && system === entry.system
        ? entry
        : {
            ...entry,
            ...(iconColor && { iconColor }),
            ...(system && { system }),
          };
    }),
  );
  publishLibrary();
}

/** Tells the windows the library changed without their asking. */
function publishLibrary() {
  for (const window of BrowserWindow.getAllWindows()) {
    window.webContents.send('library:changed', library);
  }
}

/**
 * The console an emulator game is for: by its file name when that fits one
 * console, else read from the file. Undefined when it can't be told, as for
 * a missing file.
 */
async function consoleOf(
  file: string,
  kind: EmulatorKind,
): Promise<SystemId | undefined> {
  const consoles = consolesFor(kind, file);
  if (consoles.length <= 1) return consoles[0];
  try {
    const found =
      kind === 'dolphin'
        ? dolphinConsole((await readHead(file)) ?? Buffer.alloc(0))
        : await detectSystem(file);
    return found && consoles.includes(found) ? found : undefined;
  } catch {
    return undefined;
  }
}

/**
 * The console a game file turns out to be for, even one this emulator
 * doesn't play: a disc image several consoles use is read first.
 */
async function foundConsole(
  file: string,
  kind: EmulatorKind,
): Promise<SystemId | undefined> {
  const shared = new Set(
    emulatorsFor(file).flatMap((other) => consolesFor(other, file)),
  );
  const disc =
    shared.size > 1 ? await detectSystem(file).catch(() => null) : null;
  return disc ?? (await consoleOf(file, kind));
}

const realPath = (file: string) => fs.realpath(file).catch(() => file);

/**
 * Adds programs and games. A game goes to an emulator for the console it's
 * for: `prefer` when that one plays it (a folder added from its row in
 * Settings), else the first one set up. `page` is the console a game is
 * recorded as when reading it can't tell.
 */
async function addFromPaths(
  paths: string[],
  prefer?: EmulatorKind,
  page?: SystemId,
  stopped = () => false,
  destination?: string,
  watched?: RememberedFolder,
): Promise<AddResult> {
  const errors: string[] = [];
  let skipped = 0;
  const batch: Entry[] = [];
  const keep = (entry: Entry) => {
    if (isInLibrary(library, entry) || isInLibrary(batch, entry)) {
      skipped++;
      return;
    }
    batch.push(destination ? { ...entry, page: destination } : entry);
  };
  for (const given of paths) {
    if (stopped()) break;
    // An 8.3 name or a link becomes the file's own path, so a file added
    // both ways is seen as a duplicate.
    const source = await realPath(given);
    try {
      if (source.toLowerCase().endsWith('.url')) {
        keep(await storeGameFromPath(source));
        continue;
      }
      const kinds = emulatorsFor(source);
      if (kinds.length > 0) {
        if (isInLibrary(library, { target: source, args: '' })) {
          skipped++;
          continue;
        }
        // Before reading the disc: a missing track would read as no console.
        const problem = await dumpProblem(source);
        if (problem) throw new Error(problem);
        const consoles = new Set(
          kinds.flatMap((kind) => consolesFor(kind, source)),
        );
        const system = consoles.size > 1 ? await detectSystem(source) : null;
        keep(
          await gameFromPath(
            source,
            chooseEmulators(source, kinds, system, prefer, (kind) =>
              Boolean(emulatorPaths[kind]),
            ),
            page,
          ),
        );
        continue;
      }
      const shortcut = source.toLowerCase().endsWith('.lnk')
        ? shell.readShortcutLink(source)
        : undefined;
      // A Store app's shortcut names no file, only the app Windows starts.
      if (shortcut && !shortcut.target && isAppId(shortcut.appUserModelId)) {
        const name = path.parse(source).name;
        const icon = await app.getFileIcon(source, { size: 'large' });
        keep({
          id: randomUUID(),
          name: cleanName(name) ?? name,
          target: '',
          args: '',
          cwd: '',
          appId: shortcut.appUserModelId,
          icon: icon.isEmpty() ? '' : icon.toDataURL(),
        });
        continue;
      }
      if (shortcut?.target) shortcut.target = await realPath(shortcut.target);
      const entry = newEntry(randomUUID(), source, shortcut);
      // A shortcut's name is the one the user knows; an .exe's file name
      // often isn't a name at all ("VALORANT-Win64-Shipping").
      if (!shortcut) entry.name = await programName(source, entry.name);
      if (isInLibrary(library, entry)) {
        skipped++;
        continue;
      }
      const stat = await fs.stat(entry.target).catch(() => null);
      if (!stat?.isFile()) throw new Error('the program file is missing.');
      const icon = await app.getFileIcon(entry.target, { size: 'large' });
      const program = {
        ...entry,
        icon: icon.isEmpty() ? '' : icon.toDataURL(),
      };
      const iconColor = await iconColorOf(program);
      keep(iconColor ? { ...program, iconColor } : program);
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      errors.push(`Couldn't add ${path.basename(source)}: ${reason}`);
    }
  }
  // Checked again as it goes in: another add may have taken one meanwhile.
  let added = 0;
  await changeCatalog((now) => {
    if (
      watched &&
      !now.folders.some(
        (f) =>
          sameFolder(f, watched) ||
          (f.emulator === watched.emulator && gamesReach(f)),
      )
    )
      return now;
    function gamesReach(f: RememberedFolder) {
      return (
        batch.length > 0 && batch.every((entry) => reaches(f, entry.target))
      );
    }
    const fresh = batch.filter(
      (entry) =>
        !isInLibrary(now.library, entry) &&
        !(
          watched &&
          entry.emulator &&
          isRemoved(now.folders, entry.emulator, entry.target)
        ),
    );
    added = fresh.length;
    if (!added) return now;
    const back = watched
      ? []
      : fresh.filter((entry) => entry.emulator).map((entry) => entry.target);
    return {
      library: [...now.library, ...fresh],
      folders: back.length ? withRemoved(now.folders, [], back) : now.folders,
    };
  });
  return { library, added, skipped: skipped + batch.length - added, errors };
}

/** A library entry for a game, played by the first of `kinds` set up. */
async function gameFromPath(
  source: string,
  kinds: EmulatorKind[],
  page?: SystemId,
): Promise<Entry> {
  const kind = kinds.find((k) => emulatorPaths[k]);
  if (!kind) {
    const names = kinds.map((k) => EMULATORS[k].name);
    const choices =
      names.length > 1
        ? `${names.slice(0, -1).join(', ')} or ${names.at(-1)}`
        : names[0];
    throw new Error(`set up ${choices} in Settings first.`);
  }
  const exe = emulatorPaths[kind]!;
  const stat = await fs.stat(source).catch(() => null);
  if (!stat?.isFile()) throw new Error('the game file is missing.');
  // Until there is cover art, a game wears its emulator's icon.
  const icon = await app.getFileIcon(exe, { size: 'large' });
  return {
    ...newGameEntry(
      randomUUID(),
      source,
      kind,
      (await consoleOf(source, kind)) ?? page,
    ),
    icon: icon.isEmpty() ? '' : icon.toDataURL(),
  };
}

/** A Steam or Epic game, from its .url shortcut. */
async function storeGameFromPath(source: string): Promise<Entry> {
  // A real shortcut is a few hundred bytes; don't read a huge file renamed.
  const stat = await fs.stat(source);
  if (stat.size > 64 * 1024) throw new Error("it isn't a shortcut.");
  const text = decodeText(await fs.readFile(source));
  const epicApp = epicShortcutApp(text);
  if (epicApp) {
    const game = epicInstallOf(epicApp, await epicInstalls);
    return {
      ...newEpicEntry(randomUUID(), path.parse(source).name, epicApp),
      icon: await epicIcon(game),
    };
  }
  const { entry, iconFile } = newSteamEntry(randomUUID(), source, text);
  // Steam's .ico holds sizes up to 256px; a data URL that big bloats the file.
  const image = iconFile
    ? nativeImage.createFromPath(iconFile)
    : nativeImage.createEmpty();
  const icon = image.getSize().width > 96 ? image.resize({ width: 96 }) : image;
  return { ...entry, icon: icon.isEmpty() ? '' : icon.toDataURL() };
}

/** A file dialog over the window that asked for it. */
function openDialog(event: IpcMainInvokeEvent, options: OpenDialogOptions) {
  const window = BrowserWindow.fromWebContents(event.sender);
  return window
    ? dialog.showOpenDialog(window, options)
    : dialog.showOpenDialog(options);
}

/** A question over the window that asked for it. */
function ask(event: IpcMainInvokeEvent, options: MessageBoxOptions) {
  const window = BrowserWindow.fromWebContents(event.sender);
  return window
    ? dialog.showMessageBox(window, options)
    : dialog.showMessageBox(options);
}

/** Files one drop adds, so a whole drive dropped by mistake isn't read. */
const MAX_DROP = 200;

const nothingAdded = (errors: string[] = []): AddResult => ({
  library,
  added: 0,
  skipped: 0,
  errors,
});

/** An add whose library couldn't be saved reports it as its result. */
const saved = <T extends AddResult>(adding: Promise<T>) =>
  adding.catch((error: unknown) =>
    nothingAdded([
      `Couldn't save your library, so nothing was added: ${error instanceof Error ? error.message : String(error)}`,
    ]),
  );

async function pickAndAdd(
  event: IpcMainInvokeEvent,
  options: OpenDialogOptions,
): Promise<AddResult> {
  const result = await openDialog(event, options);
  if (result.canceled) return nothingAdded();
  return addFromPaths(result.filePaths);
}

/** The picker filter for an emulator's games. */
const gameFilter = (kind: EmulatorKind, system?: SystemId) => ({
  name: `${system ? SYSTEMS[system].name : EMULATORS[kind].name} games`,
  extensions: gameExtensions(kind, system),
});

/**
 * Adds games on a console page: those for its console, with it recorded
 * when reading can't tell; the rest are left out, and the result says so.
 * The page's emulator reads its own discs, and any disc's marks tell the
 * rest (a PlayStation 2 .iso among GameCube ones).
 */
async function addForConsole(
  files: string[],
  kind: EmulatorKind,
  system: SystemId,
): Promise<AddResult> {
  const fits: string[] = [];
  const others: SystemId[] = [];
  const errors: string[] = [];
  for (const file of files) {
    const found =
      (await foundConsole(file, kind)) ??
      (await detectSystem(file).catch(() => null));
    if (
      found === system ||
      (!found && consolesFor(kind, file).includes(system))
    ) {
      fits.push(file);
    } else if (found) {
      others.push(found);
    } else {
      errors.push(
        `Couldn't add ${path.basename(file)}: it isn't a ${SYSTEMS[system].name} game.`,
      );
    }
  }
  const result = await addFromPaths(fits, kind, system);
  return {
    ...result,
    errors: [
      ...result.errors,
      ...errors,
      ...otherConsoleNotes(
        others,
        `this page is for ${SYSTEMS[system].name} games`,
      ),
    ],
  };
}

/** A console page's console, if the emulator plays it; else none. */
const pageConsole = (kind: EmulatorKind, system: unknown) =>
  isSystemId(system) && systemsOf(kind).includes(system) ? system : undefined;

/** The results of several adds as one. */
const combined = (results: AddResult[]): AddResult => ({
  library,
  added: results.reduce((sum, result) => sum + result.added, 0),
  skipped: results.reduce((sum, result) => sum + result.skipped, 0),
  errors: results.flatMap((result) => result.errors),
});

/**
 * The files in a folder that are this emulator's: a disc that turns out to
 * be another console's (a PlayStation 2 .iso among GameCube ones) isn't, and
 * one that can't be told is.
 */
async function gamesOfEmulator(files: string[], kind: EmulatorKind) {
  const games: string[] = [];
  const others: SystemId[] = [];
  for (const file of files) {
    // One already in the library needn't be read again.
    const system = isInLibrary(library, { target: file, args: '' })
      ? undefined
      : await foundConsole(file, kind);
    if (system && !systemsOf(kind).includes(system)) others.push(system);
    else games.push(file);
  }
  return { games, others };
}

/**
 * Remembers games folders and adds their emulator's games, whichever of its
 * consoles they're for. `page` is the console page they were added on, if
 * any. A folder with no games of the emulator's isn't remembered.
 */
async function addFolders(
  folders: RememberedFolder[],
  page?: SystemId,
  halted = () => false,
): Promise<AddResult> {
  const results: AddResult[] = [];
  const notes: string[] = [];
  for (const picked of folders) {
    if (halted()) break;
    const folder = { ...picked, path: await realPath(picked.path) };
    const { emulator, recursive } = folder;
    const stops = new Map<ScanStop, string>();
    const files = (
      await findGames(folder.path, emulator, recursive, (why, where) =>
        stops.set(why, where),
      )
    ).filter((file) => !isRemoved(gameFolders, emulator, file));
    const { games, others } = await gamesOfEmulator(files, emulator);
    notes.push(
      ...otherConsoleNotes(
        others,
        `${EMULATORS[emulator].name} doesn't play that console`,
      ),
    );
    notes.push(...scanNotes(folder.path, stops));
    if (games.length === 0) {
      const name = page ? SYSTEMS[page].name : EMULATORS[emulator].name;
      notes.push(
        `No ${name} games in ${folders.length > 1 ? folder.path : 'that folder'}.`,
      );
      continue;
    }
    await changeFolders((now) => {
      const remembered = withFolder(now, folder, (outer, inner) =>
        (inner === folder
          ? files
          : library
              .filter((entry) => folderOf(entry, [inner]))
              .map((entry) => entry.target)
        ).some((file) => !reaches(outer, file)),
      );
      if (remembered.coveredBy)
        notes.push(
          remembered.coveredBy.path + ' already covers ' + folder.path + '.',
        );
      return remembered.folders;
    });
    results.push(
      await addFromPaths(games, emulator, page, halted, undefined, folder),
    );
  }
  const total = combined(results);
  return { ...total, errors: [...total.errors, ...notes] };
}

/**
 * What's said about games a scan of `folder` may have missed, from where
 * findGames stopped.
 */
function scanNotes(folder: string, stops: Map<ScanStop, string>): string[] {
  return [...stops].map(([why, where]) =>
    why === 'limit'
      ? `${folder} holds too much to look through: some games in it may be missing.`
      : why === 'depth'
        ? `${folder} has games more than ${SCAN_DEPTH} folders down, in ${where}. Add that folder too to include them.`
        : `${where} couldn't be read, so games in it may be missing.`,
  );
}

/**
 * Adds the games that turned up in remembered folders since the last look,
 * leaving out those removed from the library. Says which folders couldn't
 * be looked through, or not all the way, and how many were.
 */
async function rescanFolders(): Promise<AddResult & { looked: number }> {
  const results: AddResult[] = [];
  const notes: string[] = [];
  let looked = 0;
  for (const saved of gameFolders) {
    let folder = saved;
    const { emulator, recursive } = folder;
    if (!emulatorPaths[emulator]) continue;
    if (!(await answers(folder.path))) {
      notes.push(`${folder.path} wasn't found, so it wasn't looked through.`);
      continue;
    }
    const canonical = await realPath(folder.path);
    if (canonical.toLowerCase() !== folder.path.toLowerCase()) {
      await changeCatalog((now) => {
        const current = now.folders.find((f) => sameFolder(f, saved));
        if (!current) return now;
        const moved = movedGames(now.library, now.folders, current, canonical);
        folder = { ...current, path: canonical };
        return {
          folders: withFolder(
            now.folders.filter((f) => f !== current),
            folder,
            () => true,
          ).folders,
          library: moved.size
            ? now.library.map((entry) => {
                const target = moved.get(entry.id);
                return target
                  ? { ...entry, target, cwd: path.dirname(target) }
                  : entry;
              })
            : now.library,
        };
      });
      folder = gameFolders.find((f) => sameFolder(f, folder)) ?? folder;
    }
    const stops = new Map<ScanStop, string>();
    const files = (
      await findGames(folder.path, emulator, recursive, (why, where) =>
        stops.set(why, where),
      )
    ).filter(
      (file) =>
        !isInLibrary(library, { target: file, args: '' }) &&
        !isRemoved(gameFolders, emulator, file),
    );
    if (stops.get('unreadable') !== folder.path) looked++;
    notes.push(...scanNotes(folder.path, stops));
    const { games } = await gamesOfEmulator(files, emulator);
    // It may have been removed while it was being looked through.
    if (games.length === 0 || !gameFolders.some((f) => sameFolder(f, folder)))
      continue;
    results.push(
      await addFromPaths(
        games,
        emulator,
        undefined,
        undefined,
        undefined,
        folder,
      ),
    );
  }
  const total = combined(results);
  return { ...total, errors: [...total.errors, ...notes], looked };
}

/**
 * The remembered folders, with their games counted. A disconnected
 * emulator's are listed too, to set it up again; they aren't rescanned.
 */
async function folderList(): Promise<FolderInfo[]> {
  return Promise.all(
    folderCounts(library, gameFolders).map(async (folder) => ({
      ...folder,
      status: await folderStatus(folder.path),
    })),
  );
}

const answers = answering((root) => fs.stat(root), 3000);

async function folderStatus(folder: string): Promise<FolderInfo['status']> {
  if (!(await answers(folder))) return 'missing';
  return fs.readdir(folder).then(
    () => 'ok' as const,
    (error: NodeJS.ErrnoException) =>
      error.code === 'ENOENT' ? ('missing' as const) : ('unreadable' as const),
  );
}

async function removeEntries(ids: unknown[]) {
  const gone = new Set(ids);
  let removed: Entry[] = [];
  await changeCatalog((now) => {
    removed = now.library.filter((item) => gone.has(item.id));
    return removed.length
      ? {
          library: now.library.filter((item) => !gone.has(item.id)),
          folders: withRemoved(now.folders, removed),
        }
      : now;
  });
  await discardCovers(removed);
}

async function discardCovers(removed: Entry[]) {
  for (const entry of removed) {
    await discardCover(entry);
  }
}

/**
 * Forgets a folder, and with `games` takes its games out of the library.
 * Nothing in the folder is touched.
 */
async function removeFolder(file: unknown, kind: unknown, games: unknown) {
  if (typeof file !== 'string' || !isEmulatorKind(kind)) return;
  // Only a folder already remembered: the path is looked up, never used.
  let removed: Entry[] = [];
  await changeCatalog((now) => {
    const folder = now.folders.find((item) =>
      sameFolder(item, { emulator: kind, path: file }),
    );
    if (!folder) return now;
    removed =
      games === true
        ? now.library.filter((entry) => folderOf(entry, now.folders) === folder)
        : [];
    const ids = new Set(removed.map((entry) => entry.id));
    return {
      folders: withRemoved(
        now.folders.filter((item) => item !== folder),
        removed,
      ),
      library: ids.size
        ? now.library.filter((entry) => !ids.has(entry.id))
        : now.library,
    };
  });
  await discardCovers(removed);
}

const isFile = (file: string) =>
  fs.stat(file).then(
    (stat) => stat.isFile(),
    () => false,
  );

/**
 * Points a remembered folder that moved at where it is now, after asking
 * with what was found there. Its games keep their IDs, names, covers and
 * pages; a copy added from the new place gives way to its original. Resolves
 * to why nothing changed, or null.
 */
async function locateFolder(
  event: IpcMainInvokeEvent,
  file: unknown,
  kind: unknown,
): Promise<string | null> {
  if (typeof file !== 'string' || !isEmulatorKind(kind)) return null;
  // Only a folder already remembered: the path is looked up, never used.
  const folder = gameFolders.find((item) =>
    sameFolder(item, { emulator: kind, path: file }),
  );
  if (!folder) return null;
  const result = await openDialog(event, {
    title: `Find the folder that was ${folder.path}`,
    properties: ['openDirectory'],
  });
  if (result.canceled || !path.win32.isAbsolute(result.filePaths[0] ?? '')) {
    return null;
  }
  const to = await realPath(result.filePaths[0]);
  const moved = movedGames(library, gameFolders, folder, to);
  const found = new Map<string, string>();
  for (const [id, target] of moved) {
    if (await isFile(target)) found.set(id, target);
  }
  if (moved.size > 0 && found.size === 0) {
    return `None of the folder's ${moved.size} games are in ${to}.`;
  }
  const targets = new Set([...found.values()].map((t) => t.toLowerCase()));
  const copies = library.filter(
    (entry) =>
      !found.has(entry.id) &&
      entry.emulator &&
      targets.has(entry.target.toLowerCase()),
  );
  if (moved.size > 0) {
    const { response } = await ask(event, {
      type: 'question',
      message: `Use ${to} for this folder's games?`,
      detail: [
        `${found.size} of its ${moved.size} games are there.`,
        found.size < moved.size && 'The rest are left as they are.',
        copies.length > 0 &&
          `${copies.length} were added again from there: those copies leave the library, and the games keep their names, covers and pages.`,
      ]
        .filter(Boolean)
        .join(' '),
      buttons: ['Use this folder', 'Cancel'],
      defaultId: 0,
      cancelId: 1,
      noLink: true,
    });
    if (response !== 0) return null;
  }
  const duplicates = new Set(copies.map((entry) => entry.id));
  const latest = await changeCatalog((now) => {
    const current = now.folders.find((item) => sameFolder(item, folder));
    if (!current) return now;
    const entries = now.library
      .filter((entry) => !duplicates.has(entry.id))
      .map((entry) => {
        const target = found.get(entry.id);
        return target && folderOf(entry, now.folders) === current
          ? { ...entry, target, cwd: path.dirname(target) }
          : entry;
      });
    return {
      library: entries,
      folders: withFolder(
        now.folders.filter((item) => item !== current),
        { ...current, path: to },
        () => true,
      ).folders,
    };
  });
  await discardCovers(
    copies.filter(
      (entry) => !latest.library.some((item) => item.id === entry.id),
    ),
  );
  return null;
}

/** Programs and games Addedami started that are still open, by entry ID. */
const running = new Map<string, Set<number>>();
type ExitedLauncher = { pid: number; start: number; exit: number };
const exited = new Map<string, ExitedLauncher[]>();
const starting = new Set<string>();

// Windows keeps the original parent ID on a surviving child. Its start time
// must fall within the launcher's lifetime, since Windows recycles process IDs.
function hasChild(roots: ExitedLauncher[]): Promise<boolean | null> {
  const powershell = path.join(
    windowsFolder(),
    'System32',
    'WindowsPowerShell',
    'v1.0',
    'powershell.exe',
  );
  const command = [
    "$ErrorActionPreference = 'Stop'",
    '$roots = ConvertFrom-Json $env:ADDEDAMI_PARENTS',
    'foreach ($r in $roots) {',
    '  foreach ($p in (Get-CimInstance Win32_Process -Filter ("ParentProcessId = " + [int]$r.pid))) {',
    '    $t = ([DateTimeOffset]$p.CreationDate).ToUnixTimeMilliseconds()',
    "    if ($t -ge $r.start -and $t -le $r.exit) { Write-Output 'open'; exit }",
    '  }',
    '}',
  ].join('\n');
  return new Promise((resolve) =>
    execFile(
      powershell,
      ['-NoProfile', '-NonInteractive', '-Command', command],
      {
        windowsHide: true,
        timeout: 4500,
        env: { ...process.env, ADDEDAMI_PARENTS: JSON.stringify(roots) },
      },
      (error, stdout) => resolve(error ? null : stdout.trim() === 'open'),
    ),
  );
}

/**
 * Starts an entry. One already open is started again only when `again` is
 * true: the user chose to, rather than clicked twice.
 */
async function launch(id: unknown, again: unknown): Promise<LaunchResult> {
  const entry = library.find((item) => item.id === id);
  if (!entry) return { message: 'That program is no longer in your library.' };
  if (starting.has(entry.id))
    return { message: 'This launch is already in progress.' };
  starting.add(entry.id);
  try {
    if (again !== true) {
      if (running.get(entry.id)?.size)
        return { message: entry.name + ' is still open.', running: true };
      const roots = exited.get(entry.id);
      if (roots?.length) {
        const open = await hasChild(roots);
        if (open !== false)
          return {
            message: open
              ? entry.name + ' still has a process open.'
              : 'Windows could not confirm that the previous launch closed.',
            running: true,
          };
        exited.delete(entry.id);
      }
    }
    return await startEntry(entry);
  } finally {
    starting.delete(entry.id);
  }
}

async function startEntry(entry: Entry): Promise<LaunchResult> {
  if (entry.steamAppId) {
    // The ID was checked to be digits when the library was read.
    return shell.openExternal(`steam://rungameid/${entry.steamAppId}`).then(
      () => null,
      () => ({
        message: `Couldn't start ${entry.name}: Steam didn't open. Is it installed?`,
      }),
    );
  }
  if (entry.epicApp) {
    // Checked against EPIC_APP when the library was read or the game added.
    return shell.openExternal(epicLaunchUrl(entry.epicApp)).then(
      () => null,
      () => ({
        message: `Couldn't start ${entry.name}: the Epic Games Launcher didn't open. Is it installed?`,
      }),
    );
  }
  if (entry.appId) {
    // Checked against APP_ID when the library was read: one plain argument.
    const child = spawn(
      path.join(windowsFolder(), 'explorer.exe'),
      [`shell:AppsFolder\\${entry.appId}`],
      { detached: true, stdio: 'ignore' },
    );
    // File Explorer hands the app to Windows and exits, often with code 1.
    return new Promise((resolve) => {
      child.once('spawn', () => {
        child.unref();
        resolve(null);
      });
      child.once('error', () =>
        resolve({
          message: `Couldn't start ${entry.name}: File Explorer didn't open.`,
        }),
      );
    });
  }
  if (entry.emulator) return launchGame(entry, entry.emulator);
  if (!(await isFile(entry.target))) {
    return {
      message: `Couldn't start ${entry.name}: its program isn't at ${entry.target} anymore. It may have been moved or uninstalled.`,
      locate: 'program',
    };
  }
  // No shell: args go to the program as-is, exactly as the shortcut had them.
  const child = spawn(entry.target, entry.args ? [entry.args] : [], {
    argv0: `"${entry.target}"`,
    cwd: entry.cwd,
    detached: true,
    stdio: 'ignore',
    windowsVerbatimArguments: true,
  });
  // ENOENT here, with the program found above, means its start folder is gone.
  return whenStarted(child, entry, {
    message: `its start folder ${entry.cwd} is missing.`,
    locate: 'program',
  });
}

/** Checks the emulator, then the game, so the page can offer to find either. */
async function launchGame(
  entry: Entry,
  kind: EmulatorKind,
): Promise<LaunchResult> {
  const emulator = EMULATORS[kind];
  const exe = emulatorPaths[kind];
  if (!exe || !(await isFile(exe))) {
    return {
      message: exe
        ? `Couldn't start ${entry.name}: ${emulator.name} isn't at ${exe} anymore.`
        : `Couldn't start ${entry.name}: ${emulator.name} isn't set up yet.`,
      locate: 'emulator',
    };
  }
  if (!(await isFile(entry.target))) {
    return {
      message: `Couldn't start ${entry.name}: its game file isn't at ${entry.target} anymore.`,
      locate: 'game',
    };
  }
  const problem = await dumpProblem(entry.target);
  if (problem) return { message: `Couldn't start ${entry.name}: ${problem}` };
  // No shell, and the game path is its own argument, quoted by Node.
  const child = spawn(exe, launchArgs(kind, entry.target), {
    cwd: path.dirname(exe),
    detached: true,
    stdio: 'ignore',
  });
  return whenStarted(child, entry, {
    message: `${emulator.name} isn't at ${exe} anymore.`,
    locate: 'emulator',
  });
}

/** How soon a program that closes with an error counts as not started. */
const EARLY_EXIT_MS = 1000;

/**
 * Resolves to null once the child is running, or to the problem that stopped
 * it: not starting, or closing with an error straight away. `missing` is
 * what an ENOENT means for this launch.
 */
function whenStarted(
  child: ReturnType<typeof spawn>,
  entry: Entry,
  missing: LaunchProblem,
): Promise<LaunchResult> {
  const { name } = entry;
  const start = Date.now();
  return new Promise((resolve) => {
    child.once('spawn', () => {
      const pid = child.pid!;
      const pids = running.get(entry.id) ?? new Set<number>();
      running.set(entry.id, pids);
      pids.add(pid);
      const timer = setTimeout(() => {
        child.unref();
        resolve(null);
      }, EARLY_EXIT_MS);
      child.once('exit', (code) => {
        pids.delete(pid);
        if (!pids.size) running.delete(entry.id);
        const roots = exited.get(entry.id) ?? [];
        roots.push({ pid, start, exit: Date.now() });
        exited.set(entry.id, roots);
        clearTimeout(timer);
        // Windows' own failures are NTSTATUS values, known by their hex.
        const shown =
          code && code > 0xffff ? `0x${code.toString(16).toUpperCase()}` : code;
        resolve(
          code
            ? {
                message: `Couldn't start ${name}: it closed straight away with error code ${shown}.`,
              }
            : { requested: true },
        );
      });
    });
    child.once('error', (error: NodeJS.ErrnoException) => {
      if (error.code === 'ENOENT') {
        resolve({
          ...missing,
          message: `Couldn't start ${name}: ${missing.message}`,
        });
      } else if (error.code === 'EACCES' || error.code === 'EPERM') {
        // Also what Windows says when a program needs elevation; a game's
        // emulator isn't offered it, as the game file isn't what runs.
        resolve(
          entry.emulator
            ? { message: `Couldn't start ${name}: Windows denied permission.` }
            : {
                message: `Couldn't start ${name}: Windows denied permission. It may need to run as administrator.`,
                admin: true,
              },
        );
      } else {
        resolve({ message: `Couldn't start ${name}: ${error.message}` });
      }
    });
  });
}

/**
 * Windows' Run as administrator, through PowerShell so a canceled prompt
 * (error 1223, exit 2) is told from a failure (exit 1). The script is fixed:
 * the program, its arguments and start folder go in as environment
 * variables, so nothing is built into a command.
 */
const RUN_AS = [
  '$s = New-Object Diagnostics.ProcessStartInfo $env:ADDEDAMI_FILE',
  '$s.Arguments = $env:ADDEDAMI_ARGS',
  '$s.WorkingDirectory = $env:ADDEDAMI_CWD',
  "$s.Verb = 'runas'",
  '$s.UseShellExecute = $true',
  'try { [void][Diagnostics.Process]::Start($s) } catch {',
  '  $e = $_.Exception',
  '  while ($e -and $e -isnot [ComponentModel.Win32Exception]) { $e = $e.InnerException }',
  '  if ($e.NativeErrorCode -eq 1223) { exit 2 }',
  '  exit 1',
  '}',
].join('\n');

/** Starts a program as administrator, when the user chose to. */
async function launchAsAdmin(id: unknown): Promise<LaunchResult> {
  const entry = library.find((item) => item.id === id);
  if (!entry) return { message: 'That program is no longer in your library.' };
  if (entry.emulator || !entry.target) {
    return { message: `${entry.name} can't be run as administrator.` };
  }
  if (!(await isFile(entry.target))) {
    return {
      message: `Couldn't start ${entry.name}: its program isn't at ${entry.target} anymore. It may have been moved or uninstalled.`,
      locate: 'program',
    };
  }
  const powershell = path.join(
    windowsFolder(),
    'System32',
    'WindowsPowerShell',
    'v1.0',
    'powershell.exe',
  );
  return new Promise((resolve) =>
    execFile(
      powershell,
      ['-NoProfile', '-NonInteractive', '-Command', RUN_AS],
      {
        windowsHide: true,
        env: {
          ...process.env,
          ADDEDAMI_FILE: entry.target,
          ADDEDAMI_ARGS: entry.args,
          ADDEDAMI_CWD: entry.cwd,
        },
      },
      (error) =>
        resolve(
          !error
            ? null
            : error.code === 2
              ? {
                  message: `${entry.name} wasn't started: the administrator prompt was canceled.`,
                  admin: true,
                }
              : {
                  message: `Couldn't start ${entry.name} as administrator.`,
                },
        ),
    ),
  );
}

const windowsFolder = () => process.env.SystemRoot ?? 'C:\\Windows';
const regExe = () => path.join(windowsFolder(), 'System32', 'reg.exe');

/** The values under a registry key, as `reg query` prints them; '' if none. */
function regQuery(key: string): Promise<string> {
  return new Promise((resolve) =>
    execFile(
      regExe(),
      ['query', key],
      { windowsHide: true },
      (_error, stdout) => resolve(stdout ?? ''),
    ),
  );
}

/** A registry key as `reg export` writes it (UTF-16); '' if it can't. */
async function regExport(key: string): Promise<string> {
  const file = path.join(app.getPath('temp'), `addedami-${randomUUID()}.reg`);
  try {
    await new Promise((resolve) =>
      execFile(
        regExe(),
        ['export', key, file, '/y'],
        { windowsHide: true },
        resolve,
      ),
    );
    return (await fs.readFile(file)).toString('utf16le');
  } catch {
    return '';
  } finally {
    await fs.rm(file, { force: true });
  }
}

const USER_ASSIST =
  'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist';
/** UserAssist's lists of programs and of shortcuts started. */
const USER_ASSIST_LISTS = [
  '{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}',
  '{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}',
];
const START_MENU = 'Microsoft\\Windows\\Start Menu\\Programs';
/** Where GOG Galaxy lists the games it installed, one key each. */
const GOG_GAMES = 'HKLM\\SOFTWARE\\WOW6432Node\\GOG.com\\Games';
/** Windows' lists of installed programs: 64-bit, 32-bit, the user's own. */
const UNINSTALL_KEYS = [
  'HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall',
  'HKLM\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall',
  'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall',
];
/**
 * Start menus and desktops, the user's and everyone's. Only the Start menus
 * are read into their folders: a desktop's folders can hold whole projects,
 * and Windows shows only its top level anyway.
 */
const SHORTCUT_FOLDERS = [
  { guid: 'A77F5D77-2E2B-44C3-A6A2-ABA601054A51', recursive: true },
  { guid: '0139D44E-6AFE-49F2-8690-3DAFCAE6FFB8', recursive: true },
  { guid: 'B4BFCC3A-DB2C-424C-B029-7FE99A87C641', recursive: false },
  { guid: 'C4AA340D-F20F-4863-AFEF-F87EF2E6BA25', recursive: false },
];

/** Windows' known folders that hold programs and shortcuts, by GUID. */
function knownFolders(): Record<string, string> {
  const { env } = process;
  const appData = app.getPath('appData');
  const folders: Record<string, string | undefined> = {
    '905E63B6-C1BF-494E-B29C-65B732D3D21A': env.ProgramFiles,
    '6D809377-6AF0-444B-8957-A3773F02200E': env.ProgramW6432,
    '7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E': env['ProgramFiles(x86)'],
    'F1B32785-6FBA-4FCF-9D55-7B8E7F157091': env.LOCALAPPDATA,
    '3EB685DB-65F9-4CF6-A03A-E3EF65729F3D': appData,
    '5E6C858F-0E22-4760-9AFE-EA3317B67173': app.getPath('home'),
    'B4BFCC3A-DB2C-424C-B029-7FE99A87C641': app.getPath('desktop'),
    '374DE290-123F-4565-9164-39C4925E467B': app.getPath('downloads'),
    'A77F5D77-2E2B-44C3-A6A2-ABA601054A51': path.join(appData, START_MENU),
    '0139D44E-6AFE-49F2-8690-3DAFCAE6FFB8':
      env.ProgramData && path.join(env.ProgramData, START_MENU),
    'C4AA340D-F20F-4863-AFEF-F87EF2E6BA25':
      env.PUBLIC && path.join(env.PUBLIC, 'Desktop'),
    '9E3995AB-1F9C-4F13-B827-48B24B6C7174': path.join(
      appData,
      'Microsoft\\Internet Explorer\\Quick Launch\\User Pinned',
    ),
  };
  return Object.fromEntries(
    Object.entries(folders).filter((entry): entry is [string, string] =>
      Boolean(entry[1]),
    ),
  );
}

type Program = { source: string; target: string; args: string; cwd: string };
type SteamGame = { steamAppId: string; name: string; icon: string };
type EpicGame = { epicApp: string; name: string; icon: string };
type StoreApp = { appId: string; name: string; icon: string };
type EmulatorChoice = { emulator: EmulatorKind; exe: string };
/**
 * What the latest scan found, by the ID the page got for each. Only the
 * latest scan's IDs are accepted, and only once: an older page's choices
 * may no longer be what the user sees.
 */
const found = new Map<
  string,
  | Program
  | SteamGame
  | EpicGame
  | StoreApp
  | { gog: GogGame }
  | EmulatorChoice
  | RememberedFolder
>();
/** Scans started, so one that a newer scan overtook can take its IDs back. */
let scans = 0;

/** Scans, replacing any IDs an earlier scan made up. */
async function scan(): Promise<{
  programs: FoundProgram[];
  emulators: FoundEmulator[];
}> {
  const mine = ++scans;
  found.clear();
  const result = await findOnPC((phase, programs) => {
    if (mine !== scans) return;
    for (const win of BrowserWindow.getAllWindows())
      if (!win.webContents.isDestroyed())
        win.webContents.send('discover:progress', phase, programs);
  });
  if (mine !== scans) {
    for (const { id } of result.programs) found.delete(id);
    for (const emulator of result.emulators) {
      if (emulator.id) found.delete(emulator.id);
      for (const { id } of emulator.folders) found.delete(id);
    }
  }
  return result;
}

/** A games folder to offer, if it holds games not in the library yet. */
async function foundFolder(
  kind: EmulatorKind,
  { path: folder, recursive }: GameFolder,
): Promise<FoundFolder | null> {
  const files = (await findGames(folder, kind, recursive)).filter(
    (game) =>
      !isInLibrary(library, { target: game, args: '' }) &&
      !isRemoved(gameFolders, kind, game),
  );
  // Counted as adding will count them: another console's discs aren't its.
  const { games } = await gamesOfEmulator(files, kind);
  if (games.length === 0) return null;
  const id = randomUUID();
  found.set(id, { emulator: kind, path: folder, recursive });
  return { id, path: folder, games: games.length };
}

/** The games folders a set-up emulator already lists, to offer after setup. */
async function ownFolders(kind: unknown): Promise<FoundFolder[]> {
  if (!isEmulatorKind(kind) || !emulatorPaths[kind]) return [];
  const folders: FoundFolder[] = [];
  for (const folder of await emulatorGameFolders(kind, emulatorPaths[kind])) {
    const offer = await foundFolder(kind, folder);
    if (offer) folders.push(offer);
  }
  return folders;
}

/** The Store apps on the Start menu; none if PowerShell can't say. */
function storeApps(): Promise<{ name: string; appId: string }[]> {
  const powershell = path.join(
    windowsFolder(),
    'System32',
    'WindowsPowerShell',
    'v1.0',
    'powershell.exe',
  );
  // Fixed text: nothing from the library or the page goes into it. UTF-8,
  // or names outside the code page come through garbled.
  const command =
    '[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-StartApps | ConvertTo-Json -Compress';
  return new Promise((resolve) =>
    execFile(
      powershell,
      ['-NoProfile', '-NonInteractive', '-Command', command],
      { windowsHide: true, timeout: 20_000, maxBuffer: 16 * 1024 * 1024 },
      (_error, stdout) => resolve(startApps(stdout ?? '')),
    ),
  );
}

/**
 * What's on this PC and not in the library: the programs and Store apps
 * Windows saw used, most used first, then the rest of the Start menu and
 * desktop shortcuts and Store apps by name; the installed Steam, Epic and
 * GOG games by name; and emulators, found among those programs by file
 * name, with the games folders they list. Nothing leaves the PC or is kept
 * beyond this run.
 */
async function findOnPC(
  progress: (phase: string, programs: FoundProgram[]) => void,
): Promise<{
  programs: FoundProgram[];
  emulators: FoundEmulator[];
}> {
  const steam = await steamPath;
  const libraries = steam ? await steamLibraries(steam) : [];
  const [gog, packaged] = await Promise.all([
    regExport(GOG_GAMES).then(gogGames),
    storeApps(),
  ]);
  // A Steam or GOG game's .exe is offered as that game instead.
  const skipped = [
    windowsFolder(),
    ...libraries.map((folder) => path.join(folder, 'steamapps')),
    ...gog.map((game) => path.win32.dirname(game.exe)),
  ];
  // GOG Galaxy's own shortcut to a game found there.
  const gogIds = new Set(gog.map((game) => game.id));
  const isGalaxyShortcut = (args: string) =>
    gogIds.has(/\/gameId=(\d{1,20})/i.exec(args)?.[1] ?? '');
  const folders = knownFolders();
  const exports = await Promise.all(
    USER_ASSIST_LISTS.map((list) =>
      regExport(`${USER_ASSIST}\\${list}\\Count`),
    ),
  );
  const uses = exports.flatMap((text) =>
    userAssistUses(regExportValues(text), folders),
  );
  const listed = await Promise.all(
    SHORTCUT_FOLDERS.map(async ({ guid, recursive }) => {
      const folder = folders[guid];
      const files = folder
        ? await fs.readdir(folder, { recursive }).catch(() => [])
        : [];
      return files
        .filter((file) => file.toLowerCase().endsWith('.lnk'))
        .map((file) => path.join(folder!, file));
    }),
  );
  // One per way of starting a program: shortcuts that differ in arguments
  // or start folder are offered apart, as adding keeps them apart. Usage
  // adds up across shortcuts that start it the same way, and a program's
  // own use counts toward a shortcut to it without arguments: a shortcut is
  // the better source, with the name the user knows.
  const programs: (Program & { use: Use | null })[] = [];
  const sources = [
    ...uses.map((use) => [use.path, use] as const),
    ...listed.flat().map((file) => [file, null] as const),
  ];
  for (const [source, use] of sources) {
    const isLink = source.toLowerCase().endsWith('.lnk');
    let target = source;
    let args = '';
    let cwd = '';
    if (isLink) {
      try {
        ({ target, args = '', cwd = '' } = shell.readShortcutLink(source));
      } catch {
        continue;
      }
    }
    if (!path.win32.isAbsolute(target) || !/\.exe$/i.test(target)) continue;
    target = await realPath(target);
    const known = programs.find((other) => {
      if (other.target.toLowerCase() !== target.toLowerCase()) return false;
      if (isLink && other.source.toLowerCase().endsWith('.lnk')) {
        return (
          other.args === args &&
          startFolder(other.cwd, target) === startFolder(cwd, target)
        );
      }
      return args === '' && other.args === '';
    });
    if (!known) {
      programs.push({ source, target, args, cwd, use });
      continue;
    }
    if (use) {
      known.use = known.use
        ? {
            ...known.use,
            runs: known.use.runs + use.runs,
            focusMs: known.use.focusMs + use.focusMs,
            lastRun: Math.max(known.use.lastRun, use.lastRun),
          }
        : use;
    }
    if (isLink && !known.source.toLowerCase().endsWith('.lnk')) {
      Object.assign(known, { source, args, cwd });
    }
  }
  const offered: (Program & { name: string; use: Use | null })[] = [];
  // The most used copy of each emulator; emulators aren't offered as
  // programs.
  const copies = new Map<EmulatorKind, { exe: string; use: Use | null }>();
  for (const program of programs.values()) {
    const file = path.win32.parse(program.source).name;
    if (!isOffered(program.target, file, skipped, program.args)) continue;
    if (isGalaxyShortcut(program.args)) continue;
    if (program.target.toLowerCase() === process.execPath.toLowerCase()) {
      continue;
    }
    const kind = emulatorOfExe(program.target);
    if (!kind && isInLibrary(library, program)) continue;
    const stat = await fs.stat(program.target).catch(() => null);
    if (!stat?.isFile()) continue;
    if (kind) {
      const best = copies.get(kind);
      const rank = (use: Use | null) =>
        use ?? { path: '', runs: 0, focusMs: 0, lastRun: 0 };
      if (!best || byUse(rank(program.use), rank(best.use)) < 0) {
        copies.set(kind, { exe: program.target, use: program.use });
      }
      continue;
    }
    // Named as adding it will name it.
    const name = cleanName(file) ?? file;
    offered.push({
      ...program,
      name: program.source.toLowerCase().endsWith('.lnk')
        ? name
        : await programName(program.target, name),
    });
  }
  const appUses = new Map(
    uses.filter((use) => isAppId(use.path)).map((use) => [use.path, use]),
  );
  const apps = packaged
    .filter(
      ({ appId }) => !isInLibrary(library, { target: '', args: '', appId }),
    )
    .map(({ name, appId }) => ({
      appId,
      name: cleanName(name) ?? name,
      use: appUses.get(appId) ?? null,
    }));
  const offers = [...offered, ...apps].sort((a, b) =>
    a.use && b.use
      ? byUse(a.use, b.use)
      : a.use
        ? -1
        : b.use
          ? 1
          : a.name.localeCompare(b.name),
  );
  const programChoices = await Promise.all(
    offers.map(async ({ name, use, ...program }) => {
      const id = randomUUID();
      // Windows has no file icon for a Store app; it shows its initial.
      if ('appId' in program) {
        found.set(id, { appId: program.appId, name, icon: '' });
        return {
          id,
          kind: 'program' as const,
          name,
          icon: '',
          used: use !== null,
        };
      }
      found.set(id, program);
      const icon = await app
        .getFileIcon(program.target, { size: 'large' })
        .catch(() => null);
      return {
        id,
        kind: 'program' as const,
        name,
        icon: icon && !icon.isEmpty() ? icon.toDataURL() : '',
        used: use !== null,
      };
    }),
  );
  progress('Checking Steam, Epic and GOG installations…', programChoices);
  const games = steam ? await installedSteamGames(steam) : [];
  const gameChoices = games
    .filter(
      ({ appId }) =>
        !isInLibrary(library, { target: '', args: '', steamAppId: appId }),
    )
    .map(({ appId, name, icon }) => {
      const id = randomUUID();
      const image = icon ? nativeImage.createFromPath(icon) : null;
      const game = {
        steamAppId: appId,
        name: cleanName(name) ?? name,
        icon: image && !image.isEmpty() ? image.toDataURL() : '',
      };
      found.set(id, game);
      return { id, kind: 'steam' as const, ...game, used: false };
    })
    .sort((a, b) => a.name.localeCompare(b.name))
    .map(({ steamAppId: _shown, ...choice }) => choice);
  // Read again, so a game installed since Addedami started is offered.
  epicInstalls = readEpicInstalls();
  // A manifest whose game was deleted, or is on a drive that's gone, isn't
  // an installed game.
  const installed = (
    await Promise.all(
      (await epicInstalls).map(async (install) =>
        (await exists(install.folder)) &&
        (!install.exe || (await isFile(path.join(install.folder, install.exe))))
          ? install
          : null,
      ),
    )
  ).filter((install) => install !== null);
  const epicChoices = await Promise.all(
    installed
      .filter(
        (install) =>
          !isInLibrary(library, {
            target: '',
            args: '',
            epicApp: epicAppOf(install),
          }),
      )
      .map(async (install) => {
        const id = randomUUID();
        const game = {
          epicApp: epicAppOf(install),
          name: cleanName(install.name) ?? install.app,
          icon: await epicIcon(install),
        };
        found.set(id, game);
        return {
          id,
          kind: 'epic' as const,
          name: game.name,
          icon: game.icon,
          used: false,
        };
      }),
  );
  epicChoices.sort((a, b) => a.name.localeCompare(b.name));
  const gogChoices: FoundProgram[] = [];
  for (const game of gog) {
    if (
      isInLibrary(library, {
        target: game.exe,
        args: game.args,
        cwd: game.cwd,
      }) ||
      !(await isFile(game.exe))
    ) {
      continue;
    }
    const id = randomUUID();
    found.set(id, { gog: game });
    const icon = await app
      .getFileIcon(game.exe, { size: 'large' })
      .catch(() => null);
    gogChoices.push({
      id,
      kind: 'gog',
      name: cleanName(game.name) ?? game.name,
      icon: icon && !icon.isEmpty() ? icon.toDataURL() : '',
      used: false,
    });
  }
  gogChoices.sort((a, b) => a.name.localeCompare(b.name));
  progress('Checking emulators and their games folders…', [
    ...programChoices,
    ...gameChoices,
    ...epicChoices,
    ...gogChoices,
  ]);
  // Installed ones never started from Explorer and without a shortcut, from
  // Windows' list of installed programs: the .exe their icon comes from.
  for (const key of UNINSTALL_KEYS) {
    for (const icon of regExportStrings(await regExport(key), 'DisplayIcon')) {
      const exe = iconExe(icon);
      const kind = exe && emulatorOfExe(exe);
      if (kind && !copies.has(kind) && (await exists(exe))) {
        copies.set(kind, { exe, use: null });
      }
    }
  }
  // Set-up emulators are offered only for games folders with new games.
  const emulators: FoundEmulator[] = [];
  for (const kind of Object.keys(EMULATORS) as EmulatorKind[]) {
    const setUp = emulatorPaths[kind];
    const exe = setUp ?? copies.get(kind)?.exe;
    if (!exe) continue;
    const folders: FoundFolder[] = [];
    for (const folder of await emulatorGameFolders(kind, exe)) {
      const offer = await foundFolder(kind, folder);
      if (offer) folders.push(offer);
    }
    if (setUp && folders.length === 0) continue;
    let id: string | null = null;
    if (!setUp) {
      id = randomUUID();
      found.set(id, { emulator: kind, exe });
    }
    emulators.push({
      id,
      kind,
      name: EMULATORS[kind].name,
      path: exe,
      folders,
    });
  }
  return {
    programs: [
      ...programChoices,
      ...gameChoices,
      ...epicChoices,
      ...gogChoices,
    ],
    emulators,
  };
}

/**
 * A games folder the user picks on an emulator's row, offered like a found
 * one: its offer, a reason it can't be, or null if the picker was canceled.
 */
async function pickFoundFolder(
  event: IpcMainInvokeEvent,
  kind: unknown,
): Promise<FoundFolder | string | null> {
  if (!isEmulatorKind(kind)) return null;
  const { name } = EMULATORS[kind];
  const result = await openDialog(event, {
    title: `Add a folder of ${name} games`,
    properties: ['openDirectory'],
  });
  if (result.canceled) return null;
  return (
    (await foundFolder(kind, { path: result.filePaths[0], recursive: true })) ??
    `No ${name} games in that folder that aren't in your library.`
  );
}

/**
 * Set while Get started's add is told to stop: it keeps what it added and
 * adds nothing after the item it's on.
 */
let stopFound = false;

/**
 * Adds what scans found, by ID. Programs marked as games go on the page
 * games go to; the rest land where any program does. Steam and Epic games
 * are added as if from their shortcut, launching through their launcher.
 * Emulators are set up first, then their folders' games added.
 */
async function addFound(choices: unknown): Promise<AddResult> {
  stopFound = false;
  const stopped = () => stopFound;
  if (
    !Array.isArray(choices) ||
    !choices.every(
      (choice) =>
        typeof choice?.id === 'string' && typeof choice.game === 'boolean',
    )
  ) {
    return nothingAdded();
  }
  const gamesPage = parsePages(settings?.['addedami.pages'] ?? null).games;
  const apps: string[] = [];
  const games: string[] = [];
  const storeGames: ((SteamGame | EpicGame | StoreApp) & { page?: string })[] =
    [];
  const gogs: GogGame[] = [];
  const setUps: EmulatorChoice[] = [];
  const folders: RememberedFolder[] = [];
  const seen = new Set<string>();
  for (const { id, game } of choices as { id: string; game: boolean }[]) {
    const item = found.get(id);
    if (!item || seen.has(id)) continue;
    seen.add(id);
    if ('gog' in item) gogs.push(item.gog);
    else if ('appId' in item) {
      storeGames.push(game ? { ...item, page: gamesPage } : item);
    } else if ('steamAppId' in item || 'epicApp' in item) storeGames.push(item);
    else if ('exe' in item) setUps.push(item);
    else if ('recursive' in item) folders.push(item);
    else (game ? games : apps).push(item.source);
  }
  found.clear();
  // One already set up keeps its .exe.
  await changeEmulators((now) => {
    const fresh = setUps.filter(({ emulator }) => !now[emulator]);
    if (fresh.length === 0) return now;
    return {
      ...now,
      ...Object.fromEntries(fresh.map(({ emulator, exe }) => [emulator, exe])),
    };
  });
  const first = await addFromPaths(apps, undefined, undefined, stopped);
  const second = await addFromPaths(
    games,
    undefined,
    undefined,
    stopped,
    gamesPage,
  );
  let added = 0;
  let already = 0;
  const failed: string[] = [];
  const candidates: Entry[] = [];
  for (const game of storeGames) {
    if (stopped()) break;
    candidates.push({
      id: randomUUID(),
      target: '',
      args: '',
      cwd: '',
      ...game,
    });
  }
  for (const game of gogs) {
    if (stopped()) break;
    const name = cleanName(game.name) ?? game.name;
    if (!(await isFile(game.exe))) {
      failed.push("Couldn't add " + name + ': its game file is missing.');
      continue;
    }
    const icon = await app
      .getFileIcon(game.exe, { size: 'large' })
      .catch(() => null);
    const entry: Entry = {
      id: randomUUID(),
      name,
      gogId: game.id,
      target: game.exe,
      args: game.args,
      cwd: game.cwd,
      icon: icon && !icon.isEmpty() ? icon.toDataURL() : '',
      page: gamesPage,
    };
    candidates.push({ ...entry, iconColor: await iconColorOf(entry) });
  }
  await changeLibrary((now) => {
    const fresh: Entry[] = [];
    for (const item of candidates) {
      if (isInLibrary(now, item) || isInLibrary(fresh, item)) already++;
      else fresh.push(item);
    }
    added = fresh.length;
    return added ? [...now, ...fresh] : now;
  });
  // After the games page is set, so emulator games reach their console's page.
  // One whose emulator was unticked is left: nothing would play its games.
  const total = combined([
    first,
    second,
    await addFolders(
      folders.filter(({ emulator }) => emulatorPaths[emulator]),
      undefined,
      stopped,
    ),
  ]);
  return {
    ...total,
    added: added + total.added,
    skipped: already + total.skipped,
    errors: [...failed, ...total.errors],
  };
}

/** Steam's install folder, or null if Steam isn't installed. Read once. */
const steamPath = regQuery('HKCU\\Software\\Valve\\Steam').then(
  steamPathFromReg,
);

async function serveCover(request: Request): Promise<Response> {
  const url = new URL(request.url);
  const entry = library.find((item) => item.id === url.hostname);
  if (url.pathname === '/icon') {
    const png =
      entry?.emulator === 'dolphin'
        ? await saveIconPng(entry).catch(() => null)
        : entry?.emulator
          ? await gameIconPng(entry).catch(() => null)
          : entry && !entry.steamAppId && !entry.epicApp && !entry.appId
            ? await largeIcon(entry.target)
            : null;
    return png
      ? new Response(new Uint8Array(png), {
          headers: { 'content-type': 'image/png' },
        })
      : new Response(null, { status: 404 });
  }
  const file = entry ? await coverFile(entry) : null;
  return file
    ? net.fetch(pathToFileURL(file).toString())
    : new Response(null, { status: 404 });
}

/**
 * A game's save icon from Dolphin's save data, as PNG, or null if it has no
 * save there yet. Read fresh each time, so a new save shows on next view.
 */
async function saveIconPng(entry: Entry): Promise<Buffer | null> {
  const [user, gameId] = await Promise.all([
    dolphinUserFolder(),
    readGameId(entry.target),
  ]);
  if (!user || !gameId) return null;
  const saves = await dolphinSaveFolders(user);
  const icon =
    (await wiiIcon(saves.nand, gameId)) ??
    (await gameCubeIcon(saves.gameCube, gameId));
  return icon && nativeImage.createFromBitmap(icon.bgra, icon).toPNG();
}

/**
 * The icon a game carries in its own files, as PNG, or null if it has none
 * Addedami reads: a DS banner, a 3DS SMDH, a PSP or PS3 ICON0.PNG, a Wii U
 * iconTex.tga, or a PS1 game's save icon on DuckStation's memory cards.
 */
async function gameIconPng(entry: Entry): Promise<Buffer | null> {
  const beside = (...parts: string[]) =>
    path.join(path.dirname(entry.target), '..', ...parts);
  const small = async (file: string) => {
    const stat = await fs.stat(file).catch(() => null);
    return stat?.isFile() && stat.size <= MAX_ICON_BYTES
      ? fs.readFile(file)
      : null;
  };
  const extension = path.extname(entry.target).toLowerCase();
  let icon: Icon | Buffer | null = null;
  if (entry.system === 'nds') {
    icon = await readFrom(entry.target, dsIcon);
  } else if (entry.system === 'n3ds') {
    icon = await readFrom(entry.target, n3dsIcon);
  } else if (extension === '.pbp') {
    icon = await readFrom(entry.target, pbpIcon);
  } else if (entry.system === 'psp' && extension === '.iso') {
    icon = await readFrom(entry.target, (read) =>
      isoFile(read, ['PSP_GAME', 'ICON0.PNG'], MAX_ICON_BYTES),
    );
  } else if (entry.system === 'ps3') {
    // USRDIR/EBOOT.BIN sits beside the game's ICON0.PNG.
    icon = await small(beside('ICON0.PNG'));
  } else if (entry.system === 'wiiu' && extension === '.rpx') {
    const tga = await small(beside('meta', 'iconTex.tga'));
    icon = tga && tgaImage(tga);
  } else if (entry.emulator === 'duckstation') {
    icon = await duckStationSaveIcon(entry.target);
  }
  if (!icon) return null;
  const image = Buffer.isBuffer(icon)
    ? nativeImage.createFromBuffer(icon)
    : nativeImage.createFromBitmap(icon.bgra, icon);
  return image.isEmpty() ? null : image.toPNG();
}

/**
 * A PS1 game's save icon from any of DuckStation's memory cards: a card per
 * game is named after its title in DuckStation's own list, so every card
 * is searched for a save under the game's serial. Read fresh each time.
 */
async function duckStationSaveIcon(file: string): Promise<Icon | null> {
  const [folder, serial] = await Promise.all([
    duckStationCards(),
    playStationGameSerial(file),
  ]);
  if (!folder || !serial) return null;
  const cards = await fs.readdir(folder).catch(() => []);
  for (const card of cards.filter((name) => /\.mcd$/i.test(name))) {
    const icon = await readFrom(path.join(folder, card), (read) =>
      ps1CardIcon(read, serial),
    );
    if (icon) return icon;
  }
  return null;
}

/**
 * DuckStation's memory card folder, where DuckStation looks for its data:
 * beside it when portable, else Documents if an old install made it there,
 * else local app data; then its memcards folder, unless moved in settings.
 */
async function duckStationCards(): Promise<string | null> {
  const root = await duckStationFolder(emulatorPaths.duckstation);
  if (!root) return null;
  // The folder can be moved in its settings, relative to its data folder.
  const settings = await fs
    .readFile(path.join(root, 'settings.ini'), 'utf8')
    .catch(() => '');
  const moved = iniValue(settings, 'MemoryCards', 'Directory');
  return path.resolve(root, moved ?? 'memcards');
}

const exists = (item: string) =>
  fs.stat(item).then(
    () => true,
    () => false,
  );

/**
 * DuckStation's data folder, where it looks itself: beside it when
 * portable, else Documents if an old install made it there, else local app
 * data.
 */
async function duckStationFolder(exe?: string): Promise<string | null> {
  const beside = exe ? path.dirname(exe) : null;
  const documents = path.join(app.getPath('documents'), 'DuckStation');
  const local = process.env.LOCALAPPDATA;
  return beside &&
    ((await exists(path.join(beside, 'portable.txt'))) ||
      (await exists(path.join(beside, 'settings.ini'))))
    ? beside
    : (await exists(documents))
      ? documents
      : (local && path.join(local, 'DuckStation')) || null;
}

/**
 * The folders an emulator lists its games from, in its own settings, where
 * Addedami knows them: Dolphin, DuckStation, PCSX2 and Cemu. Only folders
 * that exist; none if its settings can't be found.
 */
async function emulatorGameFolders(
  kind: EmulatorKind,
  exe: string,
): Promise<GameFolder[]> {
  const read = (file: string) => fs.readFile(file, 'utf8').catch(() => '');
  const beside = path.dirname(exe);
  let folders: GameFolder[] = [];
  if (kind === 'dolphin') {
    const user = await dolphinUserFolder(exe);
    if (user) {
      folders = dolphinGameFolders(
        await read(path.join(user, 'Config', 'Dolphin.ini')),
      );
    }
  } else if (kind === 'duckstation') {
    const root = await duckStationFolder(exe);
    if (root) {
      folders = gameListFolders(await read(path.join(root, 'settings.ini')));
    }
  } else if (kind === 'pcsx2') {
    // Portable keeps everything beside the .exe, else Documents\PCSX2.
    const portable =
      (await exists(path.join(beside, 'portable.ini'))) ||
      (await exists(path.join(beside, 'portable.txt')));
    const root = portable
      ? beside
      : path.join(app.getPath('documents'), 'PCSX2');
    folders = gameListFolders(await read(path.join(root, 'inis', 'PCSX2.ini')));
  } else if (kind === 'cemu') {
    // Cemu 2 keeps settings in a portable folder beside it, else AppData;
    // Cemu 1 kept them beside the .exe.
    for (const file of [
      path.join(beside, 'portable', 'settings.xml'),
      path.join(app.getPath('appData'), 'Cemu', 'settings.xml'),
      path.join(beside, 'settings.xml'),
    ]) {
      const xml = await read(file);
      if (xml) {
        folders = cemuGameFolders(xml);
        break;
      }
    }
  }
  // Listed twice, once recursive: the recursive listing wins.
  const found = new Map<string, boolean>();
  for (const { path: folder, recursive } of folders) {
    // A relative one depends on where the emulator runs from; skipped.
    if (!path.win32.isAbsolute(folder)) continue;
    const stat = await fs.stat(folder).catch(() => null);
    if (!stat?.isDirectory()) continue;
    // Its long path, as adding uses, so an 8.3 folder's games are seen as
    // already in the library.
    const key = await realPath(folder);
    found.set(key, recursive || (found.get(key) ?? false));
  }
  return Array.from(found, ([folder, recursive]) => ({
    path: folder,
    recursive,
  }));
}

/**
 * Dolphin's user folder, looked for where Dolphin itself looks: beside it
 * when portable or set to keep its settings there, then the folder in its
 * registry key, which Dolphin writes on first run, then the defaults.
 */
async function dolphinUserFolder(
  exe = emulatorPaths.dolphin,
): Promise<string | null> {
  const reg = await regQuery('HKCU\\Software\\Dolphin Emulator');
  const portable =
    exe &&
    (Number(regValue(reg, 'LocalUserConfig')) > 0 ||
      (await fs.stat(path.join(path.dirname(exe), 'portable.txt')).then(
        (s) => s.isFile(),
        () => false,
      )));
  if (exe && portable) {
    return path.join(path.dirname(exe), 'User');
  }
  const configured = regValue(reg, 'UserConfigPath');
  if (configured && path.win32.isAbsolute(configured)) return configured;
  // Documents was Dolphin's default before AppData, and still wins if present.
  for (const folder of [
    path.join(app.getPath('documents'), 'Dolphin Emulator'),
    path.join(app.getPath('appData'), 'Dolphin Emulator'),
  ]) {
    if (
      await fs.stat(folder).then(
        (s) => s.isDirectory(),
        () => false,
      )
    ) {
      return folder;
    }
  }
  return null;
}

/**
 * Where Dolphin keeps saves: its Wii NAND, and the folders its GameCube
 * memory cards and GCI folders are in. Each may be moved in Dolphin.ini; a
 * card's file name gets the region added, so its whole folder is searched.
 */
async function dolphinSaveFolders(user: string) {
  const ini = await fs
    .readFile(path.join(user, 'Config', 'Dolphin.ini'), 'utf8')
    .catch(() => '');
  const setting = (section: string, key: string) => {
    const value = iniValue(ini, section, key);
    return value ? path.resolve(user, value) : null;
  };
  const gameCube = [
    path.join(user, 'GC'),
    ...['MemcardAPath', 'MemcardBPath'].map((key) => {
      const card = setting('Core', key);
      return card && path.dirname(card);
    }),
    setting('Core', 'GCIFolderAPath'),
    setting('Core', 'GCIFolderBPath'),
  ].filter((folder) => folder !== null);
  return {
    nand: setting('General', 'NANDRootPath') ?? path.join(user, 'Wii'),
    gameCube: [...new Set(gameCube)],
  };
}

async function wiiIcon(nand: string, gameId: string): Promise<Icon | null> {
  // Disc games, then WiiWare and Virtual Console.
  for (const type of ['00010000', '00010001']) {
    const banner = await fs
      .readFile(
        path.join(
          nand,
          'title',
          type,
          wiiTitleFolder(gameId),
          'data',
          'banner.bin',
        ),
      )
      .catch(() => null);
    const icon = banner && wiiSaveIcon(banner);
    if (icon) return icon;
  }
  return null;
}

/** The icon of the game's first save on a memory card or in a GCI folder. */
async function gameCubeIcon(
  folders: string[],
  gameId: string,
): Promise<Icon | null> {
  if (gameId.length !== 6) return null;
  const files = new Set<string>();
  for (const folder of folders) {
    for (const file of await gameCubeSaveFiles(folder)) files.add(file);
  }
  for (const file of files) {
    const handle = await fs.open(file, 'r').catch(() => null);
    if (!handle) continue;
    const read = async (start: number, length: number) => {
      const bytes = Buffer.alloc(length);
      const { bytesRead } = await handle.read(bytes, 0, length, start);
      return bytes.subarray(0, bytesRead);
    };
    try {
      // A .gci is one save: its directory entry, then its data.
      const saves = file.toLowerCase().endsWith('.gci')
        ? [{ entry: await read(0, ENTRY), start: ENTRY }]
        : cardEntries(await read(0, 3 * BLOCK)).map((entry) => ({
            entry,
            start: saveSpan(entry).start,
          }));
      for (const { entry, start } of saves) {
        if (entry.length < ENTRY || saveGameId(entry) !== gameId) continue;
        const icon = gcSaveIcon(
          entry,
          await read(start, saveSpan(entry).length),
        );
        if (icon) return icon;
      }
    } finally {
      await handle.close();
    }
  }
  return null;
}

/** Memory card images (GC/MemoryCardA.USA.raw) and GCI folder saves. */
async function gameCubeSaveFiles(folder: string, depth = 0) {
  const found: string[] = [];
  const items = await fs
    .readdir(folder, { withFileTypes: true })
    .catch(() => []);
  for (const item of items) {
    const full = path.join(folder, item.name);
    if (item.isDirectory() && depth < 2) {
      found.push(...(await gameCubeSaveFiles(full, depth + 1)));
    } else if (item.isFile() && /\.(raw|gci)$/i.test(item.name)) {
      found.push(full);
    }
  }
  return found;
}

/**
 * Where the cover the user chose for an entry is kept. Null for an ID that
 * isn't safe in a file name, which only a hand-edited library could hold.
 */
function customCoverFile(id: string, version?: string): string | null {
  if (!/^[\w-]{1,64}$/.test(id) || (version && !/^\d{1,20}$/.test(version)))
    return null;
  const name = version ? id + '.' + version + '.png' : id + '.png';
  return path.join(app.getPath('userData'), 'covers', 'custom', name);
}

// Older profiles stored a single image per entry. New saves publish a fresh
// image through the library so a failed save cannot replace its previous art.
async function discardCover(entry: Entry) {
  if (!entry.cover) return;
  for (const version of [entry.cover, undefined]) {
    const file = customCoverFile(entry.id, version);
    if (file) await fs.rm(file, { force: true }).catch(() => {});
  }
}
let lastCoverVersion = 0;
/**
 * Makes an image the entry's cover. Only a copy is kept, scaled to at most
 * twice the widest case (300px), so the original can move or go. PNG keeps
 * a transparent background, which JPEG would turn black.
 * Resolves to the library, an error to show, or null if canceled.
 */
async function chooseCover(
  event: IpcMainInvokeEvent,
  id: unknown,
): Promise<Entry[] | string | null> {
  const entry = library.find((item) => item.id === id);
  const version = String(
    (lastCoverVersion = Math.max(Date.now(), lastCoverVersion + 1)),
  );
  const target = entry && customCoverFile(entry.id, version);
  if (!entry || !target) return null;
  const result = await openDialog(event, {
    title: `Choose a cover for ${entry.name}`,
    defaultPath: app.getPath('pictures'),
    properties: ['openFile'],
    filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'bmp'] }],
  });
  const file = result.filePaths[0];
  if (result.canceled || !file) return null;
  const stat = await fs.stat(file).catch(() => null);
  if (!stat?.isFile()) return `Couldn't find ${path.basename(file)}.`;
  if (stat.size > 50 * 1024 * 1024) {
    return `${path.basename(file)} is too large for a cover.`;
  }
  let image = nativeImage.createFromPath(file);
  if (image.isEmpty()) {
    return `${path.basename(file)} couldn't be read as an image.`;
  }
  const { width, height } = image.getSize();
  const scale = Math.min(1, 600 / width, 900 / height);
  if (scale < 1) {
    image = image.resize({
      width: Math.round(width * scale),
      height: Math.round(height * scale),
      quality: 'best',
    });
  }
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(target, image.toPNG(), { flag: 'wx' });
  let old: Entry | undefined;
  try {
    const next = await changeLibrary((now) => {
      old = now.find((item) => item.id === entry.id);
      if (!old) return now;
      return now.map((item) =>
        item === old ? { ...item, cover: version } : item,
      );
    });
    if (old) await discardCover(old);
    else await fs.rm(target, { force: true });
    return next;
  } catch (error) {
    await fs.rm(target, { force: true }).catch(() => {});
    throw error;
  }
}

/** Drops the entry's chosen cover, so its own art (if any) shows again. */
/**
 * Goes back to the entry's own cover: drops one chosen by hand, and a port's
 * pick of console, so its sharpest shows again.
 */
async function resetCover(id: unknown): Promise<Entry[]> {
  const entry = library.find((item) => item.id === id);
  if (!entry?.cover && !entry?.coverSystem) return library;
  // The entry lets go of the file before it's deleted, so a failed save
  // never leaves it pointing at nothing.
  await changeLibrary((now) =>
    now.map((item) => {
      if (item.id !== entry.id) return item;
      const { cover: _cover, coverSystem: _system, ...rest } = item;
      return rest;
    }),
  );
  await discardCover(entry);
  return library;
}

/** Shows a port with its game's cover from the console the user picked. */
async function coverFrom(id: unknown, system: unknown): Promise<Entry[]> {
  const entry = library.find((item) => item.id === id);
  if (!entry || !isSystemId(system)) return library;
  let previous: Entry | undefined;
  const next = await changeLibrary((now) =>
    now.map((item) => {
      if (item.id !== entry.id) return item;
      previous = item;
      const { cover: _old, ...rest } = item;
      return { ...rest, coverSystem: system };
    }),
  );
  if (previous) await discardCover(previous);
  return next;
}

/**
 * The consoles a program is a port of, sharpest first, each with where its
 * cover may be. A known port always; any other program only on a games
 * page, so an app is never matched to a game by its name.
 */
/** Null if a console's DAT couldn't be fetched, so the lookup can't say. */
async function portChoices(
  entry: Entry,
  signal?: AbortSignal,
): Promise<PortChoice[] | null> {
  if (entry.emulator || entry.steamAppId || entry.epicApp || entry.appId) {
    return [];
  }
  const lookup = portLookup(entry);
  const pages = parsePages(settings?.['addedami.pages'] ?? null);
  const onGamesPage =
    pages.split && pageKind(pages, pageOf(entry, pages)) === 'games';
  if (!lookup.known && !onGamesPage) return [];
  const id = `${lookup.keys.join('|')}/${lookup.systems.join('|')}`;
  let choices = portsFound.get(id);
  if (!choices && signal) return findPort(lookup, signal).catch(() => null);
  if (!choices) {
    choices = findPort(lookup);
    // A console's DAT that couldn't be fetched may hold it: look again.
    choices.catch(() => portsFound.delete(id));
    portsFound.set(id, choices);
  }
  return choices.catch(() => null);
}

type PortChoice = { system: LibretroSystem; keys: string[] };

/** What each lookup found, kept for the run once every DAT was read. */
const portsFound = new Map<string, Promise<PortChoice[]>>();

/** Throws if a console's DAT couldn't be read. */
async function findPort(
  lookup: ReturnType<typeof portLookup>,
  signal?: AbortSignal,
) {
  const matches = new Map<LibretroSystem, PortChoice>();
  let failed = false;
  await eachLimited(lookup.systems, 2, async (system) => {
    if (failed || signal?.aborted) return;
    try {
      const index = await datIndexOf(system);
      const key = lookup.keys.find((k) => index.has(k));
      if (key)
        matches.set(system, {
          system,
          keys: portCoverKeys(system, key, datSerials(index, index.get(key)!)),
        });
    } catch (error) {
      failed = true;
      throw error;
    }
  });
  return lookup.systems.flatMap((system) => matches.get(system) ?? []);
}

/** The first of a game's cover keys that has a cover. */
async function firstCover(
  keys: string[],
  signal?: AbortSignal,
): Promise<string | null> {
  for (const key of keys) {
    if (signal?.aborted) return null;
    const cover = await downloadedCover(key);
    if (cover) return cover;
  }
  return null;
}

/** A port's cover: from the console picked, else the sharpest there is. */
async function portCover(entry: Entry): Promise<string | null> {
  const choices = (await portChoices(entry)) ?? [];
  const picked = choices.find((choice) => choice.system === entry.coverSystem);
  for (const choice of picked ? [picked, ...choices] : choices) {
    const cover = await firstCover(choice.keys);
    if (cover) return cover;
  }
  return null;
}

/**
 * The consoles whose cover a port can show, for Change cover, and the one
 * it shows now (null with a cover chosen by hand). `failed` says the
 * catalog couldn't be reached, so there may be more.
 */
const coverMenus = new Map<string, AbortController>();
async function coverChoices(id: unknown) {
  const entry = library.find((item) => item.id === id);
  if (!entry) return { systems: [], current: null, failed: false };
  coverMenus.get(entry.id)?.abort();
  const controller = new AbortController();
  coverMenus.set(entry.id, controller);
  try {
    return await choicesFor(entry, controller.signal);
  } finally {
    if (coverMenus.get(entry.id) === controller) coverMenus.delete(entry.id);
  }
}
async function choicesFor(entry: Entry, signal: AbortSignal) {
  const looked = await portChoices(entry, signal);
  const choices = looked ?? [];
  const has = new Set<SystemId>();
  await eachLimited(choices, 2, async (choice) => {
    if (await firstCover(choice.keys, signal)) has.add(choice.system);
  });
  const systems = choices
    .filter((choice) => has.has(choice.system))
    .map((choice) => choice.system);
  const current = entry?.cover
    ? null
    : (systems.find((system) => system === entry?.coverSystem) ??
      systems[0] ??
      null);
  return { systems, current, failed: looked === null };
}

async function coverFile(entry: Entry): Promise<string | null> {
  const version = entry.cover && customCoverFile(entry.id, entry.cover);
  const custom =
    version && (await isFile(version))
      ? version
      : entry.cover
        ? customCoverFile(entry.id)
        : null;
  if (
    custom &&
    (await fs.stat(custom).then(
      (s) => s.isFile(),
      () => false,
    ))
  ) {
    return custom;
  }
  if (entry.steamAppId) {
    const steam = await steamPath;
    return steam ? findSteamCover(steam, entry.steamAppId) : null;
  }
  if (entry.epicApp) return epicCover(entry);
  if (entry.appId) return null;
  if (!entry.emulator) {
    return (
      (await riotCover(entry)) ??
      (await epicCover(entry)) ??
      (await portCover(entry))
    );
  }
  const game = await coverGame(entry);
  const cover = game && (await downloadedCover(game));
  if (cover) return cover;
  // A game whose ID can't be read (a CHD, say), or found nothing, may be
  // named after its game.
  const named =
    entry.system && isLibretroSystem(entry.system)
      ? nameKey(path.parse(entry.target).name)
      : null;
  return named ? downloadedCover(`${entry.system}/${named}`) : null;
}

/**
 * Where a game's cover is filed, as `platform/ID`, or null if Addedami has
 * no source for it or can't read its ID. The ID comes from the game file
 * (a cartridge's is its checksum), or for Wii U and PS3 from the files
 * Nintendo and Sony keep beside it. A Wii U disc's product code is matched
 * to its full ID in libretro's Wii U DAT.
 */
async function coverGame(entry: Entry): Promise<string | null> {
  const beside = (...parts: string[]) =>
    path.join(path.dirname(entry.target), '..', ...parts);
  let found: [CoverPlatform | LibretroSystem, string | null] | null = null;
  if (entry.emulator === 'dolphin') {
    found = ['wii', await readGameId(entry.target)];
  } else if (entry.system === 'nds' || entry.system === 'n3ds') {
    const head = (await readHead(entry.target)) ?? Buffer.alloc(0);
    found =
      entry.system === 'nds'
        ? ['ds', dsGameCode(head)]
        : ['3ds', n3dsGameCode(head)];
  } else if (entry.system === 'wiiu' && /\.rpx$/i.test(entry.target)) {
    // A game kept as folders: code/<game>.rpx beside meta/meta.xml.
    const xml = await fs
      .readFile(beside('meta', 'meta.xml'), 'utf8')
      .catch(() => '');
    found = ['wiiu', wiiuGameId(xml)];
  } else if (entry.system === 'wiiu' && /\.wu[dx]$/i.test(entry.target)) {
    const code = await readFrom(entry.target, wiiuProductCode);
    found = ['wiiu', code && (await wiiuDiscId(code))];
  } else if (entry.system === 'ps3') {
    // USRDIR/EBOOT.BIN sits beside the game's PARAM.SFO.
    const sfo = await fs
      .readFile(beside('PARAM.SFO'))
      .catch(() => Buffer.alloc(0));
    const id = sfoString(sfo, 'TITLE_ID');
    found = ['ps3', id && /^[A-Z]{4}\d{5}$/.test(id) ? id : null];
  } else if (entry.system === 'ps1' || entry.system === 'ps2') {
    found = [entry.system, await playStationGameSerial(entry.target)];
  } else if (entry.system === 'gba' || entry.system === 'n64') {
    const head = (await readHead(entry.target)) ?? Buffer.alloc(0);
    found =
      entry.system === 'gba'
        ? ['gba', gbaGameCode(head)]
        : ['n64', n64GameCode(head)];
  } else if (entry.system === 'psp') {
    const sfo =
      path.extname(entry.target).toLowerCase() === '.pbp'
        ? await readFrom(entry.target, pbpParams)
        : await readFrom(entry.target, (read) =>
            isoFile(read, ['PSP_GAME', 'PARAM.SFO'], MAX_ICON_BYTES),
          );
    found = ['psp', pspSerial(sfo && sfoString(sfo, 'DISC_ID'))];
  } else if (entry.system === 'saturn' || entry.system === 'dreamcast') {
    const image = await discImage(entry.target);
    found = [entry.system, image ? await readFrom(image, segaSerial) : null];
  } else if (entry.system && isCartridge(entry.system)) {
    const stat = await fs.stat(entry.target).catch(() => null);
    // The largest cartridges (SNES, Genesis, Jaguar) are 6 MB.
    const rom =
      stat?.isFile() && stat.size <= 16 * 1024 * 1024
        ? await fs.readFile(entry.target).catch(() => null)
        : null;
    found = [entry.system, rom && romCrc(entry.system, rom)];
  } else if (entry.system === 'xbox' || entry.system === 'xbox360') {
    const id = await readFrom(entry.target, xboxTitleId);
    found =
      entry.system === 'xbox'
        ? ['xbox', xboxSerial(id)]
        : ['xbox360', id ? id.toString(16).padStart(8, '0') : null];
  }
  return found?.[1] ? `${found[0]}/${found[1]}` : null;
}

/**
 * A PS1 or PS2 game's serial (SLUS-00594): from its disc's SYSTEM.CNF, or
 * the PARAM.SFO of a PS1 game converted for the PSP. Null for compressed
 * images such as CHD, which hide it.
 */
async function playStationGameSerial(file: string): Promise<string | null> {
  if (path.extname(file).toLowerCase() === '.pbp') {
    const sfo = await readFrom(file, pbpParams);
    const id = sfo && sfoString(sfo, 'DISC_ID');
    return id && /^[A-Z]{4}\d{5}$/.test(id)
      ? `${id.slice(0, 4)}-${id.slice(4)}`
      : null;
  }
  const image = await discImage(file);
  return image ? readFrom(image, playStationSerial) : null;
}

const downloadedCover = coverLookup(downloadCover);

/** The games the Riot Client installed, from its metadata. Read once. */
const riotInstalls = (async () => {
  const root = path.join(
    process.env.ProgramData ?? 'C:\\ProgramData',
    'Riot Games',
    'Metadata',
  );
  const folders = await fs.readdir(root).catch(() => []);
  const installs = await Promise.all(
    folders.map(async (name) =>
      riotInstall(
        name,
        await fs
          .readFile(
            path.join(root, name, `${name}.product_settings.yaml`),
            'utf8',
          )
          .catch(() => ''),
      ),
    ),
  );
  return installs.filter((install) => install !== null);
})();

/** A Riot game's library card, for a Riot shortcut or a game it installed. */
async function riotCover(entry: Entry): Promise<string | null> {
  const game = riotProductOf(entry, await riotInstalls);
  return game && downloadedRiotCover(`${game.product}.${game.patchline}`);
}

const downloadedRiotCover = coverLookup(downloadRiotCover);

/** The Riot Client's public config, fetched once a run. */
let riotConfig: Promise<unknown> | null = null;

const RIOT_DAYS = 30;

/**
 * Downloads a Riot game's card to the covers folder, and again once it's 30
 * days old: Riot changes it with each season. An old one is still used
 * while a new one can't be fetched. Throws if there's none and Riot can't be
 * reached, so it's tried again later.
 */
async function downloadRiotCover(key: string): Promise<string | null> {
  const [product, patchline] = key.split('.');
  const file = path.join(
    app.getPath('userData'),
    'covers',
    `riot-${product}-${patchline}.jpg`,
  );
  const stat = await fs.stat(file).catch(() => null);
  if (stat && (Date.now() - stat.mtimeMs) / 86_400_000 < RIOT_DAYS) {
    return file;
  }
  try {
    riotConfig ??= fetchJson(RIOT_CONFIG);
    const config = await riotConfig.catch((error) => {
      riotConfig = null;
      throw error;
    });
    const manifest = riotThemeManifest(config, { product, patchline });
    const card = manifest && riotCardUrl(await fetchJson(manifest), manifest);
    const image = card && (await fetchImage(card));
    if (!image) return stat ? file : null;
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, image.toJPEG(90));
    return file;
  } catch (error) {
    if (stat) return file;
    throw error;
  }
}

/** JSON from the web. Throws if the host doesn't answer or it won't parse. */
async function fetchJson(url: string): Promise<unknown> {
  const response = await net.fetch(url, {
    redirect: 'error',
    signal: AbortSignal.timeout(20_000),
  });
  const text = response.ok ? await response.text() : '';
  if (!text || text.length > 4 * 1024 * 1024) {
    throw new Error(`Nothing usable from ${new URL(url).host}`);
  }
  return JSON.parse(text);
}

const EPIC_DATA = path.join(
  process.env.ProgramData ?? 'C:\\ProgramData',
  'Epic',
  'EpicGamesLauncher',
  'Data',
);

/** The games the Epic Games Launcher installed, from its manifests. */
async function readEpicInstalls() {
  const root = path.join(EPIC_DATA, 'Manifests');
  const names = await fs.readdir(root).catch(() => []);
  const installs = await Promise.all(
    names
      .filter((name) => name.toLowerCase().endsWith('.item'))
      .map((name) =>
        fs
          .readFile(path.join(root, name), 'utf8')
          .then((text) => epicInstall(JSON.parse(text)))
          .catch(() => null),
      ),
  );
  return installs.filter((install): install is EpicInstall => !!install);
}

/** Read once, and again when Get started looks for games. */
let epicInstalls = readEpicInstalls();

/** An installed Epic game's icon, from its .exe; '' if there's none. */
async function epicIcon(game: EpicInstall | null): Promise<string> {
  const icon = game?.exe
    ? await app
        .getFileIcon(path.join(game.folder, game.exe), { size: 'large' })
        .catch(() => null)
    : null;
  return icon && !icon.isEmpty() ? icon.toDataURL() : '';
}

/** The launcher's catalog, with each game's store art. Read once. */
const epicItems = fs
  .readFile(path.join(EPIC_DATA, 'Catalog', 'catcache.bin'), 'utf8')
  .then(epicCatalog, () => []);

/** An Epic game's tall store art, for it or a program in its folder. */
async function epicCover(entry: Entry): Promise<string | null> {
  const installs = await epicInstalls;
  const game = entry.epicApp
    ? epicItemOf(entry.epicApp, installs)
    : epicGameOf(entry.target, installs);
  const url = game && epicBoxArt(await epicItems, game);
  return url && downloadedEpicCover(url);
}

/**
 * Downloads Epic art once, named by its address: Epic gives new art (a new
 * Fortnite season) a new one, so it's fetched again.
 */
async function downloadEpicCover(url: string): Promise<string | null> {
  const name = createHash('sha256').update(url).digest('hex').slice(0, 32);
  const file = path.join(app.getPath('userData'), 'covers', `epic-${name}.jpg`);
  if (await exists(file)) return file;
  const image = await fetchImage(url);
  if (!image) return null;
  await fs.mkdir(path.dirname(file), { recursive: true });
  await fs.writeFile(file, image.toJPEG(90));
  return file;
}

const downloadedEpicCover = coverLookup(downloadEpicCover);

/**
 * Downloads a game's cover once and keeps it in the covers folder. A Wii or
 * GameCube game's full case scan is preferred for its resolution; its front
 * is the right-hand part, about 0.7 of its height wide. Throws if the host
 * can't be reached, so the cover is tried again later instead of settling
 * for none.
 */
async function downloadCover(game: string): Promise<string | null> {
  const [platform, id] = game.split('/') as [
    CoverPlatform | LibretroSystem,
    string,
  ];
  // Wii and GameCube covers came first and keep their plain names.
  const name = platform === 'wii' ? id : `${platform}-${id}`;
  const file = path.join(app.getPath('userData'), 'covers', `${name}.jpg`);
  if (
    await fs.stat(file).then(
      (s) => s.isFile(),
      () => false,
    )
  )
    return file;
  for await (const { url, full } of coverUrlsFor(platform, id)) {
    let image = await fetchImage(url);
    if (!image) continue;
    if (full) {
      const { width, height } = image.getSize();
      const front = Math.round(height * 0.7);
      image = image.crop({ x: width - front, y: 0, width: front, height });
    }
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, image.toJPEG(90));
    return file;
  }
  return null;
}

/**
 * Where a game's cover may be, best first. PS1 and PS2 games the xlenore
 * sets miss may be in libretro's; its DAT is only fetched for those.
 */
async function* coverUrlsFor(
  platform: CoverPlatform | LibretroSystem,
  id: string,
) {
  if (isCoverPlatform(platform) && !isNameKey(id)) {
    yield* coverUrls(platform, id);
  }
  if (isLibretroSystem(platform)) yield* await libretroUrls(platform, id);
}

/**
 * An image from the web, or null if there's none at that address. Throws
 * if the host doesn't answer. A libretro thumbnail kept as a link is
 * followed once, to the file beside it that it names.
 */
async function fetchImage(
  url: string,
  follow = true,
): Promise<NativeImage | null> {
  // No redirects: a reply only counts from the host the address names.
  const response = await net
    .fetch(url, { redirect: 'error', signal: AbortSignal.timeout(20_000) })
    .catch(() => null);
  if (!response || response.status >= 500 || response.status === 429) {
    throw new Error(`No answer from ${new URL(url).host}`);
  }
  const type = response.headers.get('content-type') ?? '';
  if (follow && response.ok && type.startsWith('text/plain')) {
    const linked = linkedThumbnail(await response.text());
    return linked
      ? fetchImage(new URL(encodeURIComponent(linked), url).href, false)
      : null;
  }
  // Riot serves its art untyped; the bytes must still decode as an image.
  if (!['image/png', 'image/jpeg', 'binary/octet-stream'].includes(type)) {
    return null;
  }
  const bytes = await bodyUpTo(response, 8 * 1024 * 1024);
  if (!bytes) return null;
  const image = nativeImage.createFromBuffer(bytes);
  return image.isEmpty() ? null : image;
}

/** Each console's DAT, as serials and the games carrying them, once a run. */
const datIndexes = new Map<LibretroSystem, Promise<Map<string, string[]>>>();

// Every console's index together is about 100 MB, so they're dropped a
// minute after the last lookup; the DATs stay on disk.
let dropIndexes: ReturnType<typeof setTimeout> | undefined;

function datIndexOf(system: LibretroSystem) {
  clearTimeout(dropIndexes);
  dropIndexes = setTimeout(() => datIndexes.clear(), 60_000);
  let index = datIndexes.get(system);
  if (!index) {
    index = loadDat(system).then((dat) => datIndex(system, dat));
    // A DAT that couldn't be fetched is tried again on the next lookup.
    index.catch(() => datIndexes.delete(system));
    datIndexes.set(system, index);
  }
  return index;
}

/** Where libretro may have a game's box art, by its serial or name key. */
async function libretroUrls(
  system: LibretroSystem,
  serial: string,
): Promise<{ url: string; full: boolean }[]> {
  const games = await datIndexOf(system);
  const keys = isNameKey(serial) ? [serial] : serialForms(system, serial);
  const names = keys.flatMap((key) => games.get(key) ?? []);
  return namesToTry(names).map((name) => ({
    url: thumbnailUrl(system, name),
    full: false,
  }));
}

/** Wii U GameTDB IDs by product code, built once a run from the DAT. */
let wiiuIdsByCode: Promise<Map<string, string>> | null = null;

async function wiiuDiscId(code: string): Promise<string | null> {
  wiiuIdsByCode ??= loadDat('wiiu').then(wiiuIds);
  // A DAT that couldn't be fetched is tried again on the next lookup.
  const ids = await wiiuIdsByCode.catch(() => (wiiuIdsByCode = null));
  return ids?.get(code) ?? null;
}

const DAT_DAYS = 90;
/** A lookup can want a dozen consoles' DATs; two download at a time. */
const datDownloads = limiter(2);

/**
 * A console's DAT from libretro's database, kept in the dats folder and
 * fetched again once it's 90 days old, so games dumped since are found.
 * An old one is still used while a new one can't be fetched. Throws if
 * there's none.
 */
async function loadDat(system: LibretroSystem): Promise<string> {
  const file = path.join(app.getPath('userData'), 'dats', `${system}.dat`);
  const stat = await fs.stat(file).catch(() => null);
  const kept = stat && (await fs.readFile(file, 'utf8').catch(() => null));
  const age = stat ? (Date.now() - stat.mtimeMs) / 86_400_000 : Infinity;
  if (kept && age < DAT_DAYS) return kept;
  const body = await datDownloads(async () => {
    const response = await net
      .fetch(datUrl(system), {
        redirect: 'error',
        signal: AbortSignal.timeout(60_000),
      })
      .catch(() => null);
    return response?.ok
      ? bodyUpTo(response, 32 * 1024 * 1024).catch(() => null)
      : null;
  });
  const text = body?.toString('utf8');
  if (!text || !text.includes('game (')) {
    if (kept) return kept;
    throw new Error(`No ${system} DAT`);
  }
  await fs.mkdir(path.dirname(file), { recursive: true });
  await fs.writeFile(file, text);
  return text;
}

/**
 * A handler for a call that takes nothing. The bridge passes on whatever
 * the page gave, so a call with arguments is refused rather than ignored.
 */
function noArgs<T>(handler: () => T) {
  return (_event: IpcMainInvokeEvent, ...args: unknown[]) => {
    if (args.length > 0) throw new Error('This call takes no arguments.');
    return handler();
  };
}

function registerIpc() {
  ipcMain.handle(
    'settings:get',
    noArgs(() => settings),
  );
  ipcMain.handle(
    'settings:set',
    async (_event, key: unknown, value: unknown) => {
      await changeSettings((now) => withSetting(now, key, value) ?? now);
      if (key === 'addedami.theme') applyTheme();
    },
  );
  // Null when not installed, as in development: there's no Update.exe.
  // Windows' own Startup apps switch counts, so read whether it will run.
  ipcMain.handle(
    'startup:get',
    noArgs(async () =>
      (await isFile(loginItem.path))
        ? app.getLoginItemSettings(loginItem).executableWillLaunchAtLogin
        : null,
    ),
  );
  ipcMain.handle('startup:set', async (_event, on: unknown) => {
    if (typeof on !== 'boolean' || !(await isFile(loginItem.path))) return null;
    app.setLoginItemSettings({ ...loginItem, openAtLogin: on, enabled: on });
    return app.getLoginItemSettings(loginItem).executableWillLaunchAtLogin;
  });
  ipcMain.handle(
    'library:list',
    noArgs(() => library),
  );
  ipcMain.handle('discover:find', noArgs(scan));
  ipcMain.handle('discover:pick-folder', pickFoundFolder);
  ipcMain.handle('discover:own-folders', (_event, kind: unknown) =>
    ownFolders(kind),
  );
  ipcMain.handle('discover:add', (_event, choices: unknown) =>
    saved(addFound(choices)),
  );
  ipcMain.handle(
    'discover:stop',
    noArgs(() => {
      stopFound = true;
    }),
  );
  // Steam and Epic games come as the .url shortcuts they put on the desktop.
  ipcMain.handle('library:add-programs', (event, source: unknown) => {
    const store =
      source === 'steam' ? 'Steam' : source === 'epic' ? 'Epic' : null;
    if (!store && source !== 'programs' && source !== 'pc-game') {
      return nothingAdded();
    }
    return saved(
      pickAndAdd(
        event,
        store
          ? {
              title: `Add ${store === 'Epic' ? 'an Epic' : 'a Steam'} game`,
              defaultPath: app.getPath('desktop'),
              properties: ['openFile', 'multiSelections'],
              filters: [
                { name: `${store} game shortcuts`, extensions: ['url'] },
              ],
            }
          : {
              title: source === 'pc-game' ? 'Add a PC game' : 'Add a program',
              defaultPath: app.getPath('desktop'),
              properties: ['openFile', 'multiSelections'],
              // Steam and Epic games come as .url shortcuts.
              filters: [
                {
                  name: 'Programs and shortcuts',
                  extensions: ['exe', 'lnk', 'url'],
                },
              ],
            },
      ),
    );
  });
  ipcMain.handle('emulators:list', noArgs(emulatorList));
  ipcMain.handle('emulators:choose', async (event, kind: unknown) => {
    if (!isEmulatorKind(kind)) return emulatorList();
    const result = await openDialog(event, {
      title: `Find ${EMULATORS[kind].name}'s .exe`,
      defaultPath: emulatorPaths[kind] ?? app.getPath('desktop'),
      properties: ['openFile'],
      filters: [{ name: 'Programs', extensions: ['exe'] }],
    });
    if (!result.canceled) {
      const exe = result.filePaths[0];
      await changeEmulators((now) => ({ ...now, [kind]: exe }));
    }
    return emulatorList();
  });
  // `system` is set on a console page: only that console's games are added.
  ipcMain.handle(
    'emulators:add-files',
    async (event, kind: unknown, system: unknown) => {
      if (!isEmulatorKind(kind) || !emulatorPaths[kind]) {
        return nothingAdded(['Set up the emulator first.']);
      }
      const page = pageConsole(kind, system);
      if (system !== undefined && !page) return nothingAdded();
      // Where the last of its games was added from, likely where the rest are.
      const last = library.findLast((item) => item.emulator === kind);
      const result = await openDialog(event, {
        title: `Add ${page ? SYSTEMS[page].name : EMULATORS[kind].name} games`,
        defaultPath: last?.cwd ?? path.dirname(emulatorPaths[kind]),
        properties: ['openFile', 'multiSelections'],
        filters: [gameFilter(kind, page)],
      });
      if (result.canceled) return nothingAdded();
      return saved(
        page
          ? addForConsole(result.filePaths, kind, page)
          : addFromPaths(result.filePaths, kind),
      );
    },
  );
  ipcMain.handle('folders:list', noArgs(folderList));
  // `system` is the console page it's added on, if any.
  ipcMain.handle(
    'folders:add',
    async (event, kind: unknown, system: unknown) => {
      const done = async (result: AddResult) => ({
        ...result,
        folders: await folderList(),
      });
      if (!isEmulatorKind(kind) || !emulatorPaths[kind]) {
        return done(nothingAdded(['Set up the emulator first.']));
      }
      const page = pageConsole(kind, system);
      if (system !== undefined && !page) return done(nothingAdded());
      const name = page ? SYSTEMS[page].name : EMULATORS[kind].name;
      const result = await openDialog(event, {
        title: `Add folders of ${name} games`,
        defaultPath: path.dirname(emulatorPaths[kind]),
        properties: ['openDirectory', 'multiSelections'],
      });
      if (result.canceled) return done(nothingAdded());
      const folders = result.filePaths.map((folder) => ({
        emulator: kind,
        path: folder,
        recursive: true,
      }));
      return done(await saved(addFolders(folders, page)));
    },
  );
  ipcMain.handle(
    'folders:remove',
    async (_event, file: unknown, kind: unknown, games: unknown) => {
      await removeFolder(file, kind, games);
      return { library, folders: await folderList() };
    },
  );
  ipcMain.handle(
    'folders:rescan',
    noArgs(() => saved(rescanFolders())),
  );
  // Lets a folder's removed games come back, and adds them.
  ipcMain.handle(
    'folders:restore',
    async (_event, file: unknown, kind: unknown) => {
      const folder =
        typeof file === 'string' && isEmulatorKind(kind)
          ? gameFolders.find((item) =>
              sameFolder(item, { emulator: kind, path: file }),
            )
          : undefined;
      if (folder?.removed) {
        await changeFolders((now) =>
          now.map((item) => {
            if (!sameFolder(item, folder)) return item;
            const { removed: _back, ...rest } = item;
            return rest;
          }),
        );
      }
      return { ...(await rescanFolders()), folders: await folderList() };
    },
  );
  ipcMain.handle(
    'folders:locate',
    async (event, file: unknown, kind: unknown) => ({
      problem: await locateFolder(event, file, kind),
      library,
      folders: await folderList(),
    }),
  );
  ipcMain.handle('emulators:clear', async (_event, kind: unknown) => {
    if (isEmulatorKind(kind)) {
      await changeEmulators(({ [kind]: _gone, ...rest }) => rest);
    }
    return emulatorList();
  });
  // Paths here come only from the preload's drop handler (real OS drops).
  ipcMain.handle('library:add-dropped', async (_event, paths: unknown) => {
    const valid =
      Array.isArray(paths) &&
      paths.every((p) => typeof p === 'string' && path.win32.isAbsolute(p));
    if (!valid) return nothingAdded(["That drop couldn't be read."]);
    const result = await saved(addFromPaths(paths.slice(0, MAX_DROP)));
    const left = paths.length - MAX_DROP;
    return left > 0
      ? {
          ...result,
          errors: [
            ...result.errors,
            `${left} more ${left === 1 ? 'file was' : 'files were'} left out: drop up to ${MAX_DROP} at a time, then drop the rest.`,
          ],
        }
      : result;
  });
  // Finds a program or game file that moved. Resolves to the library, or null
  // if the picker was canceled.
  ipcMain.handle('library:locate', async (event, id: unknown) => {
    const entry = library.find((item) => item.id === id);
    if (!entry || entry.steamAppId || entry.epicApp || entry.appId) return null;
    const kind = entry.emulator;
    const result = await openDialog(event, {
      title: kind
        ? `Find ${entry.name}'s game file`
        : `Find ${entry.name}'s program`,
      defaultPath: entry.target,
      properties: ['openFile'],
      filters: [
        kind ? gameFilter(kind) : { name: 'Programs', extensions: ['exe'] },
      ],
    });
    const picked = result.filePaths[0];
    if (
      result.canceled ||
      !path.win32.isAbsolute(picked) ||
      (kind
        ? !plays(kind, picked)
        : path.extname(picked).toLowerCase() !== '.exe')
    ) {
      return null;
    }
    // Resolved as Add resolves it, so a copy added another way is seen.
    const file = await realPath(picked);
    // A start folder that was the program's own folder moves with it, and
    // one that's gone is replaced, or launching would fail again.
    const movesCwd =
      kind ||
      entry.cwd.toLowerCase() === path.dirname(entry.target).toLowerCase() ||
      !(await fs.stat(entry.cwd).then(
        (stat) => stat.isDirectory(),
        () => false,
      ));
    const copy = library.find(
      (item) =>
        item.id !== entry.id &&
        isInLibrary([item], {
          target: file,
          args: entry.args,
          cwd: movesCwd ? path.dirname(file) : entry.cwd,
        }),
    );
    if (copy) {
      const { response } = await ask(event, {
        type: 'question',
        message: `${copy.name} already starts that file. Merge them?`,
        detail: `${entry.name} keeps its name, cover and page, and ${copy.name} leaves the library.`,
        buttons: ['Merge', 'Cancel'],
        defaultId: 0,
        cancelId: 1,
        noLink: true,
      });
      if (response !== 0) return null;
    }
    // The file found may be another dump of the game, even another console's.
    const system = kind && (await consoleOf(file, kind));
    const moved = { ...entry, target: file };
    // A program wears its own icon; a game, its emulator's, which hasn't moved.
    const icon = kind ? null : await app.getFileIcon(file, { size: 'large' });
    const iconColor = kind ? entry.iconColor : await iconColorOf(moved);
    await changeLibrary((now) =>
      now
        .filter((item) => item.id !== copy?.id)
        .map((item) => {
          if (item.id !== entry.id) return item;
          const { system: _system, iconColor: _color, ...rest } = item;
          return {
            ...rest,
            ...(system && { system }),
            ...(iconColor && { iconColor }),
            ...(icon && { icon: icon.isEmpty() ? '' : icon.toDataURL() }),
            target: file,
            cwd: movesCwd ? path.dirname(file) : item.cwd,
          };
        }),
    );
    if (copy) await discardCover(copy);
    return library;
  });
  ipcMain.handle('library:remove', async (_event, ids: unknown) => {
    if (Array.isArray(ids)) await removeEntries(ids);
    return library;
  });
  ipcMain.handle('library:choose-cover', chooseCover);
  ipcMain.handle('library:reset-cover', (_event, id: unknown) =>
    resetCover(id),
  );
  ipcMain.handle('library:cancel-cover-choices', (_event, id: unknown) => {
    if (typeof id === 'string') coverMenus.get(id)?.abort();
  });
  ipcMain.handle('library:cover-choices', (_event, id: unknown) =>
    coverChoices(id),
  );
  ipcMain.handle('library:cover-from', (_event, id: unknown, system: unknown) =>
    coverFrom(id, system),
  );
  ipcMain.handle('library:move', async (_event, id: unknown, to: unknown) => {
    if (typeof id !== 'string' || !Number.isInteger(to)) return library;
    return changeLibrary((now) => moveEntry(now, id, to as number));
  });
  ipcMain.handle(
    'library:set-page',
    async (_event, ids: unknown, page: unknown) => {
      if (
        !Array.isArray(ids) ||
        typeof page !== 'string' ||
        !PAGE_ID.test(page)
      )
        return library;
      const moving = new Set(ids);
      return changeLibrary((now) =>
        now.map((item) => (moving.has(item.id) ? { ...item, page } : item)),
      );
    },
  );
  // Marks entries as favorites or hidden, or takes the mark off.
  ipcMain.handle(
    'library:set-flag',
    async (_event, ids: unknown, flag: unknown, on: unknown) => {
      if (
        !Array.isArray(ids) ||
        (flag !== 'favorite' && flag !== 'hidden') ||
        typeof on !== 'boolean'
      ) {
        return library;
      }
      const marking = new Set(ids);
      return changeLibrary((now) =>
        now.map((item) => {
          if (!marking.has(item.id)) return item;
          const next = { ...item };
          if (on) next[flag] = true;
          else delete next[flag];
          return next;
        }),
      );
    },
  );
  ipcMain.handle('library:launch', (_event, id: unknown, again: unknown) =>
    launch(id, again),
  );
  ipcMain.handle('library:launch-admin', (_event, id: unknown) =>
    launchAsAdmin(id),
  );
  ipcMain.handle(
    'library:rename',
    async (_event, id: unknown, name: unknown) => {
      const clean = cleanName(name);
      if (!clean) return library;
      return changeLibrary((now) =>
        now.map((item) => (item.id === id ? { ...item, name: clean } : item)),
      );
    },
  );
  ipcMain.handle(
    'library:show',
    async (_event, id: unknown): Promise<LaunchProblem | null> => {
      const entry = library.find((item) => item.id === id);
      if (!entry)
        return { message: 'That program is no longer in your library.' };
      if (entry.steamAppId) {
        const steam = await steamPath;
        const folder =
          steam && (await findSteamGameFolder(steam, entry.steamAppId));
        if (!folder) {
          return {
            message: `Couldn't find where Steam installed ${entry.name}. It may not be installed.`,
          };
        }
        // A checked folder, so opening it shows it in File Explorer.
        const error = await shell.openPath(folder);
        return error ? { message: error } : null;
      }
      if (entry.epicApp) {
        const game = epicInstallOf(entry.epicApp, await readEpicInstalls());
        if (!game || !(await exists(game.folder))) {
          return {
            message: `Couldn't find where Epic installed ${entry.name}. It may not be installed.`,
          };
        }
        const error = await shell.openPath(game.folder);
        return error ? { message: error } : null;
      }
      if (entry.appId) {
        return {
          message: `${entry.name} is a Microsoft Store app: Windows keeps its files out of sight.`,
        };
      }
      if (!(await isFile(entry.target))) {
        return entry.emulator
          ? {
              message: `Couldn't show ${entry.name}: its game file isn't at ${entry.target} anymore.`,
              locate: 'game',
            }
          : {
              message: `Couldn't show ${entry.name}: its program isn't at ${entry.target} anymore. It may have been moved or uninstalled.`,
              locate: 'program',
            };
      }
      shell.showItemInFolder(entry.target);
      return null;
    },
  );
  ipcMain.handle(
    'updates:get',
    noArgs(() => ({ version: app.getVersion(), state: updateState })),
  );
  ipcMain.handle('updates:check', noArgs(checkForUpdates));
  ipcMain.handle(
    'app:open-project-page',
    noArgs(() => shell.openExternal(PROJECT_PAGE)),
  );
  ipcMain.handle(
    'updates:restart',
    noArgs(() => {
      if (updateState === 'ready') autoUpdater.quitAndInstall();
    }),
  );
}

const PROJECT_PAGE = 'https://github.com/anxhk7/Addedami';
// Squirrel reads the RELEASES file of the newest GitHub release and
// downloads its package; the next start runs the new version.
const UPDATE_FEED = `${PROJECT_PAGE}/releases/latest/download`;
// Only an installed app can update itself.
let updateState: UpdateState = app.isPackaged ? 'idle' : 'unavailable';

function setUpdateState(state: UpdateState) {
  updateState = state;
  for (const window of BrowserWindow.getAllWindows()) {
    window.webContents.send('updates:state', state);
  }
}

function checkForUpdates() {
  if (!['idle', 'current', 'error'].includes(updateState)) return;
  setUpdateState('checking');
  autoUpdater.checkForUpdates();
}

function setUpUpdates() {
  if (!app.isPackaged) return;
  autoUpdater.setFeedURL({ url: UPDATE_FEED });
  autoUpdater.on('update-available', () => setUpdateState('downloading'));
  autoUpdater.on('update-not-available', () => setUpdateState('current'));
  autoUpdater.on('update-downloaded', () => setUpdateState('ready'));
  autoUpdater.on('error', () => setUpdateState('error'));
  // Right after installing, Squirrel is still busy with the app's folder.
  if (!process.argv.includes('--squirrel-firstrun')) checkForUpdates();
}

const MIN_SIZE = { width: 760, height: 520 };
const windowFile = () => path.join(app.getPath('userData'), 'window.json');

/** Where the window was last closed, or null for the first start. */
const readPlacement = () =>
  fs.readFile(windowFile(), 'utf8').then(parsePlacement, () => null);

const createWindow = (saved: Placement | null) => {
  const placed =
    saved &&
    placeWindow(
      saved,
      screen.getAllDisplays().map((display) => display.workArea),
      MIN_SIZE,
    );
  const mainWindow = new BrowserWindow({
    ...(placed ?? { width: 1100, height: 720 }),
    minWidth: MIN_SIZE.width,
    minHeight: MIN_SIZE.height,
    backgroundColor: nativeTheme.shouldUseDarkColors ? '#131c2b' : '#d4e1f2',
    // Packaged builds take the icon from the .exe; in dev it would be Electron's.
    icon: app.isPackaged
      ? undefined
      : path.join(app.getAppPath(), 'src/assets/icons/Addedami-DD.ico'),
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      devTools: !app.isPackaged,
    },
  });
  if (app.isPackaged) mainWindow.setMenuBarVisibility(false);
  if (placed && saved.maximized) mainWindow.maximize();
  // Written as it closes, so it's on disk before the app quits; a lost
  // write only means the next start opens at the default place.
  mainWindow.on('close', () => {
    const placement: Placement = {
      ...mainWindow.getNormalBounds(),
      maximized: mainWindow.isMaximized(),
    };
    try {
      writeFileSync(windowFile(), JSON.stringify(placement));
    } catch {}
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
  return mainWindow;
};

app
  .whenReady()
  .then(async () => {
    session.defaultSession.setPermissionRequestHandler((_wc, _perm, done) =>
      done(false),
    );
    await recoverCatalog();
    await loadLibrary();
    await loadEmulators();
    await loadFolders();
    await loadSettings();
    // Electron's default menu brings Reload and DevTools shortcuts. A
    // packaged build keeps only zoom and full screen, with the bar hidden;
    // hidden menus still answer their shortcuts.
    if (app.isPackaged) {
      Menu.setApplicationMenu(
        Menu.buildFromTemplate([
          {
            label: 'View',
            submenu: [
              { role: 'resetZoom' },
              { role: 'zoomIn' },
              // Ctrl+Plus needs Shift on most keyboards; = is the same key.
              { role: 'zoomIn', accelerator: 'CommandOrControl+=' },
              { role: 'zoomOut' },
              { role: 'togglefullscreen' },
            ],
          },
        ]),
      );
    }
    registerIpc();
    protocol.handle('cover', serveCover);
    const window = createWindow(await readPlacement());
    setUpUpdates();
    if (loadProblems.length > 0) {
      void dialog.showMessageBox(window, {
        type: 'warning',
        title: 'Addedami',
        message: "Some of what Addedami keeps couldn't be read.",
        detail: loadProblems.join('\n\n'),
      });
    }
    // Not saved: the next start tries again.
    void fillInOldEntries().catch(() => {});
  })
  .catch((error: unknown) => {
    // Quit rather than run with an empty library that would overwrite the file.
    dialog.showErrorBox('Addedami could not start', String(error));
    app.quit();
  });

app.on('window-all-closed', () => app.quit());
