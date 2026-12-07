import path from 'node:path';

/**
 * Riot Games' launcher publishes, without sign-in, each game's art for its
 * own game library: the config lists a theme manifest per game, and the
 * manifest names the library card, a 3:2 picture with the game's logo.
 */
export const RIOT_CONFIG =
  'https://clientconfig.rpg.riotgames.com/api/v1/config/public?namespace=keystone.products';

/** A Riot game, as the Riot Client names it: `valorant`, `live`. */
export type RiotProduct = { product: string; patchline: string };

/** Where the Riot Client installed one of its games. */
export type RiotInstall = RiotProduct & { folder: string };

const NAME = /^[a-z0-9_]{1,64}$/;

/**
 * The game a Riot shortcut starts: RiotClientServices.exe
 * --launch-product=valorant --launch-patchline=live.
 */
export function riotLaunchProduct(args: string): RiotProduct | null {
  const product = /--launch-product=([a-z0-9_]{1,64})\b/.exec(args)?.[1];
  if (!product) return null;
  const patchline =
    /--launch-patchline=([a-z0-9_]{1,64})\b/.exec(args)?.[1] ?? 'live';
  return { product, patchline };
}

/**
 * The game a Riot metadata folder (`valorant.live`) is for, and its install
 * folder from the folder's product_settings.yaml.
 */
export function riotInstall(folderName: string, yaml: string) {
  const [product, patchline, ...rest] = folderName.split('.');
  const folder = /^product_install_full_path: "([^"\r\n]+)"/m.exec(yaml)?.[1];
  if (rest.length || !NAME.test(product) || !NAME.test(patchline ?? '')) {
    return null;
  }
  return folder && path.win32.isAbsolute(folder)
    ? { product, patchline, folder: path.win32.normalize(folder) }
    : null;
}

/** The Riot game an entry starts: by its shortcut, or by where it's installed. */
export function riotProductOf(
  entry: { target: string; args: string },
  installs: RiotInstall[],
): RiotProduct | null {
  const launched = riotLaunchProduct(entry.args);
  if (launched) return launched;
  const target = path.win32.normalize(entry.target).toLowerCase();
  const install = installs.find((i) =>
    target.startsWith(i.folder.toLowerCase().replace(/\\?$/, '\\')),
  );
  return install
    ? { product: install.product, patchline: install.patchline }
    : null;
}

/** Only Riot's content hosts, over HTTPS, are trusted for its art. */
export function isRiotContent(url: string) {
  try {
    const { protocol, hostname } = new URL(url);
    return (
      protocol === 'https:' &&
      /^[a-z0-9-]+\.secure\.dyn\.riotcdn\.net$/.test(hostname)
    );
  } catch {
    return false;
  }
}

/** A game's theme manifest address, from the launcher's public config. */
export function riotThemeManifest(
  config: unknown,
  { product, patchline }: RiotProduct,
): string | null {
  const line = (config as Record<string, unknown> | null)?.[
    `keystone.products.${product}.patchlines.${patchline}`
  ] as { metadata?: { default?: Record<string, unknown> } } | undefined;
  const meta = line?.metadata?.default;
  const url = meta?.theme_manifest ?? meta?.default_theme_manifest;
  return typeof url === 'string' && isRiotContent(url) ? url : null;
}

/** The library card's address, which the manifest gives relative to itself. */
export function riotCardUrl(manifest: unknown, manifestUrl: string) {
  const library = (manifest as { game_library?: Record<string, unknown> })
    ?.game_library;
  const card = library?.game_card_image ?? library?.product_card_image;
  if (typeof card !== 'string') return null;
  const url = URL.canParse(card, manifestUrl)
    ? new URL(card, manifestUrl).href
    : '';
  return isRiotContent(url) ? url : null;
}
