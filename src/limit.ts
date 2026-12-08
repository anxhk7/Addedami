/**
 * Runs work at most `max` at a time; the rest wait their turn, in order.
 * A finished one hands its turn straight on, so none can slip in between.
 */
export function limiter(max: number) {
  let active = 0;
  const waiting: (() => void)[] = [];
  return async <T>(work: () => Promise<T>): Promise<T> => {
    if (active < max) active++;
    else await new Promise<void>((go) => waiting.push(go));
    try {
      return await work();
    } finally {
      const next = waiting.shift();
      if (next) next();
      else active--;
    }
  };
}

/**
 * A response's body, or null once it passes `max` bytes: stopped there, so
 * a huge reply is never held whole.
 */
export async function bodyUpTo(
  response: Response,
  max: number,
): Promise<Buffer | null> {
  if (Number(response.headers.get('content-length')) > max) return null;
  const reader = response.body?.getReader();
  if (!reader) return Buffer.alloc(0);
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return Buffer.concat(chunks);
    size += value.length;
    if (size > max) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
}
