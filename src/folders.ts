import path from 'node:path';
import {
  gamesOf,
  isEmulatorKind,
  SCAN_DEPTH,
  SYSTEMS,
  type EmulatorKind,
  type SystemId,
} from './emulators.ts';
import type { Entry } from './library.ts';

/**
 * A games folder Addedami remembers and rescans, for one emulator.
 * `removed` holds the games taken out of the library, by their path from
 * the folder, so a rescan leaves them out.
 */
export type RememberedFolder = {
  emulator: EmulatorKind;
  path: string;
  recursive: boolean;
  removed?: string[];
};

/** A remembered folder as the page sees it. */
export type FolderInfo = RememberedFolder & {
  status: 'ok' | 'missing' | 'unreadable';
  games: number;
  /** Its games by console; one whose console isn't known is only counted. */
  consoles: Partial<Record<SystemId, number>>;
};

type Counts = Pick<FolderInfo, 'games' | 'consoles'>;

const splitOf = (consoles: FolderInfo['consoles']) =>
  Object.entries(consoles).map(
    ([system, count]) => `${count} ${SYSTEMS[system as SystemId].name}`,
  );

/**
 * A folder row's count: "11 GameCube · 9 Wii games", or on a console's page
 * only its own.
 */
export function folderCountText(folder: Counts, system?: SystemId): string {
  if (system) {
    const count = folder.consoles[system];
    return count ? gamesOf(count, system) : `No ${SYSTEMS[system].name} games`;
  }
  if (folder.games === 0) return 'No games';
  const consoles = Object.entries(folder.consoles) as [SystemId, number][];
  const unknown =
    folder.games - consoles.reduce((sum, [, count]) => sum + count, 0);
  if (consoles.length === 1 && unknown === 0) {
    return gamesOf(folder.games, consoles[0][0]);
  }
  const games = folder.games === 1 ? 'game' : 'games';
  if (consoles.length === 0) return `${folder.games} ${games}`;
  const parts = splitOf(folder.consoles);
  if (unknown > 0) parts.push(`${unknown} other`);
  return `${parts.join(' · ')} ${games}`;
}

/**
 * What removing a folder is about: "game", "20 games", or with `split` and
 * more than one console, "20 games (11 GameCube, 9 Wii)".
 */
export function removalCount(folder: Counts, split: boolean): string {
  const games = folder.games === 1 ? 'game' : `${folder.games} games`;
  const parts = splitOf(folder.consoles);
  return split && parts.length > 1 ? `${games} (${parts.join(', ')})` : games;
}

/**
 * Whether a folder's drive or share answers within `limit` ms. One that's off
 * takes Windows far longer to give up on, and each wait holds one of Node's few
 * file threads, so a share is only looked at once until Windows is done: asking
 * again meanwhile gets the same answer, at once if it was "no".
 */
export function answering(
  look: (root: string) => Promise<unknown>,
  limit: number,
) {
  const waiting = new Map<string, Promise<boolean>>();
  return (folder: string): Promise<boolean> => {
    const root = path.win32.parse(folder).root.toLowerCase();
    let answer = waiting.get(root);
    if (!answer) {
      let timer: ReturnType<typeof setTimeout>;
      const late = new Promise<boolean>((resolve) => {
        timer = setTimeout(resolve, limit, false);
      });
      // An error is an answer too: reading the folder will say which.
      const done = () => {
        clearTimeout(timer);
        waiting.delete(root);
        return true;
      };
      answer = Promise.race([look(root).then(done, done), late]);
      waiting.set(root, answer);
    }
    return answer;
  };
}

/**
 * How many folders `inner` is below `outer`: 0 for itself, null if outside.
 * Windows paths ignore case, and so does this. Plain string work: the page
 * calls it too, through folderOf, and the page has no node:path.
 */
function depthBelow(outer: string, inner: string): number | null {
  const parts = (folder: string) =>
    folder
      .toLowerCase()
      .split(/[\\/]+/)
      .filter(Boolean);
  const from = parts(outer);
  const to = parts(inner);
  return from.every((part, at) => part === to[at])
    ? to.length - from.length
    : null;
}

export const sameFolder = (
  a: Pick<RememberedFolder, 'emulator' | 'path'>,
  b: Pick<RememberedFolder, 'emulator' | 'path'>,
) => a.emulator === b.emulator && depthBelow(a.path, b.path) === 0;

/** Whether scanning `folder` takes `file`: it isn't too far down. */
export function reaches(folder: RememberedFolder, file: string): boolean {
  const depth = depthBelow(folder.path, path.win32.dirname(file));
  return (
    depth !== null && (folder.recursive ? depth <= SCAN_DEPTH : depth === 0)
  );
}

/**
 * Whether scanning `outer` already looks into `inner`: it's inside, within
 * reach, and `inner` has no games further down than `outer` reaches.
 */
function covers(
  outer: RememberedFolder,
  inner: RememberedFolder,
  deeper: (outer: RememberedFolder, inner: RememberedFolder) => boolean,
) {
  const depth = depthBelow(outer.path, inner.path);
  return (
    outer.emulator === inner.emulator &&
    outer.recursive &&
    depth !== null &&
    depth > 0 &&
    depth <= SCAN_DEPTH &&
    !deeper(outer, inner)
  );
}

/**
 * The folders with one more. A folder another one already covers isn't kept,
 * and is named in `coveredBy`; one that covers others replaces them.
 * `deeper` says whether `inner` holds games below what `outer` reaches; a
 * folder that does is kept, as scanning only the outer one would miss them.
 */
