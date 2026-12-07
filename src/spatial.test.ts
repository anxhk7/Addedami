import assert from 'node:assert/strict';
import { test } from 'node:test';
import { nearest, type Rect } from './spatial.ts';

const box = (left: number, top: number, width = 100, height = 100): Rect => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
});

// Three columns of 100px tiles, 20px apart; the last row has one tile.
const grid = [
  box(0, 0),
  box(120, 0),
  box(240, 0),
  box(0, 120),
  box(120, 120),
  box(240, 120),
  box(0, 240),
];

test('steps to the neighbouring tile in each direction', () => {
  const middle = grid[4];
  assert.equal(nearest(middle, grid, 'left'), 3);
  assert.equal(nearest(middle, grid, 'right'), 5);
  assert.equal(nearest(middle, grid, 'up'), 1);
  assert.equal(nearest(middle, grid, 'down'), 6);
});

test('nothing past the edge', () => {
  assert.equal(nearest(grid[2], grid, 'right'), -1);
  assert.equal(nearest(grid[0], grid, 'up'), -1);
  assert.equal(nearest(grid[6], grid, 'down'), -1);
});

test('a nearer control a little off the column beats a far one in it', () => {
  const field = box(112, 485, 187, 37);
  const checkbox = box(59, 438, 13, 13);
  const colorWell = box(145, 284, 48, 48);
  assert.equal(nearest(field, [colorWell, checkbox], 'up'), 1);
});

test('left and right stay within 45° of the row', () => {
  const gear = box(361, -200, 44, 44);
  assert.equal(nearest(grid[2], [gear], 'right'), -1);
  assert.equal(nearest(grid[2], [box(400, 120, 40, 40)], 'right'), 0);
});

test('up and down reach a control well off to the side', () => {
  const tab = box(0, 0, 100, 40);
  const addButton = box(200, 70, 130, 40);
  assert.equal(nearest(tab, [addButton], 'down'), 0);
});

test('a button drawn over another is not a step from it', () => {
  const tile = box(0, 0);
  const more = box(63, 7, 30, 30);
  assert.equal(nearest(tile, [more, box(120, 0)], 'right'), 1);
  assert.equal(nearest(more, [tile], 'left'), -1);
});

test('a tie goes to the one most nearly in line', () => {
  const tab = box(200, 0, 100, 40);
  const below = [box(0, 100), box(180, 100), box(400, 100)];
  assert.equal(nearest(tab, below, 'down'), 1);
});
