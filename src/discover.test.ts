import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  byUse,
  iconExe,
  isOffered,
  regExportStrings,
  regExportValues,
  userAssistUses,
  type Use,
} from './discover.ts';

test('reads Uninstall keys: string values and the .exe of an icon', () => {
  const text = [
    'Windows Registry Editor Version 5.00',
    '',
    '[HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\mGBA]',
    '"DisplayName"="mGBA 0.10.3"',
    '"DisplayIcon"="\\"C:\\\\Program Files\\\\mGBA\\\\mGBA.exe\\",0"',
    '"InstallLocation"="C:\\\\Program Files\\\\mGBA\\\\"',
    '',
    '[HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Other]',
    '"DisplayIcon"="C:\\\\Other\\\\other.ico"',
    '"EstimatedSize"=dword:00000400',
    '',
  ].join('\r\n');
  const icons = regExportStrings(text, 'DisplayIcon');
  assert.deepEqual(icons, [
    '"C:\\Program Files\\mGBA\\mGBA.exe",0',
    'C:\\Other\\other.ico',
  ]);
  assert.deepEqual(regExportStrings(text, 'InstallLocation'), [
    'C:\\Program Files\\mGBA\\',
  ]);
  assert.equal(iconExe(icons[0]), 'C:\\Program Files\\mGBA\\mGBA.exe');
  assert.equal(iconExe(icons[1]), null);
  assert.equal(iconExe('mGBA.exe'), null);
});

const rot13 = (text: string) =>
  text.replace(/[a-z]/gi, (letter) => {
    const base = letter <= 'Z' ? 65 : 97;
    return String.fromCharCode(
      ((letter.charCodeAt(0) - base + 13) % 26) + base,
    );
  });

/** A UserAssist value as `reg export` writes it, wrapped like reg.exe does. */
function value(name: string, runs: number, focusMs: number, filetime = 0n) {
  const data = new DataView(new ArrayBuffer(72));
  data.setUint32(4, runs, true);
  data.setUint32(12, focusMs, true);
  data.setBigUint64(60, filetime, true);
  const hex = Array.from(new Uint8Array(data.buffer), (byte) =>
    byte.toString(16).padStart(2, '0'),
  );
  const escaped = rot13(name).replaceAll('\\', '\\\\');
  return `"${escaped}"=hex:${hex.slice(0, 20).join(',')},\\\r\n  ${hex.slice(20).join(',')}`;
}

const exported = (...values: string[]) =>
  [
    'Windows Registry Editor Version 5.00',
    '',
    '[HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\\Count]',
    '"HRZR_PGYFRFFVBA"=hex:00,01',
    ...values,
    '',
  ].join('\r\n');

const folders = {
  '6D809377-6AF0-444B-8957-A3773F02200E': 'C:\\Program Files',
};

test('regExportValues joins wrapped lines and unescapes names', () => {
  const values = regExportValues(
    exported(value('C:\\Users\\José\\Jeux\\Ünïcode.exe', 1, 0)),
  );
  assert.deepEqual(values.get('HRZR_PGYFRFFVBA'), Uint8Array.from([0, 1]));
  const name = rot13('C:\\Users\\José\\Jeux\\Ünïcode.exe');
  assert.equal(values.get(name)?.length, 72);
});

test('userAssistUses reads counts, folders and the last run', () => {
  const uses = userAssistUses(
    regExportValues(
      exported(
        value(
          '{6D809377-6AF0-444B-8957-A3773F02200E}\\Mozilla Firefox\\firefox.exe',
          3,
          5000,
          BigInt(Date.UTC(2026, 0, 1) + 11_644_473_600_000) * 10_000n,
        ),
        value('D:\\Games\\Tool\\tool.exe', 0, 120),
      ),
    ),
    folders,
  );
  assert.deepEqual(uses, [
    {
      path: 'C:\\Program Files\\Mozilla Firefox\\firefox.exe',
      runs: 3,
      focusMs: 5000,
      lastRun: Date.UTC(2026, 0, 1),
    },
    { path: 'D:\\Games\\Tool\\tool.exe', runs: 0, focusMs: 120, lastRun: 0 },
  ]);
});

