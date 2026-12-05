import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import {
  emulatorsFor,
  extensionsOf,
  findGames,
  gameName,
  isEmulatorKind,
  launchArgs,
  parseEmulatorPaths,
} from './emulators.ts';

test('game files go to the emulators that play them, in order', () => {
  assert.deepEqual(emulatorsFor('D:\\Games\\Melee.ISO'), ['dolphin']);
  assert.deepEqual(emulatorsFor('D:\\Games\\Brawl.wbfs'), ['dolphin']);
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

test('an emulator plays each extension of its systems once', () => {
  assert.deepEqual(extensionsOf('mgba'), ['.gb', '.gbc', '.gba']);
  const dolphin = extensionsOf('dolphin');
  assert.equal(dolphin.filter((e) => e === '.iso').length, 1);
  assert.ok(dolphin.includes('.wad') && dolphin.includes('.gcz'));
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
        xenia: 'D:\\Emulators\\Xenia\\xenia.exe',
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

test('a games folder scan finds what the emulator plays, a few levels down', async () => {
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
      await findGames(path.join(root, 'missing'), 'dolphin'),
      [],
    );
  } finally {
    await fs.rm(root, { recursive: true });
  }
});
