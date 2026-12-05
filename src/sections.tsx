import {
  Fragment,
  useContext,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
} from 'react';
import { idsBetween, moveEntry, type Entry } from './library.ts';
import type { EmulatorInfo, EmulatorKind } from './emulators.ts';
import { EntryActions, RenameField } from './actions.tsx';
import { DEFAULT_ACCENT } from './color.ts';
import { CoverFlow } from './coverflow.tsx';
import {
  AlertIcon,
  CheckIcon,
  CloseIcon,
  CoverFlowIcon,
  EntryIcon,
  LibraryIcon,
  PlusIcon,
} from './icons.tsx';
import { LOGOS } from './logos.ts';
import type { Pages } from './pages.ts';
import { PageMoveContext, PagesSettings } from './pages-ui.tsx';

/** The whole library's view; each page keeps its own under its ID. */
export const VIEW_KEY = 'addedami.libraryView';
const VIEWS = [
  { id: 'grid', title: 'Grid', icon: <LibraryIcon /> },
  { id: 'coverflow', title: 'Cover flow', icon: <CoverFlowIcon /> },
] as const;
type View = (typeof VIEWS)[number]['id'];

function useView(key: string) {
  const [view, setView] = useState<View>(() =>
    localStorage.getItem(key) === 'coverflow' ? 'coverflow' : 'grid',
  );
  useEffect(() => localStorage.setItem(key, view), [key, view]);
  return [view, setView] as const;
}

function Notice({ messages }: { messages: string[] }) {
  if (messages.length === 0) return null;
  return (
    <div className="notice" role="alert">
      <span className="notice-orb">
        <AlertIcon />
      </span>
      <div>
        {messages.map((message, i) => (
          <p key={i}>{message}</p>
        ))}
      </div>
    </div>
  );
}

