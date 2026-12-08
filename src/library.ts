import path from 'node:path';
import { isHexColor } from './color.ts';
import { EPIC_APP } from './epic.ts';
import { isAppId } from './winapps.ts';
import {
  gameName,
  isEmulatorKind,
  isSystemId,
  SYSTEMS,
  type EmulatorKind,
  type SystemId,
} from './emulators.ts';

export type Entry = {
  id: string;
  name: string;
  /** Absolute path to the .exe, or to the game file if `emulator` is set. */
  target: string;
  /** Raw Windows argument string, passed to the program verbatim. */
  args: string;
  cwd: string;
  /** data: URL of the program's icon, or '' if it has none. */
  icon: string;
  /** Set for Steam games, which Steam launches; target, args and cwd are ''. */
  steamAppId?: string;
  /** Set for Epic games, which the Epic Games Launcher starts; as Steam's. */
  epicApp?: string;
  /**
   * Set for Microsoft Store apps, which Windows starts by this ID; as
   * Steam's, they have no target.
   */
  appId?: string;
  /** A GOG installation still launches its own executable and arguments. */
  gogId?: string;
  /** Set for emulator games; the emulator's .exe comes from Settings. */
  emulator?: EmulatorKind;
  /** An emulator game's console, when it could be told; console pages use it. */
  system?: SystemId;
  /** The library page it was put on by hand; otherwise it's sorted. */
  page?: string;
  /**
   * Set when the user chose a cover: when, in ms, so a new one isn't served
   * from the image cache. The image itself is kept by main.
   */
  cover?: string;
  /** For a PC port: the console whose cover the user picked. */
  coverSystem?: SystemId;
  /** A program's case color: the main color of its icon, as #rrggbb. */
  iconColor?: string;
  /** Marked as a favorite; the page's Show menu can list only these. */
  favorite?: true;
  /** Hidden from its page; Show > Hidden lists these. */
  hidden?: true;
};

/** Page IDs: short, and safe inside an element ID. */
export const PAGE_ID = /^[\w-]{1,64}$/;

/** `skipped` counts files that were already in the library. */
export type AddResult = {
  library: Entry[];
  added: number;
  skipped: number;
  errors: string[];
};

/**
 * Why a launch failed. `locate` says which file went missing, so the page can
 * offer to find it: the game file, the emulator, or the program itself.
 * `admin` offers to run the program as administrator, and `running` to
 * start another copy of one still open.
 */
export type LaunchProblem = {
  message: string;
  locate?: 'game' | 'emulator' | 'program';
  admin?: true;
  running?: true;
};

export type LaunchResult = LaunchProblem | { requested: true } | null;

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
  const extension = path.win32.extname(source).toLowerCase();
  if (['.7z', '.rar', '.zip'].includes(extension)) {
    throw new Error("it's an archive. Extract the game from it first.");
  }
  if (!shortcut && extension !== '.exe') {
    throw new Error(`Addedami can't open ${extension || 'these'} files yet.`);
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
    name: fileName(path.win32.parse(source).name),
    target,
    args: shortcut?.args ?? '',
    cwd: shortcut?.cwd || path.win32.dirname(target),
  };
}

/**
 * Builds a library entry from the text of a Steam .url shortcut, plus the
 * path of the icon Steam saved for it ('' if none). Other .url shortcuts,
 * such as web links, are refused.
 */
export function newSteamEntry(id: string, source: string, text: string) {
  const steamAppId = /^URL=steam:\/\/rungameid\/(\d{1,20})\s*$/im.exec(
    text,
  )?.[1];
  if (!steamAppId) {
    throw new Error('only Steam and Epic game shortcuts (.url) are supported.');
  }
  const icon = /^IconFile=(.+?)\s*$/im.exec(text)?.[1] ?? '';
  const entry: Omit<Entry, 'icon'> = {
    id,
    name: fileName(path.win32.parse(source).name),
    target: '',
    args: '',
    cwd: '',
    steamAppId,
  };
  const iconFile =
    path.win32.isAbsolute(icon) &&
    path.win32.extname(icon).toLowerCase() === '.ico'
      ? icon
      : '';
  return { entry, iconFile };
}

/** Builds a library entry for an Epic game, launched through the launcher. */
export function newEpicEntry(
  id: string,
  name: string,
  epicApp: string,
): Omit<Entry, 'icon'> {
  return { id, name: fileName(name), target: '', args: '', cwd: '', epicApp };
}

