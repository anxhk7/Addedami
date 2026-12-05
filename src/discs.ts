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

  // A raw image keeps each sector's header: 16 bytes, 24 in mode 2.
  const raw = head.subarray(0, 12).equals(SYNC);
  const skip = raw ? (head[15] === 2 ? 24 : 16) : 0;
  const sector = (n: number, length = SECTOR) =>
    read(raw ? n * 2352 + skip : n * SECTOR, length);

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

  for (const base of XBOX_BASES) {
    const descriptor = await read(base + 32 * SECTOR, 28);
    if (descriptor.toString('latin1', 0, 20) !== 'MICROSOFT*XBOX*MEDIA') {
      continue;
    }
    const root = await read(
      base + descriptor.readUInt32LE(20) * SECTOR,
      Math.min(descriptor.readUInt32LE(24), 0x10000),
    );
    const names = root.toString('latin1').toLowerCase();
    if (names.includes('default.xex')) return 'xbox360';
    if (names.includes('default.xbe')) return 'xbox';
    return null;
  }
  return null;
}

/** A file's text from an ISO 9660 disc's top folder, or null. */
async function readRootFile(
  sector: (n: number, length?: number) => Promise<Buffer>,
  volume: Buffer,
  wanted: string,
): Promise<string | null> {
  if (volume.length < 190) return null;
  const start = volume.readUInt32LE(156 + 2);
  const sectors = Math.min(
    Math.ceil(volume.readUInt32LE(156 + 10) / SECTOR),
    8,
  );
  // Folders are read a sector at a time; in a raw image each has a header.
  for (let n = 0; n < sectors; n++) {
    const folder = await sector(start + n);
    for (let at = 0; at < folder.length && folder[at] > 0; at += folder[at]) {
      const name = folder.toString(
        'latin1',
        at + 33,
        at + 33 + folder[at + 32],
      );
      if (name.toUpperCase().split(';')[0] === wanted) {
        const length = Math.min(folder.readUInt32LE(at + 10), SECTOR);
        return (await sector(folder.readUInt32LE(at + 2), length)).toString(
          'latin1',
        );
      }
    }
  }
  return null;
}

/**
 * The data file a .cue sheet's first track is in, as a bare file name: the
 * sheet's tracks sit beside it, so a path in it is never followed elsewhere.
 */
export function cueDataFile(text: string): string | null {
  const match = /^\s*FILE\s+(?:"([^"]+)"|(\S+))/im.exec(text);
  const name = match?.[1] ?? match?.[2];
  return name ? (name.split(/[\\/]/).pop() ?? null) : null;
}
