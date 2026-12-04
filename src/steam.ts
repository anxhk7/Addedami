import fs from 'node:fs/promises';
import path from 'node:path';

/** Steam's install folder, from `reg query HKCU\Software\Valve\Steam`. */
export function steamPathFromReg(output: string): string | null {
  const found = /^\s*SteamPath\s+REG_SZ\s+(.+?)\s*$/m.exec(output)?.[1];
  return found && path.win32.isAbsolute(found)
    ? path.win32.normalize(found)
    : null;
}

/**
 * The portrait cover Steam cached for a game, or null if it has none. Steam
 * keeps it in the game's library cache folder, either directly or, in newer
 * clients, one folder down under a content hash.
 */
export async function findSteamCover(
  steamPath: string,
  appId: string,
): Promise<string | null> {
  // The ID becomes part of a path, so it must never be anything but digits.
  if (!/^\d{1,20}$/.test(appId)) return null;
  const folder = path.join(steamPath, 'appcache', 'librarycache', appId);
  const name = 'library_600x900.jpg';
  const subfolders = await fs
    .readdir(folder, { withFileTypes: true })
    .then((items) => items.filter((item) => item.isDirectory()))
    .catch(() => []);
  for (const candidate of [
    path.join(folder, name),
    ...subfolders.map((item) => path.join(folder, item.name, name)),
  ]) {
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
