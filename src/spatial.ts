export type Rect = { left: number; top: number; right: number; bottom: number };
export type Direction = 'up' | 'down' | 'left' | 'right';

/**
 * Index of the rect nearest `from` in `direction`, or -1 if none lies that
 * way. A candidate must lie wholly past `from`'s edge (1px slack), so a
 * button drawn over another, like a tile's ⋯, isn't a step from it. Sideways
 * offset counts twice the distance along, so the next control in a row or
 * column wins over one beside it, but a small checkbox just off the column
 * still beats a field far up it. Left and Right stay within 45° of the row,
 * so the last tile in a row doesn't step to a button far above it; Up and
 * Down don't, as the tabs, toolbar and page below them rarely line up.
 */
export function nearest(from: Rect, rects: Rect[], direction: Direction) {
  const across = direction === 'left' || direction === 'right';
  const sign = direction === 'right' || direction === 'down' ? 1 : -1;
  // [start, end] along the direction, flipped so forward is always larger.
  const along = (r: Rect) => {
    const [a, b] = across ? [r.left, r.right] : [r.top, r.bottom];
    return sign > 0 ? [a, b] : [-b, -a];
  };
  const side = (r: Rect) => (across ? [r.top, r.bottom] : [r.left, r.right]);
  const [, end] = along(from);
  const [fromLow, fromHigh] = side(from);
  let best = -1;
  let bestScore = Infinity;
  let bestCenter = Infinity;
  rects.forEach((rect, index) => {
    const [start] = along(rect);
    if (start < end - 1) return;
    const [low, high] = side(rect);
    const gap = Math.max(0, start - end);
    const offset = Math.max(0, low - fromHigh, fromLow - high);
    if (across && offset > gap) return;
    const score = gap + 2 * offset;
    // Ties go to the one most nearly in line.
    const center = Math.abs(low + high - fromLow - fromHigh);
    if (score < bestScore || (score === bestScore && center < bestCenter)) {
      best = index;
      bestScore = score;
      bestCenter = center;
    }
  });
  return best;
}
