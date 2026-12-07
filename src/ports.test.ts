import assert from 'node:assert/strict';
import { test } from 'node:test';
import { datIndex, LIBRETRO, nameKey } from './libretro.ts';
import {
  datSerials,
  PORT_SYSTEMS,
  portCoverKeys,
  portLookup,
} from './ports.ts';

const game = (name: string, serial: string) =>
  `game (\n\tname "${name}"\n\tserial "${serial}"\n\trom ( name "${name}.iso" serial "${serial}" )\n)\n`;

test('every console with a DAT can give a port its cover', () => {
  assert.deepEqual([...PORT_SYSTEMS].sort(), Object.keys(LIBRETRO).sort());
});

test('a known port is looked up as its game, on its consoles', () => {
  const unleashed = portLookup({
    name: 'Sonic Unleashed',
    target: 'C:\\Games\\Unleashed\\UnleashedRecomp.exe',
  });
  assert.deepEqual(unleashed, {
    keys: ['~sonic unleashed'],
    systems: ['ps3', 'xbox360'],
    known: true,
  });
  // Named after the port, not the game.
  assert.deepEqual(
    portLookup({
      name: 'Sonic Project-06',
      target: 'C:\\P06\\Sonic the Hedgehog.exe',
    }).keys,
    ['~sonic the hedgehog'],
  );
  assert.deepEqual(
    portLookup({ name: 'Sonic 3 A.I.R.', target: 'C:\\S3AIR\\Sonic3AIR.exe' })
      .systems,
    ['genesis'],
  );
  assert.equal(
    portLookup({ name: '2 Ship 2 Harkinian', target: 'C:\\2s2h\\2ship.exe' })
      .keys[0],
    nameKey("The Legend of Zelda: Majora's Mask"),
  );
});

test('any other program is looked up by name everywhere', () => {
  assert.deepEqual(
    portLookup({ name: 'Perfect Dark (PC)', target: 'C:\\pd\\pd.exe' }),
    {
      keys: ['~perfect dark pc', '~perfect dark'],
      systems: PORT_SYSTEMS,
      known: false,
    },
  );
});

test("a port's cover keys use a sharper source's ID where the DAT has one", () => {
  const ps3 = datIndex(
    'ps3',
    game('Sonic Unleashed (Europe)', 'BLES-00301') +
      game('Sonic Unleashed (USA, Asia) (En,Ja)', 'BLUS-30244'),
  );
  const key = nameKey('Sonic Unleashed')!;
  const names = ps3.get(key)!;
  assert.deepEqual(datSerials(ps3, names), ['BLUS30244', 'BLES00301']);
  assert.deepEqual(portCoverKeys('ps3', key, datSerials(ps3, names)), [
    'ps3/BLUS30244',
    'ps3/BLES00301',
    'ps3/~sonic unleashed',
  ]);
  // An Asian release listed first in the DAT is tried after the US one.
  assert.deepEqual(
    portCoverKeys('ps3', '~x', ['BCKS10065', 'BLAS50082', 'BLUS30244']),
    ['ps3/BLUS30244', 'ps3/BCKS10065', 'ps3/~x'],
  );
  assert.deepEqual(portCoverKeys('nds', '~x', ['NTRADMEUSA']), [
    'ds/ADME',
    'nds/~x',
  ]);
  assert.deepEqual(portCoverKeys('n3ds', '~x', ['CTRPAREE']), [
    '3ds/AREE',
    'n3ds/~x',
  ]);
  assert.deepEqual(portCoverKeys('xbox360', '~x', ['SE2066']), [
    'xbox360/53450812',
    'xbox360/~x',
  ]);
  assert.deepEqual(portCoverKeys('wiiu', '~x', ['AMKE01', 'WUPPAMKE']), [
    'wiiu/AMKE01',
    'wiiu/~x',
  ]);
  // GameCube serials lack GameTDB's maker code: libretro's thumbnail only.
  assert.deepEqual(portCoverKeys('gamecube', '~x', ['DLDOLGUPEUSA']), [
    'gamecube/~x',
  ]);
});

test('a game filed with its article last is found by its usual name', () => {
  const n64 = datIndex(
    'n64',
    'game (\n\tname "Legend of Zelda, The - Ocarina of Time (USA)"\n\trom ( name "x.z64" crc 12345678 )\n)\n',
  );
  const { keys } = portLookup({ name: 'Ship of Harkinian', target: 'soh.exe' });
  assert.ok(keys.some((key) => n64.has(key)));
});
