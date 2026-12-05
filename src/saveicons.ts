/** A decoded save icon in BGRA, the pixel order Electron's nativeImage takes. */
export type Icon = { width: number; height: number; bgra: Buffer };

/**
 * Decodes a GameCube/Wii texture. Pixels are stored in tiles, left to right
 * then top to bottom; `color` gives the RGB5A3 value of the i-th stored pixel.
 */
function decode(
  width: number,
  height: number,
  [tileWidth, tileHeight]: [number, number],
  color: (i: number) => number,
): Icon {
  const bgra = Buffer.alloc(width * height * 4);
  let i = 0;
  for (let ty = 0; ty < height; ty += tileHeight) {
    for (let tx = 0; tx < width; tx += tileWidth) {
      for (let y = ty; y < ty + tileHeight; y++) {
        for (let x = tx; x < tx + tileWidth; x++) {
          const value = color(i++);
          const at = (y * width + x) * 4;
          if (value & 0x8000) {
            // Opaque: five bits each of red, green and blue.
            const five = (shift: number) => {
              const c = (value >> shift) & 0x1f;
              return (c << 3) | (c >> 2);
            };
            bgra[at] = five(0);
            bgra[at + 1] = five(5);
            bgra[at + 2] = five(10);
            bgra[at + 3] = 255;
          } else {
            // Translucent: three bits of alpha, four each of red, green, blue.
            const alpha = (value >> 12) & 7;
            bgra[at] = (value & 0xf) * 17;
            bgra[at + 1] = ((value >> 4) & 0xf) * 17;
            bgra[at + 2] = ((value >> 8) & 0xf) * 17;
            bgra[at + 3] = (alpha << 5) | (alpha << 2) | (alpha >> 1);
          }
        }
      }
    }
  }
  return { width, height, bgra };
}

/** Where banner.bin keeps the first 48x48 icon: after its header and banner. */
const WII_ICON = 0xa0 + 192 * 64 * 2;

/** The save icon in a Wii save's banner.bin, or null if it isn't one. */
export function wiiSaveIcon(banner: Buffer): Icon | null {
  if (
    banner.length < WII_ICON + 48 * 48 * 2 ||
    banner.toString('latin1', 0, 4) !== 'WIBN'
  ) {
    return null;
  }
  return decode(48, 48, [4, 4], (i) => banner.readUInt16BE(WII_ICON + i * 2));
}

/** The Dolphin NAND folder name of a Wii title: its first 4 ID characters in hex. */
export function wiiTitleFolder(gameId: string): string {
  return Buffer.from(gameId.slice(0, 4), 'latin1').toString('hex');
}

/** A GameCube memory card is made of 8 KiB blocks. */
export const BLOCK = 0x2000;
/** Each save's directory entry; a .gci file starts with one. */
export const ENTRY = 0x40;

/**
 * The directory entries of the saves on a memory card image, given its first
 * three blocks. The card keeps two copies of the directory; the one with the
 * higher update counter is current.
 */
export function cardEntries(head: Buffer): Buffer[] {
  if (head.length < 3 * BLOCK) return [];
  const a = head.subarray(BLOCK, 2 * BLOCK);
  const b = head.subarray(2 * BLOCK, 3 * BLOCK);
  const directory = b.readUInt16BE(0x1ffa) > a.readUInt16BE(0x1ffa) ? b : a;
  return Array.from({ length: 127 }, (_, i) =>
    directory.subarray(i * ENTRY, (i + 1) * ENTRY),
  ).filter((entry) => entry.readUInt32BE(0) !== 0xffffffff);
}

/** The game ID (game code and maker code) a save belongs to. */
export const saveGameId = (entry: Buffer) => entry.toString('latin1', 0, 6);

/**
 * Where a save's data starts on the card, and how many bytes it has. A card
 * holds at most 2043 save blocks, so a damaged count can't ask for more.
 */
export const saveSpan = (entry: Buffer) => ({
  start: entry.readUInt16BE(0x36) * BLOCK,
  length: Math.min(entry.readUInt16BE(0x38), 2043) * BLOCK,
});

// Bytes per image, by its 2-bit format. Banners: none, CI8 and its palette,
// RGB5A3. Icons: none, CI8 (shared palette), RGB5A3, CI8 and its own palette.
const BANNER_SIZE = [0, 96 * 32 + 0x200, 96 * 32 * 2, 0];
const ICON_SIZE = [0, 32 * 32, 32 * 32 * 2, 32 * 32 + 0x200];
const PALETTE = 0x200;

/**
 * The first frame of a GameCube save's 32x32 icon, from its directory entry
 * and its data, or null if it has none. Icon frames follow the banner; a
 * shared palette follows the last frame.
 */
export function gcSaveIcon(entry: Buffer, data: Buffer): Icon | null {
  const formats = entry.readUInt16BE(0x30);
  const format = formats & 3;
  if (format === 0) return null;
  const start = entry.readUInt32BE(0x2c) + BANNER_SIZE[entry[7] & 3];
  let end = start;
  for (let frame = 0; frame < 8; frame++) {
    end += ICON_SIZE[(formats >> (2 * frame)) & 3];
  }
  if (format === 2) {
    if (data.length < start + ICON_SIZE[2]) return null;
    return decode(32, 32, [4, 4], (i) => data.readUInt16BE(start + i * 2));
  }
  const palette = format === 3 ? start + 32 * 32 : end;
  if (data.length < palette + PALETTE) return null;
  return decode(32, 32, [8, 4], (i) =>
    data.readUInt16BE(palette + data[start + i] * 2),
  );
}
