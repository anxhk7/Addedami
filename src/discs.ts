import type { SystemId } from './emulators.ts';

/** Reads `length` bytes at `offset`; fewer at the end of the file. */
export type Read = (offset: number, length: number) => Promise<Buffer>;

/** The 12 bytes that start every raw (2352-byte) CD sector. */
const SYNC = Buffer.from('00ffffffffffffffffffff00', 'hex');
const SECTOR = 2048;
/** Where the Xbox file system can start: a bare image, then the game area of
 * a full Xbox, Xbox 360 (XGD2) and Xbox 360 (XGD3) disc. */
const XBOX_BASES = [0, 0x18300000, 0xfd90000, 0x2080000];

/**
 * The console a disc image is for, from the marks each console's discs
 * carry, or null if it has none Addedami knows (or is compressed, like CHD).
 */
export async function discSystem(read: Read): Promise<SystemId | null> {
  const head = await read(0, 0x28);
  if (head.length < 0x28) return null;
  // GameCube and Wii discs carry a magic word in their header.
  if (head.readUInt32BE(0x18) === 0x5d1c9ea3) return 'wii';
  if (head.readUInt32BE(0x1c) === 0xc2339f3d) return 'gamecube';
  // A PSP package; PlayStation games converted for the PSP hold a PS1 image.
  if (head.toString('latin1', 0, 4) === '\0PBP') {
    const data = await read(head.readUInt32LE(0x24), 8);
    return data.toString('latin1').startsWith('PSISOIMG') ||
      data.toString('latin1').startsWith('PSTITLEI')
      ? 'ps1'
      : 'psp';
  }

  const sector = await sectorsOf(read);
  const boot = (await sector(0, 16)).toString('latin1');
  if (boot.startsWith('SEGA SEGASATURN')) return 'saturn';
  if (boot.startsWith('SEGA SEGAKATANA')) return 'dreamcast';

  const volume = await sector(16);
  if (volume.toString('latin1', 1, 6) === 'CD001') {
    const system = volume.toString('latin1', 8, 40).trim();
    if (system === 'PSP GAME') return 'psp';
    if (system === 'PLAYSTATION') {
      const config = await readRootFile(sector, volume, 'SYSTEM.CNF');
      // PS2 discs boot with BOOT2; PS1 discs with BOOT, or PSX.EXE if none.
      return config && /^\s*BOOT2\s*=/m.test(config) ? 'ps2' : 'ps1';
    }
  }

  const program = await xboxProgram(read);
  if (!program) return null;
  return program.name === 'default.xex' ? 'xbox360' : 'xbox';
}

/**
 * The program an Xbox or Xbox 360 disc starts, from the top folder of its
 * file system: where it is and how big, or null if it isn't such a disc.
 */
async function xboxProgram(read: Read) {
  for (const base of XBOX_BASES) {
    const descriptor = await read(base + 32 * SECTOR, 28);
    if (descriptor.toString('latin1', 0, 20) !== 'MICROSOFT*XBOX*MEDIA') {
      continue;
    }
    const root = await read(
      base + descriptor.readUInt32LE(20) * SECTOR,
      Math.min(descriptor.readUInt32LE(24), 0x10000),
    );
    // A folder is a tree of entries: the left and right entries' offsets in
    // 4-byte words, the file's sector and size, its attributes, its name.
    const seen = new Set<number>();
    const todo = [0];
    for (let at = todo.pop(); at !== undefined; at = todo.pop()) {
      if (seen.has(at) || at + 14 > root.length) continue;
      seen.add(at);
      const name = root
        .toString('latin1', at + 14, at + 14 + root[at + 13])
        .toLowerCase();
      if (name === 'default.xbe' || name === 'default.xex') {
        return {
          name,
          start: base + root.readUInt32LE(at + 4) * SECTOR,
          size: root.readUInt32LE(at + 8),
        };
      }
      for (const next of [root.readUInt16LE(at), root.readUInt16LE(at + 2)]) {
        if (next && next !== 0xffff) todo.push(next * 4);
      }
    }
    return null;
  }
  return null;
}

/**
 * An Xbox or Xbox 360 game's title ID (0x4D530004), from the program its
 * disc starts, or null. An Xbox program (XBE) keeps it in its certificate;
 * an Xbox 360 one (XEX2) in its execution info header.
 */
export async function xboxTitleId(read: Read): Promise<number | null> {
  const program = await xboxProgram(read);
  if (!program) return null;
  const head = await read(program.start, 0x11c);
  const at = async (offset: number, bigEndian: boolean) => {
    if (offset < 0 || offset + 4 > program.size) return null;
    const id = await read(program.start + offset, 4);
    if (id.length < 4) return null;
    return bigEndian ? id.readUInt32BE() : id.readUInt32LE();
  };
  const magic = head.toString('latin1', 0, 4);
  if (magic === 'XBEH' && head.length === 0x11c) {
    // The certificate's address is where it lands in memory, from the base.
    const certificate = head.readUInt32LE(0x118) - head.readUInt32LE(0x104);
    return at(certificate + 8, false);
  }
  if (magic === 'XEX2' && head.length >= 0x18) {
    const count = Math.min(head.readUInt32BE(0x14), 64);
    const headers = await read(program.start + 0x18, count * 8);
    for (let i = 0; i + 8 <= headers.length; i += 8) {
      if (headers.readUInt32BE(i) === 0x40006) {
        return at(headers.readUInt32BE(i + 4) + 0x0c, true);
      }
    }
  }
  return null;
}

