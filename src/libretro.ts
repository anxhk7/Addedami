/**
 * Box art from libretro's thumbnail collection. Its images are named after
 * each game's name in libretro's database (No-Intro and Redump DAT files),
 * so a game's serial, or its ROM's checksum, is first looked up in its
 * console's DAT.
 */
import { crc32 } from 'node:zlib';

/** The consoles looked up this way: their DAT and their thumbnail repo. */
export const LIBRETRO = {
  nes: {
    dat: 'metadat/no-intro/Nintendo - Nintendo Entertainment System',
    repo: 'Nintendo_-_Nintendo_Entertainment_System',
  },
  snes: {
    dat: 'metadat/no-intro/Nintendo - Super Nintendo Entertainment System',
    repo: 'Nintendo_-_Super_Nintendo_Entertainment_System',
  },
  gb: {
    dat: 'metadat/no-intro/Nintendo - Game Boy',
    repo: 'Nintendo_-_Game_Boy',
  },
  gbc: {
    dat: 'metadat/no-intro/Nintendo - Game Boy Color',
    repo: 'Nintendo_-_Game_Boy_Color',
  },
  genesis: {
    dat: 'metadat/no-intro/Sega - Mega Drive - Genesis',
    repo: 'Sega_-_Mega_Drive_-_Genesis',
  },
  atari2600: { dat: 'metadat/no-intro/Atari - 2600', repo: 'Atari_-_2600' },
  atari5200: { dat: 'metadat/no-intro/Atari - 5200', repo: 'Atari_-_5200' },
  atari7800: { dat: 'metadat/no-intro/Atari - 7800', repo: 'Atari_-_7800' },
  jaguar: { dat: 'metadat/no-intro/Atari - Jaguar', repo: 'Atari_-_Jaguar' },
  gba: {
    dat: 'metadat/no-intro/Nintendo - Game Boy Advance',
    repo: 'Nintendo_-_Game_Boy_Advance',
  },
  n64: {
    dat: 'metadat/no-intro/Nintendo - Nintendo 64',
    repo: 'Nintendo_-_Nintendo_64',
  },
  ps1: { dat: 'metadat/redump/Sony - PlayStation', repo: 'Sony_-_PlayStation' },
  ps2: {
    dat: 'metadat/redump/Sony - PlayStation 2',
    repo: 'Sony_-_PlayStation_2',
  },
  psp: {
    dat: 'metadat/redump/Sony - PlayStation Portable',
    repo: 'Sony_-_PlayStation_Portable',
  },
  saturn: { dat: 'metadat/redump/Sega - Saturn', repo: 'Sega_-_Saturn' },
  dreamcast: {
    dat: 'metadat/redump/Sega - Dreamcast',
    repo: 'Sega_-_Dreamcast',
  },
  xbox: { dat: 'metadat/redump/Microsoft - Xbox', repo: 'Microsoft_-_Xbox' },
  wiiu: { dat: 'dat/Nintendo - Wii U', repo: 'Nintendo_-_Wii_U' },
  // GameTDB and Microsoft's marketplace have these consoles' covers by ID;
  // libretro's are for games named after a file, and for PC ports.
  gamecube: {
    dat: 'metadat/redump/Nintendo - GameCube',
    repo: 'Nintendo_-_GameCube',
  },
  wii: { dat: 'metadat/redump/Nintendo - Wii', repo: 'Nintendo_-_Wii' },
  ps3: {
    dat: 'metadat/redump/Sony - PlayStation 3',
    repo: 'Sony_-_PlayStation_3',
  },
  nds: {
    dat: 'metadat/no-intro/Nintendo - Nintendo DS',
    repo: 'Nintendo_-_Nintendo_DS',
  },
  n3ds: {
    dat: 'metadat/no-intro/Nintendo - Nintendo 3DS',
    repo: 'Nintendo_-_Nintendo_3DS',
  },
  xbox360: {
    dat: 'metadat/redump/Microsoft - Xbox 360',
    repo: 'Microsoft_-_Xbox_360',
  },
} as const;

export type LibretroSystem = keyof typeof LIBRETRO;

