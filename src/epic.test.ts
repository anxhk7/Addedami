import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  epicAppOf,
  epicBoxArt,
  epicCatalog,
  epicGameOf,
  epicInstall,
  epicInstallOf,
  epicItemOf,
  epicLaunchUrl,
  epicShortcutApp,
  isEpicContent,
} from './epic.ts';

const FORTNITE = {
  AppName: 'Fortnite',
  MainGameAppName: 'Fortnite',
  InstallLocation: 'D:/Epic Games/Fortnite',
  CatalogNamespace: 'fn',
  CatalogItemId: '4fe75bbc5a674f4f9b356b5c90567da5',
  DisplayName: 'Fortnite',
  LaunchExecutable: 'FortniteGame/Binaries/Win64/FortniteLauncher.exe',
};
const GAME = {
  folder: 'D:\\Epic Games\\Fortnite',
  namespace: 'fn',
  id: '4fe75bbc5a674f4f9b356b5c90567da5',
  app: 'Fortnite',
  name: 'Fortnite',
  exe: 'FortniteGame\\Binaries\\Win64\\FortniteLauncher.exe',
};
const APP = 'fn:4fe75bbc5a674f4f9b356b5c90567da5:Fortnite';

test("a manifest gives its game's folder and catalog item", () => {
  assert.deepEqual(epicInstall(FORTNITE), GAME);
  assert.deepEqual(
    epicInstall({ ...FORTNITE, MainGameAppName: undefined }),
    GAME,
  );
  // An add-on in the game's folder.
  assert.equal(
    epicInstall({ ...FORTNITE, AppName: 'aa31f9e94e844b299ca757d1d0b97a09' }),
    null,
  );
  assert.equal(epicInstall({ ...FORTNITE, InstallLocation: 'Fortnite' }), null);
  assert.equal(epicInstall({ ...FORTNITE, CatalogItemId: '../x' }), null);
  assert.equal(epicInstall({ ...FORTNITE, AppName: 'a b' }), null);
  assert.deepEqual(epicInstall({ ...FORTNITE, LaunchExecutable: '' }), {
    ...GAME,
    exe: '',
  });
  for (const exe of ['../../Windows/x.exe', 'C:\\x.exe', 'a/../../x.exe']) {
    assert.equal(epicInstall({ ...FORTNITE, LaunchExecutable: exe }), null);
  }
  assert.equal(epicInstall(null), null);
});

test("a program is an Epic game's when it's in the game's folder", () => {
  const exe =
    'D:\\Epic Games\\Fortnite\\FortniteGame\\Binaries\\Win64\\FortniteLauncher.exe';
  assert.deepEqual(epicGameOf(exe, [GAME]), GAME);
  assert.deepEqual(epicGameOf(exe.toUpperCase(), [GAME]), GAME);
  assert.equal(epicGameOf('D:\\Epic Games\\FortniteX\\Game.exe', [GAME]), null);
});

test("the catalog gives a game's tall art, from Epic's CDN only", () => {
  const tall =
    'https://cdn1.epicgames.com/item/fn/Blade_1200x1600-6c88e2d63466451ba341e67e08c33dbc';
  const item = (url: string) => ({
    id: GAME.id,
    namespace: 'fn',
    keyImages: [
      { type: 'DieselGameBox', url: 'https://cdn1.epicgames.com/item/fn/w' },
      { type: 'DieselGameBoxTall', url },
    ],
  });
  const catcache = (items: unknown) =>
    Buffer.from(JSON.stringify(items)).toString('base64');
  assert.equal(epicBoxArt(epicCatalog(catcache([item(tall)])), GAME), tall);
  assert.equal(
    epicBoxArt(epicCatalog(catcache([item(tall)])), {
      ...GAME,
      namespace: 'other',
    }),
    null,
  );
  assert.equal(
    epicBoxArt([item('https://example.com/item/fn/tall')], GAME),
    null,
  );
  assert.equal(epicBoxArt([{ id: GAME.id, namespace: 'fn' }], GAME), null);
  assert.deepEqual(epicCatalog('not base64 json'), []);
  assert.deepEqual(epicCatalog(catcache({})), []);
});

test("only Epic's CDN over HTTPS is Epic content", () => {
  assert.equal(isEpicContent('https://cdn1.epicgames.com/item/fn/x'), true);
  assert.equal(isEpicContent('http://cdn1.epicgames.com/item/fn/x'), false);
  assert.equal(isEpicContent('https://cdn1.epicgames.com.evil.net/x'), false);
  assert.equal(isEpicContent('nonsense'), false);
});

test("an Epic shortcut names its game, as the launcher's link does", () => {
  const url = (link: string) =>
    `[InternetShortcut]\r\nURL=${link}\r\nIconIndex=0\r\n`;
  assert.equal(
    epicShortcutApp(
      url(
        'com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true',
      ),
    ),
    APP,
  );
  assert.equal(
    epicShortcutApp(
      url('com.epicgames.launcher://apps/Fortnite?action=launch&silent=true'),
    ),
    'Fortnite',
  );
  for (const link of [
    'com.epicgames.launcher://apps/Fort%20nite?action=launch',
    'com.epicgames.launcher://apps/a%3Ab?action=launch',
    'com.epicgames.launcher://store/p/fortnite',
    'steam://rungameid/220',
  ]) {
    assert.equal(epicShortcutApp(url(link)), null, link);
  }
});

test('an Epic game launches and finds its art and folder by its app', () => {
  assert.equal(epicAppOf(GAME), APP);
  assert.equal(
    epicLaunchUrl(APP),
    'com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true',
  );
  assert.deepEqual(epicItemOf(APP, []), { namespace: 'fn', id: GAME.id });
  assert.equal(epicItemOf('Fortnite', [GAME]), GAME);
  assert.equal(epicItemOf('Fortnite', []), null);
  assert.equal(epicInstallOf(APP, [GAME]), GAME);
  assert.equal(epicInstallOf('fn:x:Other', [GAME]), null);
});
