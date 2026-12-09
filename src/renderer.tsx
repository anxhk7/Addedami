import {
  StrictMode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import {
  cleanName,
  MAX_NAME,
  moveEntry,
  type AddResult,
  type Entry,
  type LaunchProblem,
} from './library.ts';
import {
  type EmulatorInfo,
  type EmulatorKind,
  type SystemId,
} from './emulators.ts';
import {
  accentSurface,
  DARK_TEXT,
  DEFAULT_ACCENT,
  isHexColor,
  textOn,
} from './color.ts';
import { LibraryIcon, MoreIcon, PlusIcon, SettingsIcon } from './icons.tsx';
import {
  LibrarySection,
  SettingsSection,
  VIEW_KEY,
  WelcomeSection,
  type Launching,
  type Notice,
} from './sections.tsx';
import type { CoverChoice } from './actions.tsx';
import {
  addedSummary,
  consoleSummary,
  libraryIndex,
  newGamesSummary,
  ownPage,
  pageKind,
  pageOf,
  parsePages,
  withConsolePages,
  type Page,
} from './pages.ts';
import {
  logoOnly,
  PAGE_MENU,
  PageIconView,
  PageMenu,
  PageMoveContext,
} from './pages-ui.tsx';
import { AddEmulatedGame } from './emulators-ui.tsx';
import { FoldersContext, type Folders } from './folders-ui.tsx';
import type { FolderInfo } from './folders.ts';
import { dragToReorder } from './drag-reorder.ts';
import logo from './assets/branding/Addedami-Pearl.png';
import { darkLook, pageLogo } from './logos.ts';
import { nearest, type Direction, type Rect } from './spatial.ts';
import { due, held, type Action } from './gamepad.ts';
import {
  getSetting,
  loadSettings,
  onSettingsFailure,
  retrySettings,
  setSetting,
} from './renderer-settings.ts';
import { GetStarted } from './get-started.tsx';
import './index.css';

const api = window.addedami;
const ACCENT_KEY = 'addedami.accent';
const PAGES_KEY = 'addedami.pages';
const OPEN_KEY = 'addedami.open';
/**
 * Set once Get started has been shown, or offered to a library from before
 * it, so neither happens again.
 */
const GET_STARTED_KEY = 'addedami.getStarted';

/** A tab: one library page, or the whole library when pages are off. */
type Tab = {
  id: string;
  title: string;
  icon: ReactNode;
  /** A console page under its console's name: the logo reads as the name. */
  logoOnly?: boolean;
  page?: Page;
};

/**
 * How long a started program stays marked as started. Launching it again is
 * ignored until then, so a double-click or a held Enter starts it once.
 */
const STARTED_FOR = 1500;

const NOT_SAVED =
  "Couldn't save your library, so that change didn't happen. Check that there's room on the drive, then try again.";

function usePages() {
  const [pages, setPages] = useState(() => parsePages(getSetting(PAGES_KEY)));
  useEffect(() => setSetting(PAGES_KEY, JSON.stringify(pages)), [pages]);
  return [pages, setPages] as const;
}

function useAccent() {
  const [accent, setAccent] = useState(() => {
    const saved = getSetting(ACCENT_KEY);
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
    // A dark theme's logo on the open tab inverts to light text, not dark.
    root.setProperty('--on-accent-invert', text === DARK_TEXT ? '0' : '1');
    setSetting(ACCENT_KEY, accent);
  }, [accent]);
  return [accent, setAccent] as const;
}

function App() {
  const [library, setLibrary] = useState<Entry[]>([]);
  const [active, setActive] = useState(() => getSetting(OPEN_KEY) ?? 'library');
  const [notice, setNotice] = useState<Notice | null>(null);
  const [launching, setLaunching] = useState<Launching | null>(null);
  const [dragging, setDragging] = useState(false);
  // The page whose tab menu is open, if not the open page's; the page whose
  // tab is being renamed.
  const [menuFor, setMenuFor] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [accent, setAccent] = useAccent();
  const [pages, setPages] = usePages();
  const [emulators, setEmulators] = useState<EmulatorInfo[]>([]);
  const [folderList, setFolderList] = useState<FolderInfo[] | null>(null);
  // The add step that follows setting an emulator up; `system` with pages on.
  const [addStep, setAddStep] = useState<{
    kind: EmulatorKind;
    system?: SystemId;
  } | null>(null);
  // Get started, or a later scan from the tab or Settings `from`.
  const [getStarted, setGetStarted] = useState<{
    from: string;
    first?: true;
  } | null>(null);
  // Entries being started; a second launch of one of them is ignored.
  const starting = useRef(new Set<string>());

  const tabs: Tab[] = pages.split
    ? pages.list.map((page) => {
        const logoUrl = pageLogo(page);
        return {
          id: `page-${page.id}`,
          title: page.name,
          icon: logoUrl ? (
            <img
              className={`tab-logo ${darkLook(logoUrl)}`}
              src={logoUrl}
              alt=""
            />
          ) : (
            <PageIconView icon={page.icon} />
          ),
          logoOnly: logoOnly(page),
          page,
        };
      })
    : [{ id: 'library', title: 'Library', icon: <LibraryIcon /> }];
  // Left and Right go through these; the logo below opens Welcome.
  const destinations = [...tabs.map((tab) => tab.id), 'settings'];
  const panels = [...destinations, 'welcome'];
  // A removed page, or pages turned on or off: the first tab opens.
  const activeId = panels.includes(active) ? active : destinations[0];
  const openPage = tabs.find((tab) => tab.id === activeId)?.page;
  const menuPage = pages.list.find((p) => p.id === (menuFor ?? openPage?.id));

  /** Opens a page's menu under its tab, from a right-click or controller X. */
  function openMenu(id: string) {
    const menu = document.getElementById(PAGE_MENU);
    if (menu?.matches(':popover-open')) menu.hidePopover();
    flushSync(() => setMenuFor(id));
    menu?.showPopover();
  }

  function focusTab(id: string) {
    requestAnimationFrame(() =>
      (
        document.getElementById(`page-${id}-tab`) ??
        document.querySelector<HTMLElement>('.tabs [aria-current="page"]')
      )?.focus(),
    );
  }

  // The next start opens the last library page; Settings and Welcome are
  // never where a launcher should open.
  useEffect(() => {
    if (activeId !== 'settings' && activeId !== 'welcome') {
      setSetting(OPEN_KEY, activeId);
    }
  }, [activeId]);

  // Drops arrive through a listener set up once; it reads the latest state.
  const latest = useRef({ library, pages, emulators, activeId });
  useLayoutEffect(() => {
    latest.current = { library, pages, emulators, activeId };
  });

  // Remembered games folders are looked through once the library is on
  // screen; only new games are worth a word.
  useEffect(
    () =>
      onSettingsFailure(() =>
        setNotice({
          at: latest.current.activeId,
          tone: 'error',
          messages: [
            "Your settings changed for this session, but couldn't be saved to disk.",
          ],
          actions: [
            {
              label: 'Try again',
              run: () => {
                setNotice(null);
                retrySettings();
              },
            },
          ],
        }),
      ),
    [],
  );

  async function rescanAtStart(list: Entry[]) {
    const result = await api.rescanFolders();
    if (result.added === 0) return;
    const known = new Set(
      [...list, ...latest.current.library].map((entry) => entry.id),
    );
    const summary = newGamesSummary(
      result.library.filter((entry) => !known.has(entry.id)),
    );
    setLibrary(result.library);
    if (!summary) return;
    setNotice(
      (current) =>
        current ?? {
          at: latest.current.activeId,
          tone: 'info',
          messages: [summary],
        },
    );
  }

  useEffect(() => {
    api.list().then((list) => {
      setLibrary(list);
      void rescanAtStart(list);
      if (getSetting(GET_STARTED_KEY)) return;
      if (list.length === 0) {
        setGetStarted({ from: 'settings', first: true });
        return;
      }
      // Updated from before Get started: offered once, on the page that opens.
      setSetting(GET_STARTED_KEY, 'offered');
      setNotice({
        at: latest.current.activeId,
        tone: 'info',
        messages: [
          'Addedami can now find the programs you use most, your Steam games and your emulators.',
        ],
        actions: [
          {
            label: 'Scan this PC',
            run: () => {
              setNotice(null);
              setGetStarted({ from: latest.current.activeId });
            },
          },
        ],
      });
    });
    api.emulators().then(setEmulators);
    return api.onLibrary(setLibrary);
  }, []);

  // Folder counts follow the library and the emulators; opening a page also
  // looks again at which folders can be reached.
  const refreshFolders = () => void api.folders().then(setFolderList);
  useEffect(refreshFolders, [library, emulators, activeId]);

  /**
   * Shows the library a change leaves. One that couldn't be saved shows the
   * library as it still is on disk, and offers to try again.
   */
  async function change(
    save: () => Promise<Entry[]>,
    from = latest.current.activeId,
  ) {
    try {
      setLibrary(await save());
    } catch {
      setLibrary(await api.list());
      setNotice({
        at: from,
        tone: 'error',
        messages: [NOT_SAVED],
        actions: [
          {
            label: 'Try again',
            run: () => {
              setNotice(null);
              void change(save, from);
            },
          },
        ],
      });
    }
  }

  /** Says what a rescan pressed for found, even when it was nothing. */
  function showRescan(result: AddResult & { looked?: number }) {
    const known = new Set(latest.current.library.map((entry) => entry.id));
    setLibrary(result.library);
    const summary = newGamesSummary(
      result.library.filter((entry) => !known.has(entry.id)),
    );
    const looked = result.looked ?? 0;
    const none =
      looked === 1
        ? 'No new games in its folder.'
        : `No new games in ${looked} folders.`;
    const messages = [
      summary ?? (looked > 0 ? none : null),
      ...result.errors,
    ].filter((message) => message !== null);
    if (messages.length === 0) return false;
    setNotice({
      at: latest.current.activeId,
      tone: result.errors.length > 0 ? 'error' : 'info',
      messages,
    });
    return true;
  }

  const folders: Folders = {
    list: folderList,
    refresh: refreshFolders,
    remove: (folder, takeGames) =>
      change(async () => {
        const result = await api.removeFolder(
          folder.path,
          folder.emulator,
          takeGames,
        );
        setFolderList(result.folders);
        return result.library;
      }),
    locate: async (folder) => {
      const result = await api.locateFolder(folder.path, folder.emulator);
      setLibrary(result.library);
      setFolderList(result.folders);
      return result.problem;
    },
    rescan: async () => showRescan(await api.rescanFolders()),
    restore: async (folder) => {
      const result = await api.restoreFolder(folder.path, folder.emulator);
      setFolderList(result.folders);
      await showRescan(result);
    },
  };

  // A tab scrolled out of view on a narrow window comes back into it.
  useEffect(() => {
    document
      .getElementById(`${activeId}-tab`)
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [activeId]);

  /**
   * Shows what an add did, on the page it was added from, with any
   * emulators it `setUp`. `folderFor` is the console of a page folders were
   * added on: its other consoles' games get their own pages. `placed` adds
   * already went where they were meant to, so they aren't kept on the page.
   * `note` is said with the result.
   * Resolves to false if nothing happened (the picker was canceled).
   */
  async function showAdded(
    result: AddResult,
    from: string,
    {
      setUp = [],
      folderFor,
      placed = false,
      note,
    }: {
      setUp?: string[];
      folderFor?: SystemId;
      placed?: boolean;
      note?: string;
    } = {},
  ) {
    const { library: before, pages: current } = latest.current;
    let pages = current;
    const known = new Set(before.map((entry) => entry.id));
    if (folderFor && pages.split) {
      pages = withConsolePages(
        pages,
        result.library
          .filter((entry) => !known.has(entry.id))
          .flatMap((entry) => entry.system ?? []),
        () => crypto.randomUUID(),
      );
      if (pages !== current) setPages(pages);
    }
    const page = pages.split
      ? pages.list.find((p) => `page-${p.id}` === from)
      : undefined;
    let next = result.library;
    if (!placed && page && !page.system && !page.steam && !page.epic) {
      // Added while a page is open: it stays on that page, unless its
      // console or store has a page of its own. A console or store page
      // keeps only its own, so anything else goes where Settings sends it.
      const elsewhere = next
        .filter((entry) => !known.has(entry.id))
        .filter((entry) => !ownPage(entry, pages))
        .filter((entry) => pageOf(entry, pages) !== page.id)
        .map((entry) => entry.id);
      if (elsewhere.length > 0) {
        next = await api.setPage(elsewhere, page.id).catch(() => next);
      }
    }
    setLibrary(next);
    const landed = pages.split
      ? [
          ...new Set(
            next
              .filter((entry) => !known.has(entry.id))
              .map((entry) => pageOf(entry, pages)),
          ),
        ]
      : [];
    // Added from Settings or Welcome: the page they went to opens.
    let shown = from;
    if ((from === 'settings' || from === 'welcome') && result.added > 0) {
      shown = pages.split ? `page-${landed[0]}` : 'library';
    }
    const shownPage = shown.startsWith('page-') ? shown.slice(5) : null;
    // Named only when they didn't all land on the page shown.
    const elsewhere =
      landed.length === 1 && landed[0] === shownPage
        ? []
        : landed.map((id) => pages.list.find((p) => p.id === id)?.name ?? id);
    const summary = folderFor
      ? consoleSummary(
          next.filter((entry) => !known.has(entry.id)),
          result.skipped,
          folderFor,
          pages,
        )
      : addedSummary(
          result.added,
          result.skipped,
          pageKind(pages, landed.length > 1 ? null : (landed[0] ?? shownPage)),
          elsewhere,
        );
    const messages = [
      ...(summary ? [summary] : []),
      ...(setUp.length > 0 ? [`${setUp.join(', ')} set up`] : []),
      ...(note ? [note] : []),
      ...result.errors,
    ];
    if (messages.length === 0) return false;
    setActive(shown);
    setNotice({
      at: shown,
      tone: result.errors.length > 0 ? 'error' : 'info',
      messages,
    });
    return true;
  }

  async function add(
    pick: () => Promise<AddResult>,
    from: string,
    folderFor?: SystemId,
  ) {
    setNotice(null);
    return showAdded(await pick(), from, { folderFor });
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

  useEffect(
    () => api.onDrop((result) => showAdded(result, latest.current.activeId)),
    [],
  );

  /** Starts an entry; `how` is a choice from a failed launch's notice. */
  async function launch(entry: Entry, how?: 'again' | 'admin') {
    if (starting.current.has(entry.id)) return;
    starting.current.add(entry.id);
    const from = latest.current.activeId;
    setNotice(null);
    setLaunching({ id: entry.id, started: false });
    const result = await (
      how === 'admin'
        ? api.launchAsAdmin(entry.id)
        : api.launch(entry.id, how === 'again')
    ).catch(() => ({
      message: 'Windows could not confirm the launch. Try again.',
    }));
    const problem = result && 'message' in result ? result : null;
    if (problem) {
      starting.current.delete(entry.id);
      setLaunching(null);
      setNotice({
        at: from,
        tone: 'error',
        messages: [problem.message],
        actions: recoveries(entry, problem),
      });
      return;
    }
    // Steam, Epic and other launchers take the request with no word on
    // whether the game started; those entries have no file of their own.
    setLaunching({
      id: entry.id,
      started: true,
      handoff:
        !entry.target ||
        how === 'admin' ||
        Boolean(result && 'requested' in result),
    });
    setTimeout(() => {
      starting.current.delete(entry.id);
      setLaunching((now) => (now?.id === entry.id ? null : now));
    }, STARTED_FOR);
  }

  /**
   * What a failed launch or Show in folder offers: find the missing file,
   * then do it again.
   */
  function recoveries(
    entry: Entry,
    problem: LaunchProblem,
    again: () => void = () => launch(entry),
  ) {
    const retry = { label: 'Try again', run: again };
    // Trying again would only be refused again.
    if (problem.admin) {
      return [
        { label: 'Run as administrator', run: () => launch(entry, 'admin') },
      ];
    }
    if (problem.running) {
      return [{ label: 'Start another', run: () => launch(entry, 'again') }];
    }
    const kind = entry.emulator;
    if (problem.locate === 'emulator' && kind) {
      const name = emulators.find((e) => e.kind === kind)?.name;
      return [
        { label: `Locate ${name ?? 'the emulator'}`, run: () => locate(kind) },
        retry,
      ];
    }
    if (problem.locate === 'game' || problem.locate === 'program') {
      return [
        {
          label:
            problem.locate === 'game' ? 'Locate game file' : 'Locate program',
          run: async () => {
            const next = await api.locate(entry.id).catch(() => NOT_SAVED);
            if (typeof next === 'string') {
              setNotice({
                at: latest.current.activeId,
                tone: 'error',
                messages: [next],
              });
              return;
            }
            if (!next) return;
            setLibrary(next);
            again();
          },
        },
        retry,
      ];
    }
    return [retry];

    async function locate(kind: EmulatorKind) {
      const before = latest.current.emulators.find((e) => e.kind === kind);
      const list = await chooseEmulator(kind);
      if (list.find((e) => e.kind === kind)?.path !== before?.path) again();
    }
  }

  async function chooseEmulator(kind: EmulatorKind) {
    const list = await savedEmulators(api.chooseEmulator(kind));
    setEmulators(list);
    return list;
  }

  /** The emulators a change leaves, or as they were if it wasn't saved. */
  function savedEmulators(saving: Promise<EmulatorInfo[]>) {
    return saving.catch(() => {
      setNotice({
        at: latest.current.activeId,
        tone: 'error',
        messages: [
          "Couldn't save your emulators, so that change didn't happen. Try again.",
        ],
      });
      return api.emulators();
    });
  }

  /**
   * Sets up an emulator, makes the pages its consoles are missing, opens one
   * and offers its games there. A console page already open stays open.
   */
  async function setUpEmulator(kind: EmulatorKind) {
    const list = await chooseEmulator(kind);
    const emulator = list.find((e) => e.kind === kind);
    if (!emulator?.path) return list;
    const { pages, activeId } = latest.current;
    if (!pages.split) {
      setAddStep({ kind });
      return list;
    }
    const systems = emulator.systems.map((system) => system.id);
    const open = pages.list.find((p) => `page-${p.id}` === activeId)?.system;
    const system = open && systems.includes(open) ? open : systems[0];
    const next = withConsolePages(pages, systems, () => crypto.randomUUID());
    setPages(next);
    setActive(`page-${next.list.find((p) => p.system === system)!.id}`);
    setAddStep({ kind, system });
    return list;
  }

  /** Game files or folders picked in an Add dialog on the page `from`. */
  function addEmulated(
    how: 'file' | 'folder',
    kind: EmulatorKind,
    from: string,
    system?: SystemId,
  ) {
    return add(
      () =>
        how === 'file'
          ? api.addGameFiles(kind, system)
          : api.addGamesFolder(kind, system),
      from,
      how === 'folder' ? system : undefined,
    );
  }

  function remove(ids: string[]) {
    return change(() => api.remove(ids));
  }

  function move(id: string, to: number) {
    // Shown at once, so a dropped game doesn't jump back while main saves.
    setLibrary((current) => moveEntry(current, id, to));
    return change(() => api.move(id, to));
  }

  function rename(entry: Entry, name: string) {
    return change(() => api.rename(entry.id, name));
  }

  async function flag(entry: Entry, flag: 'favorite' | 'hidden', on: boolean) {
    await change(() => api.setFlag([entry.id], flag, on));
  }

  async function cover(entry: Entry, how: CoverChoice) {
    const at = activeId;
    const result = await (
      how === 'choose'
        ? api.chooseCover(entry.id)
        : how === 'reset'
          ? api.resetCover(entry.id)
          : api.coverFrom(entry.id, how)
    ).catch(() => NOT_SAVED);
    if (result === null) return;
    if (typeof result === 'string') {
      setNotice({ at, tone: 'error', messages: [result] });
      return;
    }
    setLibrary(result);
    // Covers show in cover flow only; say so where the grid hides the change.
    const viewKey = at.startsWith('page-')
      ? `addedami.view.${at.slice(5)}`
      : VIEW_KEY;
    setNotice(
      how !== 'reset' && getSetting(viewKey) !== 'coverflow'
        ? {
            at,
            tone: 'info',
            messages: [`${entry.name}'s new cover shows in cover flow.`],
          }
        : null,
    );
  }

  async function showInFolder(entry: Entry) {
    const problem = await api.showInFolder(entry.id);
    setNotice(
      problem
        ? {
            at: activeId,
            tone: 'error',
            messages: [problem.message],
            actions: recoveries(entry, problem, () => showInFolder(entry)),
          }
        : null,
    );
  }

  function endGetStarted(result: AddResult | null, stopped = false) {
    const from = getStarted?.from ?? 'settings';
    setSetting(GET_STARTED_KEY, 'done');
    setGetStarted(null);
    // It may have set up emulators.
    api.emulators().then((now) => {
      setEmulators(now);
      if (!result) return;
      const setUp = now.filter(
        (emulator) =>
          emulator.path &&
          !emulators.some((was) => was.kind === emulator.kind && was.path),
      );
      // Get started sent each program to games or apps itself.
      showAdded(result, from, {
        setUp: setUp.map((emulator) => emulator.name),
        placed: true,
        note: stopped ? "Stopped: the rest weren't added." : undefined,
      });
    });
  }

  const noticeFor = (id: string) => (notice?.at === id ? notice : null);

  function content(id: string): ReactNode {
    if (id === 'welcome') {
      return (
        <WelcomeSection
          notice={noticeFor(id)}
          onDismissNotice={() => setNotice(null)}
          onScan={() => {
            setNotice(null);
            setGetStarted({ from: id });
          }}
        />
      );
    }
    if (id === 'settings') {
      return (
        <SettingsSection
          accent={accent}
          onAccent={setAccent}
          pages={pages}
          onPages={setPages}
          notice={noticeFor(id)}
          onDismissNotice={() => setNotice(null)}
          emulators={emulators}
          library={library}
          onSetUpEmulator={setUpEmulator}
          onChooseEmulator={chooseEmulator}
          onAddGamesFolder={(kind) =>
            add(() => api.addGamesFolder(kind), 'settings')
          }
          onClearEmulator={async (kind) =>
            setEmulators(await savedEmulators(api.clearEmulator(kind)))
          }
          onGetStarted={() => setGetStarted({ from: 'settings' })}
        />
      );
    }
    const tab = tabs.find((t) => t.id === id)!;
    const page = tab.page;
    const shown = page
      ? library.filter((entry) => pageOf(entry, pages) === page.id)
      : library;
    return (
      <LibrarySection
        title={tab.title}
        kind={pageKind(pages, page?.id ?? null)}
        viewKey={page ? `addedami.view.${page.id}` : VIEW_KEY}
        pageId={page?.id ?? null}
        system={page?.system}
        steam={page?.steam}
        epic={page?.epic}
        library={shown}
        active={id === activeId && !getStarted}
        libraryEmpty={library.length === 0}
        notice={noticeFor(id)}
        onDismissNotice={() => setNotice(null)}
        launching={launching}
        onLaunch={launch}
        onRemove={remove}
        onMove={(entryId, to) =>
          move(entryId, libraryIndex(library, shown, entryId, to))
        }
        onRename={rename}
        onFlag={flag}
        onShowInFolder={showInFolder}
        onCover={cover}
        onAdd={(source) => add(() => api.addPrograms(source), id)}
        onScan={() => {
          setNotice(null);
          setGetStarted({ from: id });
        }}
        emulators={emulators}
        onSetUpEmulator={setUpEmulator}
        onAddEmulated={(how, kind) => addEmulated(how, kind, id, page?.system)}
      />
    );
  }

  const pageMove =
    pages.split && pages.list.length > 1
      ? {
          pages: pages.list,
          pageOf: (entry: Entry) => pageOf(entry, pages),
          onMove: (ids: string[], page: string) =>
            change(() => api.setPage(ids, page)),
        }
      : null;

  // Left and Right move along the tabs and on to Settings, for keyboard and
  // controller use.
  function onNavKey(event: KeyboardEvent, id: string) {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const at = destinations.indexOf(id);
    const next =
      destinations[(at + step + destinations.length) % destinations.length];
    setActive(next);
    document.getElementById(`${next}-tab`)?.focus();
  }

  const started = launching && library.find((e) => e.id === launching.id);

  return (
    <PageMoveContext value={pageMove}>
      <FoldersContext value={folders}>
        <Aurora />
        <div className="app">
          <header className="topbar" inert={getStarted !== null}>
            <nav
              className="tabs"
              aria-label="Library pages"
              onWheel={(event) => {
                event.currentTarget.scrollLeft += event.deltaY;
              }}
            >
              {tabs.map((tab, at) => {
                const { page } = tab;
                if (page && page.id === renaming) {
                  return (
                    <input
                      key={tab.id}
                      id={`${tab.id}-tab`}
                      className="tab tab-rename"
                      aria-label={`Rename ${tab.title}`}
                      defaultValue={page.name}
                      maxLength={MAX_NAME}
                      autoFocus
                      onFocus={(event) => event.currentTarget.select()}
                      onBlur={(event) => {
                        setRenaming(null);
                        const name = cleanName(event.currentTarget.value);
                        if (!name || name === page.name) return;
                        setPages((now) => ({
                          ...now,
                          list: now.list.map((p) =>
                            p.id === page.id ? { ...p, name } : p,
                          ),
                        }));
                      }}
                      onKeyDown={(event) => {
                        if (event.key === 'Escape') {
                          event.currentTarget.value = page.name;
                        }
                        if (event.key !== 'Escape' && event.key !== 'Enter') {
                          return;
                        }
                        event.preventDefault();
                        event.currentTarget.blur();
                        focusTab(page.id);
                      }}
                    />
                  );
                }
                return (
                  <button
                    key={tab.id}
                    id={`${tab.id}-tab`}
                    className={tab.logoOnly ? 'tab logo-only' : 'tab'}
                    aria-current={tab.id === activeId ? 'page' : undefined}
                    aria-controls={`${tab.id}-panel`}
                    title={tab.title}
                    data-menu={page && page === menuPage ? '' : undefined}
                    onClick={() => setActive(tab.id)}
                    onKeyDown={(event) => onNavKey(event, tab.id)}
                    // Also Shift+F10, the menu key and controller X. A
                    // finger's hold picks the tab up instead; touch has the ⋯ by Settings.
                    onContextMenu={(event) => {
                      event.preventDefault();
                      const { pointerType } = event.nativeEvent as PointerEvent;
                      if (page && pointerType !== 'touch') openMenu(page.id);
                    }}
                    onPointerDown={(event) => {
                      const bar = event.currentTarget.parentElement!;
                      const items = [
                        ...bar.querySelectorAll<HTMLElement>('.tab'),
                      ];
                      if (!page || items.length < 2) return;
                      dragToReorder(
                        event.nativeEvent,
                        items[at],
                        items,
                        bar,
                        (to) =>
                          setPages((now) => ({
                            ...now,
                            list: moveEntry(now.list, page.id, to),
                          })),
                        true,
                      );
                    }}
                  >
                    {tab.icon}
                    <span
                      className={tab.logoOnly ? 'visually-hidden' : undefined}
                    >
                      {tab.title}
                    </span>
                  </button>
                );
              })}
            </nav>
            <PageMenu
              page={menuPage}
              pages={pages}
              library={library}
              onChange={setPages}
              onRename={setRenaming}
              onDone={focusTab}
            />
            {/* The open page's menu, in one place by Settings so switching
                pages moves nothing; it still opens under the open tab. Kept
                in the layout, unseen, where no page is open. */}
            <button
              className={openPage ? 'gear tab-more' : 'gear tab-more unused'}
              popoverTarget={PAGE_MENU}
              aria-label={`Page actions for ${openPage?.name ?? ''}`}
              title="Page actions"
              onClick={() => setMenuFor(null)}
            >
              <MoreIcon />
            </button>
            <button
              id="settings-tab"
              className="gear"
              title="Settings"
              aria-current={activeId === 'settings' ? 'page' : undefined}
              aria-controls="settings-panel"
              onClick={() => setActive('settings')}
              onKeyDown={(event) => onNavKey(event, 'settings')}
            >
              <SettingsIcon />
            </button>
          </header>
          {/* Every page stays mounted and only the open one shows, so each
            keeps its view, its selection and where it was scrolled to. */}
          <main className="panels">
            {panels.map((id) => (
              <section
                key={id}
                id={`${id}-panel`}
                className={
                  id === activeId && !getStarted ? 'panel open' : 'panel'
                }
                aria-labelledby={`${id}-tab`}
                inert={id !== activeId || getStarted !== null}
              >
                {content(id)}
              </section>
            ))}
            {getStarted && (
              <section
                className="panel open"
                aria-label={getStarted.first ? 'Get started' : 'Scan this PC'}
              >
                <GetStarted
                  split={pages.split}
                  first={getStarted.first === true}
                  emulators={emulators}
                  onDone={endGetStarted}
                />
              </section>
            )}
          </main>
          <footer className="brand">
            <p className="pad-hints">
              <PadHint keys={['LB', 'RB']} label="Pages" />
              <PadHint keys={['Menu']} label="Settings" />
            </p>
            <button
              id="welcome-tab"
              className="wordmark-button"
              aria-label="About Addedami"
              title="About Addedami"
              aria-current={activeId === 'welcome' ? 'page' : undefined}
              aria-controls="welcome-panel"
              inert={getStarted !== null}
              onClick={() => setActive('welcome')}
            >
              <span
                className="wordmark"
                style={{ maskImage: `url(${logo})` }}
              />
            </button>
            <p className="pad-hints end">
              <PadHint keys={['A']} label="Select" />
              <PadHint keys={['B']} label="Back" />
              <PadHint keys={['X']} label="More" />
              <PadHint keys={['Y']} label="View" />
            </p>
          </footer>
        </div>
        <p className="visually-hidden" role="status">
          {started &&
            (!launching.started
              ? `Starting ${started.name}`
              : launching.handoff
                ? `Launch requested for ${started.name}`
                : `${started.name} started`)}
        </p>
        {addStep && (
          <AddEmulatedGame
            emulators={emulators}
            system={addStep.system}
            justSetUp={addStep.kind}
            onSetUp={setUpEmulator}
            onAdd={(how, kind) =>
              addEmulated(how, kind, latest.current.activeId, addStep.system)
            }
            onAddOwn={(ids) =>
              add(
                () => api.addFound(ids.map((id) => ({ id, game: false }))),
                latest.current.activeId,
                addStep.system,
              )
            }
            onClose={() => {
              setAddStep(null);
              document
                .querySelector<HTMLElement>('.panel.open .add-button')
                ?.focus();
            }}
          />
        )}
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
      </FoldersContext>
    </PageMoveContext>
  );
}

/** A controller button in our own glyph, with what it does. */
function PadHint(props: { keys: string[]; label: string }) {
  return (
    <span className="pad-hint">
      {props.keys.map((key) => (
        <kbd key={key} className="pad-key glossy-text">
          {key}
        </kbd>
      ))}
      {props.label}
    </span>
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

// Each repeat of a held Enter clicks the focused button again; only the
// press should, so a held Enter starts a program once.
window.addEventListener(
  'keydown',
  (event) => {
    if (event.key === 'Enter' && event.repeat) event.preventDefault();
  },
  true,
);

const ARROWS: Record<string, Direction> = {
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowLeft: 'left',
  ArrowRight: 'right',
};
// Inputs where Left and Right mean nothing.
const NO_CARET = /^(button|checkbox|color|submit|reset|file|image)$/;

/**
 * Where a control is for the arrows. A list row's one button stands for the
 * row's width, so Up and Down reach it from controls at the left.
 */
function navRect(el: Element): Rect {
  const { top, bottom } = el.getBoundingClientRect();
  const row = el.closest('[data-nav-row]') ?? el;
  const { left, right } = row.getBoundingClientRect();
  return { left, top, right, bottom };
}

/**
 * The part of `el` that shows, or null if none does. Only strips that `from`
 * is outside of clip it, so arrows still scroll along the grid they're in
 * but don't jump to a tab scrolled out of the tab strip.
 */
function shownRect(el: Element, from: Element | null): Rect | null {
  const rect = navRect(el);
  for (
    let box = el.parentElement;
    box && !box.contains(from);
    box = box.parentElement
  ) {
    if (getComputedStyle(box).overflow === 'visible') continue;
    const clip = box.getBoundingClientRect();
    rect.left = Math.max(rect.left, clip.left);
    rect.top = Math.max(rect.top, clip.top);
    rect.right = Math.min(rect.right, clip.right);
    rect.bottom = Math.min(rect.bottom, clip.bottom);
    if (rect.right <= rect.left || rect.bottom <= rect.top) return null;
  }
  return rect;
}

// An arrow no control handled moves focus to the nearest control that way:
// in the open menu or dialog if there is one, else in the open page.
window.addEventListener('keydown', (event) => {
  const direction = ARROWS[event.key];
  if (!direction || event.defaultPrevented) return;
  if (event.altKey || event.ctrlKey || event.shiftKey || event.metaKey) return;
  const from = document.activeElement;
  // Selects, radios, sliders and text areas keep every arrow, as anywhere
  // in Windows. A text field keeps Left and Right; Up and Down leave it, so
  // a column of settings can be walked. The controller's arrows aren't real
  // keys, so they'd do nothing there: they always move focus, and A picks.
  const native =
    from instanceof HTMLSelectElement ||
    from instanceof HTMLTextAreaElement ||
    (from instanceof HTMLInputElement && /^(radio|range)$/.test(from.type));
  const sideways =
    from instanceof HTMLInputElement && !NO_CARET.test(from.type);
  if (
    event.isTrusted &&
    (native || (sideways && (direction === 'left' || direction === 'right')))
  )
    return;
  const layers = [...document.querySelectorAll('dialog[open], :popover-open')];
  const scope =
    layers.findLast((layer) => layer.contains(from)) ??
    layers.at(-1) ??
    document.body;
  const controls = [
    ...scope.querySelectorAll<HTMLElement>(
      'button, input, select, textarea, a[href], [tabindex]',
    ),
  ]
    .filter(
      (el) =>
        el !== from &&
        el.tabIndex >= 0 &&
        !el.matches(':disabled') &&
        !el.closest('[inert]') &&
        el.checkVisibility({ visibilityProperty: true }),
    )
    .map((el) => ({ el, rect: shownRect(el, from) }))
    .filter((control) => control.rect !== null);
  let next = controls[0]?.el;
  if (from && from !== document.body && scope.contains(from)) {
    const pick = (list: typeof controls) =>
      list[
        nearest(
          navRect(from),
          list.map((control) => control.rect!),
          direction,
        )
      ]?.el;
    // The scrolling strip it's in comes first: a row scrolled up under the
    // header is above it, though it measures below the tabs.
    let strip = from.parentElement;
    while (strip && getComputedStyle(strip).overflow === 'visible') {
      strip = strip.parentElement;
    }
    next =
      pick(controls.filter((control) => strip?.contains(control.el))) ??
      pick(controls);
  }
  if (!next) return;
  event.preventDefault();
  next.focus({ focusVisible: true });
});

// Ctrl+F searches the open page, as in File Explorer.
window.addEventListener('keydown', (event) => {
  if (!event.ctrlKey || event.altKey || event.shiftKey) return;
  if (event.key.toLowerCase() !== 'f') return;
  const search = document.querySelector<HTMLInputElement>(
    '.panel.open .search',
  );
  if (!search) return;
  event.preventDefault();
  search.focus();
  search.select();
});

/** Sends a key to `at`; true if a handler took it. */
function press(key: string, at = document.activeElement ?? document.body) {
  const event = new KeyboardEvent('keydown', {
    key,
    bubbles: true,
    cancelable: true,
  });
  return !at.dispatchEvent(event);
}

function focusShown(el: Element | null | undefined) {
  if (el instanceof HTMLElement) el.focus({ focusVisible: true });
}

function settingsOpen() {
  return document.getElementById('settings-panel')?.classList.contains('open');
}

function welcomeOpen() {
  return document.getElementById('welcome-panel')?.classList.contains('open');
}

/** Back to the library page Settings or Welcome was opened from. */
function leaveSettings() {
  const tab =
    document.getElementById(`${getSetting(OPEN_KEY)}-tab`) ??
    document.querySelector('.tabs .tab');
  if (!(tab instanceof HTMLElement)) return;
  tab.click();
  focusShown(tab);
}

const CONTROLLER_KEYS: Partial<Record<Action, string>> = {
  up: 'ArrowUp',
  down: 'ArrowDown',
  left: 'ArrowLeft',
  right: 'ArrowRight',
};

/**
 * Runs a controller action as the key the app already handles. A key sent
 * from script gets none of the browser's own responses (Enter clicking,
 * Escape closing a menu), so those are done here when no handler took it.
 */
function act(action: Action) {
  const focused = document.activeElement;
  const key = CONTROLLER_KEYS[action];
  if (key) {
    press(key);
  } else if (action === 'accept') {
    if (press('Enter') || !(focused instanceof HTMLElement)) return;
    if (focused === document.body) return;
    if (!(focused instanceof HTMLSelectElement)) {
      focused.click();
      return;
    }
    // A controller can't steer the select's own list, so A steps through
    // the choices.
    const options = [...focused.options];
    const next = [...options.slice(focused.selectedIndex + 1), ...options].find(
      (option) => !option.disabled,
    );
    if (!next || next.selected) return;
    focused.value = next.value;
    focused.dispatchEvent(new Event('change', { bubbles: true }));
  } else if (action === 'back') {
    if (press('Escape')) return;
    const menu = [...document.querySelectorAll(':popover-open')].at(-1);
    const dialog = document.querySelector('dialog[open]');
    if (menu instanceof HTMLElement) menu.hidePopover();
    else if (dialog instanceof HTMLDialogElement) dialog.requestClose();
    else if (settingsOpen() || welcomeOpen()) leaveSettings();
  } else {
    pageAction(action);
  }
}

/** X, Y, the bumpers and Menu: they act on the page, not behind a dialog. */
function pageAction(action: Action) {
  if (document.querySelector('dialog[open]')) return;
  // An open menu closes first, as a click elsewhere would close it.
  const menus = [...document.querySelectorAll(':popover-open')];
  for (const menu of menus) {
    if (menu instanceof HTMLElement) menu.hidePopover();
  }
  const panel = document.querySelector('.panel.open');
  if (action === 'more') {
    // X again closes the ⋯ bar it opened.
    if (menus.length > 0) return;
    // On a tab, X opens the page's menu, as a right-click does.
    const tab = document.activeElement?.closest('.tabs .tab');
    if (tab) {
      tab.dispatchEvent(
        new MouseEvent('contextmenu', { bubbles: true, cancelable: true }),
      );
      return;
    }
    const more =
      document.activeElement?.closest('.tile')?.querySelector('.tile-more') ??
      panel?.querySelector('.cover-more');
    if (more instanceof HTMLElement) more.click();
  } else if (action === 'view') {
    const other = panel?.querySelector('.view-toggle [aria-pressed="false"]');
    if (!(other instanceof HTMLElement)) return;
    other.click();
    // The focused tile or cover flow goes with the old view once React
    // renders the new one.
    setTimeout(() => {
      if (document.activeElement !== document.body) return;
      focusShown(panel?.querySelector('.stage, .tile-launch'));
    });
  } else if (action === 'previous' || action === 'next') {
    const tab = document.querySelector('.topbar [aria-current="page"]');
    if (tab) press(action === 'next' ? 'ArrowRight' : 'ArrowLeft', tab);
  } else if (action === 'settings') {
    if (settingsOpen()) {
      leaveSettings();
    } else {
      const gear = document.getElementById('settings-tab');
      gear?.click();
      focusShown(gear);
    }
  }
}

// The controller is read each frame while one is connected. Chromium shows a
// pad to the page only after its first button press.
const timers = new Map<Action, number>();
let polling = false;
// False for the first frame after the window comes back to the front: what
// is held then (a button still down as a game exits) is ignored until
// released. Frames may not run at all while a game covers the window.
let ready = false;

function poll(time: number) {
  const pads = navigator.getGamepads();
  const active = document.hasFocus();
  for (const action of due(timers, held(pads), time, active && ready)) {
    showPadHints(true);
    act(action);
  }
  ready = active;
  polling = pads.some(Boolean);
  if (polling) requestAnimationFrame(poll);
  else showPadHints(false);
}

/** The footer's controller hints show while the controller is in use. */
function showPadHints(show: boolean) {
  document.documentElement.toggleAttribute('data-controller', show);
}

// A click or a real key press takes over from the controller.
for (const type of ['pointerdown', 'keydown']) {
  window.addEventListener(
    type,
    (event) => {
      if (event.isTrusted) showPadHints(false);
    },
    true,
  );
}

window.addEventListener('blur', () => {
  ready = false;
});
window.addEventListener('gamepadconnected', () => {
  if (polling) return;
  polling = true;
  ready = document.hasFocus();
  requestAnimationFrame(poll);
});

// Settings come first so the first render already has them. If they can't
// be loaded, the app still opens with the defaults.
loadSettings().finally(() =>
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  ),
);
