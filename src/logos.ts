import type { SystemId } from './emulators.ts';
import atari2600 from './assets/systems/atari2600.svg';
import atari5200 from './assets/systems/atari5200.svg';
import atari7800 from './assets/systems/atari7800.svg';
import gamecube from './assets/systems/gamecube.svg';
import gb from './assets/systems/gb.svg';
import gba from './assets/systems/gba.svg';
import gbc from './assets/systems/gbc.svg';
import genesis from './assets/systems/genesis.svg';
import jaguar from './assets/systems/jaguar.svg';
import n3ds from './assets/systems/n3ds.svg';
import n64 from './assets/systems/n64.svg';
import nds from './assets/systems/nds.svg';
import nes from './assets/systems/nes.svg';
import snes from './assets/systems/snes.svg';
import wii from './assets/systems/wii.svg';

/** Each console's logo, shown beside the emulators that play it. */
export const LOGOS: Record<SystemId, string> = {
  gamecube,
  wii,
  nes,
  snes,
  n64,
  gb,
  gbc,
  gba,
  nds,
  n3ds,
  genesis,
  atari2600,
  atari5200,
  atari7800,
  jaguar,
};
