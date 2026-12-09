import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Entry } from './library.ts';
import {
  answering,
  folderCounts,
  folderCountText,
  folderOf,
  isRemoved,
  movedGames,
  parseGameFolders,
  reaches,
  removalCount,
  withFolder,
  withRemoved,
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
  // A trailing slash, a drive's root, and a share.
  const slash = dolphin('D:\\Games\\');
  assert.equal(folderOf(game('D:\\Games\\a.iso'), [slash]), slash);
  const root = dolphin('D:\\', false);
  assert.equal(folderOf(game('D:\\a.iso'), [root]), root);
  const share = dolphin('\\\\nas\\roms');
  assert.equal(folderOf(game('\\\\nas\\roms\\x\\a.iso'), [share]), share);
  assert.equal(folderOf(game('\\\\nas\\roms2\\a.iso'), [share]), undefined);
});

test('a moved folder takes its games along, at the same place inside', () => {
  const outer = dolphin('D:\\Games');
  const inner = dolphin('D:\\Games\\Wii');
  const library = [
    game('D:\\Games\\a.iso'),
    game('D:\\games\\GC\\b.iso'),
    game('D:\\Games\\Wii\\c.wbfs'),
    game('E:\\Other\\d.iso'),
  ];
  assert.deepEqual(
    movedGames(library, [outer, inner], outer, 'F:\\Roms'),
    new Map([
      ['D:\\Games\\a.iso', 'F:\\Roms\\a.iso'],
      ['D:\\games\\GC\\b.iso', 'F:\\Roms\\GC\\b.iso'],
    ]),
  );
});

test('a folder row words its count for where it is shown', () => {
  const mixed = { games: 21, consoles: { gamecube: 11, wii: 9 } };
  assert.equal(folderCountText(mixed), '11 GameCube · 9 Wii · 1 other games');
  assert.equal(folderCountText(mixed, 'gamecube'), '11 GameCube games');
  assert.equal(folderCountText(mixed, 'wiiu'), 'No Wii U games');
  assert.equal(
    folderCountText({ games: 1, consoles: { wii: 1 } }),
    '1 Wii game',
  );
  assert.equal(folderCountText({ games: 2, consoles: {} }), '2 games');
  assert.equal(folderCountText({ games: 0, consoles: {} }), 'No games');
  const both = { games: 20, consoles: { gamecube: 11, wii: 9 } };
  assert.equal(removalCount(both, false), '20 games');
  assert.equal(removalCount(both, true), '20 games (11 GameCube, 9 Wii)');
  assert.equal(removalCount({ games: 1, consoles: {} }, true), 'game');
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

test('a share that is off is waited on once, however often it is asked', async () => {
  const looked: string[] = [];
  let finish = () => {};
  const answers = answering((root) => {
    looked.push(root);
    return root.startsWith('\\\\')
      ? new Promise<void>((resolve) => (finish = resolve))
      : Promise.resolve();
  }, 10);
  assert.deepEqual(
    await Promise.all(
      ['\\\\nas\\games\\GC', '\\\\NAS\\games\\Wii', 'D:\\Games'].map(answers),
    ),
    [false, false, true],
  );
  assert.equal(await answers('\\\\nas\\games\\GC'), false);
  assert.deepEqual(looked, ['\\\\nas\\games\\', 'd:\\']);
  finish();
  await answers('D:\\Games');
  const again = answers('\\\\nas\\games\\GC');
  finish();
  assert.equal(await again, true);
});

test('a removed game is remembered by its folder until added back', () => {
  const games = dolphin('D:\\Games');
  const [kept] = withRemoved([games], [game('D:\\Games\\Wii\\a.iso')]);
  assert.deepEqual(kept.removed, ['Wii\\a.iso']);
  assert.equal(isRemoved([kept], 'dolphin', 'd:\\games\\wii\\A.ISO'), true);
  assert.equal(isRemoved([kept], 'pcsx2', 'D:\\Games\\Wii\\a.iso'), false);
  assert.equal(isRemoved([kept], 'dolphin', 'D:\\Games\\b.iso'), false);
  // A game outside every folder changes nothing.
  assert.equal(withRemoved([games], [game('E:\\c.iso')])[0], games);
  const [back] = withRemoved([kept], [], ['D:\\Games\\Wii\\a.iso']);
  assert.equal(back.removed, undefined);
  // Saved and read back, and never a path that leaves the folder.
  const read = parseGameFolders(
    JSON.stringify([
      { ...kept, removed: ['Wii\\a.iso', '..\\x.iso', 'C:\\y'] },
    ]),
  );
  assert.deepEqual(read[0].removed, ['Wii\\a.iso']);
});

test('a folder reaches games only as deep as its scan goes', () => {
  const games = dolphin('D:\\Games');
  assert.equal(reaches(games, 'D:\\Games\\1\\2\\3\\a.iso'), true);
  assert.equal(reaches(games, 'D:\\Games\\1\\2\\3\\4\\a.iso'), false);
  assert.equal(
    reaches(dolphin('D:\\Games', false), 'D:\\Games\\1\\a.iso'),
    false,
  );
  assert.equal(reaches(games, 'E:\\a.iso'), false);
});

test('a folder inside another is kept when it reaches deeper games', () => {
  const games = dolphin('D:\\Games');
  const inner = dolphin('D:\\Games\\1');
  const kept = withFolder([games], inner, () => true);
  assert.equal(kept.coveredBy, undefined);
  assert.deepEqual(kept.folders, [games, inner]);
  // And reading them back keeps both.
  assert.equal(parseGameFolders(JSON.stringify(kept.folders)).length, 2);
});

test('a recursive parent adopts the exclusions of the folder it replaces', () => {
  const inner = { ...dolphin('D:\\Games\\Wii'), removed: ['one.iso'] };
  const result = withFolder([inner], dolphin('D:\\Games'));
  assert.equal(result.folders.length, 1);
  assert.deepEqual(result.folders[0].removed, ['Wii\\one.iso']);
});
