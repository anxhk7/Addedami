import fs from 'node:fs/promises';
import path from 'node:path';
import { decodeText } from './text.ts';
import { cueFiles, gdiFiles } from './sheets.ts';

type System = {
  name: string;
  extensions: string[];
  /** Set when only one file name is a game, such as a PS3 game's EBOOT.BIN. */
  fileName?: string;
};

/**
 * The consoles Addedami plays games of, and the file extensions of their
 * games. Disc consoles share .iso, .bin, .cue and .chd, so for those the
 * disc is read to tell which console it's for (see src/discs.ts).
 */
export const SYSTEMS = {
  gamecube: {
    name: 'GameCube',
    extensions: ['.iso', '.gcm', '.gcz', '.ciso', '.rvz', '.wia'],
  },
  wii: {
    name: 'Wii',
    extensions: ['.iso', '.wbfs', '.gcz', '.ciso', '.rvz', '.wia', '.wad'],
  },
  wiiu: { name: 'Wii U', extensions: ['.wud', '.wux', '.wua', '.rpx'] },
  ps1: {
    name: 'PlayStation',
    extensions: ['.cue', '.bin', '.img', '.iso', '.chd', '.pbp'],
  },
  ps2: { name: 'PlayStation 2', extensions: ['.iso', '.chd', '.cso', '.cue'] },
  psp: { name: 'PSP', extensions: ['.iso', '.cso', '.pbp', '.chd'] },
  ps3: { name: 'PlayStation 3', extensions: [], fileName: 'eboot.bin' },
  saturn: {
    name: 'Saturn',
    extensions: ['.cue', '.chd', '.iso', '.ccd', '.mds'],
  },
  dreamcast: {
    name: 'Dreamcast',
    extensions: ['.gdi', '.cdi', '.chd', '.cue'],
  },
  xbox: { name: 'Xbox', extensions: ['.iso', '.xiso'] },
  xbox360: { name: 'Xbox 360', extensions: ['.iso', '.zar'] },
  nes: { name: 'NES', extensions: ['.nes', '.fds', '.unf', '.unif'] },
  snes: { name: 'Super Nintendo', extensions: ['.sfc', '.smc'] },
  n64: { name: 'Nintendo 64', extensions: ['.z64', '.n64', '.v64'] },
  gb: { name: 'Game Boy', extensions: ['.gb'] },
  gbc: { name: 'Game Boy Color', extensions: ['.gbc'] },
  gba: { name: 'Game Boy Advance', extensions: ['.gba'] },
  nds: { name: 'Nintendo DS', extensions: ['.nds'] },
  n3ds: { name: 'Nintendo 3DS', extensions: ['.3ds', '.cci', '.cxi', '.3dsx'] },
  genesis: { name: 'Genesis', extensions: ['.md', '.gen', '.smd'] },
  atari2600: { name: 'Atari 2600', extensions: ['.a26'] },
  atari5200: { name: 'Atari 5200', extensions: ['.a52'] },
  atari7800: { name: 'Atari 7800', extensions: ['.a78'] },
  jaguar: { name: 'Atari Jaguar', extensions: ['.j64', '.jag'] },
} satisfies Record<string, System>;

export type SystemId = keyof typeof SYSTEMS;

/** "1 Wii game", "11 GameCube games". */
export const gamesOf = (count: number, system: SystemId) =>
  `${count} ${SYSTEMS[system].name} ${count === 1 ? 'game' : 'games'}`;

export const isSystemId = (value: unknown): value is SystemId =>
  typeof value === 'string' && Object.hasOwn(SYSTEMS, value);

type Emulator = {
  name: string;
  systems: SystemId[];
  /**
   * Its .exe's file names, as its downloads name it, to find it on the PC.
   * A pattern where builds differ (DuckStation's -Release or
   * -ReleaseLTCG) or where the release doesn't say (Ymir).
   */
  exe: RegExp;
  /** Launch arguments; the game path alone if not given. */
  args?: (game: string) => string[];
};

