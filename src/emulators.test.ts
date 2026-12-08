import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import {
  chooseEmulators,
  consolesFor,
  emulatorOfExe,
  emulatorsFor,
  findGames,
  gameExtensions,
  gameName,
  isEmulatorKind,
  launchArgs,
  otherConsoleNotes,
  parseEmulatorPaths,
  plays,
  type EmulatorKind,
} from './emulators.ts';

test("a file's console is known by its name only when one fits", () => {
  assert.deepEqual(consolesFor('mgba', 'D:\\Games\\Emerald.gba'), ['gba']);
  assert.deepEqual(consolesFor('mgba', 'D:\\Games\\Red.gb'), ['gb']);
  assert.deepEqual(consolesFor('dolphin', 'D:\\Games\\Brawl.wbfs'), ['wii']);
  assert.deepEqual(consolesFor('dolphin', 'D:\\Games\\Melee.iso'), [
    'gamecube',
    'wii',
  ]);
  assert.deepEqual(consolesFor('dolphin', 'D:\\Games\\Brawl.gcz'), [
    'gamecube',
    'wii',
  ]);
  assert.deepEqual(consolesFor('dolphin', 'D:\\Games\\Red.gb'), []);
});

test('game files go to the emulators that play them, in order', () => {
  assert.deepEqual(emulatorsFor('D:\\Games\\Brawl.wbfs'), ['dolphin']);
  assert.deepEqual(emulatorsFor('D:\\Games\\Melee.ISO').slice(0, 3), [
    'dolphin',
    'duckstation',
    'pcsx2',
  ]);
  assert.deepEqual(emulatorsFor('D:\\PS3\\Game\\PS3_GAME\\USRDIR\\EBOOT.BIN'), [
    'duckstation',
    'rpcs3',
  ]);
  assert.deepEqual(emulatorsFor('D:\\PS3\\Game\\USRDIR\\data.bin'), [
    'duckstation',
  ]);
  assert.deepEqual(emulatorsFor('D:\\Games\\Mario.sfc'), [
    'snes9x',
    'bsnes',
    'mesen',
  ]);
  assert.deepEqual(emulatorsFor('D:\\N64\\Mario 64.z64'), [
    'project64',
    'gopher64',
    'rmg',
  ]);
  assert.deepEqual(emulatorsFor('D:\\Games\\game.exe'), []);
  assert.deepEqual(emulatorsFor('D:\\Games\\noextension'), []);
});

test('an emulator plays its systems by extension, or by file name', () => {
  assert.ok(plays('mgba', 'a.GBA') && !plays('mgba', 'a.nds'));
  assert.ok(plays('rpcs3', 'eboot.bin') && !plays('rpcs3', 'track.bin'));
});

test('a shared extension goes to the console the disc is for', () => {
  const none = () => false;
  const only = (kind: EmulatorKind) => (k: EmulatorKind) => k === kind;
  const iso = emulatorsFor('game.iso');
  // Read from the disc.
  assert.deepEqual(
    chooseEmulators('game.iso', iso, 'gamecube', undefined, none),
    ['dolphin'],
  );
  assert.deepEqual(
    chooseEmulators('game.iso', iso, 'saturn', undefined, none),
    ['kronos', 'ymir'],
  );
  // Unreadable (a CHD): the row it's added from, or the only one set up.
  const chd = emulatorsFor('game.chd');
  assert.deepEqual(chooseEmulators('game.chd', chd, null, 'pcsx2', none), [
    'pcsx2',
  ]);
  assert.deepEqual(
    chooseEmulators('game.chd', chd, null, undefined, only('duckstation')),
    ['duckstation'],
  );
  assert.throws(
    () => chooseEmulators('game.chd', chd, null, undefined, none),
    /couldn't tell which console/,
  );
  // A disc of a console this file type isn't played as.
  assert.throws(
    () =>
      chooseEmulators(
        'x.cue',
        emulatorsFor('x.cue'),
        'gamecube',
        undefined,
        none,
      ),
    /GameCube game/,
  );
  // A cartridge is one console's, even to an emulator that plays several:
  // it goes to the first set up, so every one is kept in order.
  const sfc = emulatorsFor('game.sfc');
  assert.deepEqual(
    chooseEmulators('game.sfc', sfc, null, undefined, (k) =>
      ['snes9x', 'mesen'].includes(k),
    ),
    sfc,
  );
  // One emulator playing every console the file could be: nothing to tell.
  assert.deepEqual(
    chooseEmulators('a.rvz', emulatorsFor('a.rvz'), null, undefined, none),
    ['dolphin'],
  );
  // The row's emulator doesn't override what the disc says it is.
  assert.deepEqual(chooseEmulators('game.iso', iso, 'ps2', 'dolphin', none), [
    'pcsx2',
  ]);
});

