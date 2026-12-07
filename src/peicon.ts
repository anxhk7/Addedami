import type { Read } from './discs.ts';

const RT_ICON = 3;
const RT_GROUP_ICON = 14;
const RT_VERSION = 16;
const PNG = Buffer.from('89504e470d0a1a0a', 'hex');
/** Bigger than any real icon image; caps what a damaged file can make us read. */
const MAX_ICON = 4 * 1024 * 1024;
const MAX_ENTRIES = 4096;

type Leaf = { rva: number; size: number };

/** A program's resources: finds one by type and ID, and reads its data. */
async function resourceReader(read: Read) {
  const dos = await read(0, 64);
  if (dos.length < 64 || dos.toString('latin1', 0, 2) !== 'MZ') return null;
  const pe = dos.readUInt32LE(0x3c);
  // The PE signature, the file header, and the optional header up to the
  // resource table's entry, which sits further in for 64-bit programs.
  const head = await read(pe, 24 + 112 + 24);
  if (head.length < 24 || head.readUInt32LE(0) !== 0x00004550) return null;
  const sectionCount = head.readUInt16LE(6);
  const optionalSize = head.readUInt16LE(20);
  const magic = head.length >= 26 ? head.readUInt16LE(24) : 0;
  const directories = 24 + (magic === 0x10b ? 96 : magic === 0x20b ? 112 : NaN);
  if (!(head.length >= directories + 24)) return null;
  const resources = head.readUInt32LE(directories + 16);
  if (!resources) return null;

  const sections = await read(pe + 24 + optionalSize, sectionCount * 40);
  const fileOffset = (rva: number) => {
    for (let at = 0; at + 40 <= sections.length; at += 40) {
      const size = Math.max(
        sections.readUInt32LE(at + 8),
        sections.readUInt32LE(at + 16),
      );
      const start = sections.readUInt32LE(at + 12);
      if (rva >= start && rva < start + size) {
        return sections.readUInt32LE(at + 20) + rva - start;
      }
    }
    return -1;
  };
  const base = fileOffset(resources);
  if (base < 0) return null;

  /** A directory's entries: numeric IDs only, and where each points. */
  const entries = async (offset: number) => {
    const header = await read(base + offset, 16);
    if (header.length < 16) return [];
    const count = Math.min(
      header.readUInt16LE(12) + header.readUInt16LE(14),
      MAX_ENTRIES,
    );
    const list = await read(base + offset + 16, count * 8);
    const found = [];
    for (let at = 0; at + 8 <= list.length; at += 8) {
      const name = list.readUInt32LE(at);
      const target = list.readUInt32LE(at + 4);
      found.push({
        id: name & 0x80000000 ? null : name,
        offset: target & 0x7fffffff,
        directory: Boolean(target & 0x80000000),
      });
    }
    return found;
  };
  /** The data of a resource, in its first language. */
  const leaf = async (type: number, id?: number): Promise<Leaf | null> => {
    const types = await entries(0);
    const named = types.find((item) => item.id === type && item.directory);
    if (!named) return null;
    const ids = await entries(named.offset);
    const chosen =
      id === undefined ? ids[0] : ids.find((item) => item.id === id);
    if (!chosen?.directory) return null;
    const language = (await entries(chosen.offset))[0];
    if (!language || language.directory) return null;
    const data = await read(base + language.offset, 8);
    if (data.length < 8) return null;
    return { rva: data.readUInt32LE(0), size: data.readUInt32LE(4) };
  };
  const bytes = async ({ rva, size }: Leaf) => {
    const offset = fileOffset(rva);
    if (offset < 0 || size > MAX_ICON) return null;
    const data = await read(offset, size);
    return data.length === size ? data : null;
  };
  return { leaf, bytes };
}

/**
 * The largest image of a Windows program's own icon (its first icon group,
 * the one File Explorer shows), as PNG, or null when that image is under
 * 64px or isn't PNG. Modern programs keep a 256px PNG there; older ones only
 * have small bitmaps, which the 48px icon Windows gives already covers.
 */
export async function largestIcon(read: Read): Promise<Buffer | null> {
  const resources = await resourceReader(read);
  if (!resources) return null;
  const { leaf, bytes } = resources;
  const group = await leaf(RT_GROUP_ICON);
  const directory = group && (await bytes(group));
  if (!directory || directory.length < 6) return null;
  // Each 14-byte entry: width (0 is 256), height, colors, reserved, planes,
  // bits per pixel, byte size, and the ID of its RT_ICON resource.
  let best: { width: number; bits: number; id: number } | null = null;
  for (let at = 6; at + 14 <= directory.length; at += 14) {
    const width = directory[at] || 256;
    const bits = directory.readUInt16LE(at + 6);
    if (
      !best ||
      width > best.width ||
      (width === best.width && bits > best.bits)
    ) {
      best = { width, bits, id: directory.readUInt16LE(at + 12) };
    }
  }
  if (!best || best.width < 64) return null;
  const image = await leaf(RT_ICON, best.id);
  const png = image && (await bytes(image));
  return png?.subarray(0, 8).equals(PNG) ? png : null;
}

const DESCRIPTION = Buffer.from('FileDescription\0', 'utf16le');

/**
 * A program's description from its version info, the name Task Manager and
 * the taskbar show ("VALORANT" for VALORANT-Win64-Shipping.exe), or null.
 */
export async function programDescription(read: Read): Promise<string | null> {
  const resources = await resourceReader(read);
  const info = resources && (await resources.leaf(RT_VERSION));
  const block = info && (await resources.bytes(info));
  if (!block) return null;
  let at = block.indexOf(DESCRIPTION);
  while (at % 2 === 1) at = block.indexOf(DESCRIPTION, at + 1);
  if (at < 0) return null;
  // The value starts at the next 4-byte boundary and ends at a 0 character.
  const start = Math.ceil((at + DESCRIPTION.length) / 4) * 4;
  let end = start;
  while (end + 1 < block.length && block.readUInt16LE(end) !== 0) end += 2;
  return block.toString('utf16le', start, end).trim() || null;
}
