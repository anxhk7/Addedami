import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  due,
  held,
  REPEAT_AFTER,
  REPEAT_EVERY,
  type Action,
  type Pad,
} from './gamepad.ts';

function pad(pressed: number[], axes = [0, 0], mapping = 'standard'): Pad {
  return {
    mapping,
    buttons: Array.from({ length: 17 }, (_, i) => ({
      pressed: pressed.includes(i),
    })),
    axes,
  };
}

test('buttons map by position', () => {
  assert.deepEqual(
    [...held([pad([0, 1, 2, 3, 4, 5, 9])])],
    ['accept', 'back', 'more', 'view', 'previous', 'next', 'settings'],
  );
  assert.deepEqual([...held([pad([12, 15])])], ['up', 'right']);
});

test('the stick moves along its stronger axis past half way', () => {
  assert.deepEqual([...held([pad([], [0.4, 0.2])])], []);
  assert.deepEqual([...held([pad([], [0.9, 0.6])])], ['right']);
  assert.deepEqual([...held([pad([], [-0.3, -0.7])])], ['up']);
});

test('pads in another layout, and empty slots, are skipped', () => {
  assert.deepEqual([...held([null, pad([0], [0, 0], '')])], []);
  assert.deepEqual([...held([null, pad([1])])], ['back']);
});

test('a press fires once; a held direction repeats', () => {
  const timers = new Map<Action, number>();
  const run = (now: Action[], time: number) =>
    due(timers, new Set(now), time, true);
  assert.deepEqual(run(['accept', 'down'], 0), ['accept', 'down']);
  assert.deepEqual(run(['accept', 'down'], REPEAT_AFTER - 1), []);
  assert.deepEqual(run(['accept', 'down'], REPEAT_AFTER), ['down']);
  assert.deepEqual(run(['accept', 'down'], REPEAT_AFTER + 50), []);
  assert.deepEqual(run(['accept', 'down'], REPEAT_AFTER + REPEAT_EVERY), [
    'down',
  ]);
  // Released and pressed again: fires at once.
  assert.deepEqual(run([], 1000), []);
  assert.deepEqual(run(['accept'], 1010), ['accept']);
});

test('held while the window was behind: ignored until released', () => {
  const timers = new Map<Action, number>();
  assert.deepEqual(due(timers, new Set(['accept']), 0, false), []);
  assert.deepEqual(due(timers, new Set(['accept']), 500, true), []);
  assert.deepEqual(due(timers, new Set(['accept']), 5000, true), []);
  assert.deepEqual(due(timers, new Set(), 5100, true), []);
  assert.deepEqual(due(timers, new Set(['accept']), 5200, true), ['accept']);
  // A direction held as the window loses focus stops repeating.
  due(timers, new Set(['down']), 6000, true);
  assert.deepEqual(due(timers, new Set(['down']), 6100, false), []);
  assert.deepEqual(due(timers, new Set(['down']), 9000, true), []);
});
