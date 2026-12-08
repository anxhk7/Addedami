import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  cleanName,
  filtersFor,
  idsBetween,
  initial,
  isInLibrary,
  isShown,
  MAX_NAME,
  moveEntry,
  newEntry,
  newEpicEntry,
  newGameEntry,
  newSteamEntry,
  parseLibrary,
  sortEntries,
  type Entry,
} from './library.ts';

test('an .exe becomes an entry named after the file', () => {
  assert.deepEqual(newEntry('1', 'C:\\Games\\Celeste\\Celeste.exe'), {
    id: '1',
    name: 'Celeste',
    target: 'C:\\Games\\Celeste\\Celeste.exe',
    args: '',
    cwd: 'C:\\Games\\Celeste',
  });
});

test('a shortcut keeps its name, arguments and start folder', () => {
  const entry = newEntry('2', 'C:\\Users\\me\\Desktop\\My Game.lnk', {
    target: 'C:\\Program Files\\Game\\bin\\game.exe',
    args: '--fullscreen -profile "Player 1"',
    cwd: 'C:\\Program Files\\Game',
  });
  assert.equal(entry.name, 'My Game');
  assert.equal(entry.args, '--fullscreen -profile "Player 1"');
  assert.equal(entry.cwd, 'C:\\Program Files\\Game');
});

test('a shortcut with no start folder uses the program folder', () => {
  const entry = newEntry('3', 'C:\\Desktop\\Tool.lnk', {
    target: 'D:\\Tools\\tool.EXE',
    cwd: '',
  });
  assert.equal(entry.cwd, 'D:\\Tools');
});

test('rejects shortcuts that are not to an absolute .exe', () => {
  const lnk = 'C:\\Desktop\\x.lnk';
  assert.throws(() => newEntry('4', lnk, { target: '' }), /program file/);
  assert.throws(
    () => newEntry('4', lnk, { target: 'C:\\Docs\\notes.txt' }),
    /\.exe/,
  );
  assert.throws(() => newEntry('4', lnk, { target: 'game.exe' }), /\.exe/);
});

test('a game file becomes an entry for its emulator', () => {
  assert.deepEqual(
    newGameEntry(
      '7',
      'D:\\Games\\Super Smash Bros. Melee (USA).iso',
      'dolphin',
    ),
    {
      id: '7',
      name: 'Super Smash Bros. Melee',
      target: 'D:\\Games\\Super Smash Bros. Melee (USA).iso',
      args: '',
      cwd: 'D:\\Games',
      emulator: 'dolphin',
    },
  );
  assert.equal(
    newGameEntry('7', 'D:\\Games\\Pikmin.iso', 'dolphin', 'gamecube').system,
    'gamecube',
  );
});

test('archives and unknown files are refused with a reason', () => {
  assert.throws(
    () => newEntry('8', 'D:\\Games\\Rhythm Heaven Fever (USA).7z'),
    /Extract the game/,
  );
  assert.throws(
    () => newEntry('8', 'D:\\Games\\Super Metroid.sfc'),
    /can't open \.sfc files yet/,
  );
});

// As Steam writes them to the Desktop.
const steamUrl = [
  '[{000214A0-0000-0000-C000-000000000046}]',
  'Prop3=19,0',
  '[InternetShortcut]',
  'IDList=',
  'IconIndex=0',
  'URL=steam://rungameid/213610',
  'IconFile=C:\\Program Files (x86)\\Steam\\steam\\games\\4f91eb.ico',
  '',
].join('\r\n');

test('a Steam shortcut becomes an entry Steam launches', () => {
  assert.deepEqual(
    newSteamEntry('5', 'C:\\Desktop\\Sonic Adventure 2.url', steamUrl),
    {
      entry: {
        id: '5',
        name: 'Sonic Adventure 2',
        target: '',
        args: '',
        cwd: '',
        steamAppId: '213610',
      },
      iconFile: 'C:\\Program Files (x86)\\Steam\\steam\\games\\4f91eb.ico',
    },
  );
  const noIcon = steamUrl.replace(/IconFile=.*/, 'IconFile=icon.exe');
  assert.equal(newSteamEntry('5', 'C:\\a.url', noIcon).iconFile, '');
});

test('refuses .url shortcuts that are not Steam games', () => {
  for (const url of [
    'URL=https://example.com/',
    'URL=steam://rungameid/213610 -novid',
    'URL=steam://run/213610',
    'URL=steam://rungameid/',
  ]) {
    assert.throws(
      () => newSteamEntry('6', 'C:\\x.url', `[InternetShortcut]\r\n${url}`),
      /only Steam and Epic game shortcuts/,
      url,
    );
  }
});

