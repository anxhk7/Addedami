import fs from 'node:fs/promises';

/** Bytes read from the start of a game file; enough for every format below. */
export const HEAD_SIZE = 0x10000;

const text = (head: Buffer, at: number, length: number) =>
  head.subarray(at, at + length).toString('latin1');

/**
 * The GameTDB ID of a GameCube or Wii game, from the first bytes of its
 * file: six characters for discs (GALE01), four for WiiWare and Virtual
 * Console (NAAE). Null for formats that hide it, such as compressed GCZ.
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
 * WAD only hold Wii games. Null when it can't be told, as for GCZ.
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

/** The first HEAD_SIZE bytes of a file, or null if it can't be read. */
export async function readHead(file: string): Promise<Buffer | null> {
  const handle = await fs.open(file, 'r').catch(() => null);
  if (!handle) return null;
  try {
    const head = Buffer.alloc(HEAD_SIZE);
    const { bytesRead } = await handle.read(head, 0, HEAD_SIZE, 0);
    return head.subarray(0, bytesRead);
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
 * Where GameTDB may have this game's cover, best first: the full high-res
 * case scan (the front is cut out of it), then the small front cover. The
 * game's own region comes first, then US and EN art.
 */
export function coverUrls(id: string): { url: string; full: boolean }[] {
  const regions = [...new Set([REGIONS[id[3]] ?? 'EN', 'US', 'EN'])];
  return [true, false].flatMap((full) =>
    regions.map((region) => ({
      url: `https://art.gametdb.com/wii/${full ? 'coverfullHQ' : 'cover'}/${region}/${id}.png`,
      full,
    })),
  );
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