/** Builds a library entry for a game file the given emulator plays. */
export function newGameEntry(
  id: string,
  source: string,
  emulator: EmulatorKind,
  system?: SystemId,
): Omit<Entry, 'icon'> {
  return {
    id,
    name: fileName(gameName(source)),
    target: source,
    args: '',
    cwd: path.win32.dirname(source),
    emulator,
    ...(system && { system }),
  };
}

const FIELDS = ['id', 'name', 'target', 'args', 'cwd', 'icon'] as const;

/**
 * Parses library.json: its valid entries, and the rows that aren't, so one
 * bad row doesn't cost the rest. Throws if the file isn't a list.
 */
export function parseLibrary(text: string): {
  entries: Entry[];
  invalid: unknown[];
} {
  const data: unknown = JSON.parse(text);
  if (!Array.isArray(data)) {
    throw new Error('The library file is not a list of entries.');
  }
  return {
    entries: data.filter(isEntry),
    invalid: data.filter((row) => !isEntry(row)),
  };
}

function isEntry(value: unknown): value is Entry {
  return (
    typeof value === 'object' &&
    value !== null &&
    FIELDS.every(
      (field) => typeof (value as Record<string, unknown>)[field] === 'string',
    ) &&
    // Launching builds a steam:// link from this, so it must be digits only.
    (!('steamAppId' in value) ||
      (typeof value.steamAppId === 'string' &&
        /^\d{1,20}$/.test(value.steamAppId))) &&
    // And a launcher link from this.
    (!('epicApp' in value) ||
      (typeof value.epicApp === 'string' && EPIC_APP.test(value.epicApp))) &&
    // And a command line from this.
    (!('appId' in value) || isAppId(value.appId)) &&
    (!('gogId' in value) ||
      (typeof value.gogId === 'string' && /^\d{1,20}$/.test(value.gogId))) &&
    (!('emulator' in value) || isEmulatorKind(value.emulator)) &&
    (!('system' in value) || isSystemId(value.system)) &&
    (!('page' in value) ||
      (typeof value.page === 'string' && PAGE_ID.test(value.page))) &&
    (!('cover' in value) ||
      (typeof value.cover === 'string' && /^\d{1,20}$/.test(value.cover))) &&
    (!('coverSystem' in value) || isSystemId(value.coverSystem)) &&
    // It goes into the page's CSS.
    (!('iconColor' in value) || isHexColor(value.iconColor)) &&
    (!('favorite' in value) || value.favorite === true) &&
    (!('hidden' in value) || value.hidden === true)
  );
}

/** A start folder as Windows sees it: an empty one is the program's own. */
export const startFolder = (cwd: string, target: string) =>
  path.win32
    .normalize(cwd || path.win32.dirname(target))
    .replace(/\\+$/, '')
    .toLowerCase();

/**
 * Whether the library already launches the same thing: the same Steam or
 * Epic game, Store app, or the same file (Windows paths ignore case) with the same
 * arguments and, for a program, the same start folder, since a program can
 * act differently started from elsewhere. A `cwd` left out isn't compared,
 * as for a game file, which its emulator starts.
 */
export function isInLibrary(
  library: Entry[],
  entry: Pick<Entry, 'target' | 'args' | 'steamAppId' | 'epicApp' | 'appId'> & {
    cwd?: string;
  },
): boolean {
  // An older Epic shortcut names the game alone.
  const epicGame = (epicApp: string) => epicApp.split(':').at(-1);
  return library.some((item) =>
    entry.steamAppId
      ? item.steamAppId === entry.steamAppId
      : entry.epicApp
        ? !!item.epicApp && epicGame(item.epicApp) === epicGame(entry.epicApp)
        : entry.appId
          ? item.appId === entry.appId
          : !item.steamAppId &&
            !item.epicApp &&
            !item.appId &&
            item.target.toLowerCase() === entry.target.toLowerCase() &&
            item.args === entry.args &&
            (entry.cwd === undefined ||
              !!item.emulator ||
              startFolder(item.cwd, item.target) ===
                startFolder(entry.cwd, entry.target)),
  );
}

export const MAX_NAME = 100;

const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/**
 * A name's first character as it reads: a whole emoji or accented letter,
 * where charAt(0) would take half of one.
 */
export const initial = (name: string) =>
  graphemes.segment(name)[Symbol.iterator]().next().value?.segment ?? '';

