import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { findSteamCover, steamPathFromReg } from './steam.ts';

test('reads the Steam folder from reg query output', () => {
  const output = [
    '',
    'HKEY_CURRENT_USER\\Software\\Valve\\Steam',
    '    SteamPath    REG_SZ    c:/program files (x86)/steam',
    '',
  ].join('\r\n');
  assert.equal(steamPathFromReg(output), 'c:\\program files (x86)\\steam');
  assert.equal(steamPathFromReg('ERROR: The system was unable to find'), null);
  assert.equal(steamPathFromReg('    SteamPath    REG_SZ    steam'), null);
});

test('finds the cached cover in either library cache layout', async () => {
  const steam = await fs.mkdtemp(path.join(os.tmpdir(), 'steam-'));
  const cache = path.join(steam, 'appcache', 'librarycache');
  const flat = path.join(cache, '213610', 'library_600x900.jpg');
  const nested = path.join(cache, '2486820', 'abc123', 'library_600x900.jpg');
  await fs.mkdir(path.join(cache, '2486820', 'def456'), { recursive: true });
  for (const file of [flat, nested]) {
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, '');
  }
  await fs.mkdir(path.join(cache, '400'));
  try {
    assert.equal(await findSteamCover(steam, '213610'), flat);
    assert.equal(await findSteamCover(steam, '2486820'), nested);
    assert.equal(await findSteamCover(steam, '400'), null);
    assert.equal(await findSteamCover(steam, '999'), null);
    assert.equal(await findSteamCover(steam, '..'), null);
  } finally {
    await fs.rm(steam, { recursive: true });
  }
});
