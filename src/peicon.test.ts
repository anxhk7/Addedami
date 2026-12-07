import assert from 'node:assert/strict';
import { test } from 'node:test';
import { largestIcon, programDescription } from './peicon.ts';

const PNG = Buffer.concat([
  Buffer.from('89504e470d0a1a0a', 'hex'),
  Buffer.from('the rest of a 256px icon'),
]);
const BITMAP = Buffer.from('a 32px bitmap icon');

/**
 * A 64-bit program whose one section holds an icon group of a 32px bitmap
 * and the given 256px image, and version info if given, laid out as a
 * linker would.
 */
function program(big: Buffer, bigWidth = 0, version?: Buffer) {
  const file = Buffer.alloc(0x800);
  const u16 = (at: number, value: number) => file.writeUInt16LE(value, at);
  const u32 = (at: number, value: number) => file.writeUInt32LE(value, at);
  file.write('MZ', 0, 'latin1');
  u32(0x3c, 0x80);
  file.write('PE\0\0', 0x80, 'latin1');
  u16(0x86, 1); // one section
  u16(0x94, 240); // optional header size
  u16(0x98, 0x20b); // PE32+
  u32(0x118, 0x1000); // resource table RVA
  u32(0x188 + 8, 0x400); // section: virtual size, address, raw size, offset
  u32(0x188 + 12, 0x1000);
  u32(0x188 + 16, 0x400);
  u32(0x188 + 20, 0x400);

  const base = 0x400;
  const directory = (at: number, links: [number, number, boolean][]) => {
    u16(base + at + 14, links.length);
    links.forEach(([id, to, isDirectory], index) => {
      u32(base + at + 16 + index * 8, id);
      u32(base + at + 20 + index * 8, isDirectory ? to + 0x80000000 : to);
    });
  };
  const data = (at: number, offset: number, bytes: Buffer) => {
    u32(base + at, 0x1000 + offset);
    u32(base + at + 4, bytes.length);
    bytes.copy(file, base + offset);
  };
  directory(0, [
    [3, 0x40, true],
    [14, 0x60, true],
    ...(version ? [[16, 0x80, true] as [number, number, boolean]] : []),
  ]);
  if (version) {
    directory(0x80, [[1, 0x160, true]]);
    directory(0x160, [[1033, 0x1b0, false]]);
    data(0x1b0, 0x300, version);
  }
  directory(0x40, [
    [1, 0x100, true],
    [2, 0x120, true],
  ]);
  directory(0x60, [[101, 0x140, true]]);
  directory(0x100, [[1033, 0x180, false]]);
  directory(0x120, [[1033, 0x190, false]]);
  directory(0x140, [[1033, 0x1a0, false]]);
  const group = Buffer.alloc(6 + 2 * 14);
  group.writeUInt16LE(1, 2);
  group.writeUInt16LE(2, 4);
  group[6] = 32;
  group.writeUInt16LE(32, 12);
  group.writeUInt16LE(1, 18);
  group[20] = bigWidth;
  group.writeUInt16LE(32, 26);
  group.writeUInt16LE(2, 32);
  data(0x180, 0x240, BITMAP);
  data(0x190, 0x260, big);
  data(0x1a0, 0x200, group);
  return file;
}

/** Version info holding a FileDescription string, after other blocks. */
function versionInfo(description: string) {
  const string = Buffer.concat([
    Buffer.alloc(6), // length, value length, type
    Buffer.from('FileDescription\0', 'utf16le'),
    Buffer.alloc(2), // to the next 4-byte boundary
    Buffer.from(`${description}\0`, 'utf16le'),
  ]);
  return Buffer.concat([Buffer.alloc(40), string]);
}

const reader = (file: Buffer) => async (offset: number, length: number) =>
  file.subarray(offset, offset + length);

test("reads a program's 256px icon", async () => {
  assert.deepEqual(await largestIcon(reader(program(PNG))), PNG);
});

test('no large PNG icon, or not a program: null', async () => {
  // Its largest is 48px, or a 256px bitmap rather than a PNG.
  assert.equal(await largestIcon(reader(program(PNG, 48))), null);
  assert.equal(await largestIcon(reader(program(BITMAP))), null);
  assert.equal(await largestIcon(reader(Buffer.from('not a program'))), null);
  assert.equal(
    await largestIcon(reader(program(PNG).subarray(0, 0x300))),
    null,
  );
});

test("reads a program's description", async () => {
  const file = program(PNG, 0, versionInfo('VALORANT'));
  assert.equal(await programDescription(reader(file)), 'VALORANT');
  assert.equal(await programDescription(reader(program(PNG))), null);
  const blank = program(PNG, 0, versionInfo(' '));
  assert.equal(await programDescription(reader(blank)), null);
});
