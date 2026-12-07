import { useEffect, useId, useRef, useState } from 'react';
import type { EmulatorInfo, EmulatorKind, SystemId } from './emulators.ts';
import { CloseIcon } from './icons.tsx';
import { LOGOS } from './logos.ts';

type System = EmulatorInfo['systems'][number];

export function SystemLogos({ systems }: { systems: System[] }) {
  return systems.map((system) =>
    LOGOS[system.id] ? (
      <img
        key={system.id}
        className="system-logo"
        src={LOGOS[system.id]}
        alt={system.name}
        title={system.name}
      />
    ) : (
      <span key={system.id} className="hint">
        {system.name}
      </span>
    ),
  );
}

/** "GameCube · Wii" */
export const systemNames = (systems: System[]) =>
  systems.map((system) => system.name).join(' · ');

/** The consoles, each with the emulators that play it, in catalog order. */
export function ConsoleGrid(props: {
  emulators: EmulatorInfo[];
  /** Whether an emulator already set up can be picked again. */
  allowAdded: boolean;
  onPick: (kind: EmulatorKind) => void;
}) {
  const consoles = [
    ...new Map(
      props.emulators.flatMap((e) => e.systems).map((s) => [s.id, s]),
    ).values(),
  ];
  return (
    <ul className="console-grid">
      {consoles.map((system, i) => (
        <ConsoleTile
          key={system.id}
          system={system}
          emulators={props.emulators.filter((e) =>
            e.systems.some((s) => s.id === system.id),
          )}
          first={i === 0}
          allowAdded={props.allowAdded}
          onPick={props.onPick}
        />
      ))}
    </ul>
  );
}

/** A console, and the menu of its emulators that drops down from it. */
function ConsoleTile(props: {
  system: System;
  emulators: EmulatorInfo[];
  first: boolean;
  allowAdded: boolean;
  onPick: (kind: EmulatorKind) => void;
}) {
  const { system } = props;
  const menu = useRef<HTMLDivElement>(null);
  const id = `console-menu-${useId()}`;
  return (
    <li>
      <button
        className="console-tile"
        popoverTarget={id}
        autoFocus={props.first}
      >
        <span className="console-logo">
          {LOGOS[system.id] ? (
            <img src={LOGOS[system.id]} alt="" />
          ) : (
            <strong>{system.name}</strong>
          )}
        </span>
        {LOGOS[system.id] && system.name}
      </button>
      <div
        id={id}
        ref={menu}
        popover="auto"
        className="console-menu"
        role="menu"
        aria-label={`${system.name} emulators`}
        onToggle={(event) => {
          if (event.newState === 'open') {
            event.currentTarget
              .querySelector<HTMLButtonElement>('button:enabled')
              ?.focus();
          }
        }}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          const items = Array.from(
            event.currentTarget.querySelectorAll<HTMLButtonElement>(
              'button:enabled',
            ),
          );
          const at = items.indexOf(document.activeElement as HTMLButtonElement);
          items[(at + step + items.length) % items.length]?.focus();
        }}
      >
        {props.emulators.map((emulator) => (
          <button
            key={emulator.kind}
            className="console-menu-item"
            role="menuitem"
            disabled={Boolean(emulator.path) && !props.allowAdded}
            onClick={() => {
              menu.current?.hidePopover();
              props.onPick(emulator.kind);
            }}
          >
            {emulator.name}
            {emulator.path && <span className="hint">Added</span>}
          </button>
        ))}
      </div>
    </li>
  );
}

/**
 * Adds an emulated game, starting from the decision left to make. With an
 * emulator set up it offers game files or games folders at once, with a
 * chooser when several are set up. Without one, it first asks for the
 * console and the emulator's .exe, then offers the same two. On a console
 * page it's only about that console: no emulator to switch, no others.
 */
