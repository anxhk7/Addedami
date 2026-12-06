import fs from 'node:fs/promises';
import { inflateSync } from 'node:zlib';
import type { Read } from './discs.ts';

/** Bytes read from the start of a game file; enough for every format below. */
export const HEAD_SIZE = 0x10000;

const text = (head: Buffer, at: number, length: number) =>
  head.subarray(at, at + length).toString('latin1');

/**
 * The GameTDB ID of a GameCube or Wii game, from the first bytes of its
 * file: six characters for discs (GALE01), four for WiiWare and Virtual
 * Console (NAAE). A GCZ's head comes unpacked from readHead.
 */
export function gameIdFromHead(head: Buffer): string | null {
  let id: string;
  const magic = text(head, 0, 4);
  if (magic === 'WBFS') {
    id = text(head, 0x200, 6);
  } else if (magic === 'CISO') {
    id = text(head, 0x8000, 6);
  } else if (magic === 'WIA\x01' || magic === 'RVZ\x01') {
    id = text(head, 0x58, 6);
  } else if (head.length >= 0x20 && head.readUInt32BE(0) === 0x20) {
    // WAD: header, certificates, ticket, then the TMD, each 64-byte aligned.
    const align = (size: number) => Math.ceil(size / 0x40) * 0x40;
    const tmd =
      0x40 + align(head.readUInt32BE(0x08)) + align(head.readUInt32BE(0x10));
    id = text(head, tmd + 0x190, 4);
  } else if (
    head.length >= 0x20 &&
    (head.readUInt32BE(0x1c) === 0xc2339f3d ||
      head.readUInt32BE(0x18) === 0x5d1c9ea3)
  ) {
    // A plain GameCube or Wii disc image, recognized by its magic word.
    id = text(head, 0, 6);
  } else {
    return null;
  }
  return /^[A-Z0-9]{4}([A-Z0-9]{2})?$/.test(id) ? id : null;
}

/**
 * Whether a Dolphin game is for the GameCube or the Wii. Discs carry a magic
 * word in their header, which compressed formats keep a copy of; WBFS and
 * WAD only hold Wii games. Null when it can't be told.
 */
export function dolphinConsole(head: Buffer): 'gamecube' | 'wii' | null {
  const magic = text(head, 0, 4);
  if (magic === 'WBFS') return 'wii';
  if (head.length >= 0x20 && head.readUInt32BE(0) === 0x20) return 'wii';
  const disc =
    magic === 'CISO'
      ? 0x8000
      : magic === 'WIA\x01' || magic === 'RVZ\x01'
        ? 0x58
        : 0;
  if (head.length < disc + 0x20) return null;
  if (head.readUInt32BE(disc + 0x18) === 0x5d1c9ea3) return 'wii';
  if (head.readUInt32BE(disc + 0x1c) === 0xc2339f3d) return 'gamecube';
  return null;
}

/**
 * The first block of a GCZ (Dolphin's compressed disc image), unpacked: it
 * starts with the disc's own header. Null if the file isn't one. A 32-byte
 * header comes first, then each block's offset (its top bit set if it's
 * stored as is), a checksum per block, and the zlib-compressed blocks.
 */
export async function gczHead(read: Read): Promise<Buffer | null> {
  const header = await read(0, 0x30);
  if (header.length < 0x30 || header.readUInt32LE(0) !== 0xb10bc001) {
    return null;
  }
  const blockSize = header.readUInt32LE(0x18);
  const blocks = header.readUInt32LE(0x1c);
  if (!blocks || blockSize < 0x440 || blockSize > 0x1000000) return null;
  const stored = 1n << 63n;
  const first = header.readBigUInt64LE(0x20);
  const start = first & ~stored;
  // The next block's offset, or for a lone block the compressed size.
  const end =
    blocks > 1
      ? header.readBigUInt64LE(0x28) & ~stored
      : header.readBigUInt64LE(0x08);
  const size = Number(end - start);
  if (size <= 0 || size > blockSize + 64) return null;
  const data = await read(0x20 + blocks * 12 + Number(start), size);
  if (first & stored) return data;
  try {
    return inflateSync(data, { maxOutputLength: blockSize });
  } catch {
    return null;
  }
}