/**
 * The emulators Addedami knows. Each one's launch arguments are fixed here, so
 * nothing the page sends can change what runs; the game file is always its
 * own argument, never spliced into a command line. When several play a
 * system, a game goes to the first one set up, in this order.
 */
export const EMULATORS = {
  dolphin: {
    name: 'Dolphin',
    systems: ['gamecube', 'wii'],
    exe: /^dolphin\.exe$/i,
    // -b closes Dolphin when the game stops, so it feels like the game itself.
    args: (game) => ['-b', '-e', game],
  },
  cemu: {
    name: 'Cemu',
    systems: ['wiiu'],
    exe: /^cemu\.exe$/i,
    args: (game) => ['-g', game],
  },
  fceux: { name: 'FCEUX', systems: ['nes'], exe: /^fceux(64)?\.exe$/i },
  nestopia: { name: 'Nestopia UE', systems: ['nes'], exe: /^nestopia\.exe$/i },
  punes: { name: 'puNES', systems: ['nes'], exe: /^punes(64)?\.exe$/i },
  snes9x: { name: 'Snes9x', systems: ['snes'], exe: /^snes9x(-x64)?\.exe$/i },
  bsnes: { name: 'bsnes', systems: ['snes'], exe: /^bsnes\.exe$/i },
  project64: { name: 'Project64', systems: ['n64'], exe: /^project64\.exe$/i },
  // Its download keeps its name: gopher64-windows-x86_64.exe.
  gopher64: { name: 'gopher64', systems: ['n64'], exe: /^gopher64.*\.exe$/i },
  rmg: { name: "Rosalie's Mupen GUI", systems: ['n64'], exe: /^rmg\.exe$/i },
  mgba: { name: 'mGBA', systems: ['gb', 'gbc', 'gba'], exe: /^mgba\.exe$/i },
  sameboy: { name: 'SameBoy', systems: ['gb', 'gbc'], exe: /^sameboy\.exe$/i },
  vbam: {
    name: 'VisualBoyAdvance-M',
    systems: ['gb', 'gbc', 'gba'],
    exe: /^visualboyadvance-m\.exe$/i,
  },
  // After the single-system emulators, so they win when both are set up.
  mesen: {
    name: 'Mesen',
    systems: ['nes', 'snes', 'gb', 'gbc'],
    exe: /^mesen\.exe$/i,
  },
  melonds: { name: 'melonDS', systems: ['nds'], exe: /^melonds\.exe$/i },
  azahar: { name: 'Azahar', systems: ['n3ds'], exe: /^azahar(-qt)?\.exe$/i },
  // -batch quits the emulator when the game is closed, as Dolphin's -b does.
  duckstation: {
    name: 'DuckStation',
    systems: ['ps1'],
    exe: /^duckstation-qt.*\.exe$/i,
    args: (game) => ['-batch', '--', game],
  },
  pcsx2: {
    name: 'PCSX2',
    systems: ['ps2'],
    exe: /^pcsx2(-qt.*)?\.exe$/i,
    args: (game) => ['-batch', '--', game],
  },
  ppsspp: { name: 'PPSSPP', systems: ['psp'], exe: /^ppssppwindows.*\.exe$/i },
  rpcs3: {
    name: 'RPCS3',
    systems: ['ps3'],
    exe: /^rpcs3\.exe$/i,
    args: (game) => ['--no-gui', game],
  },
  ares: { name: 'ares', systems: ['genesis'], exe: /^ares\.exe$/i },
  kronos: {
    name: 'Kronos',
    systems: ['saturn'],
    exe: /^kronos\.exe$/i,
    args: (game) => ['-a', '-i', game],
  },
  ymir: { name: 'Ymir', systems: ['saturn'], exe: /^ymir.*\.exe$/i },
  flycast: { name: 'Flycast', systems: ['dreamcast'], exe: /^flycast\.exe$/i },
  redream: { name: 'Redream', systems: ['dreamcast'], exe: /^redream\.exe$/i },
  xemu: {
    name: 'xemu',
    systems: ['xbox'],
    exe: /^xemu\.exe$/i,
    args: (game) => ['-dvd_path', game],
  },
  xenia: { name: 'Xenia', systems: ['xbox360'], exe: /^xenia\.exe$/i },
  xeniacanary: {
    name: 'Xenia Canary',
    systems: ['xbox360'],
    exe: /^xenia_canary\.exe$/i,
  },
  stella: { name: 'Stella', systems: ['atari2600'], exe: /^stella\.exe$/i },
  altirra: {
    name: 'Altirra',
    systems: ['atari5200'],
    exe: /^altirra(64|arm64)?\.exe$/i,
  },
  // A7800 is built on MAME: the machine first, then the cartridge.
  a7800: {
    name: 'A7800',
    systems: ['atari7800'],
    exe: /^a7800\.exe$/i,
    args: (game) => ['a7800', '-cart', game],
  },
  bigpemu: { name: 'BigPEmu', systems: ['jaguar'], exe: /^bigpemu\.exe$/i },
} satisfies Record<string, Emulator>;