test('userAssistUses leaves out what it cannot place or was never used', () => {
  const uses = userAssistUses(
    regExportValues(
      exported(
        // A folder it wasn't given, a document, never used.
        value('{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\notepad.exe', 4, 9),
        value('C:\\Notes\\list.txt', 4, 9),
        value('C:\\Tools\\idle.exe', 0, 0),
      ),
    ),
    folders,
  );
  assert.deepEqual(uses, []);
});

test('userAssistUses names a Store app by its app ID', () => {
  const uses = userAssistUses(
    regExportValues(
      exported(value('Microsoft.WindowsCalculator_8wekyb3d8bbwe!App', 4, 9)),
    ),
    folders,
  );
  assert.deepEqual(uses, [
    {
      path: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',
      runs: 4,
      focusMs: 9,
      lastRun: 0,
    },
  ]);
});

test('byUse ranks by focus time, then runs, then the latest run', () => {
  const use = (path: string, runs: number, focusMs: number, lastRun = 0) =>
    ({ path, runs, focusMs, lastRun }) satisfies Use;
  const ranked = [
    use('a', 50, 10),
    use('b', 1, 900),
    use('c', 2, 10),
    use('d', 2, 10, 5),
  ].sort(byUse);
  assert.deepEqual(
    ranked.map((u) => u.path),
    ['b', 'a', 'd', 'c'],
  );
});

test('isOffered drops skipped folders, installers and Addedami', () => {
  const offered = (target: string, name = '') =>
    isOffered(target, name, ['C:\\Windows', 'D:\\SteamLibrary\\steamapps']);
  assert.equal(offered('C:\\Program Files\\Foo\\foo.exe', 'Foo'), true);
  assert.equal(
    offered('D:\\SteamLibrary\\steamapps\\common\\Sonic\\sonic.exe'),
    false,
  );
  assert.equal(offered('D:\\SteamLibrary\\tools\\tool.exe'), true);
  assert.equal(offered('C:\\WindowsApps\\foo.exe'), true);
  assert.equal(offered('D:\\Games\\Install Hero\\hero.exe', 'Hero'), true);
  assert.equal(offered('c:\\windows\\system32\\cmd.exe'), false);
  assert.equal(offered('C:\\Program Files\\Foo\\unins000.exe'), false);
  assert.equal(offered('C:\\Foo\\foo.exe', 'Uninstall Foo'), false);
  assert.equal(offered('C:\\Downloads\\FooSetup.exe'), false);
  assert.equal(
    offered('C:\\Users\\a\\AppData\\Local\\Discord\\Update.exe'),
    false,
  );
  assert.equal(
    offered('C:\\Users\\a\\AppData\\Local\\addedami\\addedami.exe'),
    false,
  );
});

test('isOffered keeps apps that only sound like installers', () => {
  const offered = (target: string, name: string, args = '') =>
    isOffered(target, name, [], args);
  assert.equal(offered('C:\\W\\Layout.exe', 'Workshop Setup Designer'), true);
  assert.equal(offered('C:\\W\\foo.exe', 'Foo Setup'), false);
  assert.equal(offered('C:\\W\\foo.exe', 'Install Foo'), false);
  assert.equal(offered('C:\\W\\foo.exe', 'Foo Installer'), false);
  // A Squirrel app's shortcut starts it through Update.exe.
  const update = 'C:\\Users\\a\\AppData\\Local\\Discord\\Update.exe';
  assert.equal(offered(update, 'Discord', '--processStart Discord.exe'), true);
  assert.equal(
    offered(update, 'Discord', '--processStart "Discord.exe" -a'),
    true,
  );
  assert.equal(offered(update, 'Update', '--checkForUpdates'), false);
  assert.equal(
    offered(update, 'Addedami', '--processStart Addedami.exe'),
    false,
  );
});
