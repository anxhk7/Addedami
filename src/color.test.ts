import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  accentSurface,
  contrast,
  DARK_TEXT,
  isHexColor,
  mainColor,
  mix,
  SHEEN,
  textOn,
} from './color.ts';

test('text on an accent surface always reaches 4.5:1, sheen included', () => {
  const accents = [
    '#102440',
    '#1683c0',
    '#3a8a2c',
    '#cf5a17',
    '#9b3fa8',
    '#4b5563',
    '#ffd400',
    '#ffffff',
    '#000000',
    '#808080',
    '#00ff00',
    '#ff0000',
  ];
  for (const accent of accents) {
    const { surface, text } = accentSurface(accent);
    const worst = text === DARK_TEXT ? surface : mix(surface, '#ffffff', SHEEN);
    assert.ok(contrast(text, worst) >= 4.5, `${accent} -> ${surface}`);
  }
});

test('the default navy needs no adjustment', () => {
  assert.equal(accentSurface('#102440').surface, '#102440');
});

test('dark accents get white text, light accents get dark text', () => {
  assert.equal(textOn('#102440'), '#ffffff');
  assert.equal(textOn('#9b3fa8'), '#ffffff');
  assert.equal(textOn('#ffd400'), DARK_TEXT);
  assert.equal(textOn('#ffffff'), DARK_TEXT);
});

test('isHexColor only accepts #rrggbb', () => {
  assert.equal(isHexColor('#102440'), true);
  assert.equal(isHexColor('#ABCDEF'), true);
  assert.equal(isHexColor('#fff'), false);
  assert.equal(isHexColor('red'), false);
  assert.equal(isHexColor('#102440; color: red'), false);
  assert.equal(isHexColor(null), false);
});

test("an icon's main color is its most common hue, else its gray", () => {
  // BGRA pixels, each given as [r, g, b] or [r, g, b, alpha].
  const icon = (...pixels: number[][]) =>
    Uint8Array.from(pixels.flatMap(([r, g, b, a = 255]) => [b, g, r, a]));
  const white = [255, 255, 255];
  const red = [200, 20, 20];
  const blue = [20, 40, 220];
  assert.equal(mainColor(icon(white, white, white, red)), '#c81414');
  // More red than blue: red, not a purple between them.
  assert.equal(mainColor(icon(red, red, blue)), '#c81414');
  // Hardly any color: the average.
  assert.equal(
    mainColor(icon(...Array(40).fill([100, 100, 100]), [110, 100, 60])),
    '#646463',
  );
  // See-through pixels don't count.
  assert.equal(mainColor(icon(red, [20, 40, 220, 100])), '#c81414');
  assert.equal(mainColor(icon([255, 0, 0, 0])), null);
  assert.equal(mainColor(new Uint8Array()), null);
});
