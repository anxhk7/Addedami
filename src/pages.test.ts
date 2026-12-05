import assert from 'node:assert/strict';
import { test } from 'node:test';
import { moveEntry, parseLibrary, type Entry } from './library.ts';
import {
  DEFAULT_PAGES,
  libraryIndex,
  pageOf,
  parsePages,
  removePage,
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
  assert.equal(parseLibrary(line('work'))[0].page, 'work');
  assert.throws(() => parseLibrary(line('a"b')));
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
