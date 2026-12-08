import assert from 'node:assert/strict';
import { test } from 'node:test';
import { moveEntry, parseLibrary, type Entry } from './library.ts';
import {
  addedSummary,
  addLabel,
  consoleSummary,
  countOf,
  DEFAULT_PAGES,
  followers,
  libraryIndex,
  newGamesSummary,
  pageKind,
  pageOf,
  parsePages,
  removalNote,
  removePage,
  shownKind,
  withConsolePages,
  type Pages,
} from './pages.ts';

const entry = (id: string, extra: Partial<Entry> = {}): Entry => ({
  id,
  name: id,
  target: '',
  args: '',
  cwd: '',
  icon: '',
  ...extra,
});

const three: Pages = {
  ...DEFAULT_PAGES,
  list: [...DEFAULT_PAGES.list, { id: 'work', name: 'Work', icon: 'work' }],
};

test('games and programs sort to their pages unless put on one by hand', () => {
  assert.equal(pageOf(entry('a', { emulator: 'dolphin' }), three), 'games');
  assert.equal(pageOf(entry('b', { steamAppId: '220' }), three), 'games');
  assert.equal(pageOf(entry('c'), three), 'apps');
  assert.equal(pageOf(entry('d', { page: 'work' }), three), 'work');
  // A page that's gone: sorted again.
  assert.equal(pageOf(entry('e', { page: 'gone' }), three), 'apps');
});

test('what follows Settings is what has no page of its own or by hand', () => {
  const pages: Pages = {
    ...three,
    list: [
      ...three.list,
      { id: 'gc', name: 'GameCube', icon: 'games', system: 'gamecube' },
    ],
  };
  const library = [
    entry('a', { emulator: 'dolphin' }),
    entry('b', { emulator: 'dolphin', system: 'gamecube' }),
    entry('c'),
    entry('d', { page: 'work' }),
    entry('e', { page: 'gone' }),
  ];
  assert.deepEqual(followers(library, pages), { games: 1, apps: 2 });
});

test('removing a page says where what was on it goes', () => {
  const library = [
    entry('a', { emulator: 'dolphin', page: 'work' }),
    entry('b', { page: 'work' }),
    entry('c', { page: 'work' }),
    entry('d'),
  ];
  assert.equal(
    removalNote(library, three, 'work'),
    'Its 3 items will appear in Games and Apps.',
  );
  assert.equal(
    removalNote(library, three, 'apps'),
    'Its 1 app will appear in Games.',
  );
  assert.equal(removalNote([], three, 'work'), null);
});

test("a console's games go to its page unless put elsewhere by hand", () => {
  const pages: Pages = {
    ...three,
    list: [
      ...three.list,
      { id: 'gc', name: 'GameCube', icon: 'games', system: 'gamecube' },
    ],
  };
  const melee = entry('m', { emulator: 'dolphin', system: 'gamecube' });
  const mario = entry('k', { emulator: 'dolphin', system: 'wii' });
  assert.equal(pageOf(melee, pages), 'gc');
  assert.equal(pageOf(mario, pages), 'games');
  assert.equal(pageOf(entry('u', { emulator: 'dolphin' }), pages), 'games');
  assert.equal(pageOf({ ...melee, page: 'work' }, pages), 'work');
  assert.equal(pageKind(pages, 'gc'), 'games');
  // Its page removed, the game sorts as any game again.
  assert.equal(pageOf(melee, removePage(pages, 'gc')), 'games');
  // A console page is saved with its console; an unknown one is refused.
  const saved = parsePages(JSON.stringify(pages));
  assert.equal(saved.list.at(-1)?.system, 'gamecube');
  const bad = { ...pages, list: [{ ...pages.list[3], system: 'dolphin' }] };
  assert.deepEqual(parsePages(JSON.stringify(bad)), DEFAULT_PAGES);
});