test('parseLibrary keeps valid entries and sets the rest aside', () => {
  const entry = {
    id: '1',
    name: 'A',
    target: 'C:\\a.exe',
    args: '',
    cwd: 'C:\\',
    icon: '',
  };
  assert.deepEqual(parseLibrary(JSON.stringify([entry])).entries, [entry]);
  assert.deepEqual(parseLibrary('[]').entries, []);
  assert.throws(() => parseLibrary('{}'));
  assert.deepEqual(
    parseLibrary(JSON.stringify([{ ...entry, args: 1 }])).entries,
    [],
  );
  assert.throws(() => parseLibrary('not json'));
  const bad = { ...entry, id: '2', args: 1 };
  assert.deepEqual(parseLibrary(JSON.stringify([entry, bad])), {
    entries: [entry],
    invalid: [bad],
  });
  const steam = { ...entry, target: '', cwd: '', steamAppId: '213610' };
  assert.deepEqual(parseLibrary(JSON.stringify([steam])).entries, [steam]);
  for (const epicApp of ['fn:4fe75bbc:Fortnite', 'Fortnite']) {
    const epic = { ...entry, target: '', cwd: '', epicApp };
    assert.deepEqual(parseLibrary(JSON.stringify([epic])).entries, [epic]);
  }
  for (const epicApp of ['', 'a:b', 'Fortnite?action=x', 'a:b:c:d', 1]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...entry, epicApp }])).entries,
      [],
    );
  }
  const game = {
    ...entry,
    target: 'D:\\Games\\Pikmin.iso',
    emulator: 'dolphin',
  };
  assert.deepEqual(parseLibrary(JSON.stringify([game])).entries, [game]);
  for (const emulator of ['', 'cmd', '__proto__', 1]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...entry, emulator }])).entries,
      [],
    );
  }
  const covered = { ...entry, cover: '1786000000000' };
  assert.deepEqual(parseLibrary(JSON.stringify([covered])).entries, [covered]);
  for (const cover of ['', '../x', 'abc', 1]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...entry, cover }])).entries,
      [],
    );
  }
  const port = { ...entry, coverSystem: 'gamecube' };
  assert.deepEqual(parseLibrary(JSON.stringify([port])).entries, [port]);
  for (const coverSystem of ['', 'dolphin', 'constructor', 7]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...entry, coverSystem }])).entries,
      [],
    );
  }
  const colored = { ...entry, iconColor: '#1a73e8' };
  assert.deepEqual(parseLibrary(JSON.stringify([colored])).entries, [colored]);
  for (const iconColor of ['', 'red', '#fff', '#1a73e8;x:y', 1]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...entry, iconColor }])).entries,
      [],
    );
  }
  const wii = { ...game, system: 'wii' };
  assert.deepEqual(parseLibrary(JSON.stringify([wii])).entries, [wii]);
  for (const system of ['', 'dolphin', 'constructor', 7]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...game, system }])).entries,
      [],
    );
  }
  for (const steamAppId of ['', '1 & calc', 213610, null]) {
    assert.deepEqual(
      parseLibrary(JSON.stringify([{ ...entry, steamAppId }])).entries,
      [],
    );
  }
  const storeApp = {
    ...entry,
    target: '',
    cwd: '',
    appId: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',
  };
  for (const valid of [storeApp, { ...entry, favorite: true, hidden: true }]) {
    assert.deepEqual(parseLibrary(JSON.stringify([valid])), {
      entries: [valid],
      invalid: [],
    });
  }
  const malformed = [
    ...['', 'calc.exe', 'A_8wekyb3d8bbwe!App & calc', 1].map((appId) => ({
      ...entry,
      appId,
    })),
    ...[false, 'yes', 1].flatMap((flag) => [
      { ...entry, favorite: flag },
      { ...entry, hidden: flag },
    ]),
  ];
  assert.deepEqual(parseLibrary(JSON.stringify([storeApp, ...malformed])), {
    entries: [storeApp],
    invalid: malformed,
  });
});

test('a typed name is tidied, capped, and never empty', () => {
  assert.equal(cleanName('  My\tGame\n 2 '), 'My Game 2');
  assert.equal(cleanName('a'.repeat(MAX_NAME + 20)), 'a'.repeat(MAX_NAME));
  assert.equal(cleanName('🎮'.repeat(MAX_NAME + 1)), '🎮'.repeat(MAX_NAME));
  assert.equal(cleanName('   '), null);
  assert.equal(cleanName('\u0000'), null);
  assert.equal(cleanName(42), null);
});

