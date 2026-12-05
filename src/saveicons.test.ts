import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  BLOCK,
  cardEntries,
  ENTRY,
  gcSaveIcon,
  saveGameId,
  saveSpan,
  wiiSaveIcon,
  wiiTitleFolder,
} from './saveicons.ts';

const pixel = (icon: { width: number; bgra: Buffer }, x: number, y: number) => [
  ...icon.bgra.subarray((y * icon.width + x) * 4, (y * icon.width + x) * 4 + 4),
];

test('reads the 48x48 icon after a Wii banner, untiling 4x4 tiles', () => {
  const banner = Buffer.alloc(0xa0 + 0x6000 + 0x1200);
  banner.write('WIBN', 0, 'latin1');
  const icon = 0xa0 + 0x6000;
  banner.writeUInt16BE(0xfc00, icon); // opaque red, first pixel of tile 0
  // Tile 1's first pixel is (4, 0): translucent green, alpha 3 of 7.
  banner.writeUInt16BE(0x30f0, icon + 16 * 2);
  const decoded = wiiSaveIcon(banner);
  assert.ok(decoded);
  assert.equal(decoded.width, 48);
  assert.deepEqual(pixel(decoded, 0, 0), [0, 0, 255, 255]);
  assert.deepEqual(pixel(decoded, 4, 0), [0, 255, 0, 109]);
  assert.deepEqual(pixel(decoded, 0, 1), [0, 0, 0, 0]);
});

test('refuses a banner without its magic or too short', () => {
  assert.equal(wiiSaveIcon(Buffer.alloc(0x72a0)), null);
  const short = Buffer.alloc(0x100);
  short.write('WIBN', 0, 'latin1');
  assert.equal(wiiSaveIcon(short), null);
});

test('names Wii title folders by the hex of the first 4 ID characters', () => {
  assert.equal(wiiTitleFolder('RSBE01'), '52534245');
  assert.equal(wiiTitleFolder('NAAE'), '4e414145');
});

function entry(id: string, fields: [number, number, 8 | 16 | 32][]) {
  const bytes = Buffer.alloc(ENTRY);
  bytes.write(id, 0, 'latin1');
  for (const [at, value, bits] of fields) {
    if (bits === 8) bytes[at] = value;
    else if (bits === 16) bytes.writeUInt16BE(value, at);
    else bytes.writeUInt32BE(value, at);
  }
  return bytes;
}

test('finds a CI8 icon after an RGB5A3 banner and uses the shared palette', () => {
  // Banner RGB5A3 (0x1800 bytes), then two CI8 frames sharing one palette.
  const save = entry('GALE01', [
    [0x07, 2, 8],
    [0x2c, 0x40, 32],
    [0x30, 0b0101, 16],
  ]);
  const data = Buffer.alloc(0x40 + 0x1800 + 2 * 0x400 + 0x200);
  const start = 0x40 + 0x1800;
  data[start] = 7; // first pixel uses palette color 7
  data.writeUInt16BE(0x801f, start + 2 * 0x400 + 7 * 2); // opaque blue
  const icon = gcSaveIcon(save, data);
  assert.ok(icon);
  assert.equal(icon.width, 32);
  assert.deepEqual(pixel(icon, 0, 0), [255, 0, 0, 255]);
  assert.equal(gcSaveIcon(save, data.subarray(0, data.length - 1)), null);
});

test('reads an RGB5A3 icon with no palette after it', () => {
  const save = entry('GUPE8P', [[0x30, 0b10, 16]]);
  const data = Buffer.alloc(0x800);
  data.writeUInt16BE(0x83e0, 0); // opaque green
  assert.deepEqual(pixel(gcSaveIcon(save, data)!, 0, 0), [0, 255, 0, 255]);
  assert.equal(gcSaveIcon(entry('GUPE8P', []), data), null);
});

test('lists saves from the newer of the two card directories', () => {
  const card = Buffer.alloc(3 * BLOCK, 0xff);
  const old = entry('OLD_01', [
    [0x36, 5, 16],
    [0x38, 1, 16],
  ]);
  const current = entry('GM4E01', [
    [0x36, 9, 16],
    [0x38, 0xffff, 16],
  ]);
  old.copy(card, BLOCK);
  card.writeUInt16BE(4, BLOCK + 0x1ffa);
  current.copy(card, 2 * BLOCK);
  card.writeUInt16BE(5, 2 * BLOCK + 0x1ffa);
  const saves = cardEntries(card);
  assert.deepEqual(saves.map(saveGameId), ['GM4E01']);
  // A damaged block count is capped to what a card can hold.
  assert.deepEqual(saveSpan(saves[0]), {
    start: 9 * BLOCK,
    length: 2043 * BLOCK,
  });
  assert.deepEqual(cardEntries(Buffer.alloc(100)), []);
});
