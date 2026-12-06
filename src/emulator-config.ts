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
  let inside = false;
  for (const line of text.split(/\r?\n/)) {
    const header = /^\s*\[(.*)\]\s*$/.exec(line);
    if (header) {
      inside = header[1].trim().toLowerCase() === section.toLowerCase();
      continue;
    }
    const setting = /^\s*([^=;#]+?)\s*=\s*(.*?)\s*$/.exec(line);
    if (inside && setting?.[1].toLowerCase() === key.toLowerCase()) {
      return setting[2] || null;
    }
  }
  return null;
}