/**
 * The first HEAD_SIZE bytes of a file, or of a GCZ's disc; null if it
 * can't be read.
 */
export async function readHead(file: string): Promise<Buffer | null> {
  const handle = await fs.open(file, 'r').catch(() => null);
  if (!handle) return null;
  try {
    const read: Read = async (offset, length) => {
      const bytes = Buffer.alloc(length);
      const { bytesRead } = await handle.read(bytes, 0, length, offset);
      return bytes.subarray(0, bytesRead);
    };
    return (await gczHead(read)) ?? (await read(0, HEAD_SIZE));
  } finally {
    await handle.close();
  }
}

export async function readGameId(file: string): Promise<string | null> {
  const head = await readHead(file);
  return head && gameIdFromHead(head);
}

/** GameTDB's art regions, by the region letter in a game's ID. */
const REGIONS: Record<string, string> = {
  E: 'US',
  N: 'US',
  J: 'JA',
  K: 'KO',
  W: 'ZH',
  D: 'DE',
  F: 'FR',
  S: 'ES',
  I: 'IT',
  H: 'NL',
  U: 'AU',
};

/**
 * Where a game's cover is filed: GameTDB's platforms (GameCube games are
 * under Wii), and PS1 and PS2 covers kept by serial.
 */
const COVER_PLATFORMS = [
  'wii',
  'ds',
  '3ds',
  'wiiu',
  'ps3',
  'ps1',
  'ps2',
  'xbox360',
] as const;

export type CoverPlatform = (typeof COVER_PLATFORMS)[number];

export const isCoverPlatform = (platform: string): platform is CoverPlatform =>
  (COVER_PLATFORMS as readonly string[]).includes(platform);

/**
 * Where a game's cover may be, best first. PS1 and PS2 covers come from the
 * xlenore collections PCSX2 and DuckStation download from, by serial.
 * Xbox 360 covers are Microsoft's own marketplace art, by title ID in hex.
 * GameTDB has the rest, in the game's own region first, then US and EN art.
 * Wii art is a PNG: the full high-res case scan (the front is cut out of
 * it), then the small front cover. The other platforms have a high-res
 * front cover as JPEG, then a small one.
 */
export function coverUrls(
  platform: CoverPlatform,
  id: string,
): { url: string; full: boolean }[] {
  if (platform === 'ps1' || platform === 'ps2') {
    const set = platform === 'ps1' ? 'psx' : 'ps2';
    return [
      {
        url: `https://raw.githubusercontent.com/xlenore/${set}-covers/main/covers/default/${id}.jpg`,
        full: false,
      },
    ];
  }
  if (platform === 'xbox360') {
    return [
      {
        url: `https://download-ssl.xbox.com/content/images/66acd000-77fe-1000-9115-d802${id}/1033/boxartlg.jpg`,
        full: false,
      },
    ];
  }
  // PS3 IDs carry the region third (BLUS30001); Nintendo's fourth.
  const letter = platform === 'ps3' ? PS3_REGIONS[id[2]] : REGIONS[id[3]];
  const regions = [...new Set([letter ?? 'EN', 'US', 'EN'])];
  const sizes =
    platform === 'wii'
      ? [
          { folder: 'coverfullHQ', full: true },
          { folder: 'cover', full: false },
        ]
      : [
          { folder: 'coverHQ', full: false },
          { folder: 'cover', full: false },
        ];
  const extension = platform === 'wii' ? 'png' : 'jpg';
  return sizes.flatMap(({ folder, full }) =>
    regions.map((region) => ({
      url: `https://art.gametdb.com/${platform}/${folder}/${region}/${id}.${extension}`,
      full,
    })),
  );
}

const PS3_REGIONS: Record<string, string> = { U: 'US', E: 'EN', J: 'JA' };

/** A DS game's code from its ROM header (AMCE), or null for homebrew. */
export function dsGameCode(head: Buffer): string | null {
  const code = text(head, 0x0c, 4);
  return /^[A-Z0-9]{4}$/.test(code) ? code : null;
}

