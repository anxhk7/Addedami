import type { Read } from './discs.ts';
import type { Icon } from './saveicons.ts';

/** Larger than any icon or PARAM.SFO a game carries: past it, an offset is bad. */
export const MAX_ICON_BYTES = 1024 * 1024;

const scale = (five: number) => (five << 3) | (five >> 2);

/**
 * A DS game's 32x32 icon from the banner its header points to: 4-bit pixels
 * in 8x8 tiles, four tiles across, over a 16-color BGR555 palette whose
 * first color is see-through. Null for a ROM without one, or a blank one.
 */
export async function dsIcon(read: Read): Promise<Icon | null> {
  const head = await read(0x68, 4);
  if (head.length < 4) return null;
  const at = head.readUInt32LE(0);
  if (!at) return null;
  const banner = await read(at, 0x240);
  if (banner.length < 0x240) return null;
  const bgra = Buffer.alloc(32 * 32 * 4);
  let drawn = false;
  for (let i = 0; i < 32 * 32; i++) {
    const byte = banner[0x20 + (i >> 1)];
    const index = i & 1 ? byte >> 4 : byte & 15;
    if (!index) continue;
    drawn = true;
    const tile = i >> 6;
    const x = (tile % 4) * 8 + (i % 8);
    const y = (tile >> 2) * 8 + ((i >> 3) % 8);
    const color = banner.readUInt16LE(0x220 + index * 2);
    const to = (y * 32 + x) * 4;
    bgra[to] = scale((color >> 10) & 31);
    bgra[to + 1] = scale((color >> 5) & 31);
    bgra[to + 2] = scale(color & 31);
    bgra[to + 3] = 255;
  }
  return drawn ? { width: 32, height: 32, bgra } : null;
}

/**
 * A 3DS game's 48x48 icon from its SMDH: the "icon" file in the ExeFS of
 * its first partition (NCCH), which sits at the start of a .cxi or where a
 * .3ds or .cci says; a .3dsx gives its SMDH's offset in its own header.
 * Pixels are RGB565 in 8x8 tiles, six across, each tile in Z-order. Null
 * for an encrypted dump, whose ExeFS can't be read.
 */
export async function n3dsIcon(read: Read): Promise<Icon | null> {
  const head = await read(0, 0x200);
  let at: number | null = null;
  if (head.toString('latin1', 0, 4) === '3DSX') {
    // Only a header longer than the basic 0x20 bytes has the SMDH's offset.
    if (head.length >= 0x24 && head.readUInt16LE(4) > 0x20) {
      at = head.readUInt32LE(0x20);
    }
  } else {
    let ncch = 0;
    if (
      head.toString('latin1', 0x100, 0x104) === 'NCSD' &&
      head.length >= 0x124
    ) {
      ncch = head.readUInt32LE(0x120) * 0x200;
    }
    const header = await read(ncch, 0x200);
    if (header.toString('latin1', 0x100, 0x104) !== 'NCCH') return null;
    const exefs = ncch + header.readUInt32LE(0x1a0) * 0x200;
    // Ten file entries: an 8-byte name, then the offset past this header.
    const files = await read(exefs, 0xa0);
    for (let i = 0; i + 16 <= files.length; i += 16) {
      if (files.toString('latin1', i, i + 8) === 'icon\0\0\0\0') {
        at = exefs + 0x200 + files.readUInt32LE(i + 8);
      }
    }
  }
  if (at === null) return null;
  const smdh = await read(at, 0x36c0);
  if (smdh.length < 0x36c0 || smdh.toString('latin1', 0, 4) !== 'SMDH') {
    return null;
  }
  const bgra = Buffer.alloc(48 * 48 * 4);
  for (let i = 0; i < 48 * 48; i++) {
    const tile = i >> 6;
    const z = i & 63;
    const x = (tile % 6) * 8 + ((z & 1) | ((z >> 1) & 2) | ((z >> 2) & 4));
    const y =
      Math.floor(tile / 6) * 8 +
      (((z >> 1) & 1) | ((z >> 2) & 2) | ((z >> 3) & 4));
    const color = smdh.readUInt16LE(0x24c0 + i * 2);
    const green = (color >> 5) & 63;
    const to = (y * 48 + x) * 4;
    bgra[to] = scale(color & 31);
    bgra[to + 1] = (green << 2) | (green >> 4);
    bgra[to + 2] = scale(color >> 11);
    bgra[to + 3] = 255;
  }
  return { width: 48, height: 48, bgra };
}