/** The emulator an .exe is, by its file name, or null. */
export function emulatorOfExe(file: string): EmulatorKind | null {
  const name = path.win32.basename(file);
  return (
    (Object.keys(EMULATORS) as EmulatorKind[]).find((kind) =>
      EMULATORS[kind].exe.test(name),
    ) ?? null
  );
}

export type EmulatorKind = keyof typeof EMULATORS;

/** An emulator as Settings shows it; `path` is null until it's set up. */
export type EmulatorInfo = {
  kind: EmulatorKind;
  name: string;
  systems: { id: SystemId; name: string }[];
  path: string | null;
};

/** Whether the file can be a game of the system, by its name. */
function takes(id: SystemId, file: string): boolean {
  const system: System = SYSTEMS[id];
  const name = path.win32.basename(file).toLowerCase();
  return system.fileName
    ? name === system.fileName
    : system.extensions.includes(path.win32.extname(name));
}

/** The systems the emulator plays. */
export const systemsOf = (kind: EmulatorKind): SystemId[] =>
  EMULATORS[kind].systems;

/**
 * The consoles of the emulator's that a file could be for, by its name: one
 * for a cartridge, several for a disc image only reading it can tell.
 */
export const consolesFor = (kind: EmulatorKind, file: string): SystemId[] =>
  systemsOf(kind).filter((id) => takes(id, file));

/** Whether the emulator plays files named like this one. */
export function plays(kind: EmulatorKind, file: string): boolean {
  return systemsOf(kind).some((id) => takes(id, file));
}

/**
 * The file extensions of the emulator's games, or only one console's, without
 * dots, for a picker.
 */
export function gameExtensions(kind: EmulatorKind, only?: SystemId): string[] {
  const ids = systemsOf(kind).filter((id) => !only || id === only);
  const all = ids.flatMap((id) => {
    const system: System = SYSTEMS[id];
    return system.fileName
      ? [path.win32.extname(system.fileName)]
      : system.extensions;
  });
  return [...new Set(all)].map((extension) => extension.slice(1));
}

/** The arguments that start a game in the emulator. */
export function launchArgs(kind: EmulatorKind, game: string): string[] {
  const emulator: Emulator = EMULATORS[kind];
  return emulator.args ? emulator.args(game) : [game];
}

/** Where each set-up emulator's .exe is. */
export type EmulatorPaths = Partial<Record<EmulatorKind, string>>;

export function isEmulatorKind(value: unknown): value is EmulatorKind {
  return typeof value === 'string' && Object.hasOwn(EMULATORS, value);
}

/** Every emulator that plays this game file, in order; none for other files. */
export function emulatorsFor(file: string): EmulatorKind[] {
  return (Object.keys(EMULATORS) as EmulatorKind[]).filter((kind) =>
    plays(kind, file),
  );
}

/**
 * Narrows `kinds` (the emulators that take a file by its name) to the ones
 * for the console the disc was found to be, then to `prefer` (the emulator
 * whose games folder is being added) if it's one of them. When the console
 * can't be told, the file goes to `prefer`, or to the only one set up;
 * anything else would be a guess, so it throws a message for the user.
 */
