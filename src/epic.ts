import path from 'node:path';

/**
 * The Epic Games Launcher keeps, on the PC, a manifest per installed game
 * (`Data\Manifests\*.item`) and its catalog (`Data\Catalog\catcache.bin`,
 * base64 JSON) with each game's store art. No sign-in or key is needed.
 */

/** Where the launcher installed a game, and its catalog item. */
export type EpicInstall = { folder: string; namespace: string; id: string };

const ID = /^[A-Za-z0-9]{1,64}$/;

/**
 * A game's install from its manifest. Add-ons (Fortnite's Save the World)
 * share the game's folder; only the game itself is kept.
 */
export function epicInstall(manifest: unknown): EpicInstall | null {
  const item = manifest as Record<string, unknown> | null;
  const folder = item?.InstallLocation;
  const namespace = item?.CatalogNamespace;
  const id = item?.CatalogItemId;
  if (
    (item?.MainGameAppName ?? item?.AppName) !== item?.AppName ||
    typeof folder !== 'string' ||
    !path.win32.isAbsolute(folder) ||
    typeof namespace !== 'string' ||
    typeof id !== 'string' ||
    !ID.test(namespace) ||
    !ID.test(id)
  ) {
    return null;
  }
  return { folder: path.win32.normalize(folder), namespace, id };
}

/** The Epic game a program is part of, by where it's installed. */
export function epicGameOf(target: string, installs: EpicInstall[]) {
  const file = path.win32.normalize(target).toLowerCase();
  return (
    installs.find((install) =>
      file.startsWith(install.folder.toLowerCase().replace(/\\?$/, '\\')),
    ) ?? null
  );
}

/** The catalog's items, from catcache.bin; [] if it won't read. */
export function epicCatalog(catcache: string): unknown[] {
  try {
    const items = JSON.parse(Buffer.from(catcache, 'base64').toString('utf8'));
    return Array.isArray(items) ? items : [];
  } catch {
    return [];
  }
}

/** A game's tall store art (3:4) on Epic's CDN, from the catalog. */
export function epicBoxArt(catalog: unknown[], game: EpicInstall) {
  const item = catalog.find(
    (each) =>
      (each as { id?: unknown })?.id === game.id &&
      (each as { namespace?: unknown }).namespace === game.namespace,
  ) as { keyImages?: unknown } | undefined;
  const images = Array.isArray(item?.keyImages) ? item.keyImages : [];
  const url = (
    images.find(
      (image) => (image as { type?: unknown })?.type === 'DieselGameBoxTall',
    ) as { url?: unknown } | undefined
  )?.url;
  return typeof url === 'string' && isEpicContent(url) ? url : null;
}

/** Only Epic's image CDN, over HTTPS, is trusted for its art. */
export function isEpicContent(url: string) {
  try {
    const { protocol, hostname } = new URL(url);
    return protocol === 'https:' && hostname === 'cdn1.epicgames.com';
  } catch {
    return false;
  }
}
