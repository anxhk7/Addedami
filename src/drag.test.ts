import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dropAt } from './drag.ts';

const box = (left: number, top: number) => ({
  left,
  top,
  right: left + 100,
  bottom: top + 40,
});

test('along a line, an item lands after those left of the pointer', () => {
  const tabs = [box(0, 0), box(110, 0), box(220, 0)];
  assert.equal(dropAt(tabs, 10, 0, 'row'), 0);
  assert.equal(dropAt(tabs, 100, 500, 'row'), 1);
  assert.equal(dropAt(tabs, 900, 0, 'row'), 3);
});

test('down a column, after those above the pointer', () => {
  const rows = [box(0, 0), box(0, 50)];
  assert.equal(dropAt(rows, 999, 5, 'column'), 0);
  assert.equal(dropAt(rows, 0, 45, 'column'), 1);
  assert.equal(dropAt(rows, 0, 99, 'column'), 2);
});

test('in columns that wrap, in reading order', () => {
  const rows = [box(0, 0), box(110, 0), box(0, 50)];
  assert.equal(dropAt(rows, 10, 10, 'grid'), 0);
  assert.equal(dropAt(rows, 90, 10, 'grid'), 1);
  assert.equal(dropAt(rows, 200, 10, 'grid'), 2);
  assert.equal(dropAt(rows, 10, 70, 'grid'), 2);
  assert.equal(dropAt(rows, 90, 70, 'grid'), 3);
});