export function chooseEmulators(
  file: string,
  kinds: EmulatorKind[],
  system: SystemId | null,
  prefer: EmulatorKind | undefined,
  isSetUp: (kind: EmulatorKind) => boolean,
): EmulatorKind[] {
  // Ambiguous only if some emulator doesn't play every console the file
  // could be for: Dolphin takes any .rvz, GameCube or Wii. A .sfc is a
  // Super Nintendo game to Snes9x and Mesen alike.
  const consolesOf = (kind: EmulatorKind) => consolesFor(kind, file);
  const consoles = [...new Set(kinds.flatMap(consolesOf))];
  if (
    kinds.some((kind) => consoles.some((id) => !consolesOf(kind).includes(id)))
  ) {
    if (system) {
      kinds = kinds.filter((kind) => consolesOf(kind).includes(system));
      if (kinds.length === 0) {
        throw new Error(
          `it's a ${SYSTEMS[system].name} game, and Addedami can't play those from ${path.win32.extname(file)} files.`,
        );
      }
    } else if (!(prefer && kinds.includes(prefer))) {
      const setUp = kinds.filter(isSetUp);
      if (setUp.length !== 1) {
        throw new Error(
          "Addedami couldn't tell which console it's for. Add it with Add games folder on its emulator in Settings.",
        );
      }
      kinds = setUp;
    }
  }
  return prefer && kinds.includes(prefer) ? [prefer] : kinds;
}

/** Folders a game file sits in that don't name the game. */
const INNER_FOLDERS = new Set(['usrdir', 'ps3_game', 'code']);

/**
 * A game's display name from its file name, without the region, language and
 * version tags dumps carry: "Paper Mario (USA) (En,Fr)" is "Paper Mario".
 * The disc tag stays, so a game's discs can be told apart. PS3 (EBOOT.BIN)
 * and Wii U (.rpx) games are named by their folder.
 */
export function gameName(file: string): string {
  let name = path.win32.parse(file).name;
  if (/^eboot\.bin$/i.test(path.win32.basename(file)) || /\.rpx$/i.test(file)) {
    let dir = path.win32.dirname(file);
    while (INNER_FOLDERS.has(path.win32.basename(dir).toLowerCase())) {
      dir = path.win32.dirname(dir);
    }
    name = path.win32.basename(dir) || name;
  }
  const tags = /\s*(\([^)]*\)|\[[^\]]*\])/g;
  const kept = (tag: string) => (/^\s*\(dis[ck] \d/i.test(tag) ? tag : '');
  return name.replace(tags, kept).trim() || name;
}

/** Parses emulators.json, keeping only known emulators at absolute .exe paths. */
export function parseEmulatorPaths(text: string): EmulatorPaths {
  const data: unknown = JSON.parse(text);
  const paths: EmulatorPaths = {};
  if (typeof data !== 'object' || data === null) return paths;
  for (const [kind, file] of Object.entries(data)) {
    if (
      isEmulatorKind(kind) &&
      typeof file === 'string' &&
      path.win32.isAbsolute(file) &&
      path.win32.extname(file).toLowerCase() === '.exe'
    ) {
      paths[kind] = file;
    }
  }
  return paths;
}

/** How far below a picked games folder to look. */
export const SCAN_DEPTH = 3;
/** Files and folders looked at before giving up on a huge folder. */
const SCAN_LIMIT = 20_000;

/** Why a scan missed games: too many items, too deep, or unreadable. */
export type ScanStop = 'limit' | 'depth' | 'unreadable';

/**
 * The sizes DuckStation takes a BIOS image at (PS1 and PS2). Neither is a
 * whole number of a disc image's 2352-byte sectors, so a .bin this size is a
 * BIOS, often kept beside the games, and not a game.
 */
const BIOS_SIZES = new Set([512 * 1024, 4 * 1024 * 1024]);

