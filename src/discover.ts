import path from 'node:path';
import type { EmulatorKind } from './emulators.ts';
import { isAppId } from './winapps.ts';

/**
 * The hex values in the text of a `reg export` file, by name. `reg export`
 * writes UTF-16, so names outside the code page (a user folder like José)
 * come through, where `reg query`'s output garbles them.
 */
export function regExportValues(text: string): Map<string, Uint8Array> {
  const values = new Map<string, Uint8Array>();
  const joined = text.replace(/\\\r?\n\s*/g, '');
  for (const match of joined.matchAll(
    /^"((?:[^"\\]|\\.)*)"=hex:([0-9a-f,]*)\r?$/gim,
  )) {
    const hex = match[2].split(',').filter(Boolean);
    values.set(
      match[1].replace(/\\(.)/g, '$1'),
      Uint8Array.from(hex, (byte) => parseInt(byte, 16)),
    );
  }
  return values;
}

/** Every string value called `name` in a `reg export`, across its keys. */
export function regExportStrings(text: string, name: string): string[] {
  const values: string[] = [];
  for (const match of text.matchAll(
    /^"((?:[^"\\]|\\.)*)"="((?:[^"\\]|\\.)*)"\r?$/gm,
  )) {
    if (match[1].toLowerCase() !== name.toLowerCase()) continue;
    values.push(match[2].replace(/\\(.)/g, '$1'));
  }
  return values;
}

/**
 * The .exe an Uninstall key's DisplayIcon names, which may be quoted and
 * carry an icon index ("C:\mGBA\mGBA.exe",0), or null.
 */
export function iconExe(value: string): string | null {
  const file = value
    .replace(/,\s*-?\d+$/, '')
    .trim()
    .replace(/^"(.*)"$/, '$1');
  return path.win32.isAbsolute(file) && /\.exe$/i.test(file) ? file : null;
}

const rot13 = (text: string) =>
  text.replace(/[a-z]/gi, (letter) => {
    const base = letter <= 'Z' ? 65 : 97;
    return String.fromCharCode(
      ((letter.charCodeAt(0) - base + 13) % 26) + base,
    );
  });

/** How much a program or shortcut was used, from Windows' own count. */
export type Use = {
  path: string;
  runs: number;
  focusMs: number;
  /** Milliseconds since 1970; 0 if never. */
  lastRun: number;
};

/** Something Get started offers, as the page sees it: no path. */
export type FoundProgram = {
  id: string;
  kind: 'program' | 'steam' | 'epic' | 'gog';
  name: string;
  /** A data: URL, or '' for none. */
  icon: string;
  /** Windows counted it as used; the rest are only shortcuts. */
  used: boolean;
};

/**
 * An emulator Get started found: one to set up (`id`), or one already set
 * up (`id` null), with its games folders that hold games not in the
 * library. Paths are shown; the page still sends only IDs.
 */
export type FoundEmulator = {
  id: string | null;
  kind: EmulatorKind;
  name: string;
  path: string;
  folders: FoundFolder[];
};

export type FoundFolder = { id: string; path: string; games: number };

/** Milliseconds from 1601, where FILETIME starts, to 1970. */
const FILETIME_EPOCH = 11_644_473_600_000;

/**
 * Programs and shortcuts started from Explorer, the Start menu or the
 * taskbar, from the UserAssist key's values. Windows doesn't document it:
 * names are ROT13, most start with a known folder's GUID (`folders` maps
 * the ones worth reading to paths), and each 72-byte value counts runs at
 * 4, focus time at 12 and holds the last run at 60. A Store app is named by
 * its app ID, which becomes the path. Anything else is left out, as is what
 * was never run or focused.
 */
export function userAssistUses(
  values: Map<string, Uint8Array>,
  folders: Record<string, string>,
): Use[] {
  const uses: Use[] = [];
  for (const [name, data] of values) {
    if (data.length !== 72) continue;
    const decoded = rot13(name);
    const known = /^\{([0-9a-f-]{36})\}\\(.+)$/i.exec(decoded);
    const folder = known && folders[known[1].toUpperCase()];
    const full = known
      ? folder && path.win32.join(folder, known[2])
      : /^[a-z]:\\/i.test(decoded) && decoded;
    const file = isAppId(decoded)
      ? decoded
      : full && /\.(exe|lnk)$/i.test(full) && path.win32.normalize(full);
    if (!file) continue;
    const view = new DataView(data.buffer, data.byteOffset);
    const runs = view.getUint32(4, true);
    const focusMs = view.getUint32(12, true);
    const filetime = view.getBigUint64(60, true);
    if (runs === 0 && focusMs === 0) continue;
    uses.push({
      path: file,
      runs,
      focusMs,
      lastRun: filetime ? Number(filetime / 10_000n) - FILETIME_EPOCH : 0,
    });
  }
  return uses;
}

/** Most used first: time in front, then starts, then the latest start. */
export const byUse = (a: Use, b: Use) =>
  b.focusMs - a.focusMs || b.runs - a.runs || b.lastRun - a.lastRun;

/**
 * Whether a program is worth offering: not in one of the `skipped` folders
 * (Windows, Steam's libraries), not an installer, uninstaller or updater,
 * and not Addedami itself. `name` is the shortcut's name when it came from
 * one ("Uninstall Foo"), `args` its arguments. A file named like an
 * installer is one, but a shortcut's name only when it says so at either
 * end ("Foo Setup", "Uninstall Foo"), so "Workshop Setup Designer" stays.
 * An app installed with Squirrel (Discord, Slack) is started through its
 * Update.exe, so a shortcut to that which starts a program is offered.
 */
export function isOffered(
  target: string,
  name: string,
  skipped: string[],
  args = '',
) {
  for (const folder of skipped) {
    const inside = path.win32.relative(folder, target);
    if (!inside.startsWith('..') && !path.win32.isAbsolute(inside)) {
      return false;
    }
  }
  const file = path.win32.basename(target).toLowerCase();
  if (file === 'addedami.exe') return false;
  if (file === 'update.exe') {
    const started = /--processStart\s+"?([^"\s]+\.exe)/i.exec(args)?.[1];
    return !!started && started.toLowerCase() !== 'addedami.exe';
  }
  return (
    !/^unins\d*\b|setup|install|uninst/i.test(file) &&
    !/^(un)?install\b|^setup\b|\b(setup|installer|uninstall)$/i.test(
      name.trim(),
    )
  );
}
