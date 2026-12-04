/** The middle of the stage where hovering doesn't move the row. */
export const DEAD_ZONE = 0.25;
/** Covers per second with the pointer at the very edge. */
export const MAX_SPEED = 8;

/**
 * How fast cover flow should travel while the pointer hovers, in covers per
 * second. `ratio` is the pointer's horizontal place on the stage, from -1 at
 * the left edge to 1 at the right. The middle holds still so the center cover
 * can be clicked; past it, speed grows with the square of the distance, so a
 * small move nudges and the far edge races.
 */
export function hoverSpeed(ratio: number): number {
  const reach = (Math.min(Math.abs(ratio), 1) - DEAD_ZONE) / (1 - DEAD_ZONE);
  if (reach <= 0) return 0;
  return Math.sign(ratio) * MAX_SPEED * reach * reach;
}