test("an initial is a name's first character as it reads", () => {
  assert.equal(initial('Sonic'), 'S');
  assert.equal(initial('🎮 Game Tools'), '🎮');
  assert.equal(initial('👩‍💻 Dev'), '👩‍💻');
  assert.equal(initial('e\u0301clair'), 'e\u0301');
  assert.equal(initial(''), '');
});

test('a long file name is capped like a typed one', () => {
  const long = `C:\\Games\\${'A'.repeat(MAX_NAME + 69)}`;
  assert.equal(newEntry('1', `${long}.exe`).name, 'A'.repeat(MAX_NAME));
  assert.equal(
    newGameEntry('2', `${long}.iso`, 'dolphin').name,
    'A'.repeat(MAX_NAME),
  );
});

test('a range covers both ends in library order, either direction', () => {
  const library = ['a', 'b', 'c', 'd'].map((id) => ({
    id,
    name: id,
    target: '',
    args: '',
    cwd: '',
    icon: '',
  }));
  assert.deepEqual(idsBetween(library, 'b', 'd'), ['b', 'c', 'd']);
  assert.deepEqual(idsBetween(library, 'd', 'b'), ['b', 'c', 'd']);
  assert.deepEqual(idsBetween(library, 'c', 'c'), ['c']);
  assert.deepEqual(idsBetween(library, 'gone', 'b'), ['b']);
});

test('moving an entry shifts the ones between, and stays in range', () => {
  const library = ['a', 'b', 'c', 'd'].map((id) => ({
    id,
    name: id,
    target: '',
    args: '',
    cwd: '',
    icon: '',
  }));
  const ids = (moved: typeof library) => moved.map((entry) => entry.id);
  assert.deepEqual(ids(moveEntry(library, 'a', 2)), ['b', 'c', 'a', 'd']);
  assert.deepEqual(ids(moveEntry(library, 'd', 0)), ['d', 'a', 'b', 'c']);
  assert.deepEqual(ids(moveEntry(library, 'b', 99)), ['a', 'c', 'd', 'b']);
  assert.deepEqual(ids(moveEntry(library, 'c', -5)), ['c', 'a', 'b', 'd']);
  assert.equal(moveEntry(library, 'gone', 1), library);
});

test('the same file, arguments or Steam game is already in the library', () => {
  const library = [
    {
      ...newGameEntry('g', 'D:\\Games\\Sonic Heroes.iso', 'dolphin'),
      icon: '',
    },
    {
      ...newEntry('p', 'C:\\Tools\\app.lnk', {
        target: 'C:\\Tools\\app.exe',
        args: '--safe',
      }),
      icon: '',
    },
    {
      ...newSteamEntry('s', 'x.url', 'URL=steam://rungameid/220').entry,
      icon: '',
    },
    { ...newEpicEntry('e', 'Fortnite', 'fn:4fe75bbc:Fortnite'), icon: '' },
  ];
  const has = (target: string, args = '', steamAppId?: string) =>
    isInLibrary(library, { target, args, steamAppId });
  const hasEpic = (epicApp: string) =>
    isInLibrary(library, { target: '', args: '', epicApp });
  // An older shortcut names the game alone.
  assert.ok(hasEpic('fn:4fe75bbc:Fortnite'));
  assert.ok(hasEpic('Fortnite'));
  assert.ok(!hasEpic('fn:4fe75bbc:Other'));
  assert.ok(has('d:\\games\\SONIC HEROES.iso'));
  assert.ok(has('C:\\Tools\\app.exe', '--safe'));
  assert.ok(!has('C:\\Tools\\app.exe'));
  assert.ok(has('', '', '220'));
  assert.ok(!has('', '', '221'));
  // A Steam game's empty target never matches a program's.
  assert.ok(!has(''));
  const calculator = 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App';
  const withApp: Entry[] = [
    ...library,
    {
      id: 'a',
      name: 'Calculator',
      target: '',
      args: '',
      cwd: '',
      icon: '',
      appId: calculator,
    },
  ];
  const hasApp = (appId: string) =>
    isInLibrary(withApp, { target: '', args: '', appId });
  assert.ok(hasApp(calculator));
  assert.ok(!hasApp('Microsoft.WindowsAlarms_8wekyb3d8bbwe!App'));
  // Nor does a Store app's.
  assert.ok(!isInLibrary(withApp, { target: '', args: '' }));
});

