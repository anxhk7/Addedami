/**
 * The tiles a grid draws: the rows between `from` and `to` (px from the
 * grid's top) and `around` rows either side, as indexes [start, end).
 */
export function tilesInView(view: {
  from: number;
  to: number;
  rowHeight: number;
  columns: number;
  count: number;
  around: number;
}): { start: number; end: number } {
  const { rowHeight, columns, count, around } = view;
  const first = Math.max(0, Math.floor(view.from / rowHeight) - around);
  const last = Math.max(0, Math.ceil(view.to / rowHeight) + around);
  return {
    start: Math.min(count, first * columns),
    end: Math.min(count, last * columns),
  };
}

/**
 * Where an arrow key goes from tile `at` in a grid of `columns`, or null at
 * its edge, so the key can leave the grid. Down into a shorter last row
 * goes to its end.
 */
export function gridStep(
  at: number,
  key: string,
  columns: number,
  count: number,
): number | null {
  const row = (index: number) => Math.floor(index / columns);
  switch (key) {
    case 'ArrowLeft':
      return at % columns > 0 ? at - 1 : null;
    case 'ArrowRight':
      return at % columns < columns - 1 && at + 1 < count ? at + 1 : null;
    case 'ArrowUp':
      return at - columns >= 0 ? at - columns : null;
    case 'ArrowDown':
      return row(at) < row(count - 1)
        ? Math.min(at + columns, count - 1)
        : null;
    default:
      return null;
  }
}
