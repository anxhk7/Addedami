import assert from 'node:assert/strict';
import { test } from 'node:test';
import { coverLayout, FIRST_GAP, GAP } from './coverflow-layout.ts';

test('cases are sized by height, within limits', () => {
  assert.equal(coverLayout(1000, 500).caseWidth, 220);
  assert.equal(coverLayout(1000, 100).caseWidth, 110);
  assert.equal(coverLayout(1000, 2000).caseWidth, 300);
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
