/** Distance from the center case to its neighbor, in case widths. */
export const FIRST_GAP = 0.8;
/** Distance between cases past the first neighbor, in case widths. */
export const GAP = 0.58;

/**
 * Sizes cover flow for a stage. Cases are 2:3 and sized by the stage's height,
 * so a wider window shows more of them instead of bigger ones. `reach` is how
 * many slots each side to draw: enough to touch the stage's edges plus one
 * peeking in, and no more, since every drawn case costs frame time. The
 * perspective deepens with width so the outermost cases on a very wide stage
 * still read as cases rather than slivers.
 */
export function coverLayout(stageWidth: number, stageHeight: number) {
  // A case reaches 1.05 case widths above the stage's middle; 0.44 of the
  // height keeps it inside, so the floor stays below what a small window gives.
  const caseWidth = Math.min(300, Math.max(80, stageHeight * 0.44));
  const room = stageWidth / 2 - caseWidth * FIRST_GAP;
  const reach = 1 + Math.max(0, Math.ceil(room / (caseWidth * GAP))) + 1;
  const perspective = Math.max(1500, stageWidth * 1.1);
  return { caseWidth, reach, perspective };
}
