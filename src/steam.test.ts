import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import {
  appFromAcf,
  findSteamCover,
  findSteamGameFolder,
  installDirFromAcf,
  installedSteamGames,
  libraryFoldersFromVdf,
  steamPathFromReg,
} from './steam.ts';

// As Steam writes them, trimmed.
const vdf = (...folders: string[]) =>
  [
    '"libraryfolders"',
    '{',
    ...folders.flatMap((folder, i) => [
      `\t"${i}"`,
      '\t{',
      `\t\t"path"\t\t"${folder.replaceAll('\\', '\\\\')}"`,
      '\t\t"label"\t\t""',
      '\t}',
    ]),
    '}',
  ].join('\n');
const acf = (dir: string, appId = '1', name = 'A Game') =>
  `"AppState"\n{\n\t"appid"\t\t"${appId}"\n\t"name"\t\t"${name}"\n\t"installdir"\t\t"${dir}"\n}\n`;

test('reads library folders and install folders from Steam files', () => {
  assert.deepEqual(
    libraryFoldersFromVdf(
      vdf('C:\\Program Files (x86)\\Steam', 'D:\\SteamLibrary', 'relative'),
    ),
    ['C:\\Program Files (x86)\\Steam', 'D:\\SteamLibrary'],
  );
  assert.deepEqual(libraryFoldersFromVdf('not vdf'), []);
  assert.equal(
    installDirFromAcf(acf('Sonic Generations')),
    'Sonic Generations',
  );
  for (const dir of ['..', '.', '..\\\\..\\\\Windows', 'a/b', 'C:x', ' ']) {
    assert.equal(installDirFromAcf(acf(dir)), null, dir);
  }
  assert.equal(installDirFromAcf('"AppState" {}'), null);
});

test('finds an installed Steam game in any library', async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'steam-'));
  const steam = path.join(root, 'Steam');
  const other = path.join(root, 'SteamLibrary');
  const write = async (file: string, text: string) => {
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, text);
  };
  await write(path.join(steam, 'steamapps', 'libraryfolders.vdf'), vdf(other));
  await write(path.join(steam, 'steamapps', 'appmanifest_10.acf'), acf('Here'));
  await fs.mkdir(path.join(steam, 'steamapps', 'common', 'Here'), {
    recursive: true,
  });
  await write(
    path.join(other, 'steamapps', 'appmanifest_20.acf'),
    acf('There'),
  );
  await fs.mkdir(path.join(other, 'steamapps', 'common', 'There'), {
    recursive: true,
  });
  // Listed but its folder is gone, as after a manual delete.
  await write(path.join(other, 'steamapps', 'appmanifest_30.acf'), acf('Gone'));
  try {
    assert.equal(
      await findSteamGameFolder(steam, '10'),
      path.join(steam, 'steamapps', 'common', 'Here'),
    );
    assert.equal(
      await findSteamGameFolder(steam, '20'),
      path.join(other, 'steamapps', 'common', 'There'),
    );
    assert.equal(await findSteamGameFolder(steam, '30'), null);
    assert.equal(await findSteamGameFolder(steam, '40'), null);
    assert.equal(await findSteamGameFolder(steam, '..'), null);
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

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
  const capsule = path.join(cache, '252950', 'abc123', 'library_capsule.jpg');
  const header = path.join(cache, '252950', 'def456', 'library_header.jpg');
  await fs.mkdir(path.join(cache, '2486820', 'def456'), { recursive: true });
  for (const file of [flat, nested, capsule, header]) {
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, '');
  }
  await fs.mkdir(path.join(cache, '400'));
  try {
    assert.equal(await findSteamCover(steam, '213610'), flat);
    assert.equal(await findSteamCover(steam, '2486820'), nested);
    assert.equal(await findSteamCover(steam, '252950'), capsule);
    assert.equal(await findSteamCover(steam, '400'), null);
    assert.equal(await findSteamCover(steam, '999'), null);
    assert.equal(await findSteamCover(steam, '..'), null);
  } finally {
    await fs.rm(steam, { recursive: true });
  }
});

test('a cover set in Steam wins over the cached one', async () => {
  const steam = await fs.mkdtemp(path.join(os.tmpdir(), 'steam-'));
  const cached = path.join(
    steam,
    'appcache',
    'librarycache',
    '220',
    'library_600x900.jpg',
  );
  const grid = (account: string, file: string) =>
    path.join(steam, 'userdata', account, 'config', 'grid', file);
  const older = grid('111', '220p.png');
  const newer = grid('222', '220p.jpg');
  for (const file of [cached, older, newer, grid('111', '220.png')]) {
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, '');
  }
  await fs.utimes(older, 1, 1);
  try {
    // Two accounts set one: the newer. A wide image (no "p") isn't a cover.
    assert.equal(await findSteamCover(steam, '220'), newer);
    await fs.rm(newer);
    assert.equal(await findSteamCover(steam, '220'), older);
    await fs.rm(older);
    assert.equal(await findSteamCover(steam, '220'), cached);
  } finally {
    await fs.rm(steam, { recursive: true });
  }
});

test('reads the app ID and name from an appmanifest', () => {
  assert.deepEqual(appFromAcf(acf('Sonic', '71340', 'Sonic Generations')), {
    appId: '71340',
    name: 'Sonic Generations',
  });
  assert.equal(appFromAcf(acf('x', '1; rm', 'Bad')), null);
  assert.equal(appFromAcf(acf('x', '5', ' ')), null);
});

test('lists installed Steam games across libraries, once each', async () => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'steam-'));
  const steam = path.join(root, 'Steam');
  const other = path.join(root, 'SteamLibrary');
  const write = async (file: string, text: string) => {
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, text);
  };
  // Steam's own folder listed again, as Steam does.
  await write(
    path.join(steam, 'steamapps', 'libraryfolders.vdf'),
    vdf(steam, other),
  );
  await write(
    path.join(steam, 'steamapps', 'appmanifest_10.acf'),
    acf('Here', '10', 'Here Game'),
  );
  await write(
    path.join(steam, 'steamapps', 'appmanifest_228980.acf'),
    acf('Redist', '228980', 'Steamworks Common Redistributables'),
  );
  await write(
    path.join(other, 'steamapps', 'appmanifest_20.acf'),
    acf('There', '20', 'There Game'),
  );
  const icon = path.join(
    steam,
    'appcache',
    'librarycache',
    '20',
    `${'a'.repeat(40)}.jpg`,
  );
  await write(icon, 'jpeg');
  // Each game's folder, but none for a manifest left behind.
  await fs.mkdir(path.join(steam, 'steamapps', 'common', 'Here'), {
    recursive: true,
  });
  await fs.mkdir(path.join(other, 'steamapps', 'common', 'There'), {
    recursive: true,
  });
  await write(
    path.join(other, 'steamapps', 'appmanifest_30.acf'),
    acf('Gone', '30', 'Gone Game'),
  );
  const games = await installedSteamGames(steam);
  await fs.rm(root, { recursive: true });
  assert.deepEqual(games, [
    { appId: '10', name: 'Here Game', icon: null },
    { appId: '20', name: 'There Game', icon },
  ]);
});
