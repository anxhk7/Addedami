/** Distance from the center case to its neighbor, in case widths. */
export const FIRST_GAP = 0.8;
/** Distance between cases past the first neighbor, in case widths. */
export const GAP = 0.58;
/** Height of the reflection under the cases, in case widths. */
export const REFLECTION = 0.16;
/** Room above the center case, in case widths. */
const HEADROOM = 0.06;
/** The widest a case gets, in px. */
const MAX_CASE = 300;
/** The stage height at which cases reach full size; more is empty room. */
export const MAX_STAGE = MAX_CASE * (1.5 + REFLECTION + HEADROOM);

/**
 * Sizes cover flow for a stage. Cases are 2:3 and sized by the stage's height,
 * which holds a case, its reflection under it and a little room above, so a
 * wider window shows more of them instead of bigger ones. `reach` is how
 * many slots each side to draw: enough to touch the stage's edges plus one
 * peeking in, and no more, since every drawn case costs frame time. The
 * perspective deepens with width so the outermost cases on a very wide stage
 * still read as cases rather than slivers.
 */
export function coverLayout(stageWidth: number, stageHeight: number) {
  const caseWidth = Math.min(
    MAX_CASE,
    Math.max(60, stageHeight / (1.5 + REFLECTION + HEADROOM)),
  );
  const room = stageWidth / 2 - caseWidth * FIRST_GAP;
  const reach = 1 + Math.max(0, Math.ceil(room / (caseWidth * GAP))) + 1;
  const perspective = Math.max(1500, stageWidth * 1.1);
  return { caseWidth, reach, perspective };
}

/**
 * A case's width, in case widths, for art of the given shape (width over
 * height). Taller than 2:3, it narrows and keeps the standard height, so it
 * never outgrows the stage. Wider, it keeps the standard case's area: a 3:2
 * card at the height of a 2:3 box would be wider than three cases, and at
 * its width a sliver.
 */
export const caseScale = (shape = 2 / 3) =>
  shape <= 2 / 3 ? shape * 1.5 : Math.sqrt(shape * 1.5);

/**
 * How many slots from the middle a point is, given `x` case widths from the
 * middle: where the cases are drawn, run backwards.
 */
export function slotAt(x: number): number {
  const far = Math.abs(x);
  const slots =
    far <= FIRST_GAP ? far / FIRST_GAP : 1 + (far - FIRST_GAP) / GAP;
  return Math.sign(x) * slots;
}

/** Wheel travel that moves one cover, for a touchpad's small deltas. */
const WHEEL_STEP = 60;

/**
 * Covers to move for a wheel event, and the travel left over. A mouse
 * notch (100px in Chromium) moves exactly one: counted as travel, it left
 * 40px over and every other notch moved two.
 */
export function wheelSteps(carried: number, delta: number) {
  if (Math.abs(delta) >= WHEEL_STEP)
    return { steps: Math.sign(delta), left: 0 };
  const travel = carried + delta;
  const steps = Math.trunc(travel / WHEEL_STEP);
  return { steps, left: travel - steps * WHEEL_STEP };
}
