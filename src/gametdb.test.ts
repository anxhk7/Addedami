import assert from 'node:assert/strict';
import { test } from 'node:test';
import { deflateSync } from 'node:zlib';
import {
  coverLookup,
  coverUrls,
  dolphinConsole,
  dsGameCode,
  gameIdFromHead,
  gczHead,
  HEAD_SIZE,
  n3dsGameCode,
  sfoString,
  wiiuGameId,
  wiiuProductCode,
} from './gametdb.ts';

function head(writes: [number, string | number][]) {
  const buffer = Buffer.alloc(HEAD_SIZE);
  for (const [at, value] of writes) {
    if (typeof value === 'number') buffer.writeUInt32BE(value, at);
    else buffer.write(value, at, 'latin1');
  }
  return buffer;
}

test('reads the game ID from each disc format', () => {
  const gamecube = head([
    [0, 'GALE01'],
    [0x1c, 0xc2339f3d],
  ]);
  const wii = head([
    [0, 'RMCE01'],
    [0x18, 0x5d1c9ea3],
  ]);
  assert.equal(gameIdFromHead(gamecube), 'GALE01');
  assert.equal(gameIdFromHead(wii), 'RMCE01');
  assert.equal(
    gameIdFromHead(
      head([
        [0, 'WBFS'],
        [0x200, 'RSRE8P'],
      ]),
    ),
    'RSRE8P',
  );
  assert.equal(
    gameIdFromHead(
      head([
        [0, 'CISO'],
        [0x8000, 'GSNE8P'],
      ]),
    ),
    'GSNE8P',
  );
  assert.equal(
    gameIdFromHead(
      head([
        [0, 'RVZ\x01'],
        [0x58, 'SOME01'],
      ]),
    ),
    'SOME01',
  );
  assert.equal(
    gameIdFromHead(
      head([
        [0, 'WIA\x01'],
        [0x58, 'R8PE01'],
      ]),
    ),
    'R8PE01',
  );
});

test('reads the title ID of a WiiWare or Virtual Console WAD', () => {
  // Certificates 0xA00 and ticket 0x2A4 (0x2C0 aligned): TMD at 0xD00.
  const wad = head([
    [0, 0x20],
    [4, 'Is'],
    [0x08, 0xa00],
    [0x10, 0x2a4],
    [0xd00 + 0x190, 'NAAE'],
  ]);
  assert.equal(gameIdFromHead(wad), 'NAAE');
});

test('anything else has no ID', () => {
  assert.equal(gameIdFromHead(head([[0, 'GALE01']])), null, 'no disc magic');
  assert.equal(
    gameIdFromHead(
      head([
        [0, 'WBFS'],
        [0x200, '../x/'],
      ]),
    ),
    null,
  );
  assert.equal(gameIdFromHead(Buffer.from('MZ')), null);
  assert.equal(gameIdFromHead(Buffer.alloc(0)), null);
});

test('tells GameCube from Wii in every Dolphin format it can', () => {
  const cases: [[number, string | number][], 'gamecube' | 'wii' | null][] = [
    [[[0x1c, 0xc2339f3d]], 'gamecube'],
    [[[0x18, 0x5d1c9ea3]], 'wii'],
    [[[0, 'WBFS']], 'wii'],
    [[[0, 0x20]], 'wii'],
    [
      [
        [0, 'CISO'],
        [0x801c, 0xc2339f3d],
      ],
      'gamecube',
    ],
    [
      [
        [0, 'RVZ\x01'],
        [0x58 + 0x18, 0x5d1c9ea3],
      ],
      'wii',
    ],
    [
      [
        [0, 'WIA\x01'],
        [0x58 + 0x1c, 0xc2339f3d],
      ],
      'gamecube',
    ],
    // A GCZ's own bytes don't say; gczHead unpacks its disc header.
    [[[0, 0x01c00bb1]], null],
    [[[0, 'RVZ\x01']], null],
  ];
  for (const [writes, expected] of cases) {
    assert.equal(
      dolphinConsole(head(writes)),
      expected,
      JSON.stringify(writes),
    );
  }
  assert.equal(dolphinConsole(Buffer.from('CISO')), null);
  assert.equal(dolphinConsole(Buffer.alloc(0)), null);
});

