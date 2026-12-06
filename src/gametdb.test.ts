import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  coverLookup,
  coverUrls,
  dolphinConsole,
  gameIdFromHead,
  HEAD_SIZE,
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
    // GCZ compresses the header away.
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

test('cover URLs try the high-res scan first, in the game region first', () => {
  const urls = coverUrls('GALP01');
  assert.deepEqual(urls[0], {
    url: 'https://art.gametdb.com/wii/coverfullHQ/EN/GALP01.png',
    full: true,
  });
  assert.deepEqual(
    urls.map((u) => u.url.split('/').slice(4, 6).join('/')),
    ['coverfullHQ/EN', 'coverfullHQ/US', 'cover/EN', 'cover/US'],
  );
  assert.equal(coverUrls('RMCJ01')[0].url.split('/')[5], 'JA');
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
