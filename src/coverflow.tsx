import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type WheelEvent,
} from 'react';
import type { Entry } from './library.ts';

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
}) {
  const { library } = props;
  const [selected, setSelected] = useState(0);
  const target = Math.min(selected, library.length - 1);
  const position = useGlide(target);
  const wheel = useRef(0);
  const current = library[target];

  function move(step: number) {
    setSelected(Math.max(0, Math.min(library.length - 1, target + step)));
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

  return (
    <div className="coverflow">
      <div
        className="stage"
        tabIndex={0}
        role="group"
        aria-roledescription="carousel"
        aria-label="Library. Left and right arrows choose, Enter launches."
        onKeyDown={onKey}
        onWheel={onWheel}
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
              <span className="cover-name">{entry.name}</span>
            </button>
          );
        })}
      </div>
      <p className="cover-caption" aria-live="polite">
        <strong>{current.name}</strong>
        <span>
          {target + 1} of {library.length}
        </span>
      </p>
    </div>
  );
}