export function LibrarySection(props: {
  title: string;
  viewKey: string;
  /** The page shown, or null for the whole library. */
  pageId: string | null;
  library: Entry[];
  errors: string[];
  onLaunch: (entry: Entry) => void;
  onRemove: (ids: string[]) => void;
  onRename: (entry: Entry, name: string) => void;
  onShowInFolder: (entry: Entry) => void;
  onMove: (id: string, to: number) => void;
  onAdd: () => void;
}) {
  const { library, pageId } = props;
  const [view, setView] = useView(props.viewKey);
  const pageMove = useContext(PageMoveContext);
  // The tile being dragged, and the order shown while it's over the others.
  const [dragged, setDragged] = useState<string | null>(null);
  const [preview, setPreview] = useState<Entry[] | null>(null);
  const tiles = preview ?? library;
  // The ticked entry IDs while selecting, null otherwise.
  const [selection, setSelection] = useState<Set<string> | null>(null);
  const [confirming, setConfirming] = useState(false);
  // Where a Shift+click range starts: the last entry ticked or unticked.
  const anchor = useRef<string | null>(null);
  const ticked = library.filter((entry) => selection?.has(entry.id));
  const allTicked = ticked.length === library.length;

  function stopSelecting() {
    setSelection(null);
    setConfirming(false);
    anchor.current = null;
  }

  // Ctrl+click and Shift+click start selecting, as in File Explorer.
  function onTileClick(entry: Entry, event: MouseEvent) {
    if (!selection && !event.ctrlKey && !event.shiftKey) {
      props.onLaunch(entry);
      return;
    }
    const next = new Set(selection);
    if (event.shiftKey && anchor.current) {
      idsBetween(library, anchor.current, entry.id).forEach((id) =>
        next.add(id),
      );
    } else {
      if (!next.delete(entry.id)) next.add(entry.id);
      anchor.current = entry.id;
    }
    setConfirming(false);
    setSelection(next);
  }

  function onGridKey(event: KeyboardEvent) {
    if (!selection) return;
    if (event.key === 'Escape') {
      stopSelecting();
    } else if (event.key === 'a' && event.ctrlKey) {
      event.preventDefault();
      setSelection(new Set(library.map((entry) => entry.id)));
    }
  }

  function removeTicked() {
    props.onRemove(ticked.map((entry) => entry.id));
    stopSelecting();
  }
  return (
    <>
      <header className="panel-head">
        <h1>{props.title}</h1>
        <p>
          {library.length} {library.length === 1 ? 'program' : 'programs'}
        </p>
        <button
          className="add-orb glossy-text"
          aria-label="Add programs"
          title="Add programs, shortcuts or games"
          onClick={props.onAdd}
        >
          <PlusIcon />
        </button>
        {view === 'grid' && library.length > 0 && (
          <button
            className="button plain select-toggle"
            aria-pressed={selection !== null}
            title="Select several (or Ctrl+click and Shift+click)"
            onClick={() =>
              selection ? stopSelecting() : setSelection(new Set())
            }
          >
            Select
          </button>
        )}
        <div className="view-toggle" role="group" aria-label="View">
          {VIEWS.map((option) => (
            <button
              key={option.id}
              aria-pressed={view === option.id}
              aria-label={option.title}
              title={option.title}
              onClick={() => {
                stopSelecting();
                setView(option.id);
              }}
            >
              {option.icon}
            </button>
          ))}
        </div>
      </header>
      <Notice messages={props.errors} />
      {library.length === 0 ? (
        <div className="empty">
          <p>
            {pageId
              ? 'Nothing on this page yet. Click + or drag programs, shortcuts or games onto the window to add them here, or move one here with its ⋯ menu.'
              : 'Your library is empty. Click + to pick programs, shortcuts or games, or drag them onto this window.'}
          </p>
          <button className="button glossy-text" onClick={props.onAdd}>
            Add programs
          </button>
        </div>
      ) : view === 'coverflow' ? (
        <CoverFlow
          library={library}
          onLaunch={props.onLaunch}
          onRename={props.onRename}
          onShowInFolder={props.onShowInFolder}
          onRemove={(entry) => props.onRemove([entry.id])}
          onMove={props.onMove}
        />
      ) : (
        <>
          <ul
            className="grid"
            onKeyDown={onGridKey}
            // Both must be canceled for the grid to take the drop.
            onDragEnter={(event) => {
              if (dragged) event.preventDefault();
            }}
            onDragOver={(event) => {
              if (dragged) event.preventDefault();
            }}
            onDrop={() => {
              if (dragged) {
                props.onMove(
                  dragged,
                  tiles.findIndex((entry) => entry.id === dragged),
                );
              }
            }}
          >
            {tiles.map((entry, index) => (
              <Tile
                key={entry.id}
                entry={entry}
                ticked={selection ? selection.has(entry.id) : null}
                dragged={entry.id === dragged}
                onDragStart={() => setDragged(entry.id)}
                // The others make room as it passes over them.
                onDragEnter={() => {
                  if (dragged && dragged !== entry.id) {
                    setPreview(moveEntry(tiles, dragged, index));
                  }
                }}
                // Dropped outside the grid, or canceled: the order goes back.
                onDragEnd={() => {
                  setDragged(null);
                  setPreview(null);
                }}
                onNudge={(step) => props.onMove(entry.id, index + step)}
                onClick={(event) => onTileClick(entry, event)}
                onRename={(name) => props.onRename(entry, name)}
                onShowInFolder={() => props.onShowInFolder(entry)}
                onRemove={() => props.onRemove([entry.id])}
              />
            ))}
          </ul>
          {selection && (
            <div
              className="select-bar"
              role="toolbar"
              aria-label="Selection"
              onKeyDown={onGridKey}
            >
              {/* Keyed, so focus on Remove doesn't carry over to the
                  confirming Remove and delete on a second press. */}
              {confirming ? (
                <Fragment key="confirm">
                  <p>Remove {ticked.length} from library?</p>
                  <button
                    className="button plain"
                    autoFocus
                    onClick={() => setConfirming(false)}
                  >
                    Cancel
                  </button>
                  <button className="button danger" onClick={removeTicked}>
                    Remove
                  </button>
                </Fragment>
              ) : (
                <Fragment key="select">
                  <p aria-live="polite">{ticked.length} selected</p>
                  <button
                    className="button plain"
                    onClick={() =>
                      setSelection(
                        new Set(
                          allTicked ? [] : library.map((entry) => entry.id),
                        ),
                      )
                    }
                  >
                    {allTicked ? 'Deselect all' : 'Select all'}
                  </button>
                  {pageMove && (
                    <select
                      className="move-select"
                      aria-label="Move the selected to a page"
                      value=""
                      disabled={ticked.length === 0}
                      onChange={(event) => {
                        pageMove.onMove(
                          ticked.map((entry) => entry.id),
                          event.target.value,
                        );
                        stopSelecting();
                      }}
                    >
                      <option value="" disabled>
                        Move to…
                      </option>
                      {pageMove.pages
                        .filter((page) => page.id !== pageId)
                        .map((page) => (
                          <option key={page.id} value={page.id}>
                            {page.name}
                          </option>
                        ))}
                    </select>
                  )}
                  <button
                    className="button danger"
                    disabled={ticked.length === 0}
                    onClick={() => setConfirming(true)}
                  >
                    Remove
                  </button>
                  <button className="button plain" onClick={stopSelecting}>
                    Cancel
                  </button>
                </Fragment>
              )}
            </div>
          )}
        </>
      )}
    </>
  );
}

