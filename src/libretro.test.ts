import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  datIndex,
  datUrl,
  gbaGameCode,
  linkedThumbnail,
  n64GameCode,
  isNameKey,
  nameKey,
  namesToTry,
  pspSerial,
  romCrc,
  serialForms,
  thumbnailUrl,
  wiiuIds,
  xboxSerial,
} from './libretro.ts';

const DAT = `clrmamepro (
	name "Nintendo - Game Boy Advance"
)

game (
	name "Pocket Monsters - Emerald (Japan)"
	region "Japan"
	serial "BPEJ"
	rom ( name "Pocket Monsters - Emerald (Japan).gba" size 16777216 crc 4881F3F8 serial "BPEJ" )
)

game (
	name "Pokemon - Emerald Version (Europe) (Rev 1)"
	serial "BPEE"
	rom ( name "x.gba" crc 00000000 serial "BPEE" )
)

game (
	name "Pokemon - Emerald Version (USA, Europe)"
	serial "BPEE"
	rom ( name "y.gba" crc 00000001 serial "BPEE" )
)

game (
	name "No Serial (USA)"
	rom ( name "z.gba" crc 00000002 )
)
`;

test('indexes a DAT by serial, keeping every game with it', () => {
  const index = datIndex('gba', DAT);
  assert.deepEqual(index.get('BPEJ'), ['Pocket Monsters - Emerald (Japan)']);
  assert.deepEqual(index.get('BPEE'), [
    'Pokemon - Emerald Version (Europe) (Rev 1)',
    'Pokemon - Emerald Version (USA, Europe)',
  ]);
  const ids = [...index.keys()].filter((key) => !isNameKey(key));
  assert.equal(ids.length, 2);
});

test('a serial with a variant is also filed under the disc serial', () => {
  const dat = `game (
\tname "Gran Turismo (Germany)"
\tserial "SCES-01324/P"
)
`;
  const index = datIndex('ps1', dat);
  assert.deepEqual(index.get('SCES01324'), ['Gran Turismo (Germany)']);
  assert.deepEqual(index.get('SCES01324/P'), ['Gran Turismo (Germany)']);
});

test('indexes a cartridge DAT by every ROM checksum', () => {
  const dat = `game (
\tname "Super Mario Bros. (World)"
\tregion "USA"
\trom ( name "Super Mario Bros. (World).nes" size 40976 crc 3337ec46 )
\trom ( name "Super Mario Bros. (World).unh" size 40960 crc D445F698 )
)
`;
  const index = datIndex('nes', dat);
  assert.deepEqual(index.get('3337EC46'), ['Super Mario Bros. (World)']);
  assert.deepEqual(index.get('D445F698'), ['Super Mario Bros. (World)']);
  const ids = [...index.keys()].filter((key) => !isNameKey(key));
  assert.equal(ids.length, 2);
});

test('checks a ROM as the DAT does, without a SNES copier header', () => {
  const rom = Buffer.from('hello');
  assert.equal(romCrc('gb', rom), '3610A686');
  assert.equal(romCrc('gb', Buffer.from('a')), 'E8B7BE43');
  const snes = Buffer.alloc(1024, 7);
  const copied = Buffer.concat([Buffer.alloc(512), snes]);
  assert.equal(romCrc('snes', copied), romCrc('snes', snes));
  assert.notEqual(romCrc('genesis', copied), romCrc('genesis', snes));
});

test('serials are matched bare, Sega MK- ones also without it', () => {
  assert.deepEqual(serialForms('saturn', 'MK-81307'), ['MK81307', '81307']);
  assert.deepEqual(serialForms('saturn', 'T-4305G'), ['T4305G']);
  assert.deepEqual(serialForms('psp', 'MK-12345'), ['MK12345']);
  assert.deepEqual(serialForms('dreamcast', 'MK-5100053'), [
    'MK5100053',
    '5100053',
  ]);
  const dat = `game (
\tname "Sonic Adventure (Europe)"
\tserial "MK-51000-53"
)
`;
  assert.deepEqual(datIndex('dreamcast', dat).get('MK5100053'), [
    'Sonic Adventure (Europe)',
  ]);
});

