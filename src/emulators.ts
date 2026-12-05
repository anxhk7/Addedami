import fs from 'node:fs/promises';
import path from 'node:path';

/**
 * The consoles Addedami plays games of, and the file extensions of their
 * games. Only cartridge systems so far: their extensions say which console a
 * file is for. Disc systems share .iso, .cue and .chd, so they need a look
 * inside the file first. GameCube and Wii are the exception: Dolphin plays
 * both, so it doesn't matter which one a disc is.
 */
export const SYSTEMS = {
  gamecube: {
    name: 'GameCube',
    extensions: ['.iso', '.gcm', '.gcz', '.ciso', '.rvz', '.wia'],
  },
  wii: { name: 'Wii', extensions: ['.iso', '.wbfs', '.rvz', '.wia', '.wad'] },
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
};

export type SystemId = keyof typeof SYSTEMS;

type Emulator = {
  name: string;
  systems: SystemId[];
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
    // -b closes Dolphin when the game stops, so it feels like the game itself.
    args: (game) => ['-b', '-e', game],
  },
  fceux: { name: 'FCEUX', systems: ['nes'] },
  nestopia: { name: 'Nestopia UE', systems: ['nes'] },
  punes: { name: 'puNES', systems: ['nes'] },
  snes9x: { name: 'Snes9x', systems: ['snes'] },
  bsnes: { name: 'bsnes', systems: ['snes'] },
  project64: { name: 'Project64', systems: ['n64'] },
  gopher64: { name: 'gopher64', systems: ['n64'] },
  rmg: { name: "Rosalie's Mupen GUI", systems: ['n64'] },
  mgba: { name: 'mGBA', systems: ['gb', 'gbc', 'gba'] },
  sameboy: { name: 'SameBoy', systems: ['gb', 'gbc'] },
  vbam: { name: 'VisualBoyAdvance-M', systems: ['gb', 'gbc', 'gba'] },
  // After the single-system emulators, so they win when both are set up.
  mesen: { name: 'Mesen', systems: ['nes', 'snes', 'gb', 'gbc'] },
  melonds: { name: 'melonDS', systems: ['nds'] },
  azahar: { name: 'Azahar', systems: ['n3ds'] },
  ares: { name: 'ares', systems: ['genesis'] },
  stella: { name: 'Stella', systems: ['atari2600'] },
  altirra: { name: 'Altirra', systems: ['atari5200'] },
  // A7800 is built on MAME: the machine first, then the cartridge.
  a7800: {
    name: 'A7800',
    systems: ['atari7800'],
    args: (game) => ['a7800', '-cart', game],
  },
  bigpemu: { name: 'BigPEmu', systems: ['jaguar'] },
} satisfies Record<string, Emulator>;

export type EmulatorKind = keyof typeof EMULATORS;

/** An emulator as Settings shows it; `path` is null until it's set up. */
export type EmulatorInfo = {
  kind: EmulatorKind;
  name: string;
  systems: { id: SystemId; name: string }[];
  path: string | null;
};

/** The file extensions of every game the emulator plays. */
export function extensionsOf(kind: EmulatorKind): string[] {
  const systems: SystemId[] = EMULATORS[kind].systems;
  return [...new Set(systems.flatMap((id) => SYSTEMS[id].extensions))];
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
  const extension = path.win32.extname(file).toLowerCase();
  return (Object.keys(EMULATORS) as EmulatorKind[]).filter((kind) =>
    extensionsOf(kind).includes(extension),
  );
}

/**
 * A game's display name from its file name, without the region, language and
 * version tags dumps carry: "Paper Mario (USA) (En,Fr)" is "Paper Mario".
 */
export function gameName(file: string): string {
  const name = path.win32.parse(file).name;
  return name.replace(/\s*(\([^)]*\)|\[[^\]]*\])/g, '').trim() || name;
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
const SCAN_DEPTH = 3;
/** Files and folders looked at before giving up on a huge folder. */
const SCAN_LIMIT = 20_000;

/**
 * Every game file under a folder that the emulator plays, sorted. Extracted
 * game data (Dolphin's `files` and `sys` folders) runs deep and wide, so the
 * walk stops at SCAN_DEPTH folders down and after SCAN_LIMIT items.
 */
export async function findGames(
  folder: string,
  kind: EmulatorKind,
): Promise<string[]> {
  const extensions = extensionsOf(kind);
  const found: string[] = [];
  let seen = 0;
  async function walk(dir: string, depth: number) {
    const items = await fs
      .readdir(dir, { withFileTypes: true })
      .catch(() => []);
    for (const item of items) {
      if (++seen > SCAN_LIMIT) return;
      const full = path.join(dir, item.name);
      if (item.isDirectory()) {
        if (depth < SCAN_DEPTH) await walk(full, depth + 1);
      } else if (
        item.isFile() &&
        extensions.includes(path.extname(item.name).toLowerCase())
      ) {
        found.push(full);
      }
    }
  }
  await walk(folder, 0);
  return found.sort((a, b) => a.localeCompare(b));
}
