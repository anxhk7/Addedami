import fs from 'node:fs/promises';
import path from 'node:path';

/**
 * The emulators Addedami knows. Each one's launch arguments are fixed here, so
 * nothing the page sends can change what runs; the game file is always its
 * own argument, never spliced into a command line.
 */
export const EMULATORS = {
  dolphin: {
    name: 'Dolphin',
    plays: 'GameCube and Wii',
    extensions: [
      '.iso',
      '.gcm',
      '.gcz',
      '.ciso',
      '.wbfs',
      '.rvz',
      '.wia',
      '.wad',
    ],
    // -b closes Dolphin when the game stops, so it feels like the game itself.
    args: (game: string) => ['-b', '-e', game],
  },
};

export type EmulatorKind = keyof typeof EMULATORS;

/** An emulator as Settings shows it; `path` is null until it's set up. */
export type EmulatorInfo = {
  kind: EmulatorKind;
  name: string;
  plays: string;
  path: string | null;
};

/** Where each set-up emulator's .exe is. */
export type EmulatorPaths = Partial<Record<EmulatorKind, string>>;

export function isEmulatorKind(value: unknown): value is EmulatorKind {
  return typeof value === 'string' && Object.hasOwn(EMULATORS, value);
}

/** The emulator that plays this game file, or null if none does. */
export function emulatorFor(file: string): EmulatorKind | null {
  const extension = path.win32.extname(file).toLowerCase();
  const found = Object.entries(EMULATORS).find(([, emulator]) =>
    emulator.extensions.includes(extension),
  );
  return found ? (found[0] as EmulatorKind) : null;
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
  const extensions = EMULATORS[kind].extensions;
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
