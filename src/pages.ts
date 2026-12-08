import { gamesOf, isSystemId, SYSTEMS, type SystemId } from './emulators.ts';
import { MAX_NAME, moveEntry, PAGE_ID, type Entry } from './library.ts';

export const PAGE_ICONS = [
  'library',
  'games',
  'apps',
  'work',
  'star',
  'music',
  'film',
  'code',
] as const;
export type PageIcon = (typeof PAGE_ICONS)[number];

/**
 * A console page (`system` set) holds that console's emulator games; the
 * Steam page (`steam` set) holds Steam games, the Epic page (`epic`) Epic's.
 */
export type Page = {
  id: string;
  name: string;
  icon: PageIcon;
  system?: SystemId;
  steam?: true;
  epic?: true;
};

/**
 * How the library is split into pages. `games` and `apps` are the pages that
 * games and other programs go to unless one was put on a page by hand.
 */
export type Pages = {
  split: boolean;
  list: Page[];
  games: string;
  apps: string;
};

export const DEFAULT_PAGES: Pages = {
  split: true,
  list: [
    { id: 'games', name: 'Games', icon: 'games' },
    { id: 'apps', name: 'Apps', icon: 'apps' },
  ],
  games: 'games',
  apps: 'apps',
};

/** Saved pages, or the defaults if there are none or they don't parse. */
export function parsePages(text: string | null): Pages {
  let data: Partial<Record<keyof Pages, unknown>>;
  try {
    data = JSON.parse(text ?? '');
  } catch {
    return DEFAULT_PAGES;
  }
  if (typeof data !== 'object' || data === null) return DEFAULT_PAGES;
  const list: Page[] = [];
  for (const page of Array.isArray(data.list) ? data.list : []) {
    if (isPage(page) && !list.some((p) => p.id === page.id)) list.push(page);
  }
  if (list.length === 0) return DEFAULT_PAGES;
  const target = (id: unknown) =>
    list.some((page) => page.id === id) ? (id as string) : list[0].id;
  return {
    split: data.split !== false,
    list,
    games: target(data.games),
    apps: target(data.apps),
  };
}

function isPage(value: unknown): value is Page {
  if (typeof value !== 'object' || value === null) return false;
  const { id, name, icon } = value as Record<string, unknown>;
  return (
    (!('system' in value) || isSystemId(value.system)) &&
    (!('steam' in value) || value.steam === true) &&
    (!('epic' in value) || value.epic === true) &&
    typeof id === 'string' &&
    PAGE_ID.test(id) &&
    typeof name === 'string' &&
    name.trim() !== '' &&
    Array.from(name).length <= MAX_NAME &&
    PAGE_ICONS.includes(icon as PageIcon)
  );
}

export const isGame = (entry: Entry) =>
  Boolean(entry.emulator || entry.steamAppId || entry.epicApp || entry.gogId);

/** The page of its own an entry has: its console's, or its store's. */
export const ownPage = (entry: Entry, pages: Pages): string | undefined =>
  pages.list.find(
    (page) =>
      (entry.system && page.system === entry.system) ||
      (entry.steamAppId && page.steam) ||
      (entry.epicApp && page.epic),
  )?.id;

/**
 * How many games and programs show where Settings sends them: not put on a
 * page by hand, and with no console or store page of their own. Changing
 * where Settings sends them moves these.
 */
export function followers(library: Entry[], pages: Pages) {
  const counts = { games: 0, apps: 0 };
  for (const entry of library) {
    const placed = pages.list.some((page) => page.id === entry.page);
    if (placed || ownPage(entry, pages)) continue;
    counts[isGame(entry) ? 'games' : 'apps']++;
  }
  return counts;
}

/**
 * The page an entry shows on: the one it was put on by hand, else its own
 * page, else by its kind.
 */
export function pageOf(entry: Entry, pages: Pages): string {
  if (entry.page && pages.list.some((page) => page.id === entry.page)) {
    return entry.page;
  }
  return ownPage(entry, pages) ?? (isGame(entry) ? pages.games : pages.apps);
}

/**
 * What a page holds, from where Settings sends games and programs: a console
 * page, a store's page and the page games go to hold games, the one programs
 * go to holds apps, and any other page, or the whole library (`null`), holds
 * both.
 */
export type PageKind = 'games' | 'apps' | 'items';

export function pageKind(pages: Pages, id: string | null): PageKind {
  if (
    pages.list.some(
      (page) => page.id === id && (page.system || page.steam || page.epic),
    )
  ) {
    return 'games';
  }
  if (id !== null && id === pages.games && id !== pages.apps) return 'games';
  if (id !== null && id === pages.apps && id !== pages.games) return 'apps';
  return 'items';
}

/**
 * What a page's count and buttons call what it shows. A program moved to a
 * console page by hand makes it mixed; elsewhere a PC game is a plain .exe,
 * so a program can't be told from one.
 */
export const shownKind = (
  kind: PageKind,
  entries: Entry[],
  consolePage: boolean,
): PageKind =>
  consolePage && entries.some((entry) => !isGame(entry)) ? 'items' : kind;

const NOUNS: Record<PageKind, [string, string]> = {
  games: ['game', 'games'],
  apps: ['app', 'apps'],
  items: ['item', 'items'],
};