export function withFolder(
  folders: RememberedFolder[],
  added: RememberedFolder,
  deeper: (outer: RememberedFolder, inner: RememberedFolder) => boolean = () =>
    false,
): { folders: RememberedFolder[]; coveredBy?: RememberedFolder } {
  const coveredBy = folders.find((folder) => covers(folder, added, deeper));
  const known = folders.find((folder) => sameFolder(folder, added));
  const root = coveredBy ?? {
    ...added,
    recursive: added.recursive || !!known?.recursive,
  };
  const absorbed = folders.filter(
    (folder) => folder === known || covers(root, folder, deeper),
  );
  const removed = new Map<string, string>();
  for (const folder of [root, ...absorbed, added]) {
    for (const file of folder.removed ?? []) {
      const local = path.win32.relative(
        root.path,
        path.win32.join(folder.path, file),
      );
      removed.set(local.toLowerCase(), local);
    }
  }
  const kept = removed.size
    ? { ...root, removed: [...removed.values()] }
    : root;
  if (coveredBy)
    return {
      folders:
        kept === root ? folders : folders.map((f) => (f === root ? kept : f)),
      coveredBy,
    };
  const next = folders.flatMap((folder) =>
    folder === known ? [kept] : absorbed.includes(folder) ? [] : [folder],
  );
  return { folders: known ? next : [...next, kept] };
}

/** Parses gamefolders.json, keeping the rows that are folders. */
export function parseGameFolders(text: string): RememberedFolder[] {
  const data: unknown = JSON.parse(text);
  if (!Array.isArray(data)) return [];
  return data.reduce<RememberedFolder[]>((folders, row) => {
    const { emulator, path: folder, recursive, removed } = row ?? {};
    // Only paths inside the folder: they're joined to it.
    const inside = Array.isArray(removed)
      ? removed.filter(
          (file: unknown): file is string =>
            typeof file === 'string' &&
            file !== '' &&
            !path.win32.isAbsolute(file) &&
            !file.split(/[\\/]/).includes('..'),
        )
      : [];
    return isEmulatorKind(emulator) &&
      typeof folder === 'string' &&
      path.win32.isAbsolute(folder) &&
      typeof recursive === 'boolean'
      ? withFolder(
          folders,
          {
            emulator,
            path: path.win32.resolve(folder),
            recursive,
            ...(inside.length > 0 && { removed: inside }),
            // A folder inside another was kept for a reason when it was added.
          },
          () => true,
        ).folders
      : folders;
  }, []);
}

/** Whether a game file was taken out of the library from a folder of its emulator. */
export function isRemoved(
  folders: RememberedFolder[],
  emulator: EmulatorKind,
  file: string,
): boolean {
  return folders.some(
    (folder) =>
      folder.emulator === emulator &&
      !!folder.removed?.some(
        (gone) =>
          path.win32.join(folder.path, gone).toLowerCase() ===
          path.win32.resolve(file).toLowerCase(),
      ),
  );
}

/**
 * The folders with games taken out of the library remembered as removed
 * (`gone`), or with games added back forgotten (`back`).
 */
export function withRemoved(
  folders: RememberedFolder[],
  gone: Entry[],
  back: string[] = [],
): RememberedFolder[] {
  const returning = new Set(back.map((file) => file.toLowerCase()));
  const next = folders.map((folder) => {
    const removed = [
      ...(folder.removed ?? []).filter(
        (file) =>
          !returning.has(path.win32.join(folder.path, file).toLowerCase()),
      ),
      ...gone
        .filter((entry) => folderOf(entry, folders) === folder)
        .map((entry) => path.win32.relative(folder.path, entry.target)),
    ];
    const same =
      removed.length === (folder.removed?.length ?? 0) &&
      removed.every((file, i) => file === folder.removed?.[i]);
    if (same) return folder;
    const { removed: _old, ...rest } = folder;
    return removed.length > 0 ? { ...rest, removed } : rest;
  });
  return next.every((folder, i) => folder === folders[i]) ? folders : next;
}

/**
 * The remembered folder an emulator game is in, the innermost when they
 * nest. Worked out from the game's path, so nothing is kept on the entry.
 */
export function folderOf(
  entry: Entry,
  folders: RememberedFolder[],
): RememberedFolder | undefined {
  return folders
    .filter((folder) => {
      if (folder.emulator !== entry.emulator) return false;
      // 1 for a game right in the folder.
      const depth = depthBelow(folder.path, entry.target);
      return depth !== null && depth > 0 && (folder.recursive || depth === 1);
    })
    .sort((a, b) => b.path.length - a.path.length)[0];
}

/**
 * Where each of a folder's games would be if the folder were at `to`, by
 * entry ID: at the same place inside it.
 */
export function movedGames(
  library: Entry[],
  folders: RememberedFolder[],
  folder: RememberedFolder,
  to: string,
): Map<string, string> {
  const moved = new Map<string, string>();
  for (const entry of library) {
    if (folderOf(entry, folders) !== folder) continue;
    const inside = path.win32.relative(folder.path, entry.target);
    moved.set(entry.id, path.win32.join(to, inside));
  }
  return moved;
}

/** Each folder with how many of the library's games are its, by console. */
export function folderCounts(library: Entry[], folders: RememberedFolder[]) {
  const counted = folders.map((folder) => ({
    ...folder,
    games: 0,
    consoles: {} as FolderInfo['consoles'],
  }));
  for (const entry of library) {
    const folder = folderOf(entry, folders);
    if (!folder) continue;
    const row = counted[folders.indexOf(folder)];
    row.games++;
    if (entry.system) {
      row.consoles[entry.system] = (row.consoles[entry.system] ?? 0) + 1;
    }
  }
  return counted;
}