/** A two-block GCZ: the disc's first block compressed or stored, then one stored. */
function gcz(disc: Buffer, compress: boolean) {
  const blockSize = 0x4000;
  const first = compress ? deflateSync(disc) : disc;
  const second = Buffer.alloc(blockSize);
  const stored = 1n << 63n;
  const header = Buffer.alloc(0x20 + 2 * 12);
  header.writeUInt32LE(0xb10bc001, 0);
  header.writeBigUInt64LE(BigInt(first.length + second.length), 0x08);
  header.writeBigUInt64LE(BigInt(blockSize * 2), 0x10);
  header.writeUInt32LE(blockSize, 0x18);
  header.writeUInt32LE(2, 0x1c);
  header.writeBigUInt64LE(compress ? 0n : stored, 0x20);
  header.writeBigUInt64LE(BigInt(first.length) | stored, 0x28);
  const file = Buffer.concat([header, first, second]);
  return async (at: number, length: number) => file.subarray(at, at + length);
}

test('unpacks the disc header from a GCZ', async () => {
  const disc = head([
    [0, 'GALE01'],
    [0x1c, 0xc2339f3d],
  ]).subarray(0, 0x4000);
  for (const compress of [true, false]) {
    const unpacked = await gczHead(gcz(disc, compress));
    assert.ok(unpacked);
    assert.equal(gameIdFromHead(unpacked), 'GALE01');
    assert.equal(dolphinConsole(unpacked), 'gamecube');
  }
  const plain = async (at: number, length: number) =>
    disc.subarray(at, at + length);
  assert.equal(await gczHead(plain), null);
});

test('cover URLs try the high-res scan first, in the game region first', () => {
  const urls = coverUrls('wii', 'GALP01');
  assert.deepEqual(urls[0], {
    url: 'https://art.gametdb.com/wii/coverfullHQ/EN/GALP01.png',
    full: true,
  });
  assert.deepEqual(
    urls.map((u) => u.url.split('/').slice(4, 6).join('/')),
    ['coverfullHQ/EN', 'coverfullHQ/US', 'cover/EN', 'cover/US'],
  );
  assert.equal(coverUrls('wii', 'RMCJ01')[0].url.split('/')[5], 'JA');
});

test('a cover lookup is kept unless it failed', async () => {
  const calls: string[] = [];
  let online = false;
  const cover = coverLookup(async (id) => {
    calls.push(id);
    if (!online) throw new Error('offline');
    return id === 'GALP01' ? 'GALP01.jpg' : null;
  });
  assert.equal(await cover('GALP01'), null);
  online = true;
  const [first, second] = [cover('GALP01'), cover('GALP01')];
  assert.equal(await first, 'GALP01.jpg');
  assert.equal(await second, 'GALP01.jpg');
  assert.equal(await cover('RMCJ01'), null);
  assert.equal(await cover('RMCJ01'), null);
  assert.deepEqual(calls, ['GALP01', 'GALP01', 'RMCJ01']);
});

test('other platforms try the high-res front cover, as JPEG', () => {
  assert.equal(
    coverUrls('ds', 'AMCP')[0].url,
    'https://art.gametdb.com/ds/coverHQ/EN/AMCP.jpg',
  );
  assert.deepEqual(
    coverUrls('ps3', 'BLJM60001').map((u) => u.url.split('/').slice(4, 6)),
    [
      ['coverHQ', 'JA'],
      ['coverHQ', 'US'],
      ['coverHQ', 'EN'],
      ['cover', 'JA'],
      ['cover', 'US'],
      ['cover', 'EN'],
    ],
  );
  assert.equal(coverUrls('wiiu', 'AMKE01')[0].full, false);
});

test('reads a DS game code, not homebrew placeholders', () => {
  assert.equal(dsGameCode(head([[0x0c, 'AMCE']])), 'AMCE');
  assert.equal(dsGameCode(head([[0x0c, '####']])), null);
  assert.equal(dsGameCode(Buffer.alloc(0)), null);
});

