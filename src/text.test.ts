import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cueDataFile } from './discs.ts';
import { decodeText } from './text.ts';

const cue = 'FILE "Café.bin" BINARY\r\n  TRACK 01 MODE2/2352\r\n';

test('decodeText reads UTF-8, with or without its mark', () => {
  const bytes = Buffer.from(cue, 'utf8');
  assert.equal(decodeText(bytes), cue);
  assert.equal(
    decodeText(Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), bytes])),
    cue,
  );
  assert.equal(cueDataFile(decodeText(bytes)), 'Café.bin');
});

test('decodeText reads UTF-16 by its mark', () => {
  const url = '[InternetShortcut]\r\nURL=steam://rungameid/220\r\n';
  const le = Buffer.concat([
    Buffer.from([0xff, 0xfe]),
    Buffer.from(url, 'utf16le'),
  ]);
  assert.equal(decodeText(le), url);
  const be = Buffer.from(le);
  be.swap16();
  assert.equal(decodeText(be), url);
});

test('decodeText falls back to Latin-1 for older sheets', () => {
  // "é" is 0xE9 there, which isn't valid UTF-8 on its own.
  assert.equal(decodeText(Buffer.from(cue, 'latin1')), cue);
});