/** "1 game", "27 games". */
export const countOf = (count: number, kind: PageKind) =>
  `${count} ${NOUNS[kind][count === 1 ? 0 : 1]}`;

/** "Add game", "Add app", "Add item". */
export const addLabel = (kind: PageKind) => `Add ${NOUNS[kind][0]}`;

/**
 * The line reporting an add: "8 games added · 2 already in your library",
 * naming the pages they went to when that isn't the page shown. Null when
 * nothing was added or skipped.
 */
export function addedSummary(
  added: number,
  skipped: number,
  kind: PageKind,
  elsewhere: string[] = [],
): string | null {
  const parts: string[] = [];
  if (added > 0) {
    const to = elsewhere.length > 0 ? ` to ${elsewhere.join(' and ')}` : '';
    parts.push(`${countOf(added, kind)} added${to}`);
  }
  if (skipped > 0) {
    parts.push(
      `${added > 0 ? skipped : countOf(skipped, kind)} already in your library`,
    );
  }
  return parts.length > 0 ? parts.join(' · ') : null;
}

/**
 * The pages with a console page for each of `systems` that has none, or the
 * same pages if they all have one.
 */
export function withConsolePages(
  pages: Pages,
  systems: SystemId[],
  newId: () => string,
): Pages {
  const missing = [...new Set(systems)].filter(
    (system) => !pages.list.some((page) => page.system === system),
  );
  if (missing.length === 0) return pages;
  const added = missing.map((system) => ({
    id: newId(),
    name: SYSTEMS[system].name,
    icon: 'games' as const,
    system,
  }));
  return { ...pages, list: [...pages.list, ...added] };
}

function bySystem(entries: Entry[], unknown?: SystemId) {
  const counts = new Map<SystemId | undefined, Entry[]>();
  for (const entry of entries) {
    const system = entry.system ?? unknown;
    counts.set(system, [...(counts.get(system) ?? []), entry]);
  }
  return counts;
}

/**
 * The line reporting a folder added on a console page, which may hold other
 * consoles' games too: "11 GameCube games added · 9 Wii games went to the
 * Wii page". Null when nothing was added or skipped.
 */
export function consoleSummary(
  added: Entry[],
  skipped: number,
  own: SystemId,
  pages: Pages,
): string | null {
  const parts = [...bySystem(added, own)]
    .sort(([a]) => (a === own ? -1 : 1))
    .map(([system, entries]) => {
      const games = gamesOf(entries.length, system!);
      if (system === own) return `${games} added`;
      const page = pages.list.find(
        (p) => p.id === pageOf(entries[0], pages),
      )!.name;
      return `${games} went to the ${page} page`;
    });
  const already = addedSummary(0, skipped, 'games');
  if (already) {
    parts.push(
      added.length > 0 ? `${skipped} already in your library` : already,
    );
  }
  return parts.length > 0 ? parts.join(' · ') : null;
}

/** What a rescan found: "3 new games found: 2 GameCube, 1 Wii". */
export function newGamesSummary(added: Entry[]): string | null {
  if (added.length === 0) return null;
  const counts = [...bySystem(added)];
  const games = added.length === 1 ? 'game' : 'games';
  const [first] = counts[0];
  if (counts.length === 1 && first) {
    return `${added.length} new ${SYSTEMS[first].name} ${games} found`;
  }
  const split = counts.every(([system]) => system)
    ? `: ${counts.map(([system, of]) => `${of.length} ${SYSTEMS[system!].name}`).join(', ')}`
    : '';
  return `${added.length} new ${games} found${split}`;
}

/**
 * The pages without one; what went to it goes to the first page left. The
 * last page can't be removed.
 */
export function removePage(pages: Pages, id: string): Pages {
  const list = pages.list.filter((page) => page.id !== id);
  if (list.length === 0) return pages;
  const keep = (target: string) => (target === id ? list[0].id : target);
  return { ...pages, list, games: keep(pages.games), apps: keep(pages.apps) };
}

/**
 * Where removing a page sends what's on it: "Its 10 games will appear in
 * Games." Null when the page is empty.
 */
export function removalNote(
  library: Entry[],
  pages: Pages,
  id: string,
): string | null {
  const on = library.filter((entry) => pageOf(entry, pages) === id);
  if (on.length === 0) return null;
  const after = removePage(pages, id);
  const names = [...new Set(on.map((entry) => pageOf(entry, after)))].map(
    (to) => after.list.find((page) => page.id === to)?.name ?? to,
  );
  return `Its ${countOf(on.length, pageKind(pages, id))} will appear in ${names.join(' and ')}.`;
}

/**
 * Moving an entry to `to` among those `shown` on a page, as an index in the
 * whole library for moveEntry: just before the entry it now precedes on the
 * page, or just after the one it follows.
 */
export function libraryIndex(
  library: Entry[],
  shown: Entry[],
  id: string,
  to: number,
): number {
  const order = moveEntry(shown, id, to);
  const at = order.findIndex((entry) => entry.id === id);
  const rest = library.filter((entry) => entry.id !== id);
  const next = order[at + 1];
  if (next) return rest.findIndex((entry) => entry.id === next.id);
  const previous = order[at - 1];
  return previous
    ? rest.findIndex((entry) => entry.id === previous.id) + 1
    : rest.length;
}