test('Steam games go to the Steam page unless put elsewhere by hand', () => {
  const pages: Pages = {
    ...three,
    list: [
      ...three.list,
      { id: 's', name: 'Steam', icon: 'games', steam: true },
    ],
  };
  const portal = entry('p', { steamAppId: '400' });
  assert.equal(pageOf(portal, pages), 's');
  assert.equal(pageOf({ ...portal, page: 'work' }, pages), 'work');
  assert.equal(pageOf(entry('x', { emulator: 'dolphin' }), pages), 'games');
  assert.equal(pageOf(entry('y'), pages), 'apps');
  assert.equal(pageKind(pages, 's'), 'games');
  assert.equal(pageOf(portal, removePage(pages, 's')), 'games');
  assert.equal(parsePages(JSON.stringify(pages)).list.at(-1)?.steam, true);
  const bad = { ...pages, list: [{ ...pages.list[3], steam: 'yes' }] };
  assert.deepEqual(parsePages(JSON.stringify(bad)), DEFAULT_PAGES);
});

test('removing a page sends what went to it to the first page left', () => {
  const pages = removePage(three, 'games');
  assert.deepEqual(
    pages.list.map((page) => page.id),
    ['apps', 'work'],
  );
  assert.equal(pages.games, 'apps');
  assert.equal(pages.apps, 'apps');
  const last = { ...DEFAULT_PAGES, list: [DEFAULT_PAGES.list[0]] };
  assert.equal(removePage(last, 'games'), last);
});

test('saved pages are checked, and anything off falls back', () => {
  assert.deepEqual(parsePages(null), DEFAULT_PAGES);
  assert.deepEqual(parsePages('nope'), DEFAULT_PAGES);
  assert.deepEqual(parsePages('{"list":[]}'), DEFAULT_PAGES);
  const saved = parsePages(
    JSON.stringify({
      split: false,
      list: [
        { id: 'work', name: 'Work', icon: 'work' },
        { id: 'work', name: 'Again', icon: 'work' },
        { id: 'bad id!', name: 'X', icon: 'work' },
        { id: 'x', name: '  ', icon: 'work' },
        { id: 'y', name: 'Y', icon: 'rocket' },
      ],
      games: 'missing',
    }),
  );
  assert.deepEqual(saved, {
    split: false,
    list: [{ id: 'work', name: 'Work', icon: 'work' }],
    games: 'work',
    apps: 'work',
  });
});

test('an entry keeps only a well-formed page', () => {
  const line = (page: string) => JSON.stringify([{ ...entry('a'), page }]);
  assert.equal(parseLibrary(line('work')).entries[0].page, 'work');
  assert.deepEqual(parseLibrary(line('a"b')).entries, []);
});

test('moving on a page keeps the other pages in place', () => {
  // Library order a1 b1 a2 b2 a3; page A shows a1 a2 a3.
  const library = ['a1', 'b1', 'a2', 'b2', 'a3'].map((id) => entry(id));
  const shown = library.filter((e) => e.id.startsWith('a'));
  const order = (id: string, to: number) =>
    moveEntry(library, id, libraryIndex(library, shown, id, to)).map(
      (e) => e.id,
    );
  assert.deepEqual(order('a3', 0), ['a3', 'a1', 'b1', 'a2', 'b2']);
  assert.deepEqual(order('a1', 2), ['b1', 'a2', 'b2', 'a3', 'a1']);
  assert.deepEqual(order('a1', 1), ['b1', 'a2', 'b2', 'a1', 'a3']);
});

test('a page holds games, apps or both, by where Settings sends them', () => {
  assert.equal(pageKind(three, 'games'), 'games');
  assert.equal(pageKind(three, 'apps'), 'apps');
  assert.equal(pageKind(three, 'work'), 'items');
  assert.equal(pageKind(three, null), 'items');
  assert.equal(pageKind({ ...three, apps: 'games' }, 'games'), 'items');
});

test('a program on a console page makes it mixed', () => {
  const game = entry('g', { emulator: 'dolphin' });
  const program = entry('p');
  assert.equal(shownKind('games', [game], true), 'games');
  assert.equal(shownKind('games', [game, program], true), 'items');
  // On the Games page a PC game is a plain .exe too, so it stays games.
  assert.equal(shownKind('games', [game, program], false), 'games');
  assert.equal(shownKind('apps', [program], false), 'apps');
});

