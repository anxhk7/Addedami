import path from 'node:path';
import {
  isEmulatorKind,
  SCAN_DEPTH,
  type EmulatorKind,
  type SystemId,
} from './emulators.ts';
import type { Entry } from './library.ts';

/** A games folder Addedami remembers and rescans, for one emulator. */
export type RememberedFolder = {
  emulator: EmulatorKind;
  path: string;
  recursive: boolean;
};

/** A remembered folder as the page sees it. */
export type FolderInfo = RememberedFolder & {
  status: 'ok' | 'missing' | 'unreadable';
  games: number;
  /** Its games by console; one whose console isn't known is only counted. */
  consoles: Partial<Record<SystemId, number>>;
};

/** How many folders `inner` is below `outer`: 0 for itself, null if outside. */
function depthBelow(outer: string, inner: string): number | null {
  // Windows paths ignore case, and so does this.
  const relative = path.win32.relative(outer, inner);
  if (relative === '') return 0;
  const parts = relative.split('\\');
  return path.win32.isAbsolute(relative) || parts[0] === '..'
    ? null
    : parts.length;
}

export const sameFolder = (
  a: Pick<RememberedFolder, 'emulator' | 'path'>,
  b: Pick<RememberedFolder, 'emulator' | 'path'>,
) => a.emulator === b.emulator && depthBelow(a.path, b.path) === 0;

/** Whether scanning `outer` already looks into `inner`. */
function covers(outer: RememberedFolder, inner: RememberedFolder) {
  const depth = depthBelow(outer.path, inner.path);
  // shortcut: games further down than SCAN_DEPTH from `outer` but within it
  // from `inner` are only found when `inner` is added; walk both if reported.
  return (
    outer.emulator === inner.emulator &&
    outer.recursive &&
    depth !== null &&
    depth > 0 &&
    depth <= SCAN_DEPTH
  );
}

/**
 * The folders with one more. A folder another one already covers isn't kept,
 * and is named in `coveredBy`; one that covers others replaces them.
 */
export function withFolder(
  folders: RememberedFolder[],
  added: RememberedFolder,
): { folders: RememberedFolder[]; coveredBy?: RememberedFolder } {
  const coveredBy = folders.find((folder) => covers(folder, added));
  if (coveredBy) return { folders, coveredBy };
  const known = folders.find((folder) => sameFolder(folder, added));
  const kept = { ...added, recursive: added.recursive || !!known?.recursive };
  const next = folders
    .map((folder) => (folder === known ? kept : folder))
    .filter((folder) => !covers(kept, folder));
  return { folders: known ? next : [...next, kept] };
}

/** Parses gamefolders.json, keeping the rows that are folders. */
export function parseGameFolders(text: string): RememberedFolder[] {
  const data: unknown = JSON.parse(text);
  if (!Array.isArray(data)) return [];
  return data.reduce<RememberedFolder[]>((folders, row) => {
    const { emulator, path: folder, recursive } = row ?? {};
    return isEmulatorKind(emulator) &&
      typeof folder === 'string' &&
      path.win32.isAbsolute(folder) &&
      typeof recursive === 'boolean'
      ? withFolder(folders, {
          emulator,
          path: path.win32.resolve(folder),
          recursive,
        }).folders
      : folders;
  }, []);
}

/**
 * The remembered folder an emulator game is in, the innermost when they
 * nest. Worked out from the game's path, so nothing is kept on the entry.
 */
export function folderOf(
  entry: Entry,
  folders: RememberedFolder[],
): RememberedFolder | undefined {
  const parent = path.win32.dirname(entry.target);
  return folders
    .filter((folder) => {
      if (folder.emulator !== entry.emulator) return false;
      const depth = depthBelow(folder.path, parent);
      return depth !== null && (folder.recursive || depth === 0);
    })
    .sort((a, b) => b.path.length - a.path.length)[0];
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
