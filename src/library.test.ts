import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cleanName, MAX_NAME, newEntry, parseLibrary } from './library.ts';

test('an .exe becomes an entry named after the file', () => {
  assert.deepEqual(newEntry('1', 'C:\\Games\\Celeste\\Celeste.exe'), {
    id: '1',
    name: 'Celeste',
    target: 'C:\\Games\\Celeste\\Celeste.exe',
    args: '',
    cwd: 'C:\\Games\\Celeste',
  });
});

test('a shortcut keeps its name, arguments and start folder', () => {
  const entry = newEntry('2', 'C:\\Users\\me\\Desktop\\My Game.lnk', {
    target: 'C:\\Program Files\\Game\\bin\\game.exe',
    args: '--fullscreen -profile "Player 1"',
    cwd: 'C:\\Program Files\\Game',
  });
  assert.equal(entry.name, 'My Game');
  assert.equal(entry.args, '--fullscreen -profile "Player 1"');
  assert.equal(entry.cwd, 'C:\\Program Files\\Game');
});

test('a shortcut with no start folder uses the program folder', () => {
  const entry = newEntry('3', 'C:\\Desktop\\Tool.lnk', {
    target: 'D:\\Tools\\tool.EXE',
    cwd: '',
  });
  assert.equal(entry.cwd, 'D:\\Tools');
});

test('rejects shortcuts that are not to an absolute .exe', () => {
  const lnk = 'C:\\Desktop\\x.lnk';
  assert.throws(() => newEntry('4', lnk, { target: '' }), /program file/);
  assert.throws(
    () => newEntry('4', lnk, { target: 'C:\\Docs\\notes.txt' }),
    /\.exe/,
  );
  assert.throws(() => newEntry('4', lnk, { target: 'game.exe' }), /\.exe/);
});

test('rejects .url shortcuts with a clear reason', () => {
  assert.throws(
    () => newEntry('5', 'C:\\Desktop\\Some Game.url'),
    /\.url\) aren't supported/,
  );
});

test('parseLibrary accepts valid entries and rejects anything else', () => {
  const entry = {
    id: '1',
    name: 'A',
    target: 'C:\\a.exe',
    args: '',
    cwd: 'C:\\',
    icon: '',
  };
  assert.deepEqual(parseLibrary(JSON.stringify([entry])), [entry]);
  assert.deepEqual(parseLibrary('[]'), []);
  assert.throws(() => parseLibrary('{}'));
  assert.throws(() => parseLibrary(JSON.stringify([{ ...entry, args: 1 }])));
  assert.throws(() => parseLibrary('not json'));
});

test('a typed name is tidied, capped, and never empty', () => {
  assert.equal(cleanName('  My\tGame\n 2 '), 'My Game 2');
  assert.equal(cleanName('a'.repeat(MAX_NAME + 20)), 'a'.repeat(MAX_NAME));
  assert.equal(cleanName('🎮'.repeat(MAX_NAME + 1)), '🎮'.repeat(MAX_NAME));
  assert.equal(cleanName('   '), null);
  assert.equal(cleanName('\u0000'), null);
  assert.equal(cleanName(42), null);
});
