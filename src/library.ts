import path from 'node:path';

export type Entry = {
  id: string;
  name: string;
  /** Absolute path to the .exe. */
  target: string;
  /** Raw Windows argument string, passed to the program verbatim. */
  args: string;
  cwd: string;
  /** data: URL of the program's icon, or '' if it has none. */
  icon: string;
};

export type AddResult = { library: Entry[]; added: number; errors: string[] };

/** The fields of Electron's ShortcutDetails that Addedami uses. */
export type Shortcut = { target: string; args?: string; cwd?: string };

/**
 * Builds a library entry from an .exe, or from a .lnk once Electron has read
 * it. Throws a message fit to show the user if the source can't be launched.
 */
export function newEntry(
  id: string,
  source: string,
  shortcut?: Shortcut,
): Omit<Entry, 'icon'> {
  if (path.win32.extname(source).toLowerCase() === '.url') {
    throw new Error("web and Steam shortcuts (.url) aren't supported yet.");
  }
  const target = shortcut ? shortcut.target : source;
  // Store app shortcuts have no file target; they launch by app ID.
  if (!target) throw new Error("it doesn't point to a program file.");
  if (
    !path.win32.isAbsolute(target) ||
    path.win32.extname(target).toLowerCase() !== '.exe'
  ) {
    throw new Error("it doesn't point to an .exe.");
  }
  return {
    id,
    // A shortcut's file name is the name the user already sees on the desktop.
    name: path.win32.parse(source).name,
    target,
    args: shortcut?.args ?? '',
    cwd: shortcut?.cwd || path.win32.dirname(target),
  };
}

const FIELDS = ['id', 'name', 'target', 'args', 'cwd', 'icon'] as const;

/** Parses library.json. Throws if the file isn't a list of valid entries. */
export function parseLibrary(text: string): Entry[] {
  const data: unknown = JSON.parse(text);
  if (!Array.isArray(data) || !data.every(isEntry)) {
    throw new Error('The library file is not a list of entries.');
  }
  return data;
}

function isEntry(value: unknown): value is Entry {
  return (
    typeof value === 'object' &&
    value !== null &&
    FIELDS.every(
      (field) => typeof (value as Record<string, unknown>)[field] === 'string',
    )
  );
}

export const MAX_NAME = 100;

/** A name the user typed, tidied for storage, or null if nothing is left. */
export function cleanName(name: unknown): string | null {
  if (typeof name !== 'string') return null;
  // Tabs, newlines and other control characters would print as boxes.
  const tidy = name.replace(/[\p{Cc}\s]+/gu, ' ').trim();
  // Array.from counts characters, so the cap never splits an emoji in half.
  return Array.from(tidy).slice(0, MAX_NAME).join('').trimEnd() || null;
}
