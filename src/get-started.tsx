import { useEffect, useState } from 'react';
import type { FoundEmulator, FoundFolder, FoundProgram } from './discover.ts';
import type { EmulatorInfo, EmulatorKind } from './emulators.ts';
import type { AddResult } from './library.ts';
import { SystemLogos } from './emulators-ui.tsx';
import { CheckIcon } from './icons.tsx';

/** How many of the most used programs are shown, and ticked, at first. */
const FIRST = 12;

type Found = { programs: FoundProgram[]; emulators: FoundEmulator[] };

/**
 * Offers what Addedami found on the PC, ticked where it's likely wanted.
 * `onDone` gets the add's result, or null when skipped or nothing was found.
 */
export function GetStarted(props: {
  /** Pages are on, so a program can be sent to the games page. */
  split: boolean;
  /** Opened on the first start: finding nothing just ends it. */
  first: boolean;
  /** Every emulator Addedami knows, for their consoles. */
  emulators: EmulatorInfo[];
  onDone: (result: AddResult | null) => void;
}) {
  const [found, setFound] = useState<Found | null>(null);
  const [ticked, setTicked] = useState(new Set<string>());
  const [games, setGames] = useState(new Set<string>());
  const [more, setMore] = useState(false);
  const [adding, setAdding] = useState(false);
  // Why a picked folder wasn't offered, by emulator.
  const [refused, setRefused] = useState<Partial<Record<EmulatorKind, string>>>(
    {},
  );
  const { onDone } = props;

  useEffect(() => {
    let live = true;
    window.addedami.find().then((list) => {
      if (!live) return;
      const { programs, emulators } = list;
      if (programs.length + emulators.length === 0 && props.first) {
        onDone(null);
      }
      setFound(list);
      // The most used programs, every Steam and Epic game, and every
      // emulator with its folders: likely all wanted.
      setTicked(
        new Set([
          ...programs
            .filter((item) => item.used)
            .slice(0, FIRST)
            .map((item) => item.id),
          ...programs
            .filter((item) => item.kind !== 'program')
            .map((item) => item.id),
          ...emulators.flatMap((emulator) => [
            ...(emulator.id ? [emulator.id] : []),
            ...emulator.folders.map((folder) => folder.id),
          ]),
        ]),
      );
    });
    return () => {
      live = false;
    };
    // Scanned once per opening, whatever the parent passes later.
  }, []);

  // Escape skips. Listened for on the window, since on opening nothing in
  // the screen has focus, and controller B sends Escape to whatever does.
  useEffect(() => {
    const skip = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      onDone(null);
    };
    window.addEventListener('keydown', skip);
    return () => window.removeEventListener('keydown', skip);
  }, [onDone]);

  const toggle = (set: Set<string>, id: string) => {
    const next = new Set(set);
    if (!next.delete(id)) next.add(id);
    return next;
  };

  if (!found) {
    return (
      <p className="hint" role="status">
        Looking for programs, games and emulators on this PC…
      </p>
    );
  }
  if (found.programs.length + found.emulators.length === 0) {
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

  // An unticked emulator takes its folders with it: nothing would play them.
  const isOn = (emulator: FoundEmulator) =>
    emulator.id === null || ticked.has(emulator.id);
  const chosen = [
    ...found.programs.filter((item) => ticked.has(item.id)),
    ...found.emulators.flatMap((emulator) =>
      isOn(emulator)
        ? [
            ...(emulator.id ? [{ id: emulator.id, kind: 'emulator' }] : []),
            ...emulator.folders
              .filter((folder) => ticked.has(folder.id))
              .map((folder) => ({ id: folder.id, kind: 'folder' })),
          ]
        : [],
    ),
  ];
  const kinds = new Set(chosen.map((item) => item.kind));
  const one = chosen.length === 1;
  const noun =
    kinds.size > 0 &&
    [...kinds].every((kind) => kind === 'steam' || kind === 'epic')
      ? one
        ? 'game'
        : 'games'
      : kinds.size > 1 || kinds.has('emulator') || kinds.has('folder')
        ? one
          ? 'item'
          : 'items'
        : one
          ? 'program'
          : 'programs';

  async function add() {
    setAdding(true);
    onDone(
      await window.addedami.addFound(
        chosen.map(({ id }) => ({ id, game: games.has(id) })),
      ),
    );
  }

  async function pickFolder(kind: EmulatorKind) {
    const picked = await window.addedami.pickFoundFolder(kind);
    if (picked === null) return;
    setRefused((all) => ({
      ...all,
      [kind]: typeof picked === 'string' ? picked : undefined,
    }));
    if (typeof picked === 'string') return;
    const folder: FoundFolder = picked;
    setFound(
      (now) =>
        now && {
          ...now,
          // A folder picked again replaces its row: one row per folder.
          emulators: now.emulators.map((emulator) =>
            emulator.kind === kind
              ? {
                  ...emulator,
                  folders: [
                    ...emulator.folders.filter(
                      (row) =>
                        row.path.toLowerCase() !== folder.path.toLowerCase(),
                    ),
                    folder,
                  ],
                }
              : emulator,
          ),
        },
    );
    setTicked((all) => new Set(all).add(folder.id));
  }

  const programs = found.programs.filter((item) => item.kind === 'program');
  const steam = found.programs.filter((item) => item.kind === 'steam');
  const epic = found.programs.filter((item) => item.kind === 'epic');
  const top = programs.filter((item) => item.used).slice(0, FIRST);
  const rest = programs.filter((item) => !top.includes(item));

  const list = (items: FoundProgram[]) => (
    <ul className="grid">
      {items.map((item) => {
        const on = ticked.has(item.id);
        const game = games.has(item.id);
        return (
          <li key={item.id} className={on ? 'tile ticked' : 'tile'}>
            <button
              className="tile-launch"
              aria-pressed={on}
              onClick={() => setTicked((all) => toggle(all, item.id))}
            >
              <span className="tile-check" aria-hidden="true">
                {on && <CheckIcon />}
              </span>
              <span className="tile-art">
                {item.icon ? (
                  <img src={item.icon} alt="" />
                ) : (
                  <span className="tile-initial" aria-hidden="true">
                    {item.name.charAt(0)}
                  </span>
                )}
              </span>
              <span className="tile-name">{item.name}</span>
            </button>
            {/* Named by the word it shows, so voice control finds it. */}
            {props.split && on && item.kind === 'program' && (
              <button
                className={game ? 'found-kind game' : 'found-kind'}
                aria-label={`${game ? 'Game' : 'App'}: ${item.name}`}
                title={
                  game ? 'Goes to the games page' : 'Goes to the apps page'
                }
                onClick={() => setGames((all) => toggle(all, item.id))}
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
    <div className="get-started">
      <header className="toolbar">
        {/* Opened again later, it's a scan, not the app's first steps. */}
        <h1>{props.first ? 'Get started' : 'Scan this PC'}</h1>
        <button
          className="button plain found-skip"
          onClick={() => onDone(null)}
        >
          {props.first ? 'Skip' : 'Cancel'}
        </button>
        <button
          className="button glossy-text"
          disabled={chosen.length === 0 || adding}
          onClick={add}
        >
          {adding ? 'Adding…' : `Add ${chosen.length} ${noun}`}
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
      {epic.length > 0 && (
        <section className="found">
          <h2>Epic games</h2>
          {list(epic)}
        </section>
      )}
      {found.emulators.length > 0 && (
        <section className="found">
          <h2>Emulators</h2>
          <ul className="emulators">
            {found.emulators.map((emulator) => {
              const on = isOn(emulator);
              const systems =
                props.emulators.find((info) => info.kind === emulator.kind)
                  ?.systems ?? [];
              return (
                <li key={emulator.kind} className="emulator">
                  <div className="emulator-title">
                    {emulator.id ? (
                      <label className="found-check">
                        <input
                          type="checkbox"
                          checked={on}
                          onChange={() =>
                            setTicked((all) => toggle(all, emulator.id!))
                          }
                        />
                        <strong>{emulator.name}</strong>
                      </label>
                    ) : (
                      <strong>{emulator.name}</strong>
                    )}
                    <SystemLogos systems={systems} />
                  </div>
                  <p className="emulator-path" title={emulator.path}>
                    {emulator.id ? emulator.path : 'Already set up'}
                  </p>
                  {emulator.folders.map((folder) => (
                    <label key={folder.id} className="found-check">
                      <input
                        type="checkbox"
                        checked={on && ticked.has(folder.id)}
                        disabled={!on}
                        onChange={() =>
                          setTicked((all) => toggle(all, folder.id))
                        }
                      />
                      <span className="found-folder" title={folder.path}>
                        {folder.path}
                      </span>
                      <span className="hint">
                        {folder.games} {folder.games === 1 ? 'game' : 'games'}
                      </span>
                    </label>
                  ))}
                  {refused[emulator.kind] && (
                    <p className="hint" role="status">
                      {refused[emulator.kind]}
                    </p>
                  )}
                  <div className="emulator-actions">
                    <button
                      className="button plain"
                      disabled={!on}
                      onClick={() => pickFolder(emulator.kind)}
                    >
                      Add games folder
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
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
            Show {rest.length} more programs
          </button>
        ))}
    </div>
  );
}
