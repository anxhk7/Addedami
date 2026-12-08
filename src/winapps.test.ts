import assert from 'node:assert/strict';
import { test } from 'node:test';
import { gogGames, isAppId, startApps } from './winapps.ts';

test('isAppId takes only a package family and app', () => {
  assert.equal(isAppId('Microsoft.WindowsCalculator_8wekyb3d8bbwe!App'), true);
  for (const bad of [
    'Microsoft.WindowsCalculator_8wekyb3d8bbwe',
    'C:\\Windows\\notepad.exe',
    'Foo_8wekyb3d8bbwe!App & calc',
    'Foo_8wekyb3d8bbwe!App"',
    'Foo_8WEKYB3D8BBWE!App',
    42,
  ]) {
    assert.equal(isAppId(bad), false, String(bad));
  }
});

test('startApps keeps Store apps from Get-StartApps output', () => {
  const json = JSON.stringify([
    {
      Name: ' Calculator ',
      AppID: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',
    },
    {
      Name: 'Notepad++',
      AppID: '{6D809377-6AF0-444B-8957-A3773F02200E}\\Notepad++\\notepad++.exe',
    },
    { Name: '', AppID: 'Foo_8wekyb3d8bbwe!App' },
    null,
  ]);
  assert.deepEqual(startApps(json), [
    {
      name: 'Calculator',
      appId: 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',
    },
  ]);
  // One app comes as an object.
  assert.deepEqual(
    startApps(
      '{"Name":"Xbox","AppID":"Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App"}',
    ),
    [
      {
        name: 'Xbox',
        appId: 'Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App',
      },
    ],
  );
  assert.equal(startApps(`\uFEFF${json}`).length, 1);
  assert.deepEqual(startApps(''), []);
});

test('gogGames reads each game from the Games key', () => {
  const text = [
    'Windows Registry Editor Version 5.00',
    '',
    '[HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\GOG.com\\Games]',
    '',
    '[HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1207658924]',
    '"exe"="C:\\\\GOG Games\\\\Witcher\\\\witcher.exe"',
    '"gameName"="The Witcher"',
    '"launchParam"="-nolauncher"',
    '"workingDir"="C:\\\\GOG Games\\\\Witcher\\\\bin"',
    '',
    '[HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1440000000]',
    '"exe"="C:\\\\GOG Games\\\\Other\\\\other.exe"',
    '"gameName"="Other"',
    '',
    '[HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1450000000]',
    '"exe"="readme.txt"',
    '"gameName"="Not a game"',
    '',
  ].join('\r\n');
  assert.deepEqual(gogGames(text), [
    {
      id: '1207658924',
      name: 'The Witcher',
      exe: 'C:\\GOG Games\\Witcher\\witcher.exe',
      args: '-nolauncher',
      cwd: 'C:\\GOG Games\\Witcher\\bin',
    },
    {
      id: '1440000000',
      name: 'Other',
      exe: 'C:\\GOG Games\\Other\\other.exe',
      args: '',
      cwd: 'C:\\GOG Games\\Other',
    },
  ]);
  assert.deepEqual(gogGames(''), []);
});