/**
 * A program tile. Its actions sit behind the ⋯ button, in a bar over the tile.
 * While selecting (`ticked` isn't null) a click ticks it instead of launching.
 * Dragging it, or Alt+Left and Alt+Right, moves it in the library.
 */
function Tile(props: {
  entry: Entry;
  ticked: boolean | null;
  dragged: boolean;
  onDragStart: () => void;
  onDragEnter: () => void;
  onDragEnd: () => void;
  onNudge: (step: number) => void;
  onClick: (event: MouseEvent) => void;
  onRename: (name: string) => void;
  onShowInFolder: () => void;
  onRemove: () => void;
}) {
  const { entry, ticked } = props;
  const launch = useRef<HTMLButtonElement>(null);
  const [renaming, setRenaming] = useState(false);
  const selecting = ticked !== null;

  return (
    <li
      className={`tile${renaming ? ' renaming' : ''}${ticked ? ' ticked' : ''}${props.dragged ? ' dragged' : ''}`}
      draggable={!selecting && !renaming}
      onDragStart={(event) => {
        event.dataTransfer.effectAllowed = 'move';
        props.onDragStart();
      }}
      onDragEnter={props.onDragEnter}
      onDragEnd={props.onDragEnd}
    >
      <button
        ref={launch}
        className="tile-launch"
        title={selecting ? `Select ${entry.name}` : `Launch ${entry.name}`}
        aria-pressed={selecting ? ticked : undefined}
        onClick={props.onClick}
        onKeyDown={(event) => {
          const step = event.altKey
            ? { ArrowLeft: -1, ArrowRight: 1 }[event.key]
            : undefined;
          if (!step) return;
          event.preventDefault();
          props.onNudge(step);
          // React may move this tile's node, which drops its focus.
          requestAnimationFrame(() => launch.current?.focus());
        }}
      >
        {selecting && (
          <span className="tile-check" aria-hidden="true">
            {ticked && <CheckIcon />}
          </span>
        )}
        <span className="tile-art">
          {entry.icon ? (
            <EntryIcon entry={entry} />
          ) : (
            <span className="tile-initial" aria-hidden="true">
              {entry.name.charAt(0)}
            </span>
          )}
        </span>
        <span className="tile-name">{entry.name}</span>
      </button>
      {renaming && (
        <RenameField
          entry={entry}
          className="tile-rename"
          returnFocus={() => launch.current?.focus()}
          onRename={props.onRename}
          onClose={() => setRenaming(false)}
        />
      )}
      {!selecting && (
        <EntryActions
          entry={entry}
          placement="tile"
          onRename={() => setRenaming(true)}
          onShowInFolder={props.onShowInFolder}
          onRemove={props.onRemove}
        />
      )}
    </li>
  );
}

const PRESETS = [
  { name: 'Navy', value: DEFAULT_ACCENT },
  { name: 'Aqua', value: '#1683c0' },
  { name: 'Leaf', value: '#3a8a2c' },
  { name: 'Ember', value: '#cf5a17' },
  { name: 'Orchid', value: '#9b3fa8' },
  { name: 'Graphite', value: '#4b5563' },
];