export const isLibretroSystem = (system: string): system is LibretroSystem =>
  Object.hasOwn(LIBRETRO, system);

export const datUrl = (system: LibretroSystem) =>
  `https://raw.githubusercontent.com/libretro/libretro-database/master/${encodeURI(LIBRETRO[system].dat)}.dat`;

/**
 * A serial without dashes or spaces: a Dreamcast disc's MK-5100053 is
 * MK-51000-53 in the DAT, and both are MK5100053.
 */
const bare = (serial: string) => serial.replace(/[\s-]/g, '');

/**
 * Consoles whose games are found by their ROM's checksum: their cartridges
 * carry no serial the DATs list.
 */
const CARTRIDGES = [
  'nes',
  'snes',
  'gb',
  'gbc',
  'genesis',
  'atari2600',
  'atari5200',
  'atari7800',
  'jaguar',
] as const;
const BY_CRC = new Set<string>(CARTRIDGES);

export const isCartridge = (
  system: string,
): system is (typeof CARTRIDGES)[number] => BY_CRC.has(system);

/**
 * A game's name as a file might carry it, as an index key: a tilde, then
 * its words in lower case without accents or punctuation, so
 * "Crash Bandicoot (USA)" and crash_bandicoot_usa are both
 * "~crash bandicoot usa". Null if no words are left.
 */
export function nameKey(name: string): string | null {
  const words = name
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
  return words ? `~${words}` : null;
}

export const isNameKey = (key: string) => key.startsWith('~');

/**
 * A DAT's games by key, for its console: bare serial, or ROM checksum. A
 * game is a `game ( ... )` block: its name, then fields like `serial "BPEE"`
 * and a line per ROM with its `crc`. A ROM kept with and without its
 * header (NES, Atari 7800) is listed both ways, so either matches.
 * Each game is also filed by name: its full name, its title before the
 * first bracket, and that title with a trailing article put first
 * ("Legend of Zelda, The - ..." as "The Legend of Zelda - ...").
 */
export function datIndex(
  system: LibretroSystem,
  dat: string,
): Map<string, string[]> {
  const index = new Map<string, string[]>();
  for (const [, block] of dat.matchAll(/^game \(([\s\S]*?)^\)/gm)) {
    const name = /^\s*name "([^"]*)"/m.exec(block)?.[1];
    if (!name) continue;
    const serial = /^\s*serial "([^"]*)"/m.exec(block)?.[1];
    const title = name.split(' (')[0];
    const named = [
      name,
      title,
      title.replace(/^(.+?), (The|A|An)\b/, '$2 $1'),
    ].map(nameKey);
    const keys = BY_CRC.has(system)
      ? [...block.matchAll(/\bcrc ([0-9A-Fa-f]{8})\b/g)].map((match) =>
          match[1].toUpperCase(),
        )
      : serial
        ? // A release's variant follows a slash (SLES-01324/P); its disc
          // boots as SLES-01324.
          [bare(serial), bare(serial.split('/')[0])]
        : [];
    for (const key of new Set([...keys, ...named])) {
      if (!key) continue;
      const names = index.get(key) ?? [];
      // Redump lists some games once per track.
      if (!names.includes(name)) index.set(key, [...names, name]);
    }
  }
  return index;
}

/**
 * A ROM's CRC32 as DATs write it (05FBB855). A SNES dump with a copier's
 * 512-byte header is checked without it: the DAT lists none.
 */
export function romCrc(system: LibretroSystem, rom: Buffer): string {
  const data =
    system === 'snes' && rom.length % 1024 === 512 ? rom.subarray(512) : rom;
  return crc32(data).toString(16).toUpperCase().padStart(8, '0');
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

/**
 * Wii U GameTDB IDs (AMKE01) by the product code a disc carries (AMKE),
 * from libretro's Wii U DAT: the disc doesn't hold the company code.
 */
export function wiiuIds(dat: string): Map<string, string> {
  return new Map(
    [...dat.matchAll(/^\s*serial "([A-Z0-9]{4})([A-Z0-9]{2})"/gm)].map(
      ([, code, company]) => [code, code + company],
    ),
  );
}
