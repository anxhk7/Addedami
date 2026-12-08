import type { Rect } from './spatial.ts';

/** How a list is laid out: one line, one column, or wrapping columns. */
export type Layout = 'row' | 'column' | 'grid';

/**
 * Where something dragged to (x, y) lands among the `others`, in reading
 * order: how many of them come before that point.
 */
export function dropAt(
  others: Rect[],
  x: number,
  y: number,
  layout: Layout,
): number {
  return others.filter((rect) => {
    const left = (rect.left + rect.right) / 2 < x;
    const above = (rect.top + rect.bottom) / 2 < y;
    if (layout === 'row') return left;
    if (layout === 'column') return above;
    // A line above, or earlier on the same line.
    return rect.bottom <= y || (rect.top <= y && left);
  }).length;
}
