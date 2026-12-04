import {
  StrictMode,
  useEffect,
  useLayoutEffect,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { createRoot } from 'react-dom/client';
import { moveEntry, type AddResult, type Entry } from './library.ts';
import type { EmulatorInfo } from './emulators.ts';
import { accentSurface, DEFAULT_ACCENT, isHexColor, textOn } from './color.ts';
import { LibraryIcon, PlusIcon, SettingsIcon } from './icons.tsx';
import { LibrarySection, SettingsSection } from './sections.tsx';
import logo from './assets/branding/Addedami-Pearl.png';
import './index.css';

const api = window.addedami;
const ACCENT_KEY = 'addedami.accent';

const BLADES = [
  { id: 'library', title: 'Library', icon: <LibraryIcon /> },
  { id: 'settings', title: 'Settings', icon: <SettingsIcon /> },
] as const;
type BladeId = (typeof BLADES)[number]['id'];

function useAccent() {
  const [accent, setAccent] = useState(() => {
    const saved = localStorage.getItem(ACCENT_KEY);
    return isHexColor(saved) ? saved : DEFAULT_ACCENT;
  });
  // Layout effect so a saved accent is applied before the first paint.
  useLayoutEffect(() => {
    const root = document.documentElement.style;
    root.setProperty('--accent', accent);
    root.setProperty('--on-accent', textOn(accent));
    const { surface, text } = accentSurface(accent);
    root.setProperty('--accent-surface', surface);
    root.setProperty('--on-accent-surface', text);
    localStorage.setItem(ACCENT_KEY, accent);
  }, [accent]);
  return [accent, setAccent] as const;
}

function App() {
  const [library, setLibrary] = useState<Entry[]>([]);
  const [active, setActive] = useState<BladeId>('library');
  const [errors, setErrors] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
  const [accent, setAccent] = useAccent();
  const [emulators, setEmulators] = useState<EmulatorInfo[]>([]);

  useEffect(() => {
    api.list().then(setLibrary);
    api.emulators().then(setEmulators);
  }, []);

  function showAdded({ library, added, errors }: AddResult) {
    setLibrary(library);
    if (added === 0 && errors.length === 0) return; // dialog canceled
    setActive('library');
    const summary =
      added > 0 && errors.length > 0
        ? [`Added ${added}. Some couldn't be added:`]
        : [];
    setErrors([...summary, ...errors]);
  }

  async function add(pick: () => Promise<AddResult>) {
    showAdded(await pick());
  }

  // Dropped files are added by the preload; this only shows the overlay and
  // the result. The counter survives dragenter/dragleave on child elements.
  useEffect(() => {
    let depth = 0;
    const hasFiles = (event: DragEvent) =>
      event.dataTransfer?.types.includes('Files') ?? false;
    const enter = (event: DragEvent) => {
      if (hasFiles(event) && ++depth === 1) setDragging(true);
    };
    const leave = (event: DragEvent) => {
      if (hasFiles(event) && --depth === 0) setDragging(false);
    };
    const drop = () => {
      depth = 0;
      setDragging(false);
    };
    window.addEventListener('dragenter', enter);
    window.addEventListener('dragleave', leave);
    window.addEventListener('drop', drop);
    return () => {
      window.removeEventListener('dragenter', enter);
      window.removeEventListener('dragleave', leave);
      window.removeEventListener('drop', drop);
    };
  }, []);

  useEffect(() => api.onDrop(showAdded), []);

  async function launch(entry: Entry) {
    const error = await api.launch(entry.id);
    setErrors(error ? [error] : []);
  }

  async function remove(ids: string[]) {
    setLibrary(await api.remove(ids));
  }

  async function move(id: string, to: number) {
    // Shown at once, so a dropped game doesn't jump back while main saves.
    setLibrary((current) => moveEntry(current, id, to));
    setLibrary(await api.move(id, to));
  }

  async function rename(entry: Entry, name: string) {
    setLibrary(await api.rename(entry.id, name));
  }

  async function showInFolder(entry: Entry) {
    const error = await api.showInFolder(entry.id);
    setErrors(error ? [error] : []);
  }

  const content: Record<BladeId, ReactNode> = {
    library: (
      <LibrarySection
        library={library}
        errors={errors}
        onLaunch={launch}
        onRemove={remove}
        onMove={move}
        onRename={rename}
        onShowInFolder={showInFolder}
        onAdd={() => add(api.addPrograms)}
      />
    ),
    settings: (
      <SettingsSection
        accent={accent}
        onAccent={setAccent}
        emulators={emulators}
        onChooseEmulator={async (kind) =>
          setEmulators(await api.chooseEmulator(kind))
        }
        onAddGamesFolder={(kind) => add(() => api.addGamesFolder(kind))}
        onClearEmulator={async (kind) =>
          setEmulators(await api.clearEmulator(kind))
        }
      />
    ),
  };

  const activeIndex = BLADES.findIndex((blade) => blade.id === active);

  // Arrow keys move between spines, ready for keyboard and controller use.
  function onSpineKey(event: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[
      event.key
    ];
    if (!step) return;
    event.preventDefault();
    const next = BLADES[(index + step + BLADES.length) % BLADES.length];
    setActive(next.id);
    document.getElementById(`${next.id}-spine`)?.focus();
  }

  return (
    <>
      <Aurora />
      <div className="app">
        <header className="topbar">
          <div
            className="wordmark"
            role="img"
            aria-label="Addedami"
            style={{ maskImage: `url(${logo})` }}
          />
          <button
            className="add-orb glossy-text"
            aria-label="Add programs"
            title="Add programs, shortcuts or games"
            onClick={() => add(api.addPrograms)}
          >
            <PlusIcon />
          </button>
        </header>
        <main className="blades">
          {BLADES.map((blade, index) => {
            const open = blade.id === active;
            return (
              <section
                key={blade.id}
                className={open ? 'blade open' : 'blade'}
                // Blades nearer the open one sit on top, like a fanned stack;
                // --depth dims them and --side throws their shadow outward.
                style={
                  {
                    zIndex: BLADES.length - Math.abs(index - activeIndex),
                    '--depth': Math.abs(index - activeIndex),
                    '--side': Math.sign(index - activeIndex),
                  } as CSSProperties
                }
                aria-labelledby={`${blade.id}-spine`}
              >
                <button
                  id={`${blade.id}-spine`}
                  className="spine"
                  aria-expanded={open}
                  aria-controls={`${blade.id}-panel`}
                  onClick={() => setActive(blade.id)}
                  onKeyDown={(event) => onSpineKey(event, index)}
                >
                  {blade.icon}
                  <span>{blade.title}</span>
                </button>
                {open && (
                  <div id={`${blade.id}-panel`} className="panel">
                    {content[blade.id]}
                  </div>
                )}
              </section>
            );
          })}
        </main>
      </div>
      {dragging && (
        <div className="drop-overlay" aria-hidden="true">
          <div className="drop-card">
            <span className="add-orb glossy-text">
              <PlusIcon />
            </span>
            <p>Drop programs, shortcuts or games to add them</p>
          </div>
        </div>
      )}
    </>
  );
}

/** The sky's light ribbons. Colors come from the accent in index.css. */
function Aurora() {
  return (
    <svg
      className="aurora"
      viewBox="0 0 1440 900"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="aurora-fill" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" className="aurora-a" />
          <stop offset="0.55" className="aurora-b" />
          <stop offset="1" className="aurora-a" />
        </linearGradient>
        <linearGradient id="aurora-line" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#fff" stopOpacity="0" />
          <stop offset="0.45" stopColor="#fff" stopOpacity="0.9" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path
        d="M0 470 C 300 380 610 600 930 500 S 1290 400 1440 450 L 1440 900 L 0 900 Z"
        fill="url(#aurora-fill)"
      />
      <path
        d="M0 525 C 340 435 660 650 1000 540 S 1340 470 1440 500"
        fill="none"
        stroke="url(#aurora-line)"
        strokeWidth="3"
      />
      <path
        d="M0 580 C 380 500 720 700 1060 595 S 1360 550 1440 572"
        fill="none"
        stroke="url(#aurora-line)"
        strokeWidth="1.5"
        opacity="0.7"
      />
    </svg>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
