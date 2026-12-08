import { dropAt, type Layout } from './drag.ts';

/** Movement past this is a drag, not a click. */
const SLACK = 6;
/** A finger holds this long first: moving at once is scrolling the bar. */
const HOLD = 350;
/** How near the scroll box's edge a dragged item scrolls it, in px. */
const EDGE = 40;
/** How far it scrolls each frame, in px. */
const SPEED = 9;

/**
 * Drags `item` to a new place among `items`, from a press on it. Pointer
 * events rather than HTML drag-and-drop, so touch works and no ghost image
 * is made. A `bar` runs sideways and scrolls under a swipe, so there a
 * finger holds first; elsewhere the press was on a handle. `scroller` is
 * scrolled when the item is held at its edges. `onDrop` gets the index to
 * move it to.
 */
export function dragToReorder(
  down: PointerEvent,
  item: HTMLElement,
  items: HTMLElement[],
  scroller: HTMLElement,
  onDrop: (to: number) => void,
  bar = false,
) {
  if (down.button !== 0) return;
  const from = items.indexOf(item);
  const others = items.filter((other) => other !== item);
  if (from < 0 || others.length === 0) return;
  const rects = items.map((other) => other.getBoundingClientRect());
  const layout: Layout = rects.every((rect) => rect.top === rects[0].top)
    ? 'row'
    : rects.every((rect) => rect.left === rects[0].left)
      ? 'column'
      : 'grid';
  const own = rects[from];
  // The item stays within the list, or the scroll box would grow after it.
  const reach = {
    left: Math.min(...rects.map((rect) => rect.left)) - own.left,
    right: Math.max(...rects.map((rect) => rect.right)) - own.right,
    top: Math.min(...rects.map((rect) => rect.top)) - own.top,
    bottom: Math.max(...rects.map((rect) => rect.bottom)) - own.bottom,
  };
  const start = { x: down.clientX, y: down.clientY };
  const scrolled = { x: scroller.scrollLeft, y: scroller.scrollTop };
  let point = start;
  let held = !bar || down.pointerType === 'mouse';
  let lifted = false;
  let to = from;
  let frame = 0;
  const hold = held
    ? 0
    : window.setTimeout(() => {
        held = true;
        lift();
      }, HOLD);

  function mark(at: number) {
    for (const other of others) delete other.dataset.drop;
    if (at === from) return;
    const before = others[at];
    const [target, side] = before
      ? [before, layout === 'column' ? 'top' : 'left']
      : [others[others.length - 1], layout === 'column' ? 'bottom' : 'right'];
    target.dataset.drop = side;
  }

  function place() {
    const clamp = (value: number, low: number, high: number) =>
      Math.max(low, Math.min(high, value));
    const x = point.x - start.x + scroller.scrollLeft - scrolled.x;
    const y = point.y - start.y + scroller.scrollTop - scrolled.y;
    item.style.translate = `${clamp(x, reach.left, reach.right)}px ${clamp(y, reach.top, reach.bottom)}px`;
    to = dropAt(
      others.map((other) => other.getBoundingClientRect()),
      point.x,
      point.y,
      layout,
    );
    mark(to);
  }

  function scroll() {
    const box = scroller.getBoundingClientRect();
    const toward = (at: number, low: number, high: number) =>
      at < low + EDGE ? -SPEED : at > high - EDGE ? SPEED : 0;
    const x = bar ? toward(point.x, box.left, box.right) : 0;
    const y = bar ? 0 : toward(point.y, box.top, box.bottom);
    if (x || y) {
      scroller.scrollBy(x, y);
      place();
    }
    frame = requestAnimationFrame(scroll);
  }

  function lift() {
    if (lifted) return;
    lifted = true;
    item.classList.add('lifted');
    place();
    frame = requestAnimationFrame(scroll);
  }

  function move(event: PointerEvent) {
    if (event.pointerId !== down.pointerId) return;
    point = { x: event.clientX, y: event.clientY };
    if (!lifted) {
      if (Math.hypot(point.x - start.x, point.y - start.y) < SLACK) return;
      if (!held) return end(false);
      lift();
    }
    place();
  }

  // The finger moves the item, not the bar, once it's picked up.
  const still = (event: TouchEvent) => {
    if (lifted) event.preventDefault();
  };
  const up = (event: PointerEvent) => {
    if (event.pointerId === down.pointerId) end(event.type === 'pointerup');
  };
  const escape = (event: KeyboardEvent) => {
    if (event.key !== 'Escape' || !lifted) return;
    event.preventDefault();
    end(false);
  };

  function end(drop: boolean) {
    clearTimeout(hold);
    cancelAnimationFrame(frame);
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    window.removeEventListener('pointercancel', up);
    window.removeEventListener('keydown', escape, true);
    item.removeEventListener('touchmove', still);
    if (!lifted) return;
    item.classList.remove('lifted');
    item.style.translate = '';
    for (const other of others) delete other.dataset.drop;
    // The click that ends a drag must not act on what was dragged.
    const swallow = (event: MouseEvent) => {
      event.preventDefault();
      event.stopPropagation();
    };
    const moved = Math.hypot(point.x - start.x, point.y - start.y) >= SLACK;
    if (moved) {
      window.addEventListener('click', swallow, true);
      setTimeout(() => window.removeEventListener('click', swallow, true));
    }
    if (drop && to !== from) onDrop(to);
  }

  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
  window.addEventListener('pointercancel', up);
  window.addEventListener('keydown', escape, true);
  item.addEventListener('touchmove', still, { passive: false });
}
