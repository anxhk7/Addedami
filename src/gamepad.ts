/** What a controller button asks the launcher to do. */
export type Action =
  | 'up'
  | 'down'
  | 'left'
  | 'right'
  | 'accept'
  | 'back'
  | 'more'
  | 'view'
  | 'previous'
  | 'next'
  | 'settings';

/** The parts of a browser `Gamepad` that are read. */
export type Pad = {
  mapping: string;
  buttons: readonly { pressed: boolean }[];
  axes: readonly number[];
};

// Standard layout, by position: Xbox A/B/X/Y, PlayStation ✕/○/□/△.
const BUTTONS: Record<number, Action> = {
  0: 'accept',
  1: 'back',
  2: 'more',
  3: 'view',
  4: 'previous',
  5: 'next',
  9: 'settings',
  12: 'up',
  13: 'down',
  14: 'left',
  15: 'right',
};
const STICK = 0.5;
export const REPEAT_AFTER = 400;
export const REPEAT_EVERY = 120;

/**
 * Actions held on any standard-layout pad. The left stick counts along its
 * stronger axis only, so a slightly diagonal push moves one way.
 */
export function held(pads: readonly (Pad | null)[]) {
  const actions = new Set<Action>();
  for (const pad of pads) {
    // Other layouts number their buttons differently.
    if (pad?.mapping !== 'standard') continue;
    pad.buttons.forEach((button, index) => {
      if (button.pressed && BUTTONS[index]) actions.add(BUTTONS[index]);
    });
    const [x = 0, y = 0] = pad.axes;
    if (Math.max(Math.abs(x), Math.abs(y)) < STICK) continue;
    if (Math.abs(x) > Math.abs(y)) actions.add(x > 0 ? 'right' : 'left');
    else actions.add(y > 0 ? 'down' : 'up');
  }
  return actions;
}

/**
 * Actions to run now. `timers` holds when each held action next fires and
 * is updated in place. A press fires at once; a held direction repeats.
 * While the window isn't in front nothing fires, and whatever is held then
 * stays ignored until released, so a button still down when a game exits
 * doesn't act on the launcher.
 */
export function due(
  timers: Map<Action, number>,
  now: Set<Action>,
  time: number,
  active: boolean,
) {
  for (const action of timers.keys()) {
    if (!now.has(action)) timers.delete(action);
  }
  const fire: Action[] = [];
  for (const action of now) {
    const at = timers.get(action);
    if (!active) {
      timers.set(action, Infinity);
    } else if (at === undefined || at <= time) {
      fire.push(action);
      const direction = ['up', 'down', 'left', 'right'].includes(action);
      const wait = at === undefined ? REPEAT_AFTER : REPEAT_EVERY;
      timers.set(action, direction ? time + wait : Infinity);
    }
  }
  return fire;
}
