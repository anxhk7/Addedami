import type { Entry } from './library.ts';
import { DEFAULT_ACCENT } from './color.ts';
import { AlertIcon, CloseIcon, DesktopIcon, FolderIcon } from './icons.tsx';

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
  onAddPrograms: () => void;
}) {
  const { library } = props;
  return (
    <>
      <header className="panel-head">
        <h1>Library</h1>
        <p>
          {library.length} {library.length === 1 ? 'program' : 'programs'}
        </p>
      </header>
      <Notice messages={props.errors} />
      {library.length === 0 ? (
        <div className="empty">
          <p>
            Your library is empty. Add programs or import shortcuts from your
            desktop to see them here.
          </p>
          <button className="button glossy-text" onClick={props.onAddPrograms}>
            Add programs
          </button>
        </div>
      ) : (
        <ul className="grid">
          {library.map((entry) => (
            <li key={entry.id} className="tile">
              <button
                className="tile-launch"
                title={`Launch ${entry.name}`}
                onClick={() => props.onLaunch(entry)}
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
              <button
                className="tile-remove"
                aria-label={`Remove ${entry.name}`}
                title="Remove from library"
                onClick={() => props.onRemove(entry)}
              >
                <CloseIcon />
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

export function AddSection(props: {
  errors: string[];
  onChoose: () => void;
  onImport: () => void;
}) {
  return (
    <>
      <header className="panel-head">
        <h1>Add Programs</h1>
      </header>
      <Notice messages={props.errors} />
      <div className="choices">
        <button className="choice" onClick={props.onChoose}>
          <span className="choice-icon glossy">
            <FolderIcon />
          </span>
          <strong>Choose programs</strong>
          <span>Pick .exe files or shortcuts from any folder.</span>
        </button>
        <button className="choice" onClick={props.onImport}>
          <span className="choice-icon glossy">
            <DesktopIcon />
          </span>
          <strong>Import from Desktop</strong>
          <span>
            Select one or many desktop shortcuts. Their launch options and start
            folders come with them.
          </span>
        </button>
      </div>
      <p className="hint">
        Steam desktop shortcuts (.url files) can't be imported yet.
      </p>
    </>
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
