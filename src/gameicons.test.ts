import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Read } from './discs.ts';
import {
  dsIcon,
  n3dsIcon,
  pbpIcon,
  pbpParams,
  ps1CardIcon,
  tgaImage,
} from './gameicons.ts';

const reader =
  (bytes: Buffer): Read =>
  async (offset, length) =>
    bytes.subarray(offset, offset + length);

/** BGRA of one pixel. */
const pixel = (bgra: Buffer, width: number, x: number, y: number) => [
  ...bgra.subarray((y * width + x) * 4, (y * width + x) * 4 + 4),
];

test('decodes a DS banner icon from its tiles and palette', async () => {
  const rom = Buffer.alloc(0x200 + 0x240);
  rom.writeUInt32LE(0x200, 0x68);
  // Palette: 1 is red, 2 is blue (BGR555).
  rom.writeUInt16LE(0x001f, 0x200 + 0x220 + 2);
  rom.writeUInt16LE(0x7c00, 0x200 + 0x220 + 4);
  // Pixel 0 of tile 0 is red; pixel 1 of tile 5 (row 1, column 1) is blue.
  rom[0x200 + 0x20] = 0x01;
  rom[0x200 + 0x20 + 5 * 32] = 0x20;
  const icon = await dsIcon(reader(rom));
  assert.ok(icon);
  assert.deepEqual(pixel(icon.bgra, 32, 0, 0), [0, 0, 255, 255]);
  assert.deepEqual(pixel(icon.bgra, 32, 9, 8), [255, 0, 0, 255]);
  assert.deepEqual(
    pixel(icon.bgra, 32, 8, 8),
    [0, 0, 0, 0],
    'color 0 is clear',
  );
});

test('a DS ROM without a banner, or a blank one, has no icon', async () => {
  assert.equal(await dsIcon(reader(Buffer.alloc(0x200))), null);
  const blank = Buffer.alloc(0x200 + 0x240);
  blank.writeUInt32LE(0x200, 0x68);
  assert.equal(await dsIcon(reader(blank)), null);
  assert.equal(await dsIcon(reader(Buffer.alloc(0))), null);
});

test('reads ICON0.PNG out of a PSP package', async () => {
  const pbp = Buffer.alloc(0x40);
  pbp.write('\0PBP', 0, 'latin1');
  pbp.writeUInt32LE(0x28, 0x0c);
  pbp.writeUInt32LE(0x2d, 0x10);
  pbp.write('icon!', 0x28, 'latin1');
  assert.equal((await pbpIcon(reader(pbp)))?.toString('latin1'), 'icon!');
  pbp.writeUInt32LE(0x28, 0x08);
  assert.equal(await pbpParams(reader(pbp)), null, 'empty PARAM.SFO');
  pbp.writeUInt32LE(0x24, 0x08);
  pbp.write('sfo!', 0x24, 'latin1');
  assert.equal((await pbpParams(reader(pbp)))?.toString('latin1'), 'sfo!');
  pbp.writeUInt32LE(0x28, 0x10);
  assert.equal(await pbpIcon(reader(pbp)), null, 'no icon');
  assert.equal(await pbpIcon(reader(Buffer.alloc(0x40))), null, 'not a PBP');
});

test('decodes uncompressed TGA, bottom-up or top-down', () => {
  const tga = (descriptor: number, depth: number, pixels: number[][]) => {
    const head = Buffer.alloc(18);
    head[2] = 2;
    head.writeUInt16LE(1, 12);
    head.writeUInt16LE(2, 14);
    head[16] = depth * 8;
    head[17] = descriptor;
    return Buffer.concat([head, Buffer.from(pixels.flat())]);
  };
  // 1x2, stored bottom row first: the top pixel is the second one stored.
  const bottomUp = tgaImage(
    tga(0, 3, [
      [1, 2, 3],
      [4, 5, 6],
    ]),
  );
  assert.deepEqual(pixel(bottomUp!.bgra, 1, 0, 0), [4, 5, 6, 255]);
  const topDown = tgaImage(
    tga(0x28, 4, [
      [1, 2, 3, 9],
      [4, 5, 6, 0],
    ]),
  );
  assert.deepEqual(pixel(topDown!.bgra, 1, 0, 0), [1, 2, 3, 9]);
  assert.deepEqual(pixel(topDown!.bgra, 1, 0, 1), [4, 5, 6, 0]);
  // Alpha with no bits given in the header is ignored.
  const opaque = tgaImage(
    tga(0x20, 4, [
      [1, 2, 3, 0],
      [4, 5, 6, 0],
    ]),
  );
  assert.deepEqual(pixel(opaque!.bgra, 1, 0, 0), [1, 2, 3, 255]);
  assert.equal(
    tgaImage(
      tga(0, 2, [
        [1, 2],
        [3, 4],
      ]),
    ),
    null,
    '16-bit',
  );
  assert.equal(tgaImage(Buffer.alloc(10)), null);
});

