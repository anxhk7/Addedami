import path from 'node:path';
import {
  isNameKey,
  nameKey,
  namesToTry,
  type LibretroSystem,
} from './libretro.ts';

/**
 * The consoles a PC port's cover can come from, sharpest source first:
 * GameTDB's scans by serial (PS3, 3DS, DS, Wii U), then libretro's
 * thumbnails by name, then Microsoft's small Xbox 360 art. The first with a
 * cover is the default.
 */
export const PORT_SYSTEMS: LibretroSystem[] = [
  'ps3',
  'n3ds',
  'nds',
  'wiiu',
  'gamecube',
  'wii',
  'ps2',
  'xbox',
  'psp',
  'dreamcast',
  'saturn',
  'ps1',
  'n64',
  'gba',
  'snes',
  'genesis',
  'gbc',
  'gb',
  'nes',
  'jaguar',
  'atari7800',
  'atari5200',
  'atari2600',
  'xbox360',
];

/**
 * Ports whose program or name doesn't say which game they are, and the
 * consoles that game came from.
 */
const KNOWN_PORTS: {
  match: RegExp;
  game: string;
  systems: LibretroSystem[];
}[] = [
  {
    match: /^unleashedrecomp\.exe$/i,
    game: 'Sonic Unleashed',
    systems: ['xbox360', 'ps3'],
  },
  {
    match: /^marathonrecomp\.exe$|\bp(roject)?[- ]?06\b/i,
    game: 'Sonic the Hedgehog',
    systems: ['xbox360', 'ps3'],
  },
  {
    match: /^shadowrecomp\.exe$/i,
    game: 'Shadow the Hedgehog',
    systems: ['gamecube'],
  },
  {
    match: /^sonic3air\.exe$|\bsonic 3 a\.?i\.?r\b/i,
    game: 'Sonic the Hedgehog 3',
    systems: ['genesis'],
  },
  {
    match: /^2ship\.exe$|\b2 ship 2 harkinian\b|^zelda64recompiled\.exe$/i,
    game: "The Legend of Zelda: Majora's Mask",
    systems: ['n64'],
  },
  {
    match: /^soh\.exe$|\bship of harkinian\b/i,
    game: 'The Legend of Zelda: Ocarina of Time',
    systems: ['n64'],
  },
  { match: /^sm64coopdx\.exe$/i, game: 'Super Mario 64', systems: ['n64'] },
];

/**
 * What a program may be a port of: the name keys to look up, on which
 * consoles, and whether it's a known port. Any other program is looked up
 * by its name, and by its name before a bracket ("Sonic Unleashed (PC)").
 */
export function portLookup(program: { name: string; target: string }) {
  const exe = path.win32.basename(program.target);
  const known = KNOWN_PORTS.find(
    ({ match }) => match.test(exe) || match.test(program.name),
  );
  const names = known
    ? [known.game]
    : [program.name, program.name.split(' (')[0]];
  return {
    keys: [...new Set(names.map(nameKey))].filter((key) => key !== null),
    // Sharpest first, as for any other program.
    systems: known
      ? PORT_SYSTEMS.filter((system) => known.systems.includes(system))
      : PORT_SYSTEMS,
    known: Boolean(known),
  };
}

/**
 * The serials a console's DAT index files the named games under, USA
 * releases first.
 */
export function datSerials(index: Map<string, string[]>, names: string[]) {
  const serials: string[] = [];
  for (const name of namesToTry(names)) {
    for (const [key, games] of index) {
      if (!isNameKey(key) && games.includes(name)) serials.push(key);
    }
  }
  return [...new Set(serials)];
}

/**
 * Where a port's cover may be on one console, best first: the IDs a sharper
 * source files it under, from the game's serials in the DAT (bare, as the
 * index keeps them), then libretro's thumbnail by name.
 */
export function portCoverKeys(
  system: LibretroSystem,
  key: string,
  serials: string[],
): string[] {
  const ids = serials.flatMap((serial): string[] => {
    // BLUS30244 is GameTDB's ID as it is.
    if (system === 'ps3') return /^[A-Z]{4}\d{5}$/.test(serial) ? [serial] : [];
    if (system === 'wiiu') return /^[A-Z0-9]{6}$/.test(serial) ? [serial] : [];
    // NTR-ADME-USA and CTR-P-AREE carry GameTDB's four-letter code.
    const code =
      system === 'nds'
        ? /^(?:NTR|TWL)([A-Z0-9]{4})/.exec(serial)?.[1]
        : system === 'n3ds'
          ? /^[CK]TR[A-Z]([A-Z0-9]{4})$/.exec(serial)?.[1]
          : undefined;
    if (code) return [code];
    // SE-2066: the title ID's maker letters, then its number.
    const xbox = system === 'xbox360' && /^([A-Z]{2})(\d{1,5})$/.exec(serial);
    if (!xbox || Number(xbox[2]) > 0xffff) return [];
    const id =
      ((xbox[1].charCodeAt(0) << 24) |
        (xbox[1].charCodeAt(1) << 16) |
        Number(xbox[2])) >>>
      0;
    return [id.toString(16).padStart(8, '0')];
  });
  // Each ID is tried in several regions and sizes; two releases are enough,
  // the US one first: GameTDB has US art for nearly every game, and often
  // none for an Asian release.
  return [
    ...[...new Set(ids)]
      .sort((a, b) => region(system, a) - region(system, b))
      .slice(0, 2)
      .map((id) => `${GAMETDB_NAMES[system] ?? system}/${id}`),
    `${system}/${key}`,
  ];
}

/** How likely GameTDB has an ID's art: US releases, then European. */
function region(system: LibretroSystem, id: string) {
  // BLUS30244: third letter; ADME (DS, 3DS): fourth; Wii U AMKE01: fourth.
  const letter = system === 'ps3' ? id[2] : id[3];
  const order = system === 'ps3' ? 'UE' : 'EP';
  const at = order.indexOf(letter);
  return at === -1 ? order.length : at;
}

/** GameTDB's names for consoles whose own IDs differ. */
const GAMETDB_NAMES: Partial<Record<LibretroSystem, string>> = {
  nds: 'ds',
  n3ds: '3ds',
};
