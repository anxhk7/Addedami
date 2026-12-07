import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  cemuGameFolders,
  dolphinGameFolders,
  gameListFolders,
  iniValue,
  regValue,
} from './emulator-config.ts';

test("reads each emulator's own list of game folders", () => {
  const dolphin = [
    '[General]',
    'ISOPaths = 2',
    'ISOPath0 = D:\\Games\\Wii',
    'ISOPath1 = E:\\GameCube',
    'RecursiveISOPaths = True',
    '[Interface]',
    'ISOPath2 = not a game folder',
  ].join('\r\n');
  assert.deepEqual(dolphinGameFolders(dolphin), [
    { path: 'D:\\Games\\Wii', recursive: true },
    { path: 'E:\\GameCube', recursive: true },
  ]);
  assert.deepEqual(dolphinGameFolders('[General]\nISOPath0 = D:\\GC'), [
    { path: 'D:\\GC', recursive: false },
  ]);
  const duckstation = [
    '[GameList]',
    'RecursivePaths = D:\\PS1',
    'RecursivePaths = D:\\PS1 Imports',
    'Paths = E:\\Loose',
    '[BIOS]',
    'Paths = not one',
  ].join('\n');
  assert.deepEqual(gameListFolders(duckstation), [
    { path: 'E:\\Loose', recursive: false },
    { path: 'D:\\PS1', recursive: true },
    { path: 'D:\\PS1 Imports', recursive: true },
  ]);
  const cemu = [
    '<content>',
    '  <GamePaths>',
    '    <Entry>D:\\Wii U\\Games &amp; Demos</Entry>',
    '    <Entry>E:\\WiiU</Entry>',
    '  </GamePaths>',
    '  <Entry>not one</Entry>',
    '</content>',
  ].join('\n');
  assert.deepEqual(cemuGameFolders(cemu), [
    { path: 'D:\\Wii U\\Games & Demos', recursive: true },
    { path: 'E:\\WiiU', recursive: true },
  ]);
  assert.deepEqual(cemuGameFolders('<content />'), []);
});

test('reads values from reg query output', () => {
  const output = [
    '',
    'HKEY_CURRENT_USER\\Software\\Dolphin Emulator',
    '    LocalUserConfig    REG_DWORD    0x0',
    '    UserConfigPath    REG_SZ    D:\\Games\\Dolphin User\\',
    '    Empty    REG_SZ    ',
    '',
  ].join('\r\n');
  assert.equal(regValue(output, 'UserConfigPath'), 'D:\\Games\\Dolphin User\\');
  assert.equal(regValue(output, 'localuserconfig'), '0x0');
  assert.equal(regValue(output, 'Empty'), null);
  assert.equal(regValue(output, 'Missing'), null);
  assert.equal(regValue('', 'UserConfigPath'), null);
});

test('reads a setting from its section of an .ini file', () => {
  const ini = [
    '[General]',
    'NANDRootPath = D:\\Wii NAND',
    '[Core]',
    'MemcardAPath = ',
    'GCIFolderAPath=D:\\GCI',
    '; Directory = commented',
    '[MemoryCards]',
    'directory = cards',
  ].join('\n');
  assert.equal(iniValue(ini, 'General', 'NANDRootPath'), 'D:\\Wii NAND');
  assert.equal(iniValue(ini, 'core', 'GCIFolderAPath'), 'D:\\GCI');
  assert.equal(iniValue(ini, 'Core', 'MemcardAPath'), null);
  assert.equal(iniValue(ini, 'MemoryCards', 'Directory'), 'cards');
  assert.equal(iniValue(ini, 'General', 'GCIFolderAPath'), null);
});
