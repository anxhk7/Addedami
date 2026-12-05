import {
  StrictMode,
  useEffect,
  useLayoutEffect,
  useRef,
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
import { LibrarySection, SettingsSection, VIEW_KEY } from './sections.tsx';
import { libraryIndex, pageOf, parsePages, type Page } from './pages.ts';
import { PageIconView, PageMoveContext } from './pages-ui.tsx';
import logo from './assets/branding/Addedami-Pearl.png';
import './index.css';

const api = window.addedami;
const ACCENT_KEY = 'addedami.accent';
const PAGES_KEY = 'addedami.pages';

/** A blade: one library page, the whole library, or Settings. */
type Blade = { id: string; title: string; icon: ReactNode; page?: Page };

function usePages() {
  const [pages, setPages] = useState(() =>
    parsePages(localStorage.getItem(PAGES_KEY)),
  );
  useEffect(
    () => localStorage.setItem(PAGES_KEY, JSON.stringify(pages)),
    [pages],
  );
  return [pages, setPages] as const;
}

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
  const [active, setActive] = useState('library');
  const [errors, setErrors] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
  const [accent, setAccent] = useAccent();
  const [pages, setPages] = usePages();
  const [emulators, setEmulators] = useState<EmulatorInfo[]>([]);

  const blades: Blade[] = [
    ...(pages.split
      ? pages.list.map((page) => ({
          id: `page-${page.id}`,
          title: page.name,
          icon: <PageIconView icon={page.icon} />,
          page,
        }))
      : [{ id: 'library', title: 'Library', icon: <LibraryIcon /> }]),
    { id: 'settings', title: 'Settings', icon: <SettingsIcon /> },
  ];
  // A removed page, or pages turned on or off: the first blade opens.
  const activeIndex = Math.max(
    0,
    blades.findIndex((blade) => blade.id === active),
  );
  const current = blades[activeIndex];

  // Drops arrive through a listener set up once; it reads the latest state.
  const latest = useRef({ library, pages, current });
  useLayoutEffect(() => {
    latest.current = { library, pages, current };
  });

  useEffect(() => {
    api.list().then(setLibrary);
    api.emulators().then(setEmulators);
  }, []);

  async function showAdded({ library: next, added, errors }: AddResult) {
    const { library: before, pages, current } = latest.current;
    const known = new Set(before.map((entry) => entry.id));
    const fresh = next.filter((entry) => !known.has(entry.id));
    setLibrary(next);
    if (added === 0 && errors.length === 0) return; // dialog canceled
    const summary =
      added > 0 && errors.length > 0
        ? [`Added ${added}. Some couldn't be added:`]
        : [];
    setErrors([...summary, ...errors]);
    const page = current.page;
    if (page) {
      // Added while a page is open: it stays on that page.
      const elsewhere = fresh
        .filter((entry) => pageOf(entry, pages) !== page.id)
        .map((entry) => entry.id);
      if (elsewhere.length > 0) {
        setLibrary(await api.setPage(elsewhere, page.id));
      }
    } else if (current.id === 'settings') {
      setActive(
        pages.split && fresh.length > 0
          ? `page-${pageOf(fresh[0], pages)}`
          : 'library',
      );
    }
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

  function content(blade: Blade): ReactNode {
    if (blade.id === 'settings') {
      return (
        <SettingsSection
          accent={accent}
          onAccent={setAccent}
          pages={pages}
          onPages={setPages}
          emulators={emulators}
          onChooseEmulator={async (kind) =>
            setEmulators(await api.chooseEmulator(kind))
          }
          onAddGamesFolder={(kind) => add(() => api.addGamesFolder(kind))}
          onClearEmulator={async (kind) =>
            setEmulators(await api.clearEmulator(kind))
          }
        />
      );
    }
    const page = blade.page;
    const shown = page
      ? library.filter((entry) => pageOf(entry, pages) === page.id)
      : library;
    return (
      <LibrarySection
        title={blade.title}
        viewKey={page ? `addedami.view.${page.id}` : VIEW_KEY}
        pageId={page?.id ?? null}
        library={shown}
        errors={errors}
        onLaunch={launch}
        onRemove={remove}
        onMove={(id, to) => move(id, libraryIndex(library, shown, id, to))}
        onRename={rename}
        onShowInFolder={showInFolder}
        onAdd={() => add(api.addPrograms)}
      />
    );
  }

  const pageMove =
    pages.split && pages.list.length > 1
      ? {
          pages: pages.list,
          pageOf: (entry: Entry) => pageOf(entry, pages),
          onMove: async (ids: string[], page: string) =>
            setLibrary(await api.setPage(ids, page)),
        }
      : null;

  // Arrow keys move between spines, ready for keyboard and controller use.
  function onSpineKey(event: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[
      event.key
    ];
    if (!step) return;
    event.preventDefault();
    const next = blades[(index + step + blades.length) % blades.length];
    setActive(next.id);
    document.getElementById(`${next.id}-spine`)?.focus();
  }

  return (
    <PageMoveContext value={pageMove}>
      <Aurora />
      <div className="app">
        <main className="blades">
          {blades.map((blade, index) => {
            const open = index === activeIndex;
            return (
              <section
                key={blade.id}
                className={open ? 'blade open' : 'blade'}
                // Blades nearer the open one sit on top, like a fanned stack;
                // --depth dims them and --side throws their shadow outward.
                style={
                  {
                    zIndex: blades.length - Math.abs(index - activeIndex),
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
                    {content(blade)}
                  </div>
                )}
              </section>
            );
          })}
        </main>
        <footer className="brand">
          <div
            className="wordmark"
            role="img"
            aria-label="Addedami"
            style={{ maskImage: `url(${logo})` }}
          />
        </footer>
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
    </PageMoveContext>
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
