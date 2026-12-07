import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  bootSerial,
  cueDataFile,
  cueProblem,
  discSystem,
  gdiDataFile,
  isoFile,
  playStationSerial,
  type Read,
  segaSerial,
  xboxTitleId,
} from './discs.ts';

/** A disc made of byte runs at offsets, zeros elsewhere, of a given size. */
function disc(size: number, runs: [number, Buffer | string][]): Read {
  return async (offset, length) => {
    const end = Math.min(offset + length, size);
    const bytes = Buffer.alloc(Math.max(end - offset, 0));
    for (const [at, run] of runs) {
      const data = typeof run === 'string' ? Buffer.from(run, 'latin1') : run;
      for (let i = 0; i < data.length; i++) {
        const to = at + i - offset;
        if (to >= 0 && to < bytes.length) bytes[to] = data[i];
      }
    }
    return bytes;
  };
}

const u32le = (value: number) => {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(value);
  return bytes;
};

/** An ISO 9660 disc whose top folder holds one file with the given text. */
function iso(system: string, file?: [string, string], raw = false) {
  const runs: [number, Buffer | string][] = [];
  // Logical sector n's data: 2048 bytes, or past a 24-byte header when raw.
  const at = (n: number) => (raw ? n * 2352 + 24 : n * 2048);
  if (raw) {
    runs.push([0, Buffer.from('00ffffffffffffffffffff00000000', 'hex')]);
    runs.push([15, Buffer.from([2])]);
  }
  runs.push([at(16) + 1, 'CD001'], [at(16) + 8, system.padEnd(32)]);
  runs.push([at(16) + 156 + 2, u32le(20)], [at(16) + 156 + 10, u32le(2048)]);
  if (file) {
    const [name, text] = file;
    const record = Buffer.alloc(34 + name.length);
    record[0] = record.length;
    record.writeUInt32LE(21, 2);
    record.writeUInt32LE(text.length, 10);
    record[32] = name.length;
    record.write(name, 33, 'latin1');
    runs.push([at(20), record], [at(21), text]);
  }
  return disc(at(24), runs);
}

test('tells PlayStation 1 and 2 discs apart by SYSTEM.CNF', async () => {
  const ps1 = 'BOOT = cdrom:\\SLUS_005.94;1\r\nTCB = 4\r\n';
  const ps2 = 'BOOT2 = cdrom0:\\SLUS_203.12;1\r\nVER = 1.00\r\n';
  assert.equal(
    await discSystem(iso('PLAYSTATION', ['SYSTEM.CNF;1', ps1])),
    'ps1',
  );
  assert.equal(
    await discSystem(iso('PLAYSTATION', ['SYSTEM.CNF;1', ps2])),
    'ps2',
  );
  // A raw .bin, with each sector's header, and a PS1 disc with no SYSTEM.CNF.
  assert.equal(
    await discSystem(iso('PLAYSTATION', ['SYSTEM.CNF;1', ps1], true)),
    'ps1',
  );
  assert.equal(await discSystem(iso('PLAYSTATION')), 'ps1');
});

test('knows PSP, Saturn, Dreamcast and Nintendo discs by their marks', async () => {
  assert.equal(await discSystem(iso('PSP GAME')), 'psp');
  assert.equal(
    await discSystem(disc(0x10000, [[0, 'SEGA SEGASATURN SEGA ']])),
    'saturn',
  );
  assert.equal(
    await discSystem(disc(0x10000, [[0, 'SEGA SEGAKATANA SEGA ']])),
    'dreamcast',
  );
  const magic = (at: number, value: number) => {
    const bytes = Buffer.alloc(4);
    bytes.writeUInt32BE(value);
    return disc(0x10000, [[at, bytes]]);
  };
  assert.equal(await discSystem(magic(0x1c, 0xc2339f3d)), 'gamecube');
  assert.equal(await discSystem(magic(0x18, 0x5d1c9ea3)), 'wii');
});

/**
 * An Xbox file system at `base` whose top folder holds a program, reached
 * through the right branch of another entry, in sector 41.
 */
function xdvdfs(base: number, name: string, program: Buffer) {
  const entry = (right: number, sector: number, size: number, file: string) => {
    const bytes = Buffer.alloc(14 + file.length);
    bytes.writeUInt16LE(right, 2);
    bytes.writeUInt32LE(sector, 4);
    bytes.writeUInt32LE(size, 8);
    bytes[13] = file.length;
    bytes.write(file, 14, 'latin1');
    return bytes;
  };
  return disc(base + 41 * 2048 + program.length, [
    [base + 32 * 2048, 'MICROSOFT*XBOX*MEDIA'],
    [base + 32 * 2048 + 20, u32le(40)],
    [base + 32 * 2048 + 24, u32le(2048)],
    [base + 40 * 2048, entry(8, 0, 0, '$SystemUpdate')],
    [base + 40 * 2048 + 32, entry(0, 41, program.length, name)],
    [base + 41 * 2048, program],
  ]);
}