test('counts and add labels use the page noun, singular for one', () => {
  assert.equal(countOf(27, 'games'), '27 games');
  assert.equal(countOf(1, 'games'), '1 game');
  assert.equal(countOf(0, 'apps'), '0 apps');
  assert.equal(countOf(1, 'items'), '1 item');
  assert.equal(addLabel('games'), 'Add game');
  assert.equal(addLabel('apps'), 'Add app');
  assert.equal(addLabel('items'), 'Add item');
});

test('an add reports what was added, what was there, and where it went', () => {
  assert.equal(
    addedSummary(8, 2, 'games'),
    '8 games added · 2 already in your library',
  );
  assert.equal(addedSummary(1, 0, 'games'), '1 game added');
  assert.equal(addedSummary(0, 1, 'games'), '1 game already in your library');
  assert.equal(
    addedSummary(3, 0, 'items', ['Games']),
    '3 items added to Games',
  );
  assert.equal(
    addedSummary(2, 0, 'items', ['Games', 'Apps']),
    '2 items added to Games and Apps',
  );
  assert.equal(addedSummary(0, 0, 'games'), null);
});

test('the Epic page takes Epic games', () => {
  const pages: Pages = {
    ...three,
    list: [...three.list, { id: 'e', name: 'Epic', icon: 'games', epic: true }],
  };
  const fall = entry('f', { epicApp: 'a:b:c' });
  assert.equal(pageOf(fall, pages), 'e');
  assert.equal(pageOf(fall, three), 'games');
  // One put on another page by hand stays there.
  assert.equal(pageOf({ ...fall, page: 'work' }, pages), 'work');
  assert.equal(pageOf(entry('s', { steamAppId: '220' }), pages), 'games');
  assert.equal(pageKind(pages, 'e'), 'games');
  assert.equal(parsePages(JSON.stringify(pages)).list.at(-1)?.epic, true);
  const bad = { ...pages, list: [{ ...pages.list[3], epic: 'yes' }] };
  assert.deepEqual(parsePages(JSON.stringify(bad)), DEFAULT_PAGES);
  assert.equal(pageOf(fall, removePage(pages, 'e')), 'games');
});

test('missing console pages are made, once each', () => {
  let made = 0;
  const id = () => `new-${++made}`;
  const pages = withConsolePages(DEFAULT_PAGES, ['wii', 'wii'], id);
  assert.deepEqual(pages.list.at(-1), {
    id: 'new-1',
    name: 'Wii',
    icon: 'games',
    system: 'wii',
  });
  assert.equal(pages.list.length, DEFAULT_PAGES.list.length + 1);
  assert.equal(withConsolePages(pages, ['wii'], id), pages);
});

test('a folder added on a console page says where its games went', () => {
  const pages = withConsolePages(DEFAULT_PAGES, ['gamecube', 'wii'], () =>
    crypto.randomUUID(),
  );
  const games = [
    entry('a', { emulator: 'dolphin', system: 'wii' }),
    entry('b', { emulator: 'dolphin', system: 'gamecube' }),
    entry('c', { emulator: 'dolphin', system: 'gamecube' }),
  ];
  assert.equal(
    consoleSummary(games, 1, 'gamecube', pages),
    '2 GameCube games added · 1 Wii game went to the Wii page · 1 already in your library',
  );
  assert.equal(
    consoleSummary([], 2, 'gamecube', pages),
    '2 games already in your library',
  );
  assert.equal(consoleSummary([], 0, 'gamecube', pages), null);
});

test('a rescan says what it found', () => {
  const wii = entry('a', { system: 'wii' });
  const cube = entry('b', { system: 'gamecube' });
  assert.equal(newGamesSummary([]), null);
  assert.equal(newGamesSummary([wii]), '1 new Wii game found');
  assert.equal(
    newGamesSummary([cube, cube, wii]),
    '3 new games found: 2 GameCube, 1 Wii',
  );
  assert.equal(newGamesSummary([wii, entry('c')]), '2 new games found');
});
