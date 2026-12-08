import { useContext, useEffect, useId, useRef, useState } from 'react';
import type { FoundFolder } from './discover.ts';
import type { EmulatorInfo, EmulatorKind, SystemId } from './emulators.ts';
import type { Entry } from './library.ts';
import { CloseIcon } from './icons.tsx';
import { LOGOS } from './logos.ts';
import { FolderList, FoldersContext, NO_FOLDERS } from './folders-ui.tsx';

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
 * emulator set up it shows its games folders and offers more folders or game
 * files, with a chooser when several are set up. Without one, it first asks
 * for the console and the emulator's .exe. On a console page it's only about
 * that console: no emulator to switch, no others.
 */
export function AddEmulatedGame(props: {
  emulators: EmulatorInfo[];
  /** Opened on a console page: start with an emulator for that console. */
  system?: SystemId;
  /** The page's entries, so games added as files aren't called missing. */
  library?: Entry[];
  /** Just set up: offers the folders it already lists in its own settings. */
  justSetUp?: EmulatorKind;
  /** Asks for an emulator's .exe; the app carries on from there. */
  onSetUp: (kind: EmulatorKind) => Promise<EmulatorInfo[]>;
  /** Resolves to false if the picker was canceled. */
  onAdd: (how: 'file' | 'folder', kind: EmulatorKind) => Promise<boolean>;
  /** Adds the offered folders ticked, by the IDs main gave them. */
  onAddOwn?: (ids: string[]) => Promise<boolean>;
  onClose: () => void;
}) {
  const ready = props.emulators.filter((emulator) => emulator.path);
  const forPage = props.system
    ? ready.find((e) => e.systems.some((s) => s.id === props.system))
    : ready[0];
  const [chosen, setChosen] = useState(props.justSetUp ?? forPage?.kind);
  // On a console page with no emulator for it set up, start by setting one up.
  const [settingUp, setSettingUp] = useState(!forPage && !props.justSetUp);
  const [busy, setBusy] = useState<'file' | 'folder' | 'own' | 'scan' | null>(
    null,
  );
  // Null while main looks; none outside the step after setting up.
  const [own, setOwn] = useState<FoundFolder[] | null>(
    props.justSetUp ? null : [],
  );
  const [unticked, setUnticked] = useState(new Set<string>());
  const folders = useContext(FoldersContext);
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const emulator =
    ready.find((e) => e.kind === chosen) ?? (props.system ? null : ready[0]);
  const mine = folders.list?.filter((f) => f.emulator === emulator?.kind);
  const picked = own?.filter((folder) => !unticked.has(folder.id)) ?? [];
  const page = props.emulators
    .flatMap((e) => e.systems)
    .find((s) => s.id === props.system);
  const played = (props.library ?? []).filter(
    (entry) => entry.emulator && entry.emulator === emulator?.kind,
  ).length;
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
    folders.refresh();
    if (props.justSetUp) {
      window.addedami.ownFolders(props.justSetUp).then(setOwn);
    }
  }, []);

  /** Runs one thing at a time; closes once it has something to show. */
  async function run(what: NonNullable<typeof busy>, job: () => unknown) {
    if (busy) return;
    setBusy(what);
    const done = await job();
    setBusy(null);
    if (done) dialog.current?.close();
  }

  const add = (how: 'file' | 'folder') =>
    emulator && run(how, () => props.onAdd(how, emulator.kind));

  async function pick(kind: EmulatorKind) {
    if (!props.emulators.some((e) => e.kind === kind && e.path)) {
      const list = await props.onSetUp(kind);
      // Set up, the app shows the next step itself; with the .exe picker
      // canceled, the consoles stay up.
      if (list.some((e) => e.kind === kind && e.path)) dialog.current?.close();
      return;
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
          {page
            ? `Add ${page.name} games`
            : props.justSetUp
              ? `Add ${emulator?.name} games`
              : 'Add emulated game'}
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
          {props.justSetUp && (
            <p className="hint add-game-step">{emulator.name} is set up.</p>
          )}
          {!page && !props.justSetUp && (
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
          {own === null && (
            <p className="hint add-game-step" role="status">
              Looking for {emulator.name}'s games folders…
            </p>
          )}
          {own && own.length > 0 && (
            <fieldset className="own-folders">
              <legend>Folders {emulator.name} already lists</legend>
              {own.map((folder) => (
                <label key={folder.id} className="found-check">
                  <input
                    type="checkbox"
                    checked={!unticked.has(folder.id)}
                    onChange={() =>
                      setUnticked((set) => {
                        const next = new Set(set);
                        if (!next.delete(folder.id)) next.add(folder.id);
                        return next;
                      })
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
              <button
                className="button glossy-text"
                autoFocus
                disabled={picked.length === 0}
                onClick={() =>
                  run('own', () =>
                    props.onAddOwn?.(picked.map((folder) => folder.id)),
                  )
                }
              >
                {busy === 'own'
                  ? 'Adding…'
                  : `Add games from ${picked.length === 1 ? 'this folder' : `${picked.length} folders`}`}
              </button>
            </fieldset>
          )}
          {mine && mine.length > 0 ? (
            <FolderList
              folders={mine}
              system={page?.id}
              onRemove={folders.remove}
            />
          ) : (
            mine &&
            own?.length === 0 && (
              <p className="hint add-game-step">
                {played > 0
                  ? `Your ${played} ${page?.name ?? emulator.name} ${played === 1 ? 'game was' : 'games were'} added as files. Choose a games folder and Addedami also adds new games from it each time it starts.`
                  : NO_FOLDERS}
              </p>
            )
          )}
          <div className="add-game-actions" aria-busy={busy !== null}>
            <button
              className={own?.length ? 'button plain' : 'button glossy-text'}
              data-folder-fallback
              onClick={() => add('folder')}
            >
              {busy === 'folder' ? 'Adding…' : 'Choose games folders'}
            </button>
            <button className="button plain" onClick={() => add('file')}>
              {busy === 'file' ? 'Adding…' : 'Choose game files'}
            </button>
            {mine && mine.length > 0 && (
              <button
                className="button plain"
                onClick={() => run('scan', folders.rescan)}
              >
                {busy === 'scan' ? 'Rescanning…' : 'Rescan'}
              </button>
            )}
          </div>
          {!page && !props.justSetUp && (
            <button className="link-button" onClick={() => setSettingUp(true)}>
              A game for another console? Set up its emulator
            </button>
          )}
        </>
      )}
    </dialog>
  );
}