/** An Xbox program whose certificate carries a title ID. */
function xbe(titleId: number, certificate = 0x10180) {
  const bytes = Buffer.alloc(0x200);
  bytes.write('XBEH', 0, 'latin1');
  bytes.writeUInt32LE(0x10000, 0x104);
  bytes.writeUInt32LE(certificate, 0x118);
  bytes.writeUInt32LE(titleId, 0x188);
  return bytes;
}

/** An Xbox 360 program with an execution info header, if `titleId`. */
function xex(titleId?: number) {
  const bytes = Buffer.alloc(0x100);
  bytes.write('XEX2', 0, 'latin1');
  bytes.writeUInt32BE(2, 0x14);
  bytes.writeUInt32BE(0x3ff, 0x18);
  if (titleId !== undefined) {
    bytes.writeUInt32BE(0x40006, 0x20);
    bytes.writeUInt32BE(0x40, 0x24);
    bytes.writeUInt32BE(titleId, 0x4c);
  }
  return bytes;
}

test('tells Xbox from Xbox 360 by the program in the top folder', async () => {
  const halo = xbe(0x4d530004);
  assert.equal(await discSystem(xdvdfs(0, 'default.xbe', halo)), 'xbox');
  assert.equal(
    await discSystem(xdvdfs(0x2080000, 'default.xex', xex())),
    'xbox360',
  );
  assert.equal(await discSystem(xdvdfs(0, 'readme.txt', halo)), null);
});

test('reads an Xbox or Xbox 360 title ID from the program', async () => {
  const halo = xdvdfs(0, 'default.xbe', xbe(0x4d530004));
  assert.equal(await xboxTitleId(halo), 0x4d530004);
  const halo3 = xdvdfs(0xfd90000, 'Default.xex', xex(0x4d5307e6));
  assert.equal(await xboxTitleId(halo3), 0x4d5307e6);
  // A certificate past the program's end, and no execution info.
  const broken = xbe(0x4d530004, 0x20000);
  assert.equal(await xboxTitleId(xdvdfs(0, 'default.xbe', broken)), null);
  assert.equal(await xboxTitleId(xdvdfs(0, 'default.xex', xex())), null);
  assert.equal(await xboxTitleId(iso('PLAYSTATION')), null);
});

test('PSP packages hold either a PSP game or a PlayStation one', async () => {
  const pbp = (data: string) =>
    disc(0x200, [
      [0, '\0PBP'],
      [0x24, u32le(0x100)],
      [0x100, data],
    ]);
  assert.equal(await discSystem(pbp('PSISOIMG0000')), 'ps1');
  assert.equal(await discSystem(pbp('NPUMDIMG')), 'psp');
});

test('unknown or tiny files are no console', async () => {
  assert.equal(await discSystem(disc(0x40000, [])), null);
  assert.equal(await discSystem(disc(4, [])), null);
});

test('a cue sheet names its first track, never a path elsewhere', () => {
  assert.equal(
    cueDataFile(
      'FILE "Crash (USA) (Track 1).bin" BINARY\r\n  TRACK 01 MODE2/2352',
    ),
    'Crash (USA) (Track 1).bin',
  );
  assert.equal(cueDataFile('REM x\nfile game.bin binary\n'), 'game.bin');
  assert.equal(cueDataFile('FILE "..\\..\\Windows\\a.bin" BINARY'), 'a.bin');
  assert.equal(cueDataFile('TRACK 01 AUDIO'), null);
});

test('a cue dump needs every track it lists beside it', () => {
  // A Dreamcast dump: the low-density tracks, then the high-density one.
  const sheet = [
    'REM SINGLE-DENSITY AREA',
    'FILE "Sonic Adventure (USA) (Track 1).bin" BINARY',
    '  TRACK 01 MODE1/2352',
    'FILE "Sonic Adventure (USA) (Track 2).bin" BINARY',
    '  TRACK 02 AUDIO',
    'REM HIGH-DENSITY AREA',
    'FILE "Sonic Adventure (USA) (Track 3).bin" BINARY',
    '  TRACK 03 MODE1/2352',
  ].join('\r\n');
  const track = (n: number) => `sonic adventure (usa) (track ${n}).bin`;
  assert.equal(cueProblem(sheet, new Set([1, 2, 3].map(track))), null);
  assert.equal(
    cueProblem(sheet, new Set([1, 2].map(track))),
    `something's wrong with the dump: "Sonic Adventure (USA) (Track 3).bin" isn't beside its .cue. Keep every track file in the .cue's folder.`,
  );
  assert.match(
    cueProblem(sheet, new Set([track(1)])) ?? '',
    /\(Track 2\)\.bin", "Sonic Adventure \(USA\) \(Track 3\)\.bin" aren't/,
  );
  assert.equal(
    cueProblem('TRACK 01 AUDIO', new Set()),
    "something's wrong with the dump: its .cue lists no track files.",
  );
  // Two lines naming one file, through paths and in another case.
  assert.match(
    cueProblem(
      'FILE "..\\a\\x.bin" BINARY\nFILE "C:\\X.BIN" BINARY',
      new Set(),
    ) ?? '',
    /: "x\.bin" isn't beside/,
  );
});

