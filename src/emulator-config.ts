/**
 * Reading where emulators keep their data, from the registry and their own
 * settings files, so Addedami looks where the emulator itself does.
 */

/**
 * A value under a key in `reg query <key>` output, or null if it isn't
 * there. A string as written; a number as reg prints it (0x1).
 */
export function regValue(output: string, name: string): string | null {
  for (const line of output.split(/\r?\n/)) {
    const match = /^\s+(.+?)\s+REG_(?:SZ|EXPAND_SZ|DWORD)\s+(.*?)\s*$/.exec(
      line,
    );
    if (match && match[1].toLowerCase() === name.toLowerCase()) {
      return match[2] || null;
    }
  }
  return null;
}

/**
 * A setting in an .ini file (`Key = Value` under `[Section]`), or null if
 * it isn't there or is empty. Names match in any case, as Windows does.
 */
export function iniValue(
  text: string,
  section: string,
  key: string,
): string | null {
  return (
    iniValues(text, section, (name) => name === key.toLowerCase())[0] ?? null
  );
}

/**
 * Every non-empty value in a section whose key, in lower case, passes
 * `wanted`, in order. Lists are written as one key repeated or numbered.
 */
function iniValues(
  text: string,
  section: string,
  wanted: (key: string) => boolean,
): string[] {
  const values: string[] = [];
  let inside = false;
  for (const line of text.split(/\r?\n/)) {
    const header = /^\s*\[(.*)\]\s*$/.exec(line);
    if (header) {
      inside = header[1].trim().toLowerCase() === section.toLowerCase();
      continue;
    }
    const setting = /^\s*([^=;#]+?)\s*=\s*(.*?)\s*$/.exec(line);
    if (inside && setting?.[2] && wanted(setting[1].toLowerCase())) {
      values.push(setting[2]);
    }
  }
  return values;
}

/** A folder an emulator lists games from; recursive if it looks deeper. */
export type GameFolder = { path: string; recursive: boolean };

/**
 * The game folders in Dolphin.ini: ISOPath0, ISOPath1… under General.
 * RecursiveISOPaths, off unless set, applies to all of them.
 */
export function dolphinGameFolders(ini: string): GameFolder[] {
  const recursive =
    iniValue(ini, 'General', 'RecursiveISOPaths')?.toLowerCase() === 'true';
  return iniValues(ini, 'General', (key) => /^isopath\d+$/.test(key)).map(
    (path) => ({ path, recursive }),
  );
}

/**
 * The game folders in DuckStation's settings.ini or PCSX2's PCSX2.ini: both
 * repeat Paths (that folder only) and RecursivePaths under GameList.
 */
export const gameListFolders = (ini: string): GameFolder[] =>
  ['paths', 'recursivepaths'].flatMap((name) =>
    iniValues(ini, 'GameList', (key) => key === name).map((path) => ({
      path,
      recursive: name === 'recursivepaths',
    })),
  );

const XML_ENTITIES: Record<string, string> = {
  amp: '&',
  lt: '<',
  gt: '>',
  quot: '"',
  apos: "'",
};

/**
 * The game folders in Cemu's settings.xml: GamePaths' Entry elements. Cemu
 * looks inside their folders.
 */
export function cemuGameFolders(xml: string): GameFolder[] {
  const list = /<GamePaths>([\s\S]*?)<\/GamePaths>/.exec(xml)?.[1] ?? '';
  return Array.from(list.matchAll(/<Entry>([^<]+)<\/Entry>/g), (match) => ({
    path: match[1].replace(
      /&(\w+);/g,
      (all, name) => XML_ENTITIES[name] ?? all,
    ),
    recursive: true,
  }));
}
