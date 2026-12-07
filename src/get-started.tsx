import { useEffect, useState } from 'react';
import type { FoundProgram } from './discover.ts';
import type { AddResult } from './library.ts';
import { CheckIcon } from './icons.tsx';

/** How many of the most used programs are shown, and ticked, at first. */
const FIRST = 12;

/**
 * Offers what Addedami found on the PC, ticked where it's likely wanted.
 * `onDone` gets the add's result, or null when skipped or nothing was found.
 */
export function GetStarted(props: {
  /** Pages are on, so a program can be sent to the games page. */
  split: boolean;
  /** Opened on the first start: finding nothing just ends it. */
  first: boolean;
  onDone: (result: AddResult | null) => void;
}) {
  const [found, setFound] = useState<FoundProgram[] | null>(null);
  const [ticked, setTicked] = useState(new Set<string>());
  const [games, setGames] = useState(new Set<string>());
  const [more, setMore] = useState(false);
  const [adding, setAdding] = useState(false);
  const { onDone } = props;

  useEffect(() => {
    let live = true;
    window.addedami.find().then((list) => {
      if (!live) return;
      if (list.length === 0 && props.first) onDone(null);
      setFound(list);
      // The most used programs and every Steam game: likely all wanted.
      const top = list.filter((item) => item.used).slice(0, FIRST);
      const steam = list.filter((item) => item.kind === 'steam');
      setTicked(new Set([...top, ...steam].map((item) => item.id)));
    });
    return () => {
      live = false;
    };
    // Scanned once per opening, whatever the parent passes later.
  }, []);

  const toggle = (set: Set<string>, id: string) => {
    const next = new Set(set);
    if (!next.delete(id)) next.add(id);
    return next;
  };

  async function add() {
    setAdding(true);
    onDone(
      await window.addedami.addFound(
        [...ticked].map((id) => ({ id, game: games.has(id) })),
      ),
    );
  }

  if (!found) {
    return (
      <p className="hint" role="status">
        Looking for programs and games on this PC…
      </p>
    );
  }
  if (found.length === 0) {
    return (
      <div className="get-started">
        <p className="hint" role="status">
          Everything Addedami found is already in your library.
        </p>
        <button className="button plain" onClick={() => onDone(null)}>
          Done
        </button>
      </div>
    );
  }
  const programs = found.filter((item) => item.kind === 'program');
  const steam = found.filter((item) => item.kind === 'steam');
  const top = programs.filter((item) => item.used).slice(0, FIRST);
  const rest = programs.filter((item) => !top.includes(item));
  const kinds = new Set(
    found.filter((item) => ticked.has(item.id)).map((item) => item.kind),
  );
  const noun =
    kinds.size > 1
      ? 'items'
      : kinds.has('steam')
        ? ticked.size === 1
          ? 'game'
          : 'games'
        : ticked.size === 1
          ? 'program'
          : 'programs';

  const list = (programs: FoundProgram[]) => (
    <ul className="grid">
      {programs.map((program) => {
        const on = ticked.has(program.id);
        const game = games.has(program.id);
        return (
          <li key={program.id} className={on ? 'tile ticked' : 'tile'}>
            <button
              className="tile-launch"
              aria-pressed={on}
              onClick={() => setTicked((all) => toggle(all, program.id))}
            >
              <span className="tile-check" aria-hidden="true">
                {on && <CheckIcon />}
              </span>
              <span className="tile-art">
                {program.icon ? (
                  <img src={program.icon} alt="" />
                ) : (
                  <span className="tile-initial" aria-hidden="true">
                    {program.name.charAt(0)}
                  </span>
                )}
              </span>
              <span className="tile-name">{program.name}</span>
            </button>
            {props.split && on && program.kind === 'program' && (
              <button
                className="found-kind"
                aria-pressed={game}
                aria-label={`${program.name} is a game`}
                title={
                  game ? 'Goes to the games page' : 'Goes to the apps page'
                }
                onClick={() => setGames((all) => toggle(all, program.id))}
              >
                {game ? 'Game' : 'App'}
              </button>
            )}
          </li>
        );
      })}
    </ul>
  );

  return (
    <div
      className="get-started"
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || event.defaultPrevented) return;
        event.preventDefault();
        onDone(null);
      }}
    >
      <header className="toolbar">
        <h1>Get started</h1>
        <button
          className="button plain found-skip"
          onClick={() => onDone(null)}
        >
          Skip
        </button>
        <button
          className="button glossy-text"
          disabled={ticked.size === 0 || adding}
          onClick={add}
        >
          {adding ? 'Adding…' : `Add ${ticked.size} ${noun}`}
        </button>
      </header>
      <p className="hint">
        Addedami found these on your PC. Untick anything you don't want; you can
        add more later.
      </p>
      {top.length > 0 && (
        <section className="found">
          <h2>Programs you use most</h2>
          {list(top)}
        </section>
      )}
      {steam.length > 0 && (
        <section className="found">
          <h2>Steam games</h2>
          {list(steam)}
        </section>
      )}
      {rest.length > 0 &&
        (more || top.length === 0 ? (
          <section className="found">
            <h2>{top.length > 0 ? 'More programs' : 'Programs'}</h2>
            {list(rest)}
          </section>
        ) : (
          <button className="button plain" onClick={() => setMore(true)}>
            Show {rest.length} more
          </button>
        ))}
    </div>
  );
}
