import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  emulatorFor,
  EMULATORS,
  gameName,
  isEmulatorKind,
  parseEmulatorPaths,
} from './emulators.ts';

test('game files go to the emulator that plays them', () => {
  assert.equal(emulatorFor('D:\\Games\\Melee.ISO'), 'dolphin');
  assert.equal(emulatorFor('D:\\Games\\Brawl.wbfs'), 'dolphin');
  assert.equal(emulatorFor('D:\\Games\\Mario.sfc'), null);
  assert.equal(emulatorFor('D:\\Games\\game.exe'), null);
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
  assert.deepEqual(EMULATORS.dolphin.args(game), ['-b', '-e', game]);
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
