import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DEAD_ZONE, hoverSpeed, MAX_SPEED } from './flow.ts';

test('hovering the middle holds still', () => {
  assert.equal(hoverSpeed(0), 0);
  assert.equal(hoverSpeed(DEAD_ZONE), 0);
  assert.equal(hoverSpeed(-DEAD_ZONE), 0);
});

test('speed follows the pointer side and grows toward the edge', () => {
  assert.ok(hoverSpeed(0.5) > 0);
  assert.ok(hoverSpeed(-0.5) < 0);
  assert.equal(hoverSpeed(-0.6), -hoverSpeed(0.6));
  assert.ok(hoverSpeed(0.9) > hoverSpeed(0.6));
  assert.equal(hoverSpeed(1), MAX_SPEED);
  assert.equal(hoverSpeed(5), MAX_SPEED);
});