test('tries USA releases first, then World, then Europe', () => {
  assert.deepEqual(
    namesToTry([
      'Halo (Japan)',
      'Halo - Combat Evolved (Europe)',
      'Halo - Combat Evolved (USA)',
      'Halo (World)',
    ]),
    [
      'Halo - Combat Evolved (USA)',
      'Halo (World)',
      'Halo - Combat Evolved (Europe)',
      'Halo (Japan)',
    ],
  );
  assert.deepEqual(namesToTry(['Crazy Taxi (USA) (En,Ja)']), [
    'Crazy Taxi (USA) (En,Ja)',
    'Crazy Taxi (USA)',
  ]);
  assert.deepEqual(namesToTry(['Shenmue (Europe) (Disc 1) (En,Pt-BR)']), [
    'Shenmue (Europe) (Disc 1) (En,Pt-BR)',
    'Shenmue (Europe) (Disc 1)',
  ]);
});

test('names thumbnails the way libretro does', () => {
  assert.equal(
    thumbnailUrl('gba', 'Beavis & Butt-Head: Do U. (USA)'),
    'https://raw.githubusercontent.com/libretro-thumbnails/Nintendo_-_Game_Boy_Advance/master/Named_Boxarts/Beavis%20_%20Butt-Head_%20Do%20U.%20(USA).png',
  );
  assert.equal(
    datUrl('psp'),
    'https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/redump/Sony%20-%20PlayStation%20Portable.dat',
  );
});

test('a link names a file beside it, never a path', () => {
  assert.equal(
    linkedThumbnail('Game (USA) (v1.05).png'),
    'Game (USA) (v1.05).png',
  );
  assert.equal(linkedThumbnail('../other/Game.png'), null);
  assert.equal(linkedThumbnail('404: Not Found'), null);
});

test('reads a GBA game code from its header', () => {
  const rom = Buffer.alloc(0xc0);
  rom.write('BPEE', 0xac, 'latin1');
  assert.equal(gbaGameCode(rom), 'BPEE');
  assert.equal(gbaGameCode(Buffer.alloc(0xc0)), null);
});

test('reads an N64 game code in all three byte orders', () => {
  const z64 = Buffer.alloc(0x40);
  z64.writeUInt32BE(0x80371240, 0);
  z64.write('NSME', 0x3b, 'latin1');
  const v64 = Buffer.from(z64).swap16();
  const n64 = Buffer.from(z64).swap32();
  for (const rom of [z64, v64, n64]) assert.equal(n64GameCode(rom), 'NSME');
  assert.equal(n64GameCode(Buffer.alloc(0x40)), null);
});

test('puts the dash in a PSP disc ID', () => {
  assert.equal(pspSerial('ULUS10041'), 'ULUS-10041');
  assert.equal(pspSerial('ULUS-10041'), null);
  assert.equal(pspSerial(null), null);
});

test('an Xbox title ID is filed under its maker and number', () => {
  assert.equal(xboxSerial(0x4d530004), 'MS-004');
  assert.equal(xboxSerial(0x45410081), 'EA-129');
  assert.equal(xboxSerial(0x4d531000), 'MS-4096');
  assert.equal(xboxSerial(0), null);
  assert.equal(xboxSerial(null), null);
});

test('files games by the names a file might carry', () => {
  const dat = `game (
\tname "Legend of Zelda, The - A Link to the Past (USA)"
\trom ( name "z.sfc" crc 777ACA45 )
)
game (
\tname "Pokemon - Edicion Esmeralda (Spain)"
\tserial "BPES"
)
`;
  const zelda = 'Legend of Zelda, The - A Link to the Past (USA)';
  const snes = datIndex('snes', dat);
  for (const file of [
    zelda,
    'The Legend of Zelda - A Link to the Past',
    'legend_of_zelda_the_a_link_to_the_past',
  ]) {
    assert.deepEqual(snes.get(nameKey(file) ?? ''), [zelda], file);
  }
  const gba = datIndex('gba', dat);
  assert.deepEqual(gba.get(nameKey('Pokémon - Edición Esmeralda') ?? ''), [
    'Pokemon - Edicion Esmeralda (Spain)',
  ]);
  assert.equal(nameKey('(!)'), null);
});

test('maps a Wii U disc product code to its GameTDB ID', () => {
  const dat = [
    'game (',
    '\tname "Mario Kart 8 (USA)"',
    '\tserial "AMKE01"',
    '\trom (',
    '\t\tname "Mario Kart 8 (USA).wux"',
    '\t\tserial "AMKE01"',
    '\t)',
    ')',
    'game (',
    '\tname "Rayman Legends (Europe)"',
    '\tserial "ARMP41"',
    ')',
  ].join('\n');
  const ids = wiiuIds(dat);
  assert.equal(ids.get('AMKE'), 'AMKE01');
  assert.equal(ids.get('ARMP'), 'ARMP41');
  assert.equal(ids.size, 2);
});