export function SettingsSection(props: {
  accent: string;
  onAccent: (color: string) => void;
  pages: Pages;
  onPages: (pages: Pages) => void;
  emulators: EmulatorInfo[];
  onChooseEmulator: (kind: EmulatorKind) => void;
  onAddGamesFolder: (kind: EmulatorKind) => void;
  onClearEmulator: (kind: EmulatorKind) => void;
}) {
  const { accent, onAccent } = props;
  const isPreset = PRESETS.some((p) => p.value === accent);
  const added = props.emulators.filter((emulator) => emulator.path);
  return (
    <>
      <header className="panel-head">
        <h1>Settings</h1>
      </header>
      <div className="settings-columns">
        {/* Two columns when there's room: looks, then emulators. */}
        <div className="settings-column">
          <fieldset className="setting">
            <legend>Accent color</legend>
            <div className="swatches">
              {PRESETS.map((preset) => (
                <label key={preset.value} className="swatch">
                  <input
                    type="radio"
                    name="accent"
                    value={preset.value}
                    checked={accent === preset.value}
                    onChange={() => onAccent(preset.value)}
                  />
                  <span
                    className="orb"
                    style={{ backgroundColor: preset.value }}
                  />
                  <span className="swatch-name">{preset.name}</span>
                </label>
              ))}
              <label className={isPreset ? 'swatch' : 'swatch selected'}>
                <input
                  type="color"
                  value={accent}
                  onChange={(event) => onAccent(event.target.value)}
                />
                <span className="swatch-name">Custom</span>
              </label>
            </div>
          </fieldset>
          <PagesSettings pages={props.pages} onChange={props.onPages} />
        </div>
        <div className="settings-column">
          <fieldset className="setting">
            <legend>Emulators</legend>
            <p className="hint">
              Add an emulator, then a folder of its games, or single games with
              + or by dragging them onto the window.
            </p>
            <ul className="emulators">
              {added.map((emulator) => (
                <li key={emulator.kind} className="emulator">
                  <div className="emulator-title">
                    <strong>{emulator.name}</strong>
                    <SystemLogos systems={emulator.systems} />
                  </div>
                  <p
                    className="emulator-path"
                    title={emulator.path ?? undefined}
                  >
                    {emulator.path}
                  </p>
                  <div className="emulator-actions">
                    <button
                      className="button glossy-text"
                      onClick={() => props.onAddGamesFolder(emulator.kind)}
                    >
                      Add games folder
                    </button>
                    <button
                      className="button plain"
                      onClick={() => props.onChooseEmulator(emulator.kind)}
                    >
                      Change
                    </button>
                    <button
                      className="button plain"
                      aria-label={`Remove ${emulator.name}`}
                      onClick={() => props.onClearEmulator(emulator.kind)}
                    >
                      Remove
                    </button>
                  </div>
                </li>
              ))}
              <AddEmulator
                emulators={props.emulators}
                onPick={props.onChooseEmulator}
              />
            </ul>
          </fieldset>
        </div>
      </div>
    </>
  );
}

type System = EmulatorInfo['systems'][number];

function SystemLogos({ systems }: { systems: System[] }) {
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

/**
 * The Add emulator tile. It opens in place into every console; a console
 * drops down its emulators, and picking one asks where it's installed.
 */
function AddEmulator(props: {
  emulators: EmulatorInfo[];
  onPick: (kind: EmulatorKind) => void;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const reopen = useRef(false);
  const consoles = [
    ...new Map(
      props.emulators.flatMap((e) => e.systems).map((s) => [s.id, s]),
    ).values(),
  ];

  // Back on the tile after closing, so the keyboard isn't lost.
  useEffect(() => {
    if (!open && reopen.current) button.current?.focus();
  }, [open]);

  function close() {
    reopen.current = true;
    setOpen(false);
  }

  if (!open) {
    return (
      <li className="add-emulator-slot">
        <button
          ref={button}
          className="add-emulator"
          aria-expanded="false"
          onClick={() => setOpen(true)}
        >
          <span className="add-emulator-orb glossy">
            <PlusIcon />
          </span>
          Add emulator
        </button>
      </li>
    );
  }

  return (
    <li
      className="add-emulator-slot open"
      onKeyDown={(event) => {
        // While a console's menu is open, Esc closes just that menu.
        const menuOpen = event.currentTarget.querySelector(
          '.console-menu:popover-open',
        );
        if (event.key === 'Escape' && !menuOpen) close();
      }}
    >
      <div className="console-picker-head">
        <h2>Choose a console</h2>
        <button
          className="picker-icon"
          aria-label="Close"
          title="Close"
          onClick={close}
        >
          <CloseIcon />
        </button>
      </div>
      <ul className="console-grid">
        {consoles.map((system, i) => (
          <ConsoleTile
            key={system.id}
            system={system}
            emulators={props.emulators.filter((e) =>
              e.systems.some((s) => s.id === system.id),
            )}
            first={i === 0}
            onPick={(kind) => {
              close();
              props.onPick(kind);
            }}
          />
        ))}
      </ul>
    </li>
  );
}

/** A console, and the menu of its emulators that drops down from it. */
function ConsoleTile(props: {
  system: System;
  emulators: EmulatorInfo[];
  first: boolean;
  onPick: (kind: EmulatorKind) => void;
}) {
  const { system } = props;
  const menu = useRef<HTMLDivElement>(null);
  const id = `console-menu-${system.id}`;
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
            disabled={Boolean(emulator.path)}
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