test('reads a 3DS game code from a .cxi or from inside a .3ds', () => {
  const cxi = head([
    [0x100, 'NCCH'],
    [0x150, 'CTR-P-AMKE'],
  ]);
  assert.equal(n3dsGameCode(cxi), 'AMKE');
  const cart = head([
    [0x100, 'NCSD'],
    [0x4100, 'NCCH'],
    [0x4150, 'KTR-P-CB8E'],
  ]);
  cart.writeUInt32LE(0x20, 0x120);
  assert.equal(n3dsGameCode(cart), 'CB8E');
  cart.writeUInt32LE(0x40, 0x120);
  assert.equal(n3dsGameCode(cart), null, 'no partition header there');
  assert.equal(n3dsGameCode(head([[0x100, 'NCCH']])), null, 'homebrew');
});

test('builds a Wii U game ID from meta.xml', () => {
  const meta = (product: string, company: string) =>
    `<?xml version="1.0"?><menu>
  <product_code type="string" length="32">${product}</product_code>
  <company_code type="string" length="8">${company}</company_code>
</menu>`;
  assert.equal(wiiuGameId(meta('WUP-P-AMKE', '0001')), 'AMKE01');
  assert.equal(wiiuGameId(meta('WUP-P-ARPE', '008P')), 'ARPE8P');
  assert.equal(wiiuGameId(meta('', '0001')), null);
  assert.equal(wiiuGameId(''), null);
});

test('reads a text value from a PARAM.SFO', () => {
  // Two entries: APP_VER, then TITLE_ID.
  const sfo = Buffer.alloc(0x60);
  sfo.write('\0PSF', 0, 'latin1');
  sfo.writeUInt32LE(0x101, 4);
  sfo.writeUInt32LE(0x34, 0x08);
  sfo.writeUInt32LE(0x48, 0x0c);
  sfo.writeUInt32LE(2, 0x10);
  const entry = (at: number, key: number, length: number, data: number) => {
    sfo.writeUInt16LE(key, at);
    sfo.writeUInt16LE(0x0204, at + 2);
    sfo.writeUInt32LE(length, at + 4);
    sfo.writeUInt32LE(length + 2, at + 8);
    sfo.writeUInt32LE(data, at + 12);
  };
  entry(0x14, 0, 6, 0);
  entry(0x24, 8, 10, 8);
  sfo.write('APP_VER\0TITLE_ID\0', 0x34, 'latin1');
  sfo.write('01.00\0', 0x48, 'latin1');
  sfo.write('BLUS30001\0', 0x50, 'latin1');
  assert.equal(sfoString(sfo, 'TITLE_ID'), 'BLUS30001');
  assert.equal(sfoString(sfo, 'APP_VER'), '01.00');
  assert.equal(sfoString(sfo, 'TITLE'), null);
  assert.equal(sfoString(Buffer.alloc(8), 'TITLE_ID'), null);
});

test('PS1 and PS2 covers are looked up by serial', () => {
  assert.deepEqual(coverUrls('ps2', 'SLUS-21196'), [
    {
      url: 'https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers/default/SLUS-21196.jpg',
      full: false,
    },
  ]);
  assert.match(coverUrls('ps1', 'SLUS-00594')[0].url, /\/psx-covers\//);
});

test('Xbox 360 covers are the marketplace art for the title ID', () => {
  assert.deepEqual(coverUrls('xbox360', '4d5307e6'), [
    {
      url: 'https://download-ssl.xbox.com/content/images/66acd000-77fe-1000-9115-d8024d5307e6/1033/boxartlg.jpg',
      full: false,
    },
  ]);
});

test('reads a Wii U product code from a WUD or WUX', async () => {
  const disc = Buffer.alloc(0x400);
  disc.write('WUP-P-AMKE-0-00-00', 0, 'latin1');
  const read = (bytes: Buffer) => async (at: number, length: number) =>
    bytes.subarray(at, at + length);
  assert.equal(await wiiuProductCode(read(disc)), 'AMKE');
  // Four 0x100-byte disc sectors; sector 0 is stored second, after a
  // blank one, so its place comes from the table.
  const wux = Buffer.alloc(0x100 + 0x200);
  wux.write('WUX0', 0, 'latin1');
  wux.writeUInt32LE(0x1099d02e, 4);
  wux.writeUInt32LE(0x100, 8);
  wux.writeBigUInt64LE(0x400n, 0x10);
  wux.writeUInt32LE(1, 0x20);
  disc.copy(wux, 0x200, 0, 0x100);
  assert.equal(await wiiuProductCode(read(wux)), 'AMKE');
  assert.equal(await wiiuProductCode(read(Buffer.alloc(0x400))), null);
});
