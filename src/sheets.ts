/**
 * The files a .cue sheet's tracks are in, as bare file names: the sheet's
 * tracks sit beside it, so a path in it is never followed elsewhere.
 */
export function cueFiles(text: string): string[] {
  return Array.from(
    text.matchAll(/^\s*FILE\s+(?:"([^"]+)"|(\S+))/gim),
    bareName,
  ).filter((name) => name !== null);
}

/** The data file a .cue sheet's first track is in, as a bare file name. */
export const cueDataFile = (text: string): string | null =>
  cueFiles(text)[0] ?? null;

/**
 * What's wrong with a .cue dump, or null if every track file its sheet
 * lists is beside it: emulators open the sheet and read the tracks from its
 * folder. `beside` holds the folder's file names in lower case.
 */
export function cueProblem(text: string, beside: Set<string>): string | null {
  const tracks = cueFiles(text);
  if (tracks.length === 0) {
    return "something's wrong with the dump: its .cue lists no track files.";
  }
  const lower = tracks.map((track) => track.toLowerCase());
  // Two FILE lines can name the same file; it's missing once.
  const missing = tracks.filter(
    (_track, i) => !beside.has(lower[i]) && lower.indexOf(lower[i]) === i,
  );
  if (missing.length === 0) return null;
  const names = missing.map((track) => `"${track}"`).join(', ');
  const verb = missing.length === 1 ? "isn't" : "aren't";
  return `something's wrong with the dump: ${names} ${verb} beside its .cue. Keep every track file in the .cue's folder.`;
}

/** Every track file a Dreamcast .gdi lists, as bare file names. */
export function gdiFiles(text: string): string[] {
  return Array.from(
    text.matchAll(
      /^[ \t]*\d+[ \t]+\d+[ \t]+\d+[ \t]+\d+[ \t]+(?:"([^"]+)"|(\S+))/gm,
    ),
    bareName,
  ).filter((name) => name !== null);
}

/**
 * The file a Dreamcast .gdi's track 3 is in, as a bare file name. Track 3
 * starts the disc's high-density area, where the game and its boot sector
 * are. Each line is a track: number, sector, type, sector size, file.
 */
export function gdiDataFile(text: string): string | null {
  return bareName(
    /^[ \t]*3[ \t]+\d+[ \t]+\d+[ \t]+\d+[ \t]+(?:"([^"]+)"|(\S+))/m.exec(text),
  );
}

const bareName = (match: RegExpMatchArray | null) => {
  const name = match?.[1] ?? match?.[2];
  return name ? (name.split(/[\\/]/).pop() ?? null) : null;
};
