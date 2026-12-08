import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  isSettingKey,
  isSettingValue,
  MAX_KEYS,
  MAX_VALUE,
  parseSettings,
  themeOf,
  withSetting,
} from './settings.ts';

test('only the app settings are keys', () => {
  for (const key of [
    'addedami.accent',
    'addedami.pages',
    'addedami.open',
    'addedami.libraryView',
    'addedami.getStarted',
    'addedami.view.games',
    'addedami.view.page-1_a',
    'addedami.librarySort',
    'addedami.sort.games',
  ]) {
    assert.ok(isSettingKey(key), key);
  }
  for (const key of [
    'addedami.view.',
    'addedami.view.a/b',
    'addedami.sort.',
    'addedami.sorts.games',
    `addedami.view.${'a'.repeat(65)}`,
    'addedami.other',
    '__proto__',
    'accent',
    7,
  ]) {
    assert.ok(!isSettingKey(key), String(key));
  }
});

test('values are strings of bounded size', () => {
  assert.ok(isSettingValue('#102440'));
  assert.ok(isSettingValue('x'.repeat(MAX_VALUE)));
  assert.ok(!isSettingValue('x'.repeat(MAX_VALUE + 1)));
  assert.ok(!isSettingValue({}));
  assert.ok(!isSettingValue(null));
});

test('setting one keeps the others, and refuses non-settings', () => {
  const one = withSetting(null, 'addedami.accent', '#102440');
  assert.deepEqual(one, { 'addedami.accent': '#102440' });
  assert.deepEqual(withSetting(one, 'addedami.open', 'page-games'), {
    'addedami.accent': '#102440',
    'addedami.open': 'page-games',
  });
  assert.equal(withSetting(one, 'other', 'x'), null);
  assert.equal(withSetting(one, 'addedami.open', 1), null);
});

test('no new keys past the limit, but existing ones still change', () => {
  const full = Object.fromEntries(
    Array.from({ length: MAX_KEYS }, (_, i) => [`addedami.view.p${i}`, 'grid']),
  );
  assert.equal(withSetting(full, 'addedami.accent', '#102440'), null);
  assert.equal(
    withSetting(full, 'addedami.view.p0', 'coverflow')?.['addedami.view.p0'],
    'coverflow',
  );
});

test('a settings file keeps its settings and drops the rest', () => {
  assert.deepEqual(
    parseSettings(
      JSON.stringify({
        'addedami.accent': '#102440',
        'addedami.view.games': 'coverflow',
        'addedami.open': 1,
        other: 'x',
      }),
    ),
    { 'addedami.accent': '#102440', 'addedami.view.games': 'coverflow' },
  );
  assert.deepEqual(parseSettings('{"__proto__": "x"}'), {});
  assert.throws(() => parseSettings('[]'));
  assert.throws(() => parseSettings('null'));
  assert.throws(() => parseSettings('not json'));
});

test('a theme is saved, and anything else follows Windows', () => {
  assert.equal(themeOf({ 'addedami.theme': 'dark' }), 'dark');
  assert.equal(themeOf({ 'addedami.theme': 'Dark' }), 'system');
  assert.equal(themeOf({}), 'system');
  assert.equal(themeOf(null), 'system');
  assert.ok(withSetting(null, 'addedami.theme', 'light'));
});
