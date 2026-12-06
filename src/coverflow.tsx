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

/** Consoles whose boxes aren't 2:3: their cases take their art's shape. */
const BOXED = new Set<string>([
  'nds',
  'n3ds',
  'gb',
  'gbc',
  'gba',
  'ps1',
  'ps2',
  'ps3',
  'wiiu',
]);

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
  // Cases of games in other boxes take the shape of their art once it loads.
  const [shapes, setShapes] = useState<Record<string, number>>({});
  // While the icon strip is dragged the row follows it between slots too, so
  // scrubbing glides instead of stepping; letting go settles on a case.
  const [scrub, setScrub] = useState<number | null>(null);
  const drag = useRef<{
    x: number;
    from: number;
    index: number;
    hold: number;
  } | null>(null);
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

  // Resting the mouse on a case brings it to the center. Only pointer moves
  // count, so a case gliding under a still pointer doesn't keep the row going,
  // and the short dwell lets the pointer cross the row without changing it.
  // Mouse only: a touch has no hover to read.
  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType !== 'mouse') return;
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

  function onStripMove(event: PointerEvent<HTMLDivElement>) {
    if (!drag.current) return;
    const dx = event.clientX - drag.current.x;
    if (carry) {
      // shortcut: the strip doesn't scroll while carrying, so one drag moves a
      // game about half the strip's width; add edge scrolling if that's short.
      const to = Math.max(
        0,
        Math.min(library.length - 1, carry.from + Math.round(dx / SLOT)),
      );
      if (to !== carry.to) setCarry({ ...carry, to });
      return;
    }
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
    if (pressed) clearTimeout(pressed.hold);
    if (carry && carry.to !== carry.from) {
      setCarry(null);
      props.onMove(carry.id, carry.to);
      // The same game stays in the middle, wherever it now sits.
      setSelected(
        moveEntry(library, carry.id, carry.to).findIndex(
          (entry) => entry.id === current.id,
        ),
      );
    } else if (pressed && scrub === null && pressed.index >= 0) {
      // A click, or a game picked up and put back: go to it.
      setCarry(null);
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
        onPointerMove={onPointerMove}
        onPointerLeave={stopHover}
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
                  key={entry.cover}
                  className="cover-image"
                  src={`cover://${entry.id}${entry.cover ? `?v=${entry.cover}` : ''}`}
                  alt=""
                  draggable={false}
                  onLoad={(event) => {
                    if (!entry.system || !BOXED.has(entry.system)) return;
                    const { naturalWidth, naturalHeight } = event.currentTarget;
                    // Kept within reason, so an odd image can't make a sliver.
                    const shape = Math.min(
                      Math.max(naturalWidth / naturalHeight, 2 / 3),
                      1.4,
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
