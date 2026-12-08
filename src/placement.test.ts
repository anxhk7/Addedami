import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parsePlacement, placeWindow } from './placement.ts';

const min = { width: 760, height: 520 };
const left = { x: 0, y: 0, width: 1920, height: 1040 };
const right = { x: 1920, y: 0, width: 2560, height: 1400 };

test('window.json is read only when it holds a placement', () => {
  const saved = { x: -8, y: 10, width: 1100, height: 720, maximized: true };
  assert.deepEqual(parsePlacement(JSON.stringify(saved)), saved);
  assert.equal(parsePlacement('not json'), null);
  assert.equal(parsePlacement('null'), null);
  assert.equal(parsePlacement(JSON.stringify({ ...saved, width: 0 })), null);
  assert.equal(parsePlacement(JSON.stringify({ ...saved, x: 1.5 })), null);
  assert.equal(
    parsePlacement(JSON.stringify({ ...saved, maximized: 'yes' })),
    null,
  );
});

test('a window opens back where it was, on the screen it was on', () => {
  const saved = { x: 2000, y: 100, width: 1200, height: 800 };
  assert.deepEqual(placeWindow(saved, [left, right], min), saved);
});

test('a window that no longer fits is made to fit its screen', () => {
  // Half off the right edge, and taller than the screen now is.
  assert.deepEqual(
    placeWindow({ x: 1500, y: 200, width: 1000, height: 1300 }, [left], min),
    { x: 920, y: 0, width: 1000, height: 1040 },
  );
});

test('a window whose screen is gone opens at the default place', () => {
  assert.equal(
    placeWindow({ x: 2000, y: 100, width: 1200, height: 800 }, [left], min),
    null,
  );
});
