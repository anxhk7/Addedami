import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  isRiotContent,
  riotCardUrl,
  riotInstall,
  riotLaunchProduct,
  riotProductOf,
  riotThemeManifest,
} from './riot.ts';

const VALORANT = { product: 'valorant', patchline: 'live' };

test("a Riot shortcut's arguments name its game", () => {
  assert.deepEqual(
    riotLaunchProduct('--launch-product=valorant --launch-patchline=live'),
    VALORANT,
  );
  assert.deepEqual(riotLaunchProduct('--launch-product=league_of_legends'), {
    product: 'league_of_legends',
    patchline: 'live',
  });
  assert.equal(riotLaunchProduct(''), null);
  assert.equal(riotLaunchProduct('--launch-product=../x'), null);
});

test('a Riot metadata folder gives its game and install folder', () => {
  const yaml =
    'patching_policy: "manual"\nproduct_install_full_path: "D:/Riot Games/VALORANT/live"\nshortcut_name: "VALORANT.lnk"\n';
  assert.deepEqual(riotInstall('valorant.live', yaml), {
    ...VALORANT,
    folder: 'D:\\Riot Games\\VALORANT\\live',
  });
  assert.equal(riotInstall('Riot Client', yaml), null);
  assert.equal(riotInstall('a.b.c', yaml), null);
  assert.equal(riotInstall('valorant.live', 'nothing'), null);
  assert.equal(
    riotInstall('valorant.live', 'product_install_full_path: "VALORANT"'),
    null,
  );
});

test("an entry is a Riot game by its shortcut or where it's installed", () => {
  const installs = [{ ...VALORANT, folder: 'D:\\Riot Games\\VALORANT\\live' }];
  const exe =
    'D:\\Riot Games\\VALORANT\\live\\ShooterGame\\Binaries\\Win64\\VALORANT-Win64-Shipping.exe';
  assert.deepEqual(
    riotProductOf({ target: exe, args: '' }, installs),
    VALORANT,
  );
  assert.deepEqual(
    riotProductOf({ target: exe.toUpperCase(), args: '' }, installs),
    VALORANT,
  );
  assert.deepEqual(
    riotProductOf(
      {
        target: 'C:\\Riot Games\\Riot Client\\RiotClientServices.exe',
        args: '--launch-product=valorant --launch-patchline=live',
      },
      [],
    ),
    VALORANT,
  );
  // Beside the folder, not in it.
  assert.equal(
    riotProductOf(
      { target: 'D:\\Riot Games\\VALORANT\\live2\\x.exe', args: '' },
      installs,
    ),
    null,
  );
  assert.equal(
    riotProductOf(
      { target: 'C:\\Riot Games\\Riot Client\\x.exe', args: '' },
      installs,
    ),
    null,
  );
});

test("a game's card comes only from Riot's content hosts", () => {
  const manifest =
    'https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/manifest.json';
  const config = {
    'keystone.products.valorant.patchlines.live': {
      metadata: { default: { theme_manifest: manifest } },
    },
    'keystone.products.league_of_legends.patchlines.live': {
      metadata: {
        default: {
          default_theme_manifest: 'https://lol.secure.dyn.riotcdn.net/m.json',
        },
      },
    },
    'keystone.products.evil.patchlines.live': {
      metadata: { default: { theme_manifest: 'https://example.com/m.json' } },
    },
  };
  assert.equal(riotThemeManifest(config, VALORANT), manifest);
  assert.equal(
    riotThemeManifest(config, {
      product: 'league_of_legends',
      patchline: 'live',
    }),
    'https://lol.secure.dyn.riotcdn.net/m.json',
  );
  assert.equal(
    riotThemeManifest(config, { product: 'evil', patchline: 'live' }),
    null,
  );
  assert.equal(riotThemeManifest(null, VALORANT), null);
  assert.equal(
    riotCardUrl(
      { game_library: { game_card_image: '../game-card-image.png' } },
      manifest,
    ),
    'https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/game-card-image.png',
  );
  assert.equal(
    riotCardUrl(
      { game_library: { game_card_image: 'https://example.com/a.png' } },
      manifest,
    ),
    null,
  );
  assert.equal(riotCardUrl({}, manifest), null);
  assert.ok(!isRiotContent('http://lol.secure.dyn.riotcdn.net/a.png'));
  assert.ok(!isRiotContent('https://lol.secure.dyn.riotcdn.net.example.com/a'));
});
