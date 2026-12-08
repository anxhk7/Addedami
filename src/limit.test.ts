import assert from 'node:assert/strict';
import { test } from 'node:test';
import { bodyUpTo, limiter } from './limit.ts';

test('limiter runs at most so many at once, in order', async () => {
  const limit = limiter(2);
  let running = 0;
  let most = 0;
  const order: number[] = [];
  await Promise.all(
    [1, 2, 3, 4, 5].map((n) =>
      limit(async () => {
        running++;
        most = Math.max(most, running);
        await new Promise((done) => setTimeout(done, 5));
        order.push(n);
        running--;
      }),
    ),
  );
  assert.equal(most, 2);
  assert.deepEqual(order, [1, 2, 3, 4, 5]);
  // A failure still hands its turn on.
  await assert.rejects(limit(() => Promise.reject(new Error('x'))));
  assert.equal(await limit(async () => 'next'), 'next');
});

test('bodyUpTo stops at the limit', async () => {
  const stream = (...parts: string[]) =>
    new Response(
      new ReadableStream({
        start(controller) {
          for (const part of parts) {
            controller.enqueue(new TextEncoder().encode(part));
          }
          controller.close();
        },
      }),
    );
  assert.equal((await bodyUpTo(stream('ab', 'cd'), 4))?.toString(), 'abcd');
  assert.equal(await bodyUpTo(stream('ab', 'cde'), 4), null);
  const told = new Response('abcde', {
    headers: { 'content-length': '5' },
  });
  assert.equal(await bodyUpTo(told, 4), null);
});
