import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  caseScale,
  coverLayout,
  FIRST_GAP,
  GAP,
  MAX_STAGE,
  REFLECTION,
  slotAt,
  wheelSteps,
} from './coverflow-layout.ts';

test('a point on the stage is the slot drawn there', () => {
  assert.equal(slotAt(0), 0);
  assert.equal(slotAt(FIRST_GAP), 1);
  assert.equal(Math.round(slotAt(-FIRST_GAP - GAP) * 1000), -2000);
  assert.equal(slotAt(FIRST_GAP / 2), 0.5);
});

test('cases are sized by height, within limits', () => {
  const { caseWidth } = coverLayout(1000, 400);
  assert.ok(caseWidth * (1.5 + REFLECTION) < 400, 'case and reflection fit');
  assert.ok(caseWidth * (1.5 + REFLECTION) > 380, 'with little to spare');
  assert.equal(coverLayout(1000, 50).caseWidth, 60);
  assert.equal(coverLayout(1000, 2000).caseWidth, 300);
  // The stage stops growing where cases do.
  assert.equal(coverLayout(1000, MAX_STAGE).caseWidth, 300);
  assert.ok(coverLayout(1000, MAX_STAGE - 10).caseWidth < 300);
  assert.equal(
    coverLayout(800, 500).caseWidth,
    coverLayout(3000, 500).caseWidth,
  );
});

test('a wider stage draws more cases, reaching past both edges', () => {
  for (const width of [600, 1300, 2500, 3800]) {
    const { caseWidth, reach } = coverLayout(width, 600);
    const outermost = caseWidth * (FIRST_GAP + (reach - 1) * GAP);
    assert.ok(outermost > width / 2, `${width}px: last case inside the edge`);
  }
  assert.ok(coverLayout(2500, 600).reach > coverLayout(1300, 600).reach);
});

test('a narrow stage still draws the neighbors', () => {
  assert.ok(coverLayout(100, 600).reach >= 2);
});

test('a case keeps the standard height when tall, the standard area when wide', () => {
  const area = (shape: number) => caseScale(shape) ** 2 / shape;
  assert.equal(caseScale(), 1);
  assert.equal(caseScale(0.55), 0.55 * 1.5);
  for (const shape of [0.8, 1, 1.13, 1.5]) {
    assert.ok(Math.abs(area(shape) - 1.5) < 1e-9, String(shape));
  }
  // A 3:2 card: one and a half cases wide, two-thirds of a case's height.
  assert.ok(Math.abs(caseScale(1.5) - 1.5) < 1e-9);
});

test('a mouse notch moves one cover; a touchpad adds up', () => {
  let left = 0;
  for (let notch = 0; notch < 5; notch++) {
    const step = wheelSteps(left, 100);
    assert.equal(step.steps, 1);
    left = step.left;
  }
  assert.deepEqual(wheelSteps(0, -100), { steps: -1, left: 0 });
  assert.deepEqual(wheelSteps(0, 20), { steps: 0, left: 20 });
  assert.deepEqual(wheelSteps(50, 20), { steps: 1, left: 10 });
  assert.deepEqual(wheelSteps(-50, -20), { steps: -1, left: -10 });
});