/** A name the user typed, tidied for storage, or null if nothing is left. */
export function cleanName(name: unknown): string | null {
  if (typeof name !== 'string') return null;
  // Tabs, newlines and other control characters would print as boxes.
  const tidy = name.replace(/[\p{Cc}\s]+/gu, ' ').trim();
  // Array.from counts characters, so the cap never splits an emoji in half.
  return Array.from(tidy).slice(0, MAX_NAME).join('').trimEnd() || null;
}

/** A name taken from a file, held to the same limit as a typed one. */
function fileName(name: string) {
  return cleanName(name) ?? name;
}

/**
 * The IDs from one entry to another, both included, in library order, for a
 * Shift+click range. If the first entry is gone, just the second.
 */
export function idsBetween(library: Entry[], from: string, to: string) {
  const start = library.findIndex((entry) => entry.id === from);
  const end = library.findIndex((entry) => entry.id === to);
  if (start < 0 || end < 0) return [to];
  return library
    .slice(Math.min(start, end), Math.max(start, end) + 1)
    .map((entry) => entry.id);
}

/**
 * The list with one entry (or page) moved to the given index, kept in range.
 * An unknown ID changes nothing.
 */
export function moveEntry<T extends { id: string }>(
  library: T[],
  id: string,
  to: number,
): T[] {
  const from = library.findIndex((entry) => entry.id === id);
  if (from < 0) return library;
  const rest = library.filter((_, index) => index !== from);
  rest.splice(Math.max(0, Math.min(rest.length, to)), 0, library[from]);
  return rest;
}

/** How a page lists its entries; `own` is the order they were arranged in. */
export const SORTS = ['own', 'name', 'source'] as const;
export type Sort = (typeof SORTS)[number];

// Numbers in names count up (Sonic 2 before Sonic 10), and case is ignored.
const byName = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: 'base',
}).compare;

/**
 * Steam games, Epic games, then other programs, then emulated games console
 * by console.
 */
const source = (entry: Entry) =>
  entry.steamAppId
    ? '0'
    : entry.epicApp
      ? '1'
      : entry.gogId
        ? '1g'
        : entry.appId
          ? '2s'
          : entry.emulator
            ? `3${entry.system ? SYSTEMS[entry.system].name : ''}`
            : '2';

/** What a page's Show menu narrows it to. */
export const FILTERS = [
  'all',
  'favorites',
  'steam',
  'epic',
  'gog',
  'store',
  'emulated',
  'programs',
  'hidden',
] as const;
export type Filter = (typeof FILTERS)[number];

const sourceOf = (entry: Entry): Filter =>
  entry.steamAppId
    ? 'steam'
    : entry.epicApp
      ? 'epic'
      : entry.gogId
        ? 'gog'
        : entry.appId
          ? 'store'
          : entry.emulator
            ? 'emulated'
            : 'programs';

/** Text as a search compares it: without case or accents. */
const folded = (text: string) =>
  text.normalize('NFKD').replace(/\p{M}/gu, '').toLocaleLowerCase();

/**
 * Whether a page shows an entry: hidden ones only under Hidden, and with a
 * search, only one whose name holds it. Punctuation counts as typed.
 */
export function isShown(entry: Entry, filter: Filter, search: string) {
  const fits =
    filter === 'hidden'
      ? entry.hidden
      : !entry.hidden &&
        (filter === 'all' ||
          (filter === 'favorites'
            ? entry.favorite
            : sourceOf(entry) === filter));
  return Boolean(fits) && folded(entry.name).includes(folded(search.trim()));
}

/** The Show choices worth offering for a page's entries, All first. */
export function filtersFor(library: Entry[]): Filter[] {
  const sources = new Set(
    library.filter((entry) => !entry.hidden).map(sourceOf),
  );
  return FILTERS.filter((filter) =>
    filter === 'all'
      ? true
      : filter === 'favorites'
        ? library.some((entry) => entry.favorite && !entry.hidden)
        : filter === 'hidden'
          ? library.some((entry) => entry.hidden)
          : sources.size > 1 && sources.has(filter),
  );
}

/** The entries in the given order, A to Z within each source. */
export function sortEntries(library: Entry[], sort: Sort): Entry[] {
  if (sort === 'own') return library;
  return [...library].sort(
    (a, b) =>
      (sort === 'source' ? byName(source(a), source(b)) : 0) ||
      byName(a.name, b.name),
  );
}
