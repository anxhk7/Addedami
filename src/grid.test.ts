import assert from 'node:assert/strict';
import { test } from 'node:test';
import { gridStep, tilesInView } from './grid.ts';

test('a grid draws the rows in view and a few either side', () => {
  const view = { rowHeight: 100, columns: 5, count: 550, around: 2 };
  assert.deepEqual(tilesInView({ ...view, from: 0, to: 450 }), {
    start: 0,
    end: 35,
  });
  assert.deepEqual(tilesInView({ ...view, from: 1000, to: 1450 }), {
    start: 40,
    end: 85,
  });
  // Near the end, and scrolled above the grid.
  assert.deepEqual(tilesInView({ ...view, from: 10_800, to: 11_250 }), {
    start: 530,
    end: 550,
  });
  assert.deepEqual(tilesInView({ ...view, from: -300, to: 150 }), {
    start: 0,
    end: 20,
  });
});

test('arrows move by tile and by row, and stop at the edges', () => {
  // Three columns, eight tiles: the last row holds 6 and 7.
  const step = (at: number, key: string) => gridStep(at, key, 3, 8);
  assert.equal(step(4, 'ArrowLeft'), 3);
  assert.equal(step(3, 'ArrowLeft'), null);
  assert.equal(step(4, 'ArrowRight'), 5);
  assert.equal(step(5, 'ArrowRight'), null);
  assert.equal(step(7, 'ArrowRight'), null);
  assert.equal(step(4, 'ArrowUp'), 1);
  assert.equal(step(1, 'ArrowUp'), null);
  assert.equal(step(1, 'ArrowDown'), 4);
  assert.equal(step(5, 'ArrowDown'), 7);
  assert.equal(step(6, 'ArrowDown'), null);
  assert.equal(step(4, 'Enter'), null);
});
