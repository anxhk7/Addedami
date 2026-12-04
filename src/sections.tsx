import { useEffect, useRef, useState } from 'react';
import type { Entry } from './library.ts';
import type { EmulatorInfo, EmulatorKind } from './emulators.ts';
import { EntryActions, RenameField } from './actions.tsx';
import { DEFAULT_ACCENT } from './color.ts';
import { CoverFlow } from './coverflow.tsx';
import { AlertIcon, CoverFlowIcon, LibraryIcon } from './icons.tsx';

const VIEW_KEY = 'addedami.libraryView';
const VIEWS = [
  { id: 'grid', title: 'Grid', icon: <LibraryIcon /> },
  { id: 'coverflow', title: 'Cover flow', icon: <CoverFlowIcon /> },
] as const;
type View = (typeof VIEWS)[number]['id'];

function useView() {
  const [view, setView] = useState<View>(() =>
    localStorage.getItem(VIEW_KEY) === 'coverflow' ? 'coverflow' : 'grid',
  );
  useEffect(() => localStorage.setItem(VIEW_KEY, view), [view]);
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
  library: Entry[];
  errors: string[];
  onLaunch: (entry: Entry) => void;
  onRemove: (entry: Entry) => void;
  onRename: (entry: Entry, name: string) => void;
  onShowInFolder: (entry: Entry) => void;
  onAdd: () => void;
}) {
  const { library } = props;
  const [view, setView] = useView();
  return (
    <>
      <header className="panel-head">
        <h1>Library</h1>
        <p>
          {library.length} {library.length === 1 ? 'program' : 'programs'}
        </p>
        <div className="view-toggle" role="group" aria-label="View">
          {VIEWS.map((option) => (
            <button
              key={option.id}
              aria-pressed={view === option.id}
              aria-label={option.title}
              title={option.title}
              onClick={() => setView(option.id)}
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
            Your library is empty. Click + to pick programs, shortcuts or games,
            or drag them onto this window.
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
          onRemove={props.onRemove}
        />
      ) : (
        <ul className="grid">
          {library.map((entry) => (
            <Tile
              key={entry.id}
              entry={entry}
              onLaunch={() => props.onLaunch(entry)}
              onRename={(name) => props.onRename(entry, name)}
              onShowInFolder={() => props.onShowInFolder(entry)}
              onRemove={() => props.onRemove(entry)}
            />
          ))}
        </ul>
      )}
    </>
  );
}

/** A program tile. Its actions sit behind the ⋯ button, in a bar over the tile. */
function Tile(props: {
  entry: Entry;
  onLaunch: () => void;
  onRename: (name: string) => void;
  onShowInFolder: () => void;
  onRemove: () => void;
}) {
  const { entry } = props;
  const launch = useRef<HTMLButtonElement>(null);
  const [renaming, setRenaming] = useState(false);

  return (
    <li className={renaming ? 'tile renaming' : 'tile'}>
      <button
        ref={launch}
        className="tile-launch"
        title={`Launch ${entry.name}`}
        onClick={props.onLaunch}
      >
        <span className="tile-art">
          {entry.icon ? (
            <img src={entry.icon} alt="" />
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
      <EntryActions
        entry={entry}
        placement="tile"
        onRename={() => setRenaming(true)}
        onShowInFolder={props.onShowInFolder}
        onRemove={props.onRemove}
      />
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
  emulators: EmulatorInfo[];
  onChooseEmulator: (kind: EmulatorKind) => void;
  onAddGamesFolder: (kind: EmulatorKind) => void;
  onClearEmulator: (kind: EmulatorKind) => void;
}) {
  const { accent, onAccent } = props;
  const isPreset = PRESETS.some((p) => p.value === accent);
  return (
    <>
      <header className="panel-head">
        <h1>Settings</h1>
      </header>
      <fieldset className="setting">
        <legend>Accent color</legend>
        <p className="hint">
          Tints the sky, the glass and every button. Navy is the default.
        </p>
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
              <span className="orb" style={{ backgroundColor: preset.value }} />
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
      <fieldset className="setting">
        <legend>Emulators</legend>
        <p className="hint">
          Choose where an emulator is installed, then add a folder of its games,
          or single games with + or by dragging them onto the window.
        </p>
        <ul className="emulators">
          {props.emulators.map((emulator) => (
            <li key={emulator.kind} className="emulator">
              <div>
                <strong>{emulator.name}</strong>
                <span className="hint">{emulator.plays}</span>
                <p className="emulator-path" title={emulator.path ?? undefined}>
                  {emulator.path ?? 'Not set up'}
                </p>
              </div>
              {emulator.path && (
                <button
                  className="button glossy-text"
                  onClick={() => props.onAddGamesFolder(emulator.kind)}
                >
                  Add games folder
                </button>
              )}
              <button
                className="button plain"
                onClick={() => props.onChooseEmulator(emulator.kind)}
              >
                {emulator.path ? 'Change' : 'Choose'}
              </button>
              {emulator.path && (
                <button
                  className="button plain"
                  aria-label={`Remove ${emulator.name}`}
                  onClick={() => props.onClearEmulator(emulator.kind)}
                >
                  Remove
                </button>
              )}
            </li>
          ))}
        </ul>
      </fieldset>
    </>
  );
}
