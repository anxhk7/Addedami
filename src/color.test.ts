import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  accentSurface,
  contrast,
  DARK_TEXT,
  isHexColor,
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
