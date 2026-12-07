import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type WheelEvent,
} from 'react';
import { moveEntry, type Entry } from './library.ts';
import { EntryActions, RenameField } from './actions.tsx';
import {
  coverLayout,
  FIRST_GAP,
  GAP,
  MAX_STAGE,
  REFLECTION,
} from './coverflow-layout.ts';
import { CheckIcon, EntryIcon, PlayIcon } from './icons.tsx';
import type { Launching } from './sections.tsx';

/** How long the pointer rests on a case before it slides to the center. */
const DWELL = 120;
/** Glide time constant in ms: quick, never floaty. */
const GLIDE = 65;
/** Wheel travel that moves one cover. */
const WHEEL_STEP = 60;
/** Width of one mini icon's slot in the strip under the cases, in px. */
const SLOT = 34;
/** How long a press on a mini icon lasts before it picks the game up. */
const HOLD = 350;
/** How near the strip's ends a carried icon scrolls it, in px. */
const EDGE = 36;
/** How fast the strip scrolls under a carried icon, in slots a second. */
const EDGE_SPEED = 12;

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
  library: Entry[];
  launching: Launching | null;
  /** The Play button's word for an entry: Play, or Open for a program. */
  verb: (entry: Entry) => string;
  onLaunch: (entry: Entry) => void;
  onRename: (entry: Entry, name: string) => void;
  onShowInFolder: (entry: Entry) => void;
  onCover: (entry: Entry, how: 'choose' | 'reset') => void;
  onRemove: (entry: Entry) => void;
  onMove: (id: string, to: number) => void;
}) {
  const { library } = props;
  const [selected, setSelected] = useState(0);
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
    // While carrying: where the strip has scrolled to, the way it's
    // scrolling at an end (-1, 0, 1), and the frame doing it.
    at: number;
    edge: number;
    frame: number;
  } | null>(null);
  const strip = useRef<HTMLDivElement>(null);
  // A game picked up in the strip to move, and the slot it would land in.
  const [carry, setCarry] = useState<{
    id: string;
    from: number;
    to: number;
  } | null>(null);
  const target = Math.min(selected, library.length - 1);
  const position = useGlide(scrub ?? target);
  const current = library[target];
  const state =
    props.launching?.id === current.id
      ? props.launching.started
        ? 'started'
        : 'starting'
      : null;
  const stage = useRef<HTMLDivElement>(null);
  const [layout, setLayout] = useState(() => coverLayout(0, 0));
  const wheel = useRef(0);

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) =>
      setLayout(coverLayout(entry.contentRect.width, entry.contentRect.height)),
    );
    observer.observe(stage.current!);
    return () => observer.disconnect();
  }, []);
  const hover = useRef<{ index: number; timer: number } | null>(null);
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
    wheel.current += event.deltaX || event.deltaY;
    const steps = Math.trunc(wheel.current / WHEEL_STEP);
    if (steps === 0) return;
    wheel.current -= steps * WHEEL_STEP;
    move(steps);
  }

  // A finger or pen swiped across the cases pulls the row along, a case per
  // gap between cases, and lets go on the nearest. A tap still picks the case
  // tapped, or starts the one in the middle.
  function onStageDown(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType === 'mouse') return;
    swipe.current = {
      x: event.clientX,
      from: position,
      down: true,
      moved: false,
    };
  }

  function onStageUp() {
    if (!swipe.current) return;
    // Kept until the click that follows, which a swipe swallows.
    swipe.current.down = false;
    if (swipe.current.moved) setScrub(null);
  }

  // Resting the mouse on a case brings it to the center. Only pointer moves
  // count, so a case gliding under a still pointer doesn't keep the row going,
  // and the short dwell lets the pointer cross the row without changing it.
  // A touch has no hover to read; it swipes instead.
  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    const pressed = swipe.current;
    if (event.pointerType !== 'mouse') {
      if (!pressed?.down) return;
      const dx = event.clientX - pressed.x;
      if (!pressed.moved && Math.abs(dx) < 8) return;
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
      return;
    }
    const cover = (event.target as Element).closest<HTMLElement>('.cover');
    const index = cover ? Number(cover.dataset.index) : -1;
    if (hover.current?.index === index) return;
    stopHover();
    if (index < 0) return;
    hover.current = {
      index,
      timer: window.setTimeout(() => setSelected(index), DWELL),
    };
  }

  function stopHover() {
    if (hover.current) clearTimeout(hover.current.timer);
    hover.current = null;
  }

  useEffect(() => stopHover, []);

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
    event.currentTarget.setPointerCapture(event.pointerId);
    stopHover();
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
        index < 0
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
    const under = (pressed.x - (box.left + box.width / 2)) / SLOT + pressed.at;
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
        pressed.at + (pressed.edge * EDGE_SPEED * (time - last)) / 1000,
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
      props.onMove(carry.id, carry.to);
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

  return (
    <div
      className={renaming ? 'coverflow renaming' : 'coverflow'}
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
        onPointerLeave={stopHover}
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
        {library.map((entry, index) => {
          const offset = index - position;
          if (Math.abs(offset) > layout.reach) return null;
          return (
            <button
              key={entry.id}
              data-index={index}
              className={[
                'cover',
                index === target && 'current',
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
                  aspectRatio: shapes[entry.id],
                  '--narrow': Math.min((shapes[entry.id] ?? 1) * 1.5, 1),
                  zIndex: 100 - Math.round(Math.abs(offset) * 10),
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
                  <span className="tile-initial">{entry.name.charAt(0)}</span>
                )}
              </span>
              {(entry.steamAppId || entry.emulator || entry.cover) && (
                <img
                  // A changed cover gets a new address, past the image cache.
                  key={`${entry.cover ?? ''}/${online}`}
                  className="cover-image"
                  src={`cover://${entry.id}${entry.cover ? `?v=${entry.cover}` : ''}`}
                  alt=""
                  draggable={false}
                  onLoad={(event) => {
                    if (!entry.emulator) return;
                    const { naturalWidth, naturalHeight } = event.currentTarget;
                    // From a tall PSP case to a wide N64 box, but no sliver.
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
              )}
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
            {state === 'started' ? <CheckIcon /> : <PlayIcon />}
            {state === 'starting'
              ? 'Starting…'
              : state === 'started'
                ? 'Started'
                : props.verb(current)}
          </button>
          <EntryActions
            key={`actions-${current.id}`}
            entry={current}
            placement="cover"
            onRename={() => {
              stopHover();
              setRenaming(true);
            }}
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
            {(carry ? moveEntry(library, carry.id, carry.to) : library).map(
              (entry, index) => (
                <span
                  key={entry.id}
                  data-index={index}
                  className={
                    entry.id === carry?.id ? 'strip-icon carried' : 'strip-icon'
                  }
                  title={entry.name}
                >
                  {entry.icon ? (
                    <EntryIcon entry={entry} />
                  ) : (
                    entry.name.charAt(0)
                  )}
                </span>
              ),
            )}
          </div>
        </div>
        <span className="cover-position">
          {target + 1} of {library.length}
        </span>
      </div>
    </div>
  );
}