/**
 * A 3DS game's code (AMKE) from its product code (CTR-P-AMKE), which sits in
 * the header of its first partition: at the start of a .cxi, or where a .3ds
 * or .cci says the partition starts. Null for homebrew and encrypted
 * containers without one.
 */
export function n3dsGameCode(head: Buffer): string | null {
  let ncch = 0;
  if (text(head, 0x100, 4) === 'NCSD' && head.length >= 0x124) {
    ncch = head.readUInt32LE(0x120) * 0x200;
  }
  if (text(head, ncch + 0x100, 4) !== 'NCCH') return null;
  const product = text(head, ncch + 0x150, 16);
  return /^[CK]TR-[A-Z]-([A-Z0-9]{4})/.exec(product)?.[1] ?? null;
}

/**
 * A Wii U game's GameTDB ID (AMKE01) from its meta/meta.xml: the last four
 * characters of the product code, then the last two of the company code.
 */
export function wiiuGameId(xml: string): string | null {
  const field = (name: string) =>
    new RegExp(`<${name}[^>]*>([^<]*)</${name}>`).exec(xml)?.[1].trim();
  const product = /^WUP-[A-Z]-([A-Z0-9]{4})$/.exec(field('product_code') ?? '');
  const company = /([A-Z0-9]{2})$/.exec(field('company_code') ?? '');
  return product && company ? product[1] + company[1] : null;
}

/**
 * A Wii U disc's product code (AMKE) from the start of its image, which
 * reads WUP-P-AMKE. A WUD is the raw disc. A WUX keeps it in sectors: a
 * 32-byte header (WUX0, a second magic word, the sector size, the disc's
 * size), then a u32 per disc sector giving which stored sector holds it,
 * then the stored sectors from the next sector-size boundary.
 */
export async function wiiuProductCode(read: Read): Promise<string | null> {
  let start = 0;
  const head = await read(0, 0x24);
  if (
    head.length >= 0x24 &&
    text(head, 0, 4) === 'WUX0' &&
    head.readUInt32LE(4) === 0x1099d02e
  ) {
    const sectorSize = head.readUInt32LE(8);
    if (sectorSize < 0x100 || sectorSize >= 0x10000000) return null;
    const sectors = Math.ceil(Number(head.readBigUInt64LE(0x10)) / sectorSize);
    const table = Math.ceil((0x20 + sectors * 4) / sectorSize) * sectorSize;
    start = table + head.readUInt32LE(0x20) * sectorSize;
  }
  const code = text(await read(start, 10), 0, 10);
  return /^WUP-[A-Z]-([A-Z0-9]{4})$/.exec(code)?.[1] ?? null;
}

/**
 * A text value from a PlayStation PARAM.SFO, such as TITLE_ID, or null if
 * it isn't there. Its index lists each key's offset into the key table and
 * its value's offset and length in the data table.
 */
export function sfoString(sfo: Buffer, key: string): string | null {
  if (sfo.length < 0x14 || text(sfo, 0, 4) !== '\0PSF') return null;
  const keys = sfo.readUInt32LE(0x08);
  const data = sfo.readUInt32LE(0x0c);
  const count = sfo.readUInt32LE(0x10);
  for (let i = 0; i < count; i++) {
    const at = 0x14 + i * 16;
    if (at + 16 > sfo.length) return null;
    const name = keys + sfo.readUInt16LE(at);
    if (text(sfo, name, key.length + 1) !== `${key}\0`) continue;
    const value = data + sfo.readUInt32LE(at + 12);
    return text(sfo, value, sfo.readUInt32LE(at + 4)).replace(/\0+$/, '');
  }
  return null;
}

/**
 * Looks each game's cover up once per run, however many ask at once. A
 * lookup that fails (GameTDB unreachable) is forgotten, so the next view of
 * the game tries again; one that found no cover is kept.
 */
export function coverLookup(
  load: (gameId: string) => Promise<string | null>,
): (gameId: string) => Promise<string | null> {
  const covers = new Map<string, Promise<string | null>>();
  return (gameId) => {
    let cover = covers.get(gameId);
    if (!cover) {
      cover = load(gameId).catch(() => {
        covers.delete(gameId);
        return null;
      });
      covers.set(gameId, cover);
    }
    return cover;
  };
}
