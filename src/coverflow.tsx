import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type WheelEvent,
} from 'react';
import type { Entry } from './library.ts';
import { EntryActions, RenameField } from './actions.tsx';
import { hoverSpeed } from './flow.ts';

/** Covers beyond this many slots from the center aren't drawn. */
const REACH = 4.6;
/** Glide time constant in ms: quick, never floaty. */
const GLIDE = 65;
/** Wheel travel that moves one cover. */
const WHEEL_STEP = 60;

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
  library: Entry[];
  onLaunch: (entry: Entry) => void;
  onRename: (entry: Entry, name: string) => void;
  onShowInFolder: (entry: Entry) => void;
  onRemove: (entry: Entry) => void;
}) {
  const { library } = props;
  const [selected, setSelected] = useState(0);
  const [renaming, setRenaming] = useState(false);
  const target = Math.min(selected, library.length - 1);
  const position = useGlide(target);
  const current = library[target];
  const stage = useRef<HTMLDivElement>(null);
  const wheel = useRef(0);
  const hover = useRef<{ ratio: number; frame: number } | null>(null);
  // The hover loop outlives renders, so it reads the count from here.
  const count = useRef(library.length);
  useEffect(() => {
    count.current = library.length;
  });

  function move(step: number) {
    setSelected((index) =>
      Math.max(
        0,
        Math.min(count.current - 1, Math.min(index, count.current - 1) + step),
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
      props.onLaunch(current);
    }
  }

  function onWheel(event: WheelEvent) {
    wheel.current += event.deltaX || event.deltaY;
    const steps = Math.trunc(wheel.current / WHEEL_STEP);
    if (steps === 0) return;
    wheel.current -= steps * WHEEL_STEP;
    move(steps);
  }

  // Hovering flows the row toward the pointer's side, faster the farther out
  // it is (see hoverSpeed). Mouse only: a touch has no hover to read.
  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType !== 'mouse') return;
    const box = event.currentTarget.getBoundingClientRect();
    const ratio = ((event.clientX - box.left) / box.width) * 2 - 1;
    if (hover.current) {
      hover.current.ratio = ratio;
      return;
    }
    const state = { ratio, frame: 0 };
    hover.current = state;
    let last = performance.now();
    let carry = 0;
    const tick = (now: number) => {
      carry += (hoverSpeed(state.ratio) * (now - last)) / 1000;
      last = now;
      const steps = Math.trunc(carry);
      if (steps !== 0) {
        carry -= steps;
        move(steps);
      }
      state.frame = requestAnimationFrame(tick);
    };
    state.frame = requestAnimationFrame(tick);
  }

  function stopHover() {
    if (hover.current) cancelAnimationFrame(hover.current.frame);
    hover.current = null;
  }

  useEffect(() => stopHover, []);

  return (
    <div className={renaming ? 'coverflow renaming' : 'coverflow'}>
      <div
        ref={stage}
        className="stage"
        tabIndex={0}
        role="group"
        aria-roledescription="carousel"
        aria-label="Library. Left and right arrows choose, Enter launches."
        onKeyDown={onKey}
        onWheel={onWheel}
        onPointerMove={onPointerMove}
        onPointerLeave={stopHover}
      >
        {library.map((entry, index) => {
          const offset = index - position;
          if (Math.abs(offset) > REACH) return null;
          return (
            <button
              key={entry.id}
              className={index === target ? 'cover current' : 'cover'}
              tabIndex={-1}
              aria-hidden="true"
              style={
                {
                  '--d': offset,
                  '--a': Math.abs(offset),
                  '--s': Math.sign(offset),
                  zIndex: 100 - Math.round(Math.abs(offset) * 10),
                } as CSSProperties
              }
              onClick={() =>
                index === target ? props.onLaunch(entry) : setSelected(index)
              }
            >
              <span className="cover-art">
                {entry.icon ? (
                  <img src={entry.icon} alt="" />
                ) : (
                  <span className="tile-initial">{entry.name.charAt(0)}</span>
                )}
              </span>
            </button>
          );
        })}
      </div>
      <div className="cover-caption">
        <div className="cover-title">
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
            <strong aria-live="polite">{current.name}</strong>
          )}
          <EntryActions
            key={`actions-${current.id}`}
            entry={current}
            placement="cover"
            onRename={() => {
              stopHover();
              setRenaming(true);
            }}
            onShowInFolder={() => props.onShowInFolder(current)}
            onRemove={() => props.onRemove(current)}
          />
        </div>
        <span>
          {target + 1} of {library.length}
        </span>
      </div>
    </div>
  );
}