/**
 * A PlayStation game's save icon from a memory card (.mcd), for the save
 * whose name carries the game's serial (BASLUS-00594...). The card's first
 * block lists its saves, 128 bytes each; a save's own first block holds its
 * title, a 16-color BGR555 palette whose 0 is see-through, and a 16x16
 * icon of 4-bit pixels. Drawn four times as large in square pixels, so it
 * stays sharp when shown larger. Null if the card has no such save.
 */
export async function ps1CardIcon(
  read: Read,
  serial: string,
): Promise<Icon | null> {
  const bare = (text: string) => text.replace(/[^A-Z0-9]/g, '');
  const directory = await read(0, 0x800);
  if (directory.length < 0x800 || directory.toString('latin1', 0, 2) !== 'MC') {
    return null;
  }
  for (let block = 1; block < 16; block++) {
    // 0x51 marks the first block of a save; its name follows at 0x0A.
    if (directory[block * 128] !== 0x51) continue;
    const name = directory.toString(
      'latin1',
      block * 128 + 0x0a,
      block * 128 + 0x1e,
    );
    if (bare(name.slice(2, 12)) !== bare(serial)) continue;
    const save = await read(block * 0x2000, 0x100);
    if (save.length < 0x100 || save.toString('latin1', 0, 2) !== 'SC') continue;
    const size = 64;
    const bgra = Buffer.alloc(size * size * 4);
    let drawn = false;
    for (let i = 0; i < 256; i++) {
      const byte = save[0x80 + (i >> 1)];
      const color = save.readUInt16LE(
        0x60 + (i & 1 ? byte >> 4 : byte & 15) * 2,
      );
      if (!color) continue;
      drawn = true;
      for (let dy = 0; dy < 4; dy++) {
        for (let dx = 0; dx < 4; dx++) {
          const to = (((i >> 4) * 4 + dy) * size + (i % 16) * 4 + dx) * 4;
          bgra[to] = scale((color >> 10) & 31);
          bgra[to + 1] = scale((color >> 5) & 31);
          bgra[to + 2] = scale(color & 31);
          bgra[to + 3] = 255;
        }
      }
    }
    if (drawn) return { width: size, height: size, bgra };
  }
  return null;
}

/**
 * A part of a PSP package (EBOOT.PBP), PSP games and PlayStation games
 * converted for the PSP alike: 0 is PARAM.SFO, 1 is ICON0.PNG. Its header
 * lists where each part starts; a part runs to the start of the next.
 */
async function pbpPart(read: Read, part: number): Promise<Buffer | null> {
  const head = await read(0, 0x28);
  if (head.length < 0x28 || head.toString('latin1', 0, 4) !== '\0PBP') {
    return null;
  }
  const start = head.readUInt32LE(0x08 + part * 4);
  const length = head.readUInt32LE(0x0c + part * 4) - start;
  if (length <= 0 || length > MAX_ICON_BYTES) return null;
  return read(start, length);
}

export const pbpParams = (read: Read) => pbpPart(read, 0);
export const pbpIcon = (read: Read) => pbpPart(read, 1);

/**
 * An uncompressed true-color TGA, such as a Wii U game's meta/iconTex.tga.
 * Rows run bottom to top unless the header says otherwise; alpha counts only
 * if the header gives it bits.
 */
export function tgaImage(tga: Buffer): Icon | null {
  if (tga.length < 18 || tga[1] !== 0 || tga[2] !== 2) return null;
  const width = tga.readUInt16LE(12);
  const height = tga.readUInt16LE(14);
  const depth = tga[16] / 8;
  if (depth !== 3 && depth !== 4) return null;
  if (!width || !height || width > 512 || height > 512) return null;
  const start = 18 + tga[0];
  if (tga.length < start + width * height * depth) return null;
  const topDown = (tga[17] & 0x20) !== 0;
  const alpha = depth === 4 && (tga[17] & 0x0f) > 0;
  const bgra = Buffer.alloc(width * height * 4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const row = topDown ? y : height - 1 - y;
      const from = start + (row * width + x) * depth;
      const to = (y * width + x) * 4;
      tga.copy(bgra, to, from, from + 3);
      bgra[to + 3] = alpha ? tga[from + 3] : 255;
    }
  }
  return { width, height, bgra };
}
