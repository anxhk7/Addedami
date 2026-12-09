import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type WheelEvent,
} from 'react';
import { flushSync } from 'react-dom';
import { initial, moveEntry, type Entry } from './library.ts';
import {
  EntryActions,
  menuPointOf,
  RenameField,
  type CoverChoice,
  type EntryMenu,
} from './actions.tsx';
import {
  caseScale,
  coverLayout,
  FIRST_GAP,
  GAP,
  MAX_STAGE,
  REFLECTION,
  slotAt,
  wheelSteps,
} from './coverflow-layout.ts';
import { CheckIcon, EntryIcon, PlayIcon } from './icons.tsx';
import type { Launching } from './sections.tsx';

/** Glide time constant in ms: quick, never floaty. */
const GLIDE = 65;
/** Width of one mini icon's slot in the strip under the cases, in px. */
const SLOT = 34;
/** Strip icons drawn either side of the frame: more than a wide screen's. */
const STRIP_REACH = 48;
/** How long a press on a mini icon lasts before it picks the game up. */
const HOLD = 350;
/** How near the strip's ends a carried icon scrolls it, in px. */
const EDGE = 36;
/** How fast the strip scrolls under a carried icon, in slots a second. */
const EDGE_SPEED = 12;
/** The same for a carried case, in the wider and slower row of cases. */
const STAGE_EDGE = 90;
const STAGE_SPEED = 5;
/** Movement past this picks a case up, or starts a swipe. */
const SLACK = 8;

/**
 * Eases a continuous position toward the target index. Every cover is placed
 * from its offset to this position, so the row travels along the arch itself
 * instead of cutting straight between slots, and a new target mid-glide just
 * redirects it.
 */
function useGlide(target: number) {
  const [position, setPosition] = useState(target);
  const current = useRef(target);
  useEffect(() => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
      current.current = target;
      setPosition(target);
      return;
    }
    let frame = 0;
    let last = performance.now();
    const step = (now: number) => {
      const eased =
        target + (current.current - target) * Math.exp(-(now - last) / GLIDE);
      last = now;
      current.current = Math.abs(eased - target) < 0.002 ? target : eased;
      setPosition(current.current);
      if (current.current !== target) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [target]);
  return position;
}