test('reads a file from a folder on an ISO 9660 image', async () => {
  const record = (name: string, start: number, size: number) => {
    const bytes = Buffer.alloc(34 + name.length);
    bytes[0] = bytes.length;
    bytes.writeUInt32LE(start, 2);
    bytes.writeUInt32LE(size, 10);
    bytes[32] = name.length;
    bytes.write(name, 33, 'latin1');
    return bytes;
  };
  const umd = disc(24 * 2048, [
    [16 * 2048 + 1, 'CD001'],
    [16 * 2048 + 156 + 2, u32le(20)],
    [16 * 2048 + 166, u32le(2048)],
    [
      20 * 2048,
      Buffer.concat([
        record('UMD_DATA.BIN;1', 23, 10),
        record('PSP_GAME', 21, 2048),
      ]),
    ],
    [21 * 2048, record('ICON0.PNG;1', 22, 5)],
    [22 * 2048, 'icon!'],
  ]);
  const icon = await isoFile(umd, ['PSP_GAME', 'ICON0.PNG'], 1024);
  assert.equal(icon?.toString('latin1'), 'icon!');
  assert.equal(await isoFile(umd, ['PSP_GAME', 'ICON0.PNG'], 4), null);
  assert.equal(await isoFile(umd, ['PSP_GAME', 'PIC1.PNG'], 1024), null);
  assert.equal(await isoFile(disc(48 * 1024, []), ['PSP_GAME'], 1024), null);
});

test('reads the serial from a SYSTEM.CNF boot line', () => {
  assert.equal(bootSerial('BOOT2 = cdrom0:\\SLUS_203.12;1\r\n'), 'SLUS-20312');
  assert.equal(bootSerial('BOOT = cdrom:\\SCUS_944.26;1'), 'SCUS-94426');
  assert.equal(bootSerial('BOOT=cdrom:SLUS_000.67;1'), 'SLUS-00067');
  assert.equal(bootSerial('BOOT = cdrom:\\GAME\\sles_123.45;1'), 'SLES-12345');
  assert.equal(bootSerial('BOOT = cdrom:\\PSX.EXE;1'), null);
  assert.equal(bootSerial('VMODE = NTSC'), null);
});

test('reads a PlayStation serial from a plain or raw disc', async () => {
  const config = 'BOOT2 = cdrom0:\\SLUS_211.96;1\r\nVER = 1.00\r\n';
  for (const raw of [false, true]) {
    const image = iso('PLAYSTATION', ['SYSTEM.CNF;1', config], raw);
    assert.equal(await playStationSerial(image), 'SLUS-21196');
  }
  assert.equal(await playStationSerial(iso('PLAYSTATION')), null);
  assert.equal(await playStationSerial(disc(64 * 1024, [])), null);
});

test('reads a Saturn product number from the boot sector', async () => {
  const boot = (serial: string) =>
    disc(64 * 1024, [
      [0, 'SEGA SEGASATURN SEGA ENTERPRISES'],
      [0x20, serial.padEnd(10)],
    ]);
  assert.equal(await segaSerial(boot('MK-81088')), 'MK-81088');
  assert.equal(await segaSerial(boot('mk 81088')), null, 'not a serial');
  assert.equal(await segaSerial(boot('')), null);
  assert.equal(await segaSerial(disc(64 * 1024, [[0x20, 'MK-81088']])), null);
});

test('reads a Dreamcast product number from a plain or raw track', async () => {
  const ip = 'SEGA SEGAKATANA SEGA ENTERPRISES5A68 GD-ROM1/1  JUE     ';
  const plain = disc(64 * 1024, [
    [0, ip],
    [0x40, 'MK-5100053'],
  ]);
  assert.equal(await segaSerial(plain), 'MK-5100053');
  // A raw mode 1 sector: its data follows a 16-byte header.
  const raw = disc(64 * 1024, [
    [0, Buffer.from('00ffffffffffffffffffff00000000', 'hex')],
    [15, Buffer.from([1])],
    [16, ip],
    [16 + 0x40, 'T-8101N   '],
  ]);
  assert.equal(await segaSerial(raw), 'T-8101N');
});

test('a .gdi names its track 3 file, never a path elsewhere', () => {
  const gdi = [
    '3',
    '1 0 4 2352 track01.bin 0',
    '2 756 0 2352 track02.raw 0',
    '3 45000 4 2352 "Crazy Taxi (Track 3).bin" 0',
  ].join('\r\n');
  assert.equal(gdiDataFile(gdi), 'Crazy Taxi (Track 3).bin');
  assert.equal(
    gdiDataFile('3\n3 45000 4 2048 ../x/track03.iso 0'),
    'track03.iso',
  );
  assert.equal(gdiDataFile('2\n1 0 4 2352 track01.bin 0'), null);
});