type Sector = (n: number, length?: number) => Promise<Buffer>;

/** Reads a disc image's logical sectors, whether it's plain or raw. */
async function sectorsOf(read: Read): Promise<Sector> {
  const head = await read(0, 16);
  // A raw image keeps each sector's header: 16 bytes, 24 in mode 2.
  const raw = head.length === 16 && head.subarray(0, 12).equals(SYNC);
  const skip = raw ? (head[15] === 2 ? 24 : 16) : 0;
  return (n, length = SECTOR) =>
    read(raw ? n * 2352 + skip : n * SECTOR, length);
}

/**
 * A PlayStation or PlayStation 2 game's serial (SLUS-00594), from the
 * program its disc's SYSTEM.CNF boots, or null.
 */
export async function playStationSerial(read: Read): Promise<string | null> {
  const sector = await sectorsOf(read);
  const volume = await sector(16);
  if (volume.toString('latin1', 1, 6) !== 'CD001') return null;
  const config = await readRootFile(sector, volume, 'SYSTEM.CNF');
  return config && bootSerial(config);
}

/**
 * A Saturn or Dreamcast game's product number (MK-81088), ten bytes from
 * its disc's boot sector, after the console's and maker's marks; a
 * Dreamcast disc's also carries its device info and regions first.
 */
export async function segaSerial(read: Read): Promise<string | null> {
  const sector = await sectorsOf(read);
  const boot = (await sector(0, 0x50)).toString('latin1');
  const at = boot.startsWith('SEGA SEGASATURN')
    ? 0x20
    : boot.startsWith('SEGA SEGAKATANA')
      ? 0x40
      : -1;
  if (at < 0) return null;
  const serial = boot.slice(at, at + 10).trim();
  return /^[A-Z0-9][A-Z0-9 -]{2,9}$/.test(serial) ? serial : null;
}

/** The serial in a SYSTEM.CNF boot line: cdrom0:\SLUS_203.12;1 is SLUS-20312. */
export function bootSerial(config: string): string | null {
  const match =
    /^\s*BOOT2?\s*=\s*cdrom0?:\\?(?:[^;\r\n]*[\\/])?([A-Z]{4})[_-](\d{3})\.?(\d{2})/im.exec(
      config,
    );
  return match ? `${match[1].toUpperCase()}-${match[2]}${match[3]}` : null;
}
/** Where a file or folder's data starts, in sectors, and its size. */
type Extent = { start: number; size: number };

/** The top folder of an ISO 9660 disc, from its volume descriptor. */
const rootFolder = (volume: Buffer): Extent | null =>
  volume.length < 190
    ? null
    : { start: volume.readUInt32LE(156 + 2), size: volume.readUInt32LE(166) };

/** A file or folder in an ISO 9660 folder, by name, or null. */
async function findInFolder(
  sector: Sector,
  folder: Extent,
  wanted: string,
): Promise<Extent | null> {
  const sectors = Math.min(Math.ceil(folder.size / SECTOR), 8);
  // Folders are read a sector at a time; in a raw image each has a header.
  for (let n = 0; n < sectors; n++) {
    const records = await sector(folder.start + n);
    for (let at = 0; at < records.length && records[at] > 0;) {
      const name = records.toString(
        'latin1',
        at + 33,
        at + 33 + records[at + 32],
      );
      if (name.toUpperCase().split(';')[0] === wanted) {
        return {
          start: records.readUInt32LE(at + 2),
          size: records.readUInt32LE(at + 10),
        };
      }
      at += records[at];
    }
  }
  return null;
}

/** A file's text from an ISO 9660 disc's top folder, or null. */
async function readRootFile(
  sector: Sector,
  volume: Buffer,
  wanted: string,
): Promise<string | null> {
  const root = rootFolder(volume);
  const file = root && (await findInFolder(sector, root, wanted));
  return file
    ? (await sector(file.start, Math.min(file.size, SECTOR))).toString('latin1')
    : null;
}

/**
 * A file from a plain ISO 9660 image (2048-byte sectors, like a PSP UMD),
 * by its path of upper-case names from the top folder. Null if it isn't
 * there or is over `limit` bytes.
 */
export async function isoFile(
  read: Read,
  names: string[],
  limit: number,
): Promise<Buffer | null> {
  const sector: Sector = (n, length = SECTOR) => read(n * SECTOR, length);
  const volume = await sector(16);
  if (volume.toString('latin1', 1, 6) !== 'CD001') return null;
  let found = rootFolder(volume);
  for (const name of names) {
    if (!found) return null;
    found = await findInFolder(sector, found, name);
  }
  if (!found || found.size > limit) return null;
  return read(found.start * SECTOR, found.size);
}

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
