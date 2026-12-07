import path from 'node:path';

/**
 * The Epic Games Launcher keeps, on the PC, a manifest per installed game
 * (`Data\Manifests\*.item`) and its catalog (`Data\Catalog\catcache.bin`,
 * base64 JSON) with each game's store art. No sign-in or key is needed.
 */

/** A game's catalog item. */
export type EpicItem = { namespace: string; id: string };

/** Where the launcher installed a game, and what it is. */
export type EpicInstall = EpicItem & {
  folder: string;
  /** The launcher's name for the game: `Fortnite`, or a hex ID. */
  app: string;
  name: string;
  /** The game's .exe inside `folder`, or '' if the manifest names none. */
  exe: string;
};

const ID = /^[A-Za-z0-9]{1,64}$/;

/**
 * How Addedami keeps an Epic game: `namespace:item:app`, as the launcher's
 * own shortcuts name it, or `app` alone from an older shortcut. It goes
 * into a launcher link, so nothing else is allowed.
 */
export const EPIC_APP =
  /^(?:[A-Za-z0-9]{1,64}:[A-Za-z0-9]{1,64}:)?[A-Za-z0-9]{1,64}$/;

/**
 * A game's install from its manifest. Add-ons (Fortnite's Save the World)
 * share the game's folder; only the game itself is kept.
 */
export function epicInstall(manifest: unknown): EpicInstall | null {
  const item = manifest as Record<string, unknown> | null;
  const folder = item?.InstallLocation;
  const namespace = item?.CatalogNamespace;
  const id = item?.CatalogItemId;
  const app = item?.AppName;
  const exe =
    typeof item?.LaunchExecutable === 'string' && item.LaunchExecutable
      ? path.win32.normalize(item.LaunchExecutable)
      : '';
  if (
    (item?.MainGameAppName ?? item?.AppName) !== item?.AppName ||
    typeof folder !== 'string' ||
    !path.win32.isAbsolute(folder) ||
    typeof namespace !== 'string' ||
    typeof id !== 'string' ||
    !ID.test(namespace) ||
    !ID.test(id) ||
    typeof app !== 'string' ||
    !ID.test(app) ||
    // Only a file inside the game's folder.
    (exe && (path.win32.isAbsolute(exe) || exe.startsWith('..')))
  ) {
    return null;
  }
  const name = typeof item?.DisplayName === 'string' ? item.DisplayName : app;
  return {
    folder: path.win32.normalize(folder),
    namespace,
    id,
    app,
    name,
    exe,
  };
}

/** The `epicApp` of an installed game. */
export const epicAppOf = (game: EpicInstall) =>
  `${game.namespace}:${game.id}:${game.app}`;

/** The game an Epic .url shortcut starts, as an `epicApp`, or null. */
export function epicShortcutApp(text: string): string | null {
  const link = /^URL=com\.epicgames\.launcher:\/\/apps\/([^?\s]+)\?\S*$/im.exec(
    text,
  )?.[1];
  const app = link?.replaceAll(/%3A/gi, ':');
  return app && EPIC_APP.test(app) ? app : null;
}

/** The launcher link that starts a game. */
export const epicLaunchUrl = (epicApp: string) =>
  `com.epicgames.launcher://apps/${epicApp.replaceAll(':', '%3A')}?action=launch&silent=true`;

/** Where the launcher installed an `epicApp`, if it's installed. */
export function epicInstallOf(epicApp: string, installs: EpicInstall[]) {
  const app = epicApp.split(':').at(-1);
  return installs.find((install) => install.app === app) ?? null;
}

/** An `epicApp`'s catalog item: named in it, else from its install. */
export function epicItemOf(
  epicApp: string,
  installs: EpicInstall[],
): EpicItem | null {
  const [namespace, id, app] = epicApp.split(':');
  return app ? { namespace, id } : epicInstallOf(epicApp, installs);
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
export function epicBoxArt(catalog: unknown[], game: EpicItem) {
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
