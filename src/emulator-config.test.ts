import assert from 'node:assert/strict';
import { test } from 'node:test';
import { iniValue, regValue } from './emulator-config.ts';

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