async function isBios(file: string) {
  if (path.extname(file).toLowerCase() !== '.bin') return false;
  const stat = await fs.stat(file).catch(() => null);
  return stat !== null && BIOS_SIZES.has(stat.size);
}

/**
 * Every game file under a folder that the emulator plays, sorted; only the
 * folder's own files unless `recursive`. Extracted game data (Dolphin's
 * `files` and `sys` folders) runs deep and wide, so the walk takes games
 * only SCAN_DEPTH folders down and stops after SCAN_LIMIT items. Games it
 * misses are reported through `onStop`, with where: past the depth (the
 * first folder below it holding one), past the limit, or in a folder that
 * can't be read. Track files a .cue or .gdi beside them lists aren't games
 * of their own; nor is a BIOS.
 */
export async function findGames(
  folder: string,
  kind: EmulatorKind,
  recursive = true,
  onStop?: (why: ScanStop, where: string) => void,
): Promise<string[]> {
  const found: string[] = [];
  let seen = 0;
  let deeper = false;
  async function walk(dir: string, depth: number) {
    const items = await fs.readdir(dir, { withFileTypes: true }).catch(() => {
      onStop?.('unreadable', dir);
      return [];
    });
    for (const item of items) {
      if (++seen > SCAN_LIMIT) return onStop?.('limit', folder);
      const full = path.join(dir, item.name);
      if (item.isDirectory()) {
        if (recursive && depth < SCAN_DEPTH) await walk(full, depth + 1);
        else if (recursive && !deeper) await peek(full);
      } else if (item.isFile() && plays(kind, item.name)) {
        found.push(full);
      }
    }
  }
  // Below the depth only looks for whether there's a game at all, within
  // the same limit, to say where.
  async function peek(dir: string): Promise<void> {
    const items = await fs.readdir(dir, { withFileTypes: true }).catch(() => {
      onStop?.('unreadable', dir);
      return [];
    });
    for (const item of items) {
      if (deeper) return;
      if (++seen > SCAN_LIMIT) return onStop?.('limit', folder);
      if (item.isFile() && plays(kind, item.name)) {
        deeper = true;
        onStop?.('depth', dir);
      } else if (item.isDirectory()) {
        await peek(path.join(dir, item.name));
      }
    }
  }
  await walk(folder, 0);
  const tracks = await sheetTracks(found);
  const games = found.filter((file) => !tracks.has(file.toLowerCase()));
  const bios = await Promise.all(games.map(isBios));
  return games
    .filter((_, index) => !bios[index])
    .sort((a, b) => a.localeCompare(b));
}

/**
 * What's said about games left out for being another console's: "2 Wii games
 * left out: this page is for GameCube games."
 */
/**
 * The track files the .cue and .gdi sheets among `files` list, in lower
 * case: those are the sheets' discs, not games. A sheet's tracks sit beside
 * it. Its names use the same decoder as the import and launch checks.
 */
async function sheetTracks(files: string[]): Promise<Set<string>> {
  const tracks = new Set<string>();
  for (const sheet of files.filter((file) => /\.(cue|gdi)$/i.test(file))) {
    const stat = await fs.stat(sheet).catch(() => null);
    // A sheet is text a few lines long; a big file renamed lists nothing.
    if (!stat || stat.size > 64 * 1024) continue;
    const bytes = await fs.readFile(sheet).catch(() => Buffer.alloc(0));
    const list = /\.cue$/i.test(sheet) ? cueFiles : gdiFiles;
    for (const name of list(decodeText(bytes))) {
      if (/^eboot\.bin$/i.test(name)) continue;
      tracks.add(path.join(path.dirname(sheet), name).toLowerCase());
    }
  }
  return tracks;
}

export function otherConsoleNotes(found: SystemId[], why: string) {
  const counts = new Map<SystemId, number>();
  for (const id of found) counts.set(id, (counts.get(id) ?? 0) + 1);
  return [...counts].map(
    ([id, count]) =>
      `${count} ${SYSTEMS[id].name} ${count === 1 ? 'game' : 'games'} left out: ${why}.`,
  );
}
