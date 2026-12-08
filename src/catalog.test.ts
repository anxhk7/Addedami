import assert from 'node:assert/strict';
import test from 'node:test';
import { catalogEdits } from './catalog.ts';

test('paired edits roll a completed write back and the next edit uses the saved state', async () => {
  let memory = { library: ['a'], folders: ['f'] };
  const disk = { ...memory };
  let refuse = true;
  let journal: typeof memory | null = null;
  const edit = catalogEdits(
    () => memory,
    (next) => {
      memory = next;
    },
    async (next) => {
      disk.library = next;
    },
    async (next) => {
      if (refuse) throw Error('disk full');
      disk.folders = next;
    },
    async (before) => {
      journal = before;
    },
    async () => {
      journal = null;
    },
  );
  const remove = () => edit(() => ({ library: [], folders: ['excluded'] }));
  await assert.rejects(remove(), /disk full/);
  assert.deepEqual(disk, { library: ['a'], folders: ['f'] });
  assert.deepEqual(memory, disk);
  assert.equal(journal, null);
  refuse = false;
  await Promise.all([
    remove(),
    edit((now) => ({ ...now, library: [...now.library, 'b'] })),
  ]);
  assert.deepEqual(memory, { library: ['b'], folders: ['excluded'] });
  assert.deepEqual(disk, memory);
  assert.equal(journal, null);
});
