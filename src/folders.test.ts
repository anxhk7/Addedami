import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Entry } from './library.ts';
import {
  folderCounts,
  folderOf,
  parseGameFolders,
  withFolder,
  type RememberedFolder,
} from './folders.ts';

const dolphin = (path: string, recursive = true): RememberedFolder => ({
  emulator: 'dolphin',
  path,
  recursive,
});

const game = (target: string, extra: Partial<Entry> = {}): Entry => ({
  id: target,
  name: target,
  target,
  args: '',
  cwd: '',
  icon: '',
  emulator: 'dolphin',
  ...extra,
});

test('gamefolders.json keeps good rows and drops bad ones', () => {
  const rows = [
    dolphin('D:\\Games\\'),
    { emulator: 'nope', path: 'D:\\A', recursive: true },
    { emulator: 'dolphin', path: 'relative', recursive: true },
    { emulator: 'dolphin', path: 'D:\\B' },
    null,
    'D:\\C',
    dolphin('d:\\games'),
    { ...dolphin('E:\\Wii', false), extra: 1 },
  ];
  assert.deepEqual(parseGameFolders(JSON.stringify(rows)), [
    dolphin('d:\\games'),
    dolphin('E:\\Wii', false),
  ]);
  assert.deepEqual(parseGameFolders('{}'), []);
});

test('a folder is kept once, whatever its case or trailing slash', () => {
  const { folders } = withFolder(
    [dolphin('D:\\Games', false)],
    dolphin('d:\\GAMES\\'),
  );
  assert.equal(folders.length, 1);
  assert.equal(folders[0].recursive, true);
});

test('a folder inside a remembered one is covered by it', () => {
  const games = dolphin('D:\\Games');
  const inside = withFolder([games], dolphin('D:\\Games\\Wii'));
  assert.equal(inside.coveredBy, games);
  assert.deepEqual(inside.folders, [games]);
  // Too far down for the scan to reach, or the outer one doesn't look in.
  const deep = dolphin('D:\\Games\\a\\b\\c\\d');
  assert.equal(withFolder([games], deep).folders.length, 2);
  const flat = [dolphin('D:\\Games', false)];
  assert.equal(withFolder(flat, dolphin('D:\\Games\\Wii')).folders.length, 2);
  // Another emulator's folder covers nothing of this one's.
  const other: RememberedFolder = { ...games, emulator: 'cemu' };
  assert.equal(
    withFolder([other], dolphin('D:\\Games\\Wii')).folders.length,
    2,
  );
});

test('adding a parent replaces the folders inside it', () => {
  const other = dolphin('E:\\More');
  const { folders } = withFolder(
    [dolphin('D:\\Games\\Wii'), other, dolphin('D:\\Games\\GC', false)],
    dolphin('D:\\Games'),
  );
  assert.deepEqual(folders, [other, dolphin('D:\\Games')]);
});

test('a game belongs to the innermost folder of its emulator', () => {
  const outer = dolphin('D:\\Games', false);
  const inner = dolphin('D:\\Games\\Wii');
  const folders = [outer, inner];
  assert.equal(folderOf(game('D:\\games\\a.iso'), folders), outer);
  assert.equal(folderOf(game('D:\\Games\\Wii\\VC\\b.wad'), folders), inner);
  // The outer one isn't recursive, and these are outside both.
  assert.equal(folderOf(game('D:\\Games\\GC\\c.iso'), folders), undefined);
  assert.equal(folderOf(game('D:\\Games2\\d.iso'), folders), undefined);
  assert.equal(
    folderOf(game('D:\\Games\\a.iso', { emulator: 'pcsx2' }), folders),
    undefined,
  );
});

test('games are counted once, by console', () => {
  const folders = [dolphin('D:\\Games'), dolphin('D:\\Games\\a\\b\\c\\d')];
  const library = [
    game('D:\\Games\\1.iso', { system: 'gamecube' }),
    game('D:\\Games\\2.wbfs', { system: 'wii' }),
    game('D:\\Games\\3.iso'),
    game('D:\\Games\\a\\b\\c\\d\\4.iso', { system: 'gamecube' }),
  ];
  assert.deepEqual(
    folderCounts(library, folders).map(({ games, consoles }) => [
      games,
      consoles,
    ]),
    [
      [3, { gamecube: 1, wii: 1 }],
      [1, { gamecube: 1 }],
    ],
  );
});
