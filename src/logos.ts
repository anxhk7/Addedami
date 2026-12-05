import type { SystemId } from './emulators.ts';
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
import ps1 from './assets/systems/ps1.svg';
import ps2 from './assets/systems/ps2.svg';
import psp from './assets/systems/psp.svg';
import snes from './assets/systems/snes.svg';
import wii from './assets/systems/wii.svg';
import wiiu from './assets/systems/wiiu.svg';
import xbox360 from './assets/systems/xbox360.svg';

/**
 * Each console's logo, shown beside the emulators that play it. A console
 * without one here is shown by name.
 */
export const LOGOS: Partial<Record<SystemId, string>> = {
  gamecube,
  wii,
  wiiu,
  nes,
  snes,
  n64,
  gb,
  gbc,
  gba,
  nds,
  n3ds,
  ps1,
  ps2,
  psp,
  xbox360,
  genesis,
  jaguar,
};