export function AddEmulatedGame(props: {
  emulators: EmulatorInfo[];
  /** Opened on a console page: start with an emulator for that console. */
  system?: SystemId;
  onChooseEmulator: (kind: EmulatorKind) => Promise<EmulatorInfo[]>;
  /** Resolves to false if the picker was canceled. */
  onAdd: (how: 'file' | 'folder', kind: EmulatorKind) => Promise<boolean>;
  onClose: () => void;
}) {
  const ready = props.emulators.filter((emulator) => emulator.path);
  const forPage = props.system
    ? ready.find((e) => e.systems.some((s) => s.id === props.system))
    : ready[0];
  const [chosen, setChosen] = useState(forPage?.kind);
  // On a console page with no emulator for it set up, start by setting one up.
  const [settingUp, setSettingUp] = useState(!forPage);
  const [busy, setBusy] = useState<'file' | 'folder' | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const emulator =
    ready.find((e) => e.kind === chosen) ?? (props.system ? null : ready[0]);
  const page = props.emulators
    .flatMap((e) => e.systems)
    .find((s) => s.id === props.system);
  // A console page sets up only its own console's emulators.
  const choices = page
    ? props.emulators
        .filter((e) => e.systems.some((s) => s.id === page.id))
        .map((e) => ({ ...e, systems: [page] }))
    : props.emulators;

  // showModal moves focus to the first button, the close one; the next step
  // should have it instead.
  useEffect(() => {
    dialog.current?.showModal();
    dialog.current
      ?.querySelector<HTMLElement>('.add-game-actions button, .console-tile')
      ?.focus();
  }, []);

  async function add(how: 'file' | 'folder') {
    if (busy || !emulator) return;
    setBusy(how);
    const done = await props.onAdd(how, emulator.kind);
    setBusy(null);
    if (done) dialog.current?.close();
  }

  async function pick(kind: EmulatorKind) {
    const setUp = props.emulators.some((e) => e.kind === kind && e.path);
    if (!setUp) {
      const list = await props.onChooseEmulator(kind);
      // The .exe picker was canceled: the consoles stay up.
      if (!list.some((e) => e.kind === kind && e.path)) return;
    }
    setChosen(kind);
    setSettingUp(false);
  }

  return (
    <dialog
      ref={dialog}
      className="add-game"
      aria-labelledby={titleId}
      onClose={props.onClose}
    >
      <div className="console-picker-head">
        <h2 id={titleId}>
          {page ? `Add ${page.name} games` : 'Add emulated game'}
        </h2>
        <button
          className="picker-icon"
          title="Close"
          onClick={() => dialog.current?.close()}
        >
          <CloseIcon />
        </button>
      </div>
      {settingUp || !emulator ? (
        <>
          <p className="hint add-game-step">
            {page
              ? `${page.name} games play in an emulator. Choose yours; you'll need its .exe file.`
              : ready.length > 0
                ? 'Which console is the game for?'
                : "Choose a console, then its emulator. You'll need the emulator's .exe file."}
          </p>
          <ConsoleGrid emulators={choices} allowAdded onPick={pick} />
          {ready.length > 0 && !page && (
            <button
              className="button plain add-game-back"
              onClick={() => setSettingUp(false)}
            >
              Back
            </button>
          )}
        </>
      ) : (
        <>
          {!page && (
            <>
              <div className="played-with">
                <span className="hint">Emulator</span>
                {ready.length > 1 ? (
                  <select
                    aria-label="Emulator"
                    value={emulator.kind}
                    onChange={(event) =>
                      setChosen(event.target.value as EmulatorKind)
                    }
                  >
                    {ready.map((e) => (
                      <option key={e.kind} value={e.kind}>
                        {e.name}
                      </option>
                    ))}
                  </select>
                ) : (
                  <strong>{emulator.name}</strong>
                )}
                <SystemLogos systems={emulator.systems} />
              </div>
              <p className="emulator-path" title={emulator.path ?? undefined}>
                {systemNames(emulator.systems)} · {emulator.path}
              </p>
            </>
          )}
          <div className="add-game-actions" aria-busy={busy !== null}>
            <button
              className="button glossy-text"
              autoFocus
              onClick={() => add('file')}
            >
              {busy === 'file' ? 'Adding…' : 'Choose game files'}
            </button>
            <button className="button plain" onClick={() => add('folder')}>
              {busy === 'folder' ? 'Adding…' : 'Choose games folders'}
            </button>
          </div>
          {!page && (
            <button className="link-button" onClick={() => setSettingUp(true)}>
              A game for another console? Set up its emulator
            </button>
          )}
        </>
      )}
    </dialog>
  );
}
