import fs from 'node:fs/promises';
import path from 'node:path';

/** Steam's install folder, from `reg query HKCU\Software\Valve\Steam`. */
export function steamPathFromReg(output: string): string | null {
  const found = /^\s*SteamPath\s+REG_SZ\s+(.+?)\s*$/m.exec(output)?.[1];
  return found && path.win32.isAbsolute(found)
    ? path.win32.normalize(found)
    : null;
}

/** A quoted value in Steam's VDF/ACF text, with its \\ and \" unescaped. */
function vdfValues(text: string, key: string): string[] {
  const pattern = new RegExp(`^\\s*"${key}"\\s+"((?:[^"\\\\]|\\\\.)*)"`, 'gm');
  return Array.from(text.matchAll(pattern), (match) =>
    match[1].replace(/\\(.)/g, '$1'),
  );
}

/** The library folders in Steam's `steamapps\libraryfolders.vdf`. */
export const libraryFoldersFromVdf = (text: string): string[] =>
  vdfValues(text, 'path')
    .filter((folder) => path.win32.isAbsolute(folder))
    .map((folder) => path.win32.normalize(folder));

/** A game's folder name under `steamapps\common`, from its appmanifest. */
export function installDirFromAcf(text: string): string | null {
  const dir = vdfValues(text, 'installdir')[0]?.trim();
  // Joined onto steamapps\common, so it must be one folder name, not a path.
  return dir && !/[\\/:]/.test(dir) && dir !== '.' && dir !== '..' ? dir : null;
}

/** A game's app ID and name, from its appmanifest. */
export function appFromAcf(text: string) {
  const appId = vdfValues(text, 'appid')[0];
  const name = vdfValues(text, 'name')[0]?.trim();
  return appId && /^\d{1,20}$/.test(appId) && name ? { appId, name } : null;
}

/**
 * Every Steam library on the PC. Steam's own folder is always one, even if
 * libraryfolders.vdf is missing, and the file may list it again.
 */
export async function steamLibraries(steamPath: string): Promise<string[]> {
  const vdf = await fs
    .readFile(path.join(steamPath, 'steamapps', 'libraryfolders.vdf'), 'utf8')
    .catch(() => '');
  const libraries = new Map(
    [steamPath, ...libraryFoldersFromVdf(vdf)].map((folder) => [
      path.win32.normalize(folder).toLowerCase(),
      folder,
    ]),
  );
  return [...libraries.values()];
}

/** Steamworks Common Redistributables: installed with games, not one. */
const NOT_GAMES = new Set(['228980']);

/**
 * The installed Steam games, from each library's appmanifest_<id>.acf, with
 * the 32px icon Steam keeps in its library cache, if any.
 */
export async function installedSteamGames(steamPath: string) {
  const games = new Map<
    string,
    { appId: string; name: string; icon: string | null }
  >();
  for (const library of await steamLibraries(steamPath)) {
    const apps = path.join(library, 'steamapps');
    const files = await fs.readdir(apps).catch(() => []);
    for (const file of files.filter((f) => /^appmanifest_\d+\.acf$/.test(f))) {
      const text = await fs
        .readFile(path.join(apps, file), 'utf8')
        .catch(() => '');
      const app = appFromAcf(text);
      if (!app || NOT_GAMES.has(app.appId) || games.has(app.appId)) continue;
      const dir = installDirFromAcf(text);
      const installed =
        dir &&
        (await fs.stat(path.join(apps, 'common', dir)).then(
          (stat) => stat.isDirectory(),
          () => false,
        ));
      if (!installed) continue;
      const cache = path.join(steamPath, 'appcache', 'librarycache', app.appId);
      const icon = (await fs.readdir(cache).catch(() => [])).find((f) =>
        /^[0-9a-f]{40}\.jpg$/.test(f),
      );
      games.set(app.appId, {
        ...app,
        icon: icon ? path.join(cache, icon) : null,
      });
    }
  }
  return [...games.values()];
}

/**
 * The folder a Steam game is installed in, or null if it isn't installed.
 * Every library lists its games as appmanifest_<id>.acf.
 */
export async function findSteamGameFolder(
  steamPath: string,
  appId: string,
): Promise<string | null> {
  if (!/^\d{1,20}$/.test(appId)) return null;
  for (const library of await steamLibraries(steamPath)) {
    const manifest = await fs
      .readFile(
        path.join(library, 'steamapps', `appmanifest_${appId}.acf`),
        'utf8',
      )
      .catch(() => null);
    if (manifest === null) continue;
    const dir = installDirFromAcf(manifest);
    if (!dir) return null;
    const folder = path.join(library, 'steamapps', 'common', dir);
    const isFolder = await fs.stat(folder).then(
      (s) => s.isDirectory(),
      () => false,
    );
    return isFolder ? folder : null;
  }
  return null;
}

/**
 * A game's portrait cover: the one the user set in Steam if there is one,
 * else the one Steam cached, else null. Steam keeps the cached one in the
 * game's library cache folder, either directly or, in newer clients, one
 * folder down under a content hash and named library_capsule.jpg.
 */
export async function findSteamCover(
  steamPath: string,
  appId: string,
): Promise<string | null> {
  // The ID becomes part of a path, so it must never be anything but digits.
  if (!/^\d{1,20}$/.test(appId)) return null;
  const custom = await customSteamCover(steamPath, appId);
  if (custom) return custom;
  const folder = path.join(steamPath, 'appcache', 'librarycache', appId);
  const subfolders = await fs
    .readdir(folder, { withFileTypes: true })
    .then((items) => items.filter((item) => item.isDirectory()))
    .catch(() => []);
  for (const candidate of [
    folder,
    ...subfolders.map((item) => path.join(folder, item.name)),
  ].flatMap((dir) =>
    ['library_600x900.jpg', 'library_capsule.jpg'].map((name) =>
      path.join(dir, name),
    ),
  )) {
    if (
      await fs.stat(candidate).then(
        (s) => s.isFile(),
        () => false,
      )
    ) {
      return candidate;
    }
  }
  return null;
}

/**
 * The portrait cover set with Set Custom Artwork in Steam, which saves it as
 * `<appid>p.png` or `.jpg` in each Steam account's grid folder. With several
 * accounts on the PC, the newest wins.
 */
async function customSteamCover(
  steamPath: string,
  appId: string,
): Promise<string | null> {
  const userdata = path.join(steamPath, 'userdata');
  const accounts = await fs
    .readdir(userdata, { withFileTypes: true })
    .then((items) => items.filter((item) => item.isDirectory()))
    .catch(() => []);
  let newest: { file: string; time: number } | null = null;
  for (const account of accounts) {
    for (const extension of ['png', 'jpg']) {
      const file = path.join(
        userdata,
        account.name,
        'config',
        'grid',
        `${appId}p.${extension}`,
      );
      const stat = await fs.stat(file).catch(() => null);
      if (stat?.isFile() && (!newest || stat.mtimeMs > newest.time)) {
        newest = { file, time: stat.mtimeMs };
      }
    }
  }
  return newest?.file ?? null;
}
