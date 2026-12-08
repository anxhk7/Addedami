import path from 'node:path';

/**
 * A packaged Windows app's AppUserModelID: its package family name (name,
 * then the 13-character publisher hash) and the app in it, as Windows
 * starts it through `shell:AppsFolder`. Nothing else is allowed: it goes on
 * a command line.
 */
export const APP_ID = /^[A-Za-z0-9.-]{1,128}_[a-z0-9]{13}![A-Za-z0-9.-]{1,64}$/;

export const isAppId = (value: unknown): value is string =>
  typeof value === 'string' && APP_ID.test(value);

/**
 * The packaged apps on the Start menu, from `Get-StartApps | ConvertTo-Json`.
 * Programs with a file of their own are listed there too, by path; those
 * are found through their shortcuts instead.
 */
export function startApps(json: string): { name: string; appId: string }[] {
  let data: unknown;
  try {
    // PowerShell may start UTF-8 output with a byte order mark.
    data = JSON.parse(json.replace(/^\uFEFF/, ''));
  } catch {
    return [];
  }
  // One app comes as an object, not a list of one.
  const rows = Array.isArray(data) ? data : [data];
  return rows.flatMap((row) => {
    const { Name: name, AppID: appId } = (row ?? {}) as Record<string, unknown>;
    return typeof name === 'string' && name.trim() && isAppId(appId)
      ? [{ name: name.trim(), appId }]
      : [];
  });
}

/** A game GOG Galaxy installed, from its registry key. */
export type GogGame = {
  id: string;
  name: string;
  exe: string;
  args: string;
  cwd: string;
};

const unescape = (value: string) => value.replace(/\\(.)/g, '$1');

/**
 * The games GOG Galaxy installed, from `reg export` of its Games key: one
 * subkey per game, named by its ID, with the .exe it starts, its arguments
 * and start folder.
 */
export function gogGames(text: string): GogGame[] {
  const games: GogGame[] = [];
  for (const block of text.split(/^\[/m).slice(1)) {
    const id = /\\Games\\(\d{1,20})\]/i.exec(block)?.[1];
    if (!id) continue;
    const values = new Map<string, string>();
    for (const match of block.matchAll(
      /^"((?:[^"\\]|\\.)*)"="((?:[^"\\]|\\.)*)"\r?$/gm,
    )) {
      values.set(match[1].toLowerCase(), unescape(match[2]));
    }
    const exe = values.get('exe') ?? '';
    const name = values.get('gamename')?.trim();
    if (!name || !path.win32.isAbsolute(exe) || !/\.exe$/i.test(exe)) continue;
    const cwd = values.get('workingdir') ?? '';
    games.push({
      id,
      name,
      exe,
      args: values.get('launchparam') ?? '',
      cwd: path.win32.isAbsolute(cwd) ? cwd : path.win32.dirname(exe),
    });
  }
  return games;
}