export function CoverFlow(props: {
  /** The page's name, for the carousel's label. */
  label: string;
  selected: number;
  setSelected: React.Dispatch<React.SetStateAction<number>>;
  library: Entry[];
  launching: Launching | null;
  /** The Play button's word for an entry: Play, or Open for a program. */
  verb: (entry: Entry) => string;
  onLaunch: (entry: Entry) => void;
  onRename: (entry: Entry, name: string) => void;
  onFlag: (entry: Entry, flag: 'favorite' | 'hidden', on: boolean) => void;
  onShowInFolder: (entry: Entry) => void;
  onCover: (entry: Entry, how: CoverChoice) => void;
  onRemove: (entry: Entry) => void;
  /** Left out on a sorted page: its games can't be picked up to move. */
  onMove?: (id: string, to: number) => void;
}) {
  const { library } = props;
  const { selected, setSelected } = props;
  const [renaming, setRenaming] = useState(false);
  // A game's case takes the shape of its box art once it loads.
  const [shapes, setShapes] = useState<Record<string, number>>({});
  // While the icon strip is dragged the row follows it between slots too, so
  // scrubbing glides instead of stepping; letting go settles on a case.
  const [scrub, setScrub] = useState<number | null>(null);
  const drag = useRef<{
    // Where the pointer went down; while carrying, where it is now.
    x: number;
    from: number;
    index: number;
    hold: number;
    // While carrying: where the row has scrolled to, the way it's
    // scrolling at an end (-1, 0, 1), and the frame doing it.
    at: number;
    edge: number;
    frame: number;
  } | null>(null);
  const strip = useRef<HTMLDivElement>(null);
  // A case pressed on, to pick up and move along the row.
  const grab = useRef<{
    pointer: number;
    x: number;
    y: number;
    // From the pointer to the case's middle, so it doesn't jump to it.
    offset: number;
    hold: number;
    lifted: boolean;
    moved: boolean;
  } | null>(null);
  // A game picked up to move, in the strip or by its case, and the slot it
  // would land in. `x` is set for a case: its middle, from the stage's.
  const [carry, setCarry] = useState<{
    id: string;
    from: number;
    to: number;
    x?: number;
  } | null>(null);
  const target = Math.min(selected, library.length - 1);
  const position = useGlide(scrub ?? target);
  const current = library[target];
  const state =
    props.launching?.id === current.id
      ? props.launching.started
        ? props.launching.handoff
          ? 'requested'
          : 'started'
        : 'starting'
      : null;
  const stage = useRef<HTMLDivElement>(null);
  const menu = useRef<EntryMenu>(null);
  const [layout, setLayout] = useState(() => coverLayout(0, 0));
  const wheel = useRef(0);

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) =>
      setLayout(coverLayout(entry.contentRect.width, entry.contentRect.height)),
    );
    observer.observe(stage.current!);
    return () => observer.disconnect();
  }, []);
  const swipe = useRef<{
    x: number;
    from: number;
    down: boolean;
    moved: boolean;
  } | null>(null);

  function move(step: number) {
    setSelected((index) =>
      Math.max(
        0,
        Math.min(
          library.length - 1,
          Math.min(index, library.length - 1) + step,
        ),
      ),
    );
  }

  function onKey(event: KeyboardEvent) {
    const steps: Record<string, number> = {
      ArrowLeft: -1,
      ArrowRight: 1,
      Home: -target,
      End: library.length - 1 - target,
    };
    if (event.key in steps) {
      event.preventDefault();
      move(steps[event.key]);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      // A held Enter repeats; only the press launches.
      if (!event.repeat) props.onLaunch(current);
    }
  }

  function onWheel(event: WheelEvent) {
    if (grab.current?.lifted) return;
    const { steps, left } = wheelSteps(
      wheel.current,
      event.deltaX || event.deltaY,
    );
    wheel.current = left;
    if (steps !== 0) move(steps);
  }

  // A finger or pen swiped across the cases pulls the row along, a case per
  // gap between cases, and lets go on the nearest. A tap still picks the case
  // tapped, or starts the one in the middle.
  function onStageDown(event: PointerEvent<HTMLDivElement>) {
    swipe.current = null;
    pressCase(event);
    if (event.pointerType === 'mouse') return;
    swipe.current = {
      x: event.clientX,
      from: position,
      down: true,
      moved: false,
    };
  }

  function onStageUp(event: PointerEvent<HTMLDivElement>) {
    if (releaseCase(event.type === 'pointerup')) return;
    if (!swipe.current) return;
    // Kept until the click that follows, which a swipe swallows.
    swipe.current.down = false;
    if (swipe.current.moved) setScrub(null);
  }

  // The mouse picks a case by clicking it; only a finger or pen drags the row.
  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (carryCase(event)) return;
    const pressed = swipe.current;
    if (!pressed?.down) return;
    const dx = event.clientX - pressed.x;
    if (!pressed.moved && Math.abs(dx) < SLACK) return;
    if (!pressed.moved) {
      pressed.moved = true;
      event.currentTarget.setPointerCapture(event.pointerId);
    }
    const at = Math.max(
      0,
      Math.min(
        library.length - 1,
        pressed.from - dx / (layout.caseWidth * GAP),
      ),
    );
    setScrub(at);
    setSelected(Math.round(at));
  }

  /** Where the stage's middle is on screen. */
  const middle = () => {
    const box = stage.current!.getBoundingClientRect();
    return box.left + box.width / 2;
  };

  function pressCase(event: PointerEvent<HTMLDivElement>) {
    const pressed = (event.target as Element).closest<HTMLElement>('.cover');
    if (!pressed || !props.onMove || library.length < 2 || event.button !== 0) {
      return;
    }
    const index = Number(pressed.dataset.index);
    const box = pressed.getBoundingClientRect();
    grab.current = {
      pointer: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      offset: box.left + box.width / 2 - event.clientX,
      lifted: false,
      moved: false,
      hold: window.setTimeout(() => liftCase(), HOLD),
    };
    drag.current = {
      x: event.clientX,
      from: position,
      index,
      hold: 0,
      at: position,
      edge: 0,
      frame: 0,
    };
  }

  function liftCase() {
    const held = grab.current;
    const pressed = drag.current;
    if (!held || !pressed) return;
    held.lifted = true;
    // A held finger carries the case instead of swiping the row.
    swipe.current = null;
    const { index } = pressed;
    setCarry({
      id: library[index].id,
      from: index,
      to: index,
      x: pressed.x + held.offset - middle(),
    });
  }

  /** True while the press is a case's: the row isn't swiped then. */
  function carryCase(event: PointerEvent<HTMLDivElement>) {
    const held = grab.current;
    if (!held || event.pointerId !== held.pointer) return false;
    const far =
      Math.hypot(event.clientX - held.x, event.clientY - held.y) >= SLACK;
    if (!held.lifted) {
      if (!far) return true;
      clearTimeout(held.hold);
      // A finger that moves at once is swiping the row.
      if (event.pointerType !== 'mouse') {
        grab.current = null;
        drag.current = null;
        return false;
      }
    }
    if (far && !held.moved) {
      held.moved = true;
      // Only now: capturing on a plain press would take the case's click.
      stage.current!.setPointerCapture(event.pointerId);
    }
    const pressed = drag.current!;
    pressed.x = event.clientX;
    if (!held.lifted) liftCase();
    const box = stage.current!.getBoundingClientRect();
    pressed.edge =
      event.clientX < box.left + STAGE_EDGE
        ? -1
        : event.clientX > box.right - STAGE_EDGE
          ? 1
          : 0;
    if (pressed.edge && !pressed.frame) {
      pressed.frame = requestAnimationFrame((time) => scrollEdge(time));
    }
    const x = event.clientX + held.offset - middle();
    setCarry((now) => now && { ...now, x });
    aim();
    return true;
  }

  /** True if a case was being carried; it's dropped, or put back. */
  function releaseCase(drop: boolean) {
    const held = grab.current;
    if (!held) return false;
    grab.current = null;
    clearTimeout(held.hold);
    const pressed = drag.current;
    drag.current = null;
    cancelAnimationFrame(pressed?.frame ?? 0);
    if (!held.lifted) return false;
    setCarry(null);
    setScrub(null);
    if (held.moved) {
      // Swallows the click a drag ends with; a press held still is a click.
      swipe.current = { x: 0, from: 0, down: false, moved: true };
      // The row stays where it was left, with the case where it was put.
      setSelected(Math.round(pressed!.at));
      if (drop && carry && carry.to !== carry.from) {
        props.onMove?.(carry.id, carry.to);
      }
    }
    return true;
  }

  // Covers that failed offline load again when the network is back; the
  // page stays mounted on other tabs, so nothing else would ask again.
  const [online, setOnline] = useState(0);
  useEffect(() => {
    const retry = () => setOnline((count) => count + 1);
    window.addEventListener('online', retry);
    return () => window.removeEventListener('online', retry);
  }, []);

  // The strip is a filmstrip: dragging pulls the icons under the frame, and a
  // click without a drag jumps to the icon clicked.
  function onStripDown(event: PointerEvent<HTMLDivElement>) {
    if (grab.current?.lifted) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const icon = (event.target as Element).closest<HTMLElement>('.strip-icon');
    const index = icon ? Number(icon.dataset.index) : -1;
    drag.current = {
      x: event.clientX,
      from: position,
      index,
      at: position,
      edge: 0,
      frame: 0,
      // Holding still on an icon picks it up, Wii Menu style; moving first
      // scrubs instead.
      hold:
        index < 0 || !props.onMove
          ? 0
          : window.setTimeout(
              () => setCarry({ id: library[index].id, from: index, to: index }),
              HOLD,
            ),
    };
  }

  /** Lands the carried game in the slot under the pointer. */
  function aim() {
    const pressed = drag.current;
    const box = strip.current?.getBoundingClientRect();
    if (!pressed || !box) return;
    const held = grab.current;
    const under = held
      ? pressed.at +
        slotAt((pressed.x + held.offset - middle()) / layout.caseWidth)
      : (pressed.x - (box.left + box.width / 2)) / SLOT + pressed.at;
    const to = Math.max(0, Math.min(library.length - 1, Math.round(under)));
    setCarry((held) => (held && held.to !== to ? { ...held, to } : held));
  }

  // Held at an end of the strip, a carried game scrolls it, so it can go
  // anywhere in the library in one drag.
  function scrollEdge(time: number, last = time) {
    const pressed = drag.current;
    if (!pressed?.edge) {
      if (pressed) pressed.frame = 0;
      return;
    }
    pressed.at = Math.max(
      0,
      Math.min(
        library.length - 1,
        pressed.at +
          (pressed.edge *
            (grab.current ? STAGE_SPEED : EDGE_SPEED) *
            (time - last)) /
            1000,
      ),
    );
    setScrub(pressed.at);
    setSelected(Math.round(pressed.at));
    aim();
    pressed.frame = requestAnimationFrame((next) => scrollEdge(next, time));
  }

  function onStripMove(event: PointerEvent<HTMLDivElement>) {
    if (!drag.current) return;
    if (carry) {
      const pressed = drag.current;
      const box = event.currentTarget.getBoundingClientRect();
      pressed.x = event.clientX;
      pressed.edge =
        event.clientX < box.left + EDGE
          ? -1
          : event.clientX > box.right - EDGE
            ? 1
            : 0;
      if (pressed.edge && !pressed.frame) {
        pressed.frame = requestAnimationFrame((time) => scrollEdge(time));
      }
      aim();
      return;
    }
    const dx = event.clientX - drag.current.x;
    const at = Math.max(
      0,
      Math.min(library.length - 1, drag.current.from - dx / SLOT),
    );
    // A few pixels of wobble is still a click.
    if (scrub === null && Math.abs(at - drag.current.from) * SLOT < 4) return;
    clearTimeout(drag.current.hold);
    setScrub(at);
    setSelected(Math.round(at));
  }

  function onStripUp() {
    const pressed = drag.current;
    drag.current = null;
    setScrub(null);
    setCarry(null);
    if (pressed) {
      clearTimeout(pressed.hold);
      cancelAnimationFrame(pressed.frame);
    }
    if (carry && carry.to !== carry.from) {
      props.onMove?.(carry.id, carry.to);
      // The same game stays in the middle, wherever it now sits.
      setSelected(
        moveEntry(library, carry.id, carry.to).findIndex(
          (entry) => entry.id === current.id,
        ),
      );
    } else if (pressed && (carry || scrub === null) && pressed.index >= 0) {
      // A click, or a game picked up and put back (even after the strip
      // scrolled under it): go to it.
      setSelected(pressed.index);
    }
  }

  // The cases make room for a carried one; the strip does the same.
  const moved = carry ? moveEntry(library, carry.id, carry.to) : library;
  const row = carry?.x === undefined ? library : moved;
  const slots = new Map(row.map((entry, slot) => [entry.id, slot]));
  // The strip draws the icons near its frame; a spacer holds the rest's room.
  const stripFrom = Math.max(0, Math.round(position) - STRIP_REACH);
  const stripTo = Math.round(position) + STRIP_REACH;

  return (
    <div
      className={[
        'coverflow',
        renaming && 'renaming',
        carry?.x !== undefined && 'carrying',
      ]
        .filter(Boolean)
        .join(' ')}
      style={{ '--stage-max': `${MAX_STAGE}px` } as CSSProperties}
    >
      <div
        ref={stage}
        className="stage"
        tabIndex={0}
        role="group"
        aria-roledescription="carousel"
        aria-label={`${props.label}. Left and right arrows choose, Enter starts the one in the middle.`}
        onKeyDown={onKey}
        onWheel={onWheel}
        onPointerDown={onStageDown}
        onPointerMove={onPointerMove}
        onPointerUp={onStageUp}
        onPointerCancel={onStageUp}
        // A right-click, Shift+F10 or the menu key opens the menu of the
        // case it's on, brought to the middle first. A long press is picking
        // a case up, not asking for a menu.
        onContextMenu={(event) => {
          event.preventDefault();
          if (
            (event.nativeEvent as globalThis.PointerEvent).pointerType ===
            'touch'
          ) {
            return;
          }
          const on = (event.target as Element).closest<HTMLElement>('.cover');
          const index = Number(on?.dataset.index ?? target);
          if (index !== target) flushSync(() => setSelected(index));
          menu.current?.open(menuPointOf(event));
        }}
        onClickCapture={(event) => {
          if (swipe.current?.moved) event.stopPropagation();
          swipe.current = null;
        }}
        style={
          {
            '--w': `${layout.caseWidth}px`,
            perspective: `${layout.perspective}px`,
            '--first-gap': FIRST_GAP,
            '--gap': GAP,
            '--reflection': REFLECTION,
          } as CSSProperties
        }
      >
        {/* Kept in library order, so a case's node never moves and its
            slide to a new slot isn't cut short. */}
        {library.map((entry, index) => {
          const slot = slots.get(entry.id)!;
          const carried = carry?.x !== undefined && entry.id === carry.id;
          const offset = carried ? 0 : slot - position;
          if (!carried && Math.abs(offset) > layout.reach) return null;
          return (
            <button
              key={entry.id}
              data-index={index}
              className={[
                'cover',
                slot === target && 'current',
                carried && 'carried',
                entry.iconColor && 'colored',
              ]
                .filter(Boolean)
                .join(' ')}
              tabIndex={-1}
              aria-hidden="true"
              style={
                {
                  '--icon-color': entry.iconColor,
                  '--d': offset,
                  '--a': Math.abs(offset),
                  '--s': Math.sign(offset),
                  '--x': carried ? `${carry.x}px` : undefined,
                  aspectRatio: shapes[entry.id],
                  '--size': caseScale(shapes[entry.id]),
                  zIndex: carried
                    ? 200
                    : 100 - Math.round(Math.abs(offset) * 10),
                } as CSSProperties
              }
              onClick={() =>
                index === target ? props.onLaunch(entry) : setSelected(index)
              }
            >
              <span className="cover-art">
                {entry.icon ? (
                  <EntryIcon entry={entry} />
                ) : (
                  <span className="tile-initial">{initial(entry.name)}</span>
                )}
              </span>
              {/* Any entry may have art: Steam's, a console cover, a Riot
                  card or one chosen by hand. */}
              <img
                // A changed cover, or a port's other console, gets a new
                // address, past the image cache.
                key={`${entry.cover ?? ''}/${entry.coverSystem ?? ''}/${online}`}
                className="cover-image"
                src={`cover://${entry.id}?v=${entry.cover ?? ''}${entry.coverSystem ?? ''}`}
                alt=""
                draggable={false}
                onLoad={(event) => {
                  const { naturalWidth, naturalHeight } = event.currentTarget;
                  // From a tall PSP case to a wide N64 box or Riot card,
                  // but no sliver.
                  const shape = Math.min(
                    Math.max(naturalWidth / naturalHeight, 0.55),
                    1.5,
                  );
                  setShapes((all) => ({ ...all, [entry.id]: shape }));
                }}
                // No cached art: the generated face underneath stays, in
                // the standard case.
                onError={(event) => {
                  event.currentTarget.hidden = true;
                  setShapes(({ [entry.id]: _dropped, ...rest }) => rest);
                }}
              />
            </button>
          );
        })}
      </div>
      {/* The name, Play and ⋯ sit right under the center case, as one unit.
          The ⋯ is beside Play, so neither moves with the length of the name. */}
      <div className="cover-caption">
        {renaming ? (
          <RenameField
            key={`rename-${current.id}`}
            entry={current}
            className="cover-rename"
            returnFocus={() => stage.current?.focus()}
            onRename={(name) => props.onRename(current, name)}
            onClose={() => setRenaming(false)}
          />
        ) : (
          <strong className="cover-title" aria-live="polite">
            {current.name}
          </strong>
        )}
        <div className="cover-play">
          <button
            className="button glossy-text play"
            aria-disabled={state !== null}
            onClick={() => props.onLaunch(current)}
          >
            {state === 'started' || state === 'requested' ? (
              <CheckIcon />
            ) : (
              <PlayIcon />
            )}
            {state === 'starting'
              ? 'Starting…'
              : state === 'started'
                ? 'Started'
                : state === 'requested'
                  ? 'Requested'
                  : props.verb(current)}
          </button>
          <EntryActions
            key={`actions-${current.id}`}
            ref={menu}
            entry={current}
            placement="cover"
            returnFocus={() => stage.current?.focus()}
            onRename={() => setRenaming(true)}
            onFlag={(flag, on) => props.onFlag(current, flag, on)}
            onShowInFolder={() => props.onShowInFolder(current)}
            onCover={(how) => props.onCover(current, how)}
            onRemove={() => props.onRemove(current)}
          />
        </div>
      </div>
      {/* Mouse only: the stage already takes arrow keys, Home and End. The
          current game sits in the frame at the middle, as its case does. */}
      <div className="cover-foot">
        <div
          ref={strip}
          className={carry ? 'strip carrying' : 'strip'}
          aria-hidden="true"
          onPointerDown={onStripDown}
          onPointerMove={onStripMove}
          onLostPointerCapture={onStripUp}
          onWheel={onWheel}
        >
          <div
            className="strip-icons"
            style={{ transform: `translateX(${-(position + 0.5) * SLOT}px)` }}
          >
            <span style={{ flex: 'none', width: stripFrom * SLOT }} />
            {moved.slice(stripFrom, stripTo + 1).map((entry, at) => (
              <span
                key={entry.id}
                data-index={stripFrom + at}
                className={
                  entry.id === carry?.id ? 'strip-icon carried' : 'strip-icon'
                }
                title={entry.name}
              >
                {entry.icon ? <EntryIcon entry={entry} /> : initial(entry.name)}
              </span>
            ))}
          </div>
        </div>
        <span className="cover-position">
          {target + 1} of {library.length}
        </span>
      </div>
    </div>
  );
}