test('a picker offers every extension the emulator plays, once', () => {
  const dolphin = gameExtensions('dolphin');
  for (const extension of ['iso', 'gcm', 'rvz', 'wbfs', 'wad']) {
    assert.ok(dolphin.includes(extension), extension);
  }
  assert.equal(dolphin.filter((extension) => extension === 'iso').length, 1);
  assert.deepEqual(gameExtensions('rpcs3'), ['bin']);
  // A console page's picker: GameCube discs, not Wii's own formats.
  const gamecube = gameExtensions('dolphin', 'gamecube');
  assert.ok(gamecube.includes('iso'));
  assert.ok(!gamecube.includes('wbfs'));
  assert.ok(!gamecube.includes('wad'));
});

test("a console page names the other consoles' games it left out", () => {
  assert.deepEqual(otherConsoleNotes(['wii', 'ps2', 'wii'], 'not here'), [
    '2 Wii games left out: not here.',
    '1 PlayStation 2 game left out: not here.',
  ]);
  assert.deepEqual(otherConsoleNotes([], 'not here'), []);
});

test('game names drop the dump tags', () => {
  assert.equal(
    gameName('D:\\U\\Paper Mario - Color Splash (USA) (En,Fr,Es).wux'),
    'Paper Mario - Color Splash',
  );
  assert.equal(
    gameName('D:\\Switch\\Super Mario RPG [0100BC0018138000].nsp'),
    'Super Mario RPG',
  );
  assert.equal(gameName('D:\\Games\\Pikmin.iso'), 'Pikmin');
  assert.equal(gameName('D:\\Games\\(USA).iso'), '(USA)');
  assert.equal(
    gameName('D:\\PS1\\Final Fantasy VII (USA) (Disc 2).cue'),
    'Final Fantasy VII (Disc 2)',
  );
  assert.equal(
    gameName('D:\\PS2\\Xenosaga III (USA) (Disk 1 of 2) [!].iso'),
    'Xenosaga III (Disk 1 of 2)',
  );
  // PS3 and Wii U games are named by their folder.
  assert.equal(
    gameName("D:\\PS3\\Demon's Souls (USA)\\PS3_GAME\\USRDIR\\EBOOT.BIN"),
    "Demon's Souls",
  );
  assert.equal(gameName('D:\\WiiU\\Pikmin 3\\code\\Pikmin3.rpx'), 'Pikmin 3');
});

test('the game path stays one argument, whatever it holds', () => {
  const game = 'D:\\My Games\\A "quoted" & odd (USA).iso';
  assert.deepEqual(launchArgs('dolphin', game), ['-b', '-e', game]);
  assert.deepEqual(launchArgs('snes9x', game), [game]);
  assert.deepEqual(launchArgs('a7800', game), ['a7800', '-cart', game]);
});

test('only known emulators at absolute .exe paths are kept', () => {
  assert.deepEqual(
    parseEmulatorPaths(
      JSON.stringify({
        dolphin: 'D:\\Emulators\\Dolphin\\Dolphin.exe',
        ryujinx: 'D:\\Emulators\\Ryujinx\\Ryujinx.exe',
      }),
    ),
    { dolphin: 'D:\\Emulators\\Dolphin\\Dolphin.exe' },
  );
  assert.deepEqual(parseEmulatorPaths('{"dolphin":"Dolphin.exe"}'), {});
  assert.deepEqual(parseEmulatorPaths('{"dolphin":"C:\\\\a.bat"}'), {});
  assert.deepEqual(parseEmulatorPaths('[]'), {});
  assert.deepEqual(parseEmulatorPaths('null'), {});
  assert.equal(isEmulatorKind('toString'), false);
  assert.equal(isEmulatorKind('__proto__'), false);
});

