/**
 * Box art from libretro's thumbnail collection. Its images are named after
 * each game's name in libretro's database (No-Intro and Redump DAT files),
 * so a game's serial is first looked up in its console's DAT.
 */

/** The consoles looked up this way: their DAT and their thumbnail repo. */
export const LIBRETRO = {
  gba: {
    dat: 'no-intro/Nintendo - Game Boy Advance',
    repo: 'Nintendo_-_Game_Boy_Advance',
  },
  n64: {
    dat: 'no-intro/Nintendo - Nintendo 64',
    repo: 'Nintendo_-_Nintendo_64',
  },
  psp: {
    dat: 'redump/Sony - PlayStation Portable',
    repo: 'Sony_-_PlayStation_Portable',
  },
  saturn: { dat: 'redump/Sega - Saturn', repo: 'Sega_-_Saturn' },
  dreamcast: { dat: 'redump/Sega - Dreamcast', repo: 'Sega_-_Dreamcast' },
  xbox: { dat: 'redump/Microsoft - Xbox', repo: 'Microsoft_-_Xbox' },
} as const;

export type LibretroSystem = keyof typeof LIBRETRO;

export const isLibretroSystem = (system: string): system is LibretroSystem =>
  Object.hasOwn(LIBRETRO, system);

export const datUrl = (system: LibretroSystem) =>
  `https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/${encodeURI(LIBRETRO[system].dat)}.dat`;

/**
 * A serial without dashes or spaces: a Dreamcast disc's MK-5100053 is
 * MK-51000-53 in the DAT, and both are MK5100053.
 */
const bare = (serial: string) => serial.replace(/[\s-]/g, '');

/**
 * Each serial in a DAT, bare, and the names of the games that carry it. A
 * game is a `game ( ... )` block: its name, then fields like `serial "BPEE"`.
 */
export function serialIndex(dat: string): Map<string, string[]> {
  const index = new Map<string, string[]>();
  for (const [, block] of dat.matchAll(/^game \(([\s\S]*?)^\)/gm)) {
    const name = /^\s*name "([^"]*)"/m.exec(block)?.[1];
    const serial = /^\s*serial "([^"]*)"/m.exec(block)?.[1];
    if (!name || !serial) continue;
    const names = index.get(bare(serial)) ?? [];
    index.set(bare(serial), [...names, name]);
  }
  return index;
}

/**
 * The bare serials a game may be filed under. Redump lists some of Sega of
 * America's own Saturn and Dreamcast games without the MK- their discs
 * carry.
 */
export const serialForms = (system: LibretroSystem, serial: string) =>
  (system === 'saturn' || system === 'dreamcast') && serial.startsWith('MK-')
    ? [bare(serial), bare(serial.slice(3))]
    : [bare(serial)];

const REGION_ORDER = ['(USA', '(World', '(Europe'];

/** A name's languages, like ` (En,Ja,Fr)`. */
const LANGUAGES =
  / \([A-Z][a-z](?:-[A-Za-z]+)?(?:,[A-Z][a-z](?:-[A-Za-z]+)?)+\)/;

/**
 * Names to try for a serial: USA releases first, then World, then Europe.
 * Some thumbnails leave out the languages, so each is tried without too.
 */
export function namesToTry(names: string[]): string[] {
  const rank = (name: string) => {
    const at = REGION_ORDER.findIndex((region) => name.includes(region));
    return at === -1 ? REGION_ORDER.length : at;
  };
  const best = [...names].sort((a, b) => rank(a) - rank(b)).slice(0, 4);
  return [
    ...new Set(best.flatMap((name) => [name, name.replace(LANGUAGES, '')])),
  ];
}

/**
 * Where a game's box art is. Thumbnails are named after the game with
 * &*\/:`<>?\\|" each replaced by an underscore.
 */
export const thumbnailUrl = (system: LibretroSystem, name: string) =>
  `https://raw.githubusercontent.com/libretro-thumbnails/${LIBRETRO[system].repo}/master/Named_Boxarts/${encodeURIComponent(name.replace(/[&*/:`<>?\\|"]/g, '_'))}.png`;

/**
 * A duplicate thumbnail is kept as a symbolic link, which GitHub serves as
 * the name of the file it points to. That name, or null if it isn't one.
 */
export function linkedThumbnail(body: string): string | null {
  return /^[^/\\\r\n]{1,250}\.png$/.test(body) ? body : null;
}

const code = (text: string) => (/^[A-Z0-9]{4}$/.test(text) ? text : null);

/** A GBA game's code from its ROM header (BPEE), or null for homebrew. */
export const gbaGameCode = (head: Buffer) =>
  code(head.toString('latin1', 0xac, 0xb0));

/**
 * An N64 game's code (NSME) from its ROM header. Dumps come in three byte
 * orders, told apart by the first word: big-endian .z64, .v64 with each
 * pair of bytes swapped, and .n64 with each four reversed.
 */
export function n64GameCode(head: Buffer): string | null {
  if (head.length < 0x40) return null;
  const first = head.readUInt32BE(0);
  const swap =
    first === 0x80371240
      ? 0
      : first === 0x37804012
        ? 2
        : first === 0x40123780
          ? 4
          : -1;
  if (swap < 0) return null;
  const header = Buffer.from(head.subarray(0, 0x40));
  if (swap === 2) header.swap16();
  if (swap === 4) header.swap32();
  return code(header.toString('latin1', 0x3b, 0x3f));
}

/** A PSP DISC_ID (ULUS10041) in the DAT's form (ULUS-10041), or null. */
export function pspSerial(discId: string | null): string | null {
  const match = /^([A-Z]{4})(\d{5})$/.exec(discId ?? '');
  return match ? `${match[1]}-${match[2]}` : null;
}

/**
 * An Xbox title ID's serial in the DAT's form: its maker's two letters,
 * then its number (0x4D530004 is MS-004). Null if it has no maker letters.
 */
export function xboxSerial(titleId: number | null): string | null {
  if (titleId === null) return null;
  const maker = String.fromCharCode(titleId >>> 24, (titleId >>> 16) & 0xff);
  return /^[A-Z]{2}$/.test(maker)
    ? `${maker}-${String(titleId & 0xffff).padStart(3, '0')}`
    : null;
}