test('a program started from another folder is another entry', () => {
  const library = [
    {
      ...newEntry('a', 'C:\\Start\\Tool alpha.lnk', {
        target: 'C:\\Tools\\tool.exe',
        args: 'alpha',
        cwd: 'C:\\A',
      }),
      icon: '',
    },
  ];
  const has = (args: string, cwd?: string) =>
    isInLibrary(library, { target: 'c:\\tools\\TOOL.exe', args, cwd });
  assert.ok(has('alpha', 'c:\\a\\'));
  assert.ok(!has('alpha', 'C:\\B'));
  assert.ok(!has('beta', 'C:\\A'));
  // Not compared when it isn't known.
  assert.ok(has('alpha'));
  // An empty start folder is the program's own.
  const plain = [{ ...newEntry('p', 'C:\\Tools\\tool.exe'), icon: '' }];
  assert.ok(
    isInLibrary(plain, { target: 'C:\\Tools\\tool.exe', args: '', cwd: '' }),
  );
});

test('a search finds names without case or accents, punctuation as typed', () => {
  const item = (name: string, more: Partial<Entry> = {}): Entry => ({
    id: name,
    name,
    target: '',
    args: '',
    cwd: '',
    icon: '',
    ...more,
  });
  const shown = (entry: Entry, search: string) => isShown(entry, 'all', search);
  assert.ok(shown(item('Pokémon Ruby'), 'pokemon'));
  assert.ok(shown(item('Pokémon Ruby'), 'POKÉ'));
  assert.ok(shown(item('Half-Life 2'), 'f-l'));
  assert.ok(!shown(item('Half-Life 2'), 'f l'));
  assert.ok(shown(item('C++ Tools'), 'c++'));
  assert.ok(shown(item('Anything'), '   '));
  assert.ok(!shown(item('Sonic', { hidden: true }), ''));
  assert.ok(isShown(item('Sonic', { hidden: true }), 'hidden', ''));
  assert.ok(!isShown(item('Sonic'), 'hidden', ''));
  assert.ok(isShown(item('Sonic', { favorite: true }), 'favorites', ''));
  assert.ok(isShown(item('Sonic', { steamAppId: '1' }), 'steam', ''));
  assert.ok(!isShown(item('Sonic', { steamAppId: '1' }), 'programs', ''));
});

test('Show offers only what a page holds', () => {
  const item = (id: string, more: Partial<Entry> = {}): Entry => ({
    id,
    name: id,
    target: '',
    args: '',
    cwd: '',
    icon: '',
    ...more,
  });
  assert.deepEqual(filtersFor([item('a'), item('b')]), ['all']);
  assert.deepEqual(
    filtersFor([
      item('a', { steamAppId: '1', favorite: true }),
      item('b'),
      item('c', { emulator: 'dolphin', hidden: true }),
    ]),
    ['all', 'favorites', 'steam', 'programs', 'hidden'],
  );
});

test('a page sorts by name, or by source and then name', () => {
  const entry = (name: string, more: Partial<Entry> = {}): Entry => ({
    id: name,
    name,
    target: '',
    args: '',
    cwd: '',
    icon: '',
    ...more,
  });
  const library = [
    entry('valorant'),
    entry('Sonic 10', { steamAppId: '1' }),
    entry('Wii Sports', { emulator: 'dolphin', system: 'wii' }),
    entry('Sonic 2', { steamAppId: '2' }),
    entry('F-Zero GX', { emulator: 'dolphin', system: 'gamecube' }),
    entry('Unsorted', { emulator: 'dolphin' }),
    entry('Aimlabs', { steamAppId: '3' }),
    entry('Fortnite', { epicApp: 'Fortnite' }),
  ];
  const names = (sorted: Entry[]) => sorted.map((e) => e.name);
  assert.equal(sortEntries(library, 'own'), library);
  assert.deepEqual(names(sortEntries(library, 'name')), [
    'Aimlabs',
    'F-Zero GX',
    'Fortnite',
    'Sonic 2',
    'Sonic 10',
    'Unsorted',
    'valorant',
    'Wii Sports',
  ]);
  assert.deepEqual(names(sortEntries(library, 'source')), [
    'Aimlabs',
    'Sonic 2',
    'Sonic 10',
    'Fortnite',
    'valorant',
    'Unsorted',
    'F-Zero GX',
    'Wii Sports',
  ]);
  assert.equal(library[0].name, 'valorant');
});

test('discovered storefronts remain distinguishable from other PC programs', () => {
  const base = {
    id: 'one',
    name: 'Game',
    target: 'C:\\Games\\g.exe',
    args: '',
    cwd: 'C:\\Games',
    icon: '',
  };
  const gog = { ...base, gogId: '123' };
  const store = {
    ...base,
    appId: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',
    target: '',
    cwd: '',
  };
  assert.deepEqual(parseLibrary(JSON.stringify([gog, store])).entries, [
    gog,
    store,
  ]);
  assert.ok(isShown(gog, 'gog', 'Game'));
  assert.ok(isShown(store, 'store', ''));
  assert.ok(!isShown(gog, 'programs', ''));
});