test('finds a PS1 save icon on a memory card by serial', async () => {
  const card = Buffer.alloc(128 * 1024);
  card.write('MC', 0, 'latin1');
  // Two saves: another game's in block 1, Metal Gear Solid's in block 2.
  for (const [block, name] of [
    [1, 'BASCUS-94426CTR'],
    [2, 'BASLUS-00594MGS'],
  ] as const) {
    card[block * 128] = 0x51;
    card.write(name, block * 128 + 0x0a, 'latin1');
    card.write('SC', block * 0x2000, 'latin1');
    card[block * 0x2000 + 2] = 0x11;
  }
  // Color 1 is red; the first pixel uses it, the second is see-through.
  card.writeUInt16LE(0x801f, 2 * 0x2000 + 0x62);
  card[2 * 0x2000 + 0x80] = 0x01;
  const icon = await ps1CardIcon(reader(card), 'SLUS-00594');
  assert.equal(icon?.width, 64);
  assert.deepEqual(pixel(icon.bgra, 64, 0, 0), [0, 0, 255, 255]);
  assert.deepEqual(pixel(icon.bgra, 64, 3, 3), [0, 0, 255, 255]);
  assert.deepEqual(pixel(icon.bgra, 64, 4, 0), [0, 0, 0, 0]);
  // The other save is blank, and there's no save for a third game.
  assert.equal(await ps1CardIcon(reader(card), 'SCUS-94426'), null);
  assert.equal(await ps1CardIcon(reader(card), 'SLUS-01041'), null);
  assert.equal(
    await ps1CardIcon(reader(Buffer.alloc(0x800)), 'SLUS-00594'),
    null,
  );
});

/** An SMDH whose large icon has pixel i (in file order) colored i in RGB565. */
function smdh() {
  const bytes = Buffer.alloc(0x36c0);
  bytes.write('SMDH', 0, 'latin1');
  for (let i = 0; i < 48 * 48; i++) bytes.writeUInt16LE(i, 0x24c0 + i * 2);
  return bytes;
}

/** Pixel i back from its color, undoing the 5- and 6-bit widening. */
const index = (bgra: Buffer, x: number, y: number) => {
  const [blue, green, red] = pixel(bgra, 48, x, y);
  return ((red >> 3) << 11) | ((green >> 2) << 5) | (blue >> 3);
};

test('decodes a 3DS icon from its tiled pixels, in each file kind', async () => {
  // A .cxi: NCCH header, ExeFS at media unit 1 with "icon" 0x400 in.
  const cxi = Buffer.alloc(0x200 + 0x200 + 0x400 + 0x36c0);
  cxi.write('NCCH', 0x100, 'latin1');
  cxi.writeUInt32LE(1, 0x1a0);
  cxi.write('banner', 0x200, 'latin1');
  cxi.write('icon', 0x210, 'latin1');
  cxi.writeUInt32LE(0x400, 0x218);
  smdh().copy(cxi, 0x800);
  // A .3ds: NCSD header, its first partition at media unit 2.
  const cci = Buffer.alloc(0x400);
  cci.write('NCSD', 0x100, 'latin1');
  cci.writeUInt32LE(2, 0x120);
  const n3ds = Buffer.concat([cci, cxi]);
  // A .3dsx with an extended header pointing at its SMDH.
  const homebrew = Buffer.alloc(0x100 + 0x36c0);
  homebrew.write('3DSX', 0, 'latin1');
  homebrew.writeUInt16LE(0x2c, 4);
  homebrew.writeUInt32LE(0x100, 0x20);
  smdh().copy(homebrew, 0x100);
  for (const file of [cxi, n3ds, homebrew]) {
    const icon = await n3dsIcon(reader(file));
    assert.ok(icon);
    assert.equal(icon.width, 48);
    // Z-order within a tile, then tiles six across.
    assert.equal(index(icon.bgra, 0, 0), 0);
    assert.equal(index(icon.bgra, 1, 0), 1);
    assert.equal(index(icon.bgra, 0, 1), 2);
    assert.equal(index(icon.bgra, 2, 0), 4);
    assert.equal(index(icon.bgra, 7, 7), 63);
    assert.equal(index(icon.bgra, 8, 0), 64);
    assert.equal(index(icon.bgra, 0, 8), 6 * 64);
    assert.equal(index(icon.bgra, 47, 47), 48 * 48 - 1);
  }
});

test('an encrypted 3DS dump or plain 3DSX has no icon', async () => {
  const encrypted = Buffer.alloc(0x1000, 0xa5);
  encrypted.write('NCCH', 0x100, 'latin1');
  encrypted.writeUInt32LE(1, 0x1a0);
  assert.equal(await n3dsIcon(reader(encrypted)), null);
  const plain = Buffer.alloc(0x100);
  plain.write('3DSX', 0, 'latin1');
  plain.writeUInt16LE(0x20, 4);
  assert.equal(await n3dsIcon(reader(plain)), null);
  assert.equal(await n3dsIcon(reader(Buffer.alloc(0x200))), null);
});
