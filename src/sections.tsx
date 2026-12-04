import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from 'react';
import { MAX_NAME, type Entry } from './library.ts';
import { DEFAULT_ACCENT } from './color.ts';
import { CoverFlow } from './coverflow.tsx';
import {
  AlertIcon,
  CoverFlowIcon,
  FolderIcon,
  LibraryIcon,
  MoreIcon,
  RemoveIcon,
  RenameIcon,
} from './icons.tsx';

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
            Your library is empty. Click + to pick programs or shortcuts from
            your Desktop, or drag them onto this window.
          </p>
          <button className="button glossy-text" onClick={props.onAdd}>
            Add programs
          </button>
        </div>
      ) : view === 'coverflow' ? (
        <CoverFlow library={library} onLaunch={props.onLaunch} />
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

/**
 * A program tile. Its actions sit behind the ⋯ button, in an icon bar laid
 * over the tile, so nothing destructive is one stray click away; removing
 * asks first. The bar is a popover, so Esc or an outside click closes it.
 */
function Tile(props: {
  entry: Entry;
  onLaunch: () => void;
  onRename: (name: string) => void;
  onShowInFolder: () => void;
  onRemove: () => void;
}) {
  const { entry } = props;
  const bar = useRef<HTMLDivElement>(null);
  const launch = useRef<HTMLButtonElement>(null);
  const [renaming, setRenaming] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const id = `actions-${entry.id}`;

  function closeBar(then: () => void) {
    bar.current?.hidePopover();
    then();
  }

  function finishRename(value: string) {
    setRenaming(false);
    if (value.trim() && value !== entry.name) props.onRename(value);
  }

  // Arrow keys move between the icons, for keyboard and controller use.
  function onBarKey(event: KeyboardEvent<HTMLDivElement>) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[
      event.key
    ];
    if (!step) return;
    event.preventDefault();
    const items = Array.from(event.currentTarget.querySelectorAll('button'));
    const current = items.indexOf(document.activeElement as HTMLButtonElement);
    items[(current + step + items.length) % items.length].focus();
  }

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
        // Edits the name in place. Enter or clicking away saves; Esc cancels.
        <input
          className="tile-rename"
          aria-label={`Rename ${entry.name}`}
          defaultValue={entry.name}
          maxLength={MAX_NAME}
          autoFocus
          onFocus={(event) => event.currentTarget.select()}
          onBlur={(event) => finishRename(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === 'Escape') event.currentTarget.value = entry.name;
            if (event.key === 'Escape' || event.key === 'Enter') {
              event.preventDefault();
              launch.current?.focus();
            }
          }}
        />
      )}
      <button
        className="tile-more"
        popoverTarget={id}
        aria-label={`Options for ${entry.name}`}
        title="Options"
      >
        <MoreIcon />
      </button>
      <div
        id={id}
        ref={bar}
        popover="auto"
        className={confirming ? 'tile-actions confirming' : 'tile-actions'}
        role="group"
        aria-label={`Options for ${entry.name}`}
        onKeyDown={onBarKey}
        onToggle={(event) => {
          if (event.newState === 'open') {
            event.currentTarget.querySelector('button')?.focus();
          } else {
            setConfirming(false);
          }
        }}
      >
        {/* Keyed views, so React mounts fresh buttons: reusing the trash
            button for Remove would carry its focus and make a second press
            remove without reading the question. */}
        {confirming ? (
          <Fragment key="confirm">
            <p>Remove from library?</p>
            <button
              className="button plain"
              autoFocus
              onClick={() => setConfirming(false)}
            >
              Cancel
            </button>
            <button
              className="button danger"
              onClick={() => closeBar(props.onRemove)}
            >
              Remove
            </button>
          </Fragment>
        ) : (
          <Fragment key="actions">
            <button
              className="tile-action"
              aria-label="Rename"
              title="Rename"
              autoFocus
              onClick={() => closeBar(() => setRenaming(true))}
            >
              <RenameIcon />
            </button>
            <button
              className="tile-action"
              aria-label="Show in folder"
              title="Show in folder"
              onClick={() => closeBar(props.onShowInFolder)}
            >
              <FolderIcon />
            </button>
            <button
              className="tile-action danger"
              aria-label="Remove from library"
              title="Remove from library"
              onClick={() => setConfirming(true)}
            >
              <RemoveIcon />
            </button>
          </Fragment>
        )}
      </div>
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
    </>
  );
}