test('a games folder scan finds what the emulator plays, a few levels down unless told not to', async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'games-'));
  const files = [
    'Melee (USA).iso',
    'Wii/Mario Kart Wii.WBFS',
    'Wii/VC/a/Super Mario 64.wad',
    'Wii/VC/a/b/Too Deep.iso',
    'Sonic Riders.7z',
    'notes.txt',
    'Akaneia/sys/main.dol',
  ];
  for (const file of files) {
    const full = path.join(root, file);
    await fs.mkdir(path.dirname(full), { recursive: true });
    await fs.writeFile(full, '');
  }
  try {
    assert.deepEqual(
      (await findGames(root, 'dolphin')).map((file) =>
        path.relative(root, file),
      ),
      [
        'Melee (USA).iso',
        path.join('Wii', 'Mario Kart Wii.WBFS'),
        path.join('Wii', 'VC', 'a', 'Super Mario 64.wad'),
      ],
    );
    assert.deepEqual(
      (await findGames(root, 'dolphin', false)).map((file) =>
        path.relative(root, file),
      ),
      ['Melee (USA).iso'],
    );
    assert.deepEqual(
      await findGames(path.join(root, 'missing'), 'dolphin'),
      [],
    );
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

test('a scan counts a cue sheet, not the tracks it lists', async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'games-'));
  const files: [string, string][] = [
    [
      'Crash/Crash (USA).cue',
      'FILE "Crash (USA) (Track 1).bin" BINARY\nFILE "Crash (USA) (Track 2).bin" BINARY\n',
    ],
    ['Crash/Crash (USA) (Track 1).bin', ''],
    ['Crash/Crash (USA) (Track 2).bin', ''],
    // Beside a sheet, but not on it: a game of its own.
    ['Crash/Spyro (USA).img', ''],
    ['Spyro (USA).bin', ''],
    // A UTF-8 sheet naming an accented track.
    ['Café/Café.cue', 'FILE "Café.bin" BINARY\n'],
    ['Café/Café.bin', ''],
  ];
  for (const [file, text] of files) {
    const full = path.join(root, file);
    await fs.mkdir(path.dirname(full), { recursive: true });
    await fs.writeFile(full, text);
  }
  try {
    assert.deepEqual(
      (await findGames(root, 'duckstation')).map((file) =>
        path.relative(root, file),
      ),
      [
        path.join('Café', 'Café.cue'),
        path.join('Crash', 'Crash (USA).cue'),
        path.join('Crash', 'Spyro (USA).img'),
        'Spyro (USA).bin',
      ],
    );
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

test('a scan says where games lie too deep to take', async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'games-'));
  const deep = path.join(root, '1', '2', '3', '4');
  await fs.mkdir(deep, { recursive: true });
  await fs.writeFile(path.join(deep, 'sample.gba'), '');
  await fs.writeFile(path.join(root, 'top.gba'), '');
  const stops: [string, string][] = [];
  try {
    const games = await findGames(root, 'mgba', true, (why, where) =>
      stops.push([why, where]),
    );
    assert.deepEqual(games, [path.join(root, 'top.gba')]);
    assert.deepEqual(stops, [['depth', deep]]);
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

test('a scan leaves out BIOS files kept beside the games', async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'games-'));
  const files: [string, number][] = [
    ['scph1001.bin', 512 * 1024],
    ['SCPH-39001.BIN', 4 * 1024 * 1024],
    ['Spyro (USA).bin', 2352 * 300],
  ];
  for (const [file, size] of files) {
    await fs.writeFile(path.join(root, file), Buffer.alloc(size));
  }
  try {
    assert.deepEqual(
      (await findGames(root, 'duckstation')).map((file) =>
        path.relative(root, file),
      ),
      ['Spyro (USA).bin'],
    );
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

test('emulatorOfExe knows emulators by their file names only', () => {
  const of = (file: string) => emulatorOfExe(`D:\\Emulators\\${file}`);
  assert.equal(of('Dolphin.exe'), 'dolphin');
  assert.equal(of('duckstation-qt-x64-ReleaseLTCG.exe'), 'duckstation');
  assert.equal(of('duckstation-qt-x64-Release.exe'), 'duckstation');
  assert.equal(of('pcsx2-qt.exe'), 'pcsx2');
  assert.equal(of('PPSSPPWindows64.exe'), 'ppsspp');
  assert.equal(of('gopher64-windows-x86_64.exe'), 'gopher64');
  assert.equal(of('xenia_canary.exe'), 'xeniacanary');
  assert.equal(of('Altirra64.exe'), 'altirra');
  // A tool beside Dolphin, and names that only contain one.
  assert.equal(of('DolphinTool.exe'), null);
  assert.equal(of('SkyMirrorTo.exe'), null);
  assert.equal(of('Dolphin.exe.lnk'), null);
});
