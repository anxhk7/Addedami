import {
  Fragment,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type Ref,
} from 'react';
import { flushSync } from 'react-dom';
import { gridStep, tilesInView } from './grid.ts';
import {
  filtersFor,
  idsBetween,
  initial,
  isShown,
  moveEntry,
  sortEntries,
  SORTS,
  type Entry,
  type Filter,
  type Sort,
} from './library.ts';
import type { EmulatorInfo, EmulatorKind, SystemId } from './emulators.ts';
import {
  EntryActions,
  menuPointOf,
  RenameField,
  type CoverChoice,
  type EntryMenu,
} from './actions.tsx';
import { FolderList, FoldersContext, NO_FOLDERS } from './folders-ui.tsx';
import { folderOf } from './folders.ts';
import { DEFAULT_ACCENT } from './color.ts';
import { CoverFlow } from './coverflow.tsx';
import { AddEmulatedGame, ConsoleGrid, SystemLogos } from './emulators-ui.tsx';
import {
  AlertIcon,
  CheckIcon,
  CloseIcon,
  CoverFlowIcon,
  EntryIcon,
  LibraryIcon,
  PlusIcon,
} from './icons.tsx';
import {
  addLabel,
  countOf,
  isGame,
  shownKind,
  type PageKind,
  type Pages,
} from './pages.ts';
import { PageMoveContext, PagesSettings } from './pages-ui.tsx';
import { getSetting, setSetting } from './renderer-settings.ts';
import { THEMES, type Theme } from './settings.ts';
import type { UpdateState } from './preload.ts';
import logo from './assets/branding/Addedami-Pearl.png';

/** The whole library's view; each page keeps its own under its ID. */
export const VIEW_KEY = 'addedami.libraryView';
/** Tiles drawn before the grid has been measured: more than a screen. */
const FIRST_TILES = 60;

const VIEWS = [
  { id: 'grid', title: 'Grid', icon: <LibraryIcon /> },
  { id: 'coverflow', title: 'Cover flow', icon: <CoverFlowIcon /> },
] as const;
const SORT_NAMES: Record<Sort, string> = {
  own: 'Your order',
  name: 'A to Z',
  source: 'By source',
};
const FILTER_NAMES: Record<Filter, string> = {
  all: 'Show all',
  favorites: 'Favorites',
  steam: 'Steam games',
  epic: 'Epic games',
  gog: 'GOG games',
  store: 'Microsoft Store apps',
  emulated: 'Emulated games',
  programs: 'PC programs',
  hidden: 'Hidden',
};

/** A saved choice; anything else in the setting means the first choice. */
function useChoice<T extends string>(key: string, choices: readonly T[]) {
  const [choice, setChoice] = useState<T>(
    () => choices.find((c) => c === getSetting(key)) ?? choices[0],
  );
  useEffect(() => setSetting(key, choice), [key, choice]);
  return [choice, setChoice] as const;
}

/** A result or a problem to show on a page, with ways to act on it. */
export type Notice = {
  /** The tab or Settings it was raised on; it shows only there. */
  at: string;
  tone: 'info' | 'error';
  messages: string[];
  actions?: { label: string; run: () => void }[];
};

/**
 * The entry being started, and whether it has started yet. `handoff` means
 * a launcher only took the request.
 */
export type Launching = { id: string; started: boolean; handoff?: boolean };

function NoticeView(props: { notice: Notice | null; onDismiss: () => void }) {
  const { notice } = props;
  if (!notice) return null;
  const error = notice.tone === 'error';
  return (
    <div
      className={error ? 'notice' : 'notice info'}
      role={error ? 'alert' : 'status'}
    >
      <span className="notice-orb">
        {error ? <AlertIcon /> : <CheckIcon />}
      </span>
      <div>
        {notice.messages.map((message, i) => (
          <p key={i}>{message}</p>
        ))}
        {notice.actions && (
          <div className="notice-actions">
            {notice.actions.map((action, i) => (
              <button
                key={action.label}
                className={i === 0 ? 'button glossy-text' : 'button plain'}
                onClick={action.run}
              >
                {action.label}
              </button>
            ))}
          </div>
        )}
      </div>
      <button className="picker-icon" title="Dismiss" onClick={props.onDismiss}>
        <CloseIcon />
      </button>
    </div>
  );
}

/**
 * Where something is added from. A PC game is added like any program; the
 * source only titles the picker. Steam and Epic are only their pages'.
 */
type Source = 'emulated' | 'steam' | 'epic' | 'programs' | 'pc-game';

const SOURCES: Record<
  Exclude<PageKind, 'apps'>,
  { source: Source; title: string; detail: string }[]
> = {
  games: [
    {
      source: 'emulated',
      title: 'Emulated game',
      detail: 'A game file, played in an emulator',
    },
    {
      source: 'pc-game',
      title: 'PC game',
      detail: 'Its .exe or a shortcut, Steam and Epic ones too',
    },
  ],
  items: [
    {
      source: 'programs',
      title: 'Program',
      detail: 'Its .exe or a shortcut to it',
    },
    {
      source: 'emulated',
      title: 'Emulated game',
      detail: 'A game file, played in an emulator',
    },
  ],
};

/**
 * The page's Add button. A page that holds one kind of thing (Apps, a
 * console page, a store's page) adds it at once; the others drop down the
 * kinds of thing that can be added.
 */
function AddButton(props: {
  kind: PageKind;
  only: Source | null;
  ref: Ref<HTMLButtonElement>;
  onPick: (source: Source) => void;
}) {
  const id = `add-menu-${useId()}`;
  const menu = useRef<HTMLDivElement>(null);
  const label = addLabel(props.kind);
  const { only } = props;
  if (only || props.kind === 'apps') {
    return (
      <button
        ref={props.ref}
        className="button plain add-button"
        onClick={() => props.onPick(only ?? 'programs')}
      >
        <PlusIcon />
        {label}
      </button>
    );
  }
  return (
    <span className="add-anchor">
      <button
        ref={props.ref}
        className="button plain add-button"
        popoverTarget={id}
        aria-haspopup="menu"
      >
        <PlusIcon />
        {label}
      </button>
      <div
        id={id}
        ref={menu}
        popover="auto"
        className="add-menu"
        role="menu"
        aria-label={label}
        onToggle={(event) => {
          if (event.newState === 'open') {
            event.currentTarget.querySelector('button')?.focus();
          }
        }}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          const items = Array.from(
            event.currentTarget.querySelectorAll('button'),
          );
          const at = items.indexOf(document.activeElement as HTMLButtonElement);
          items[(at + step + items.length) % items.length].focus();
        }}
      >
        {SOURCES[props.kind].map((item) => (
          <button
            key={item.source}
            className="add-menu-item"
            role="menuitem"
            onClick={() => {
              menu.current?.hidePopover();
              props.onPick(item.source);
            }}
          >
            <strong>{item.title}</strong>
            <span>{item.detail}</span>
          </button>
        ))}
      </div>
    </span>
  );
}

export function LibrarySection(props: {
  title: string;
  kind: PageKind;
  viewKey: string;
  /** The page shown, or null for the whole library. */
  pageId: string | null;
  /** A console page's console: Add game starts with its emulator. */
  system?: SystemId;
  /** Set on the Steam page. */
  steam?: true;
  /** Set on the Epic page. */
  epic?: true;
  library: Entry[];
  /** Nothing on any page: offer to fill it, not to move things here. */
  libraryEmpty: boolean;
  active: boolean;
  notice: Notice | null;
  onDismissNotice: () => void;
  launching: Launching | null;
  onLaunch: (entry: Entry) => void;
  onRemove: (ids: string[]) => void;
  onRename: (entry: Entry, name: string) => void;
  onFlag: (entry: Entry, flag: 'favorite' | 'hidden', on: boolean) => void;
  onShowInFolder: (entry: Entry) => void;
  onCover: (entry: Entry, how: CoverChoice) => void;
  onMove: (id: string, to: number) => void;
  onAdd: (source: Exclude<Source, 'emulated'>) => void;
  /** Opens the screen that finds programs, games and emulators. */
  onScan: () => void;
  emulators: EmulatorInfo[];
  onSetUpEmulator: (kind: EmulatorKind) => Promise<EmulatorInfo[]>;
  onAddEmulated: (
    how: 'file' | 'folder',
    kind: EmulatorKind,
  ) => Promise<boolean>;
}) {
  const { pageId, kind } = props;
  const [view, setView] = useChoice(
    props.viewKey,
    VIEWS.map((option) => option.id),
  );
  // A console page's games, or a store page's, all have one source.
  const sorts =
    props.system || props.steam || props.epic
      ? SORTS.filter((id) => id !== 'source')
      : SORTS;
  const [sort, setSort] = useChoice(
    pageId ? `addedami.sort.${pageId}` : 'addedami.librarySort',
    sorts,
  );
  // A search, and the Show menu, narrow what the page shows.
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState<Filter>('all');
  const filters = filtersFor(props.library);
  // One the page no longer offers, such as Hidden once nothing is, is All.
  const showing = filters.includes(filter) ? filter : 'all';
  const narrowed = showing !== 'all' || search.trim() !== '';
  const everything = sortEntries(props.library, sort);
  const library = everything.filter((entry) => isShown(entry, showing, search));
  const unhidden = everything.filter((entry) => !entry.hidden).length;
  // Moves are by index in the page's own order, so a sorted or narrowed
  // page can't move.
  const sorted =
    sort !== 'own' || narrowed || library.length !== props.library.length;
  const shown = shownKind(kind, library, Boolean(props.system));
  const [addingGame, setAddingGame] = useState(false);
  const addButton = useRef<HTMLButtonElement>(null);
  // Games are played; anything else, or a program on a mixed page, is opened.
  const verb = (entry: Entry) =>
    shown === 'games' || (shown === 'items' && isGame(entry)) ? 'Play' : 'Open';
  const pageMove = useContext(PageMoveContext);
  const folderList = useContext(FoldersContext).list ?? [];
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
  // Only the tiles in view, and a few rows either side, are drawn; the rest
  // are empty boxes of a tile's size, so the grid keeps its shape and the
  // page its scroll height. The focused tile is always drawn.
  const grid = useRef<HTMLUListElement>(null);
  const [range, setRange] = useState({ start: 0, end: FIRST_TILES });
  const [focusedAt, setFocusedAt] = useState<number | null>(null);
  const drawn = (index: number) =>
    (index >= range.start && index < range.end) ||
    index === focusedAt ||
    index === 0;

  const scrollPosition = useRef(0);
  const [coverIndex, setCoverIndex] = useState(0);
  useLayoutEffect(() => {
    if (!props.active) return;
    const panel = document.getElementById(
      pageId ? 'page-' + pageId + '-panel' : 'library-panel',
    );
    if (!panel) return;
    panel.scrollTop = scrollPosition.current;
    const remember = () => {
      scrollPosition.current = panel.scrollTop;
    };
    panel.addEventListener('scroll', remember);
    return () => panel.removeEventListener('scroll', remember);
  }, [props.active, pageId]);

  useEffect(() => {
    const list = grid.current;
    const panel = list?.closest<HTMLElement>('.panel');
    if (!props.active || !list || !panel) return;
    const measure = () => {
      const tile = list.querySelector<HTMLElement>('.tile:not(.tile-space)');
      // A page that isn't open isn't laid out; it keeps its range.
      if (!tile || !panel.classList.contains('open')) return;
      const styles = getComputedStyle(list);
      list.style.setProperty('--tile-height', `${tile.offsetHeight}px`);
      const top =
        panel.getBoundingClientRect().top - list.getBoundingClientRect().top;
      const next = tilesInView({
        from: top,
        to: top + panel.clientHeight,
        rowHeight: tile.offsetHeight + parseFloat(styles.rowGap),
        columns: styles.gridTemplateColumns.split(' ').length,
        count: list.children.length,
        around: 3,
      });
      setRange((now) =>
        now.start === next.start && now.end === next.end ? now : next,
      );
    };
    measure();
    panel.addEventListener('scroll', measure, { passive: true });
    const resized = new ResizeObserver(measure);
    resized.observe(panel);
    return () => {
      panel.removeEventListener('scroll', measure);
      resized.disconnect();
    };
  }, [view, tiles.length, props.active]);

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

  /**
   * Arrows between tiles go by place in the grid, which needn't measure
   * every control on the page. At its edge, they leave the grid as usual.
   */
  function onGridArrow(event: KeyboardEvent<HTMLUListElement>) {
    // From a tile itself: not its rename field or menu.
    const tile = (event.target as Element).closest(
      '.tile-launch',
    )?.parentElement;
    if (!tile || event.altKey || event.ctrlKey || event.shiftKey) return;
    const tiles = [...event.currentTarget.children];
    const columns = getComputedStyle(
      event.currentTarget,
    ).gridTemplateColumns.split(' ').length;
    const to = gridStep(tiles.indexOf(tile), event.key, columns, tiles.length);
    if (to === null) return;
    event.preventDefault();
    flushSync(() => setFocusedAt(to));
    event.currentTarget.children[to]
      ?.querySelector<HTMLElement>('.tile-launch')
      ?.focus({ focusVisible: true });
  }

  function onGridKey(event: KeyboardEvent) {
    // Ctrl+A in a rename field selects its text, not the tiles.
    if (event.target instanceof HTMLInputElement) return;
    if (event.key === 'Escape') {
      if (selection) stopSelecting();
    } else if (event.key.toLowerCase() === 'a' && event.ctrlKey) {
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
      <header className="toolbar">
        <h1 className="visually-hidden">{props.title}</h1>
        <p className="count">
          <span>
            {narrowed
              ? `${library.length} of ${countOf(unhidden, shown)}`
              : countOf(library.length, shown)}
          </span>
          {/* As wide as the count gets while searching, so typing never
              changes which controls fit on the toolbar's first row. */}
          <span aria-hidden="true">
            {`${everything.length} of ${countOf(everything.length, shown)}`}
          </span>
        </p>
        {everything.length > 0 && (
          <input
            type="search"
            className="search"
            aria-label={`Search ${props.title}`}
            placeholder="Search"
            title="Search this page (Ctrl+F)"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        )}
        {filters.length > 1 && (
          <select
            className="sort-select"
            aria-label="Show"
            title="Show"
            value={showing}
            onChange={(event) => setFilter(event.target.value as Filter)}
          >
            {filters.map((id) => (
              <option key={id} value={id}>
                {FILTER_NAMES[id]}
              </option>
            ))}
          </select>
        )}
        {everything.length > 1 && (
          <select
            className="sort-select"
            aria-label="Sort"
            title="Sort"
            value={sort}
            onChange={(event) => setSort(event.target.value as Sort)}
          >
            {sorts.map((id) => (
              <option key={id} value={id}>
                {SORT_NAMES[id]}
              </option>
            ))}
          </select>
        )}
        {/* Kept while a search shows nothing, so the toolbar holds still. */}
        {view === 'grid' && everything.length > 0 && (
          <button
            className="button plain select-toggle"
            aria-pressed={selection !== null}
            title="Select several (or Ctrl+click and Shift+click)"
            onClick={() =>
              selection ? stopSelecting() : setSelection(new Set())
            }
            // Clicking Select leaves focus here, not in the grid.
            onKeyDown={onGridKey}
          >
            Select
          </button>
        )}
        <AddButton
          kind={kind}
          only={
            props.system
              ? 'emulated'
              : props.steam
                ? 'steam'
                : props.epic
                  ? 'epic'
                  : null
          }
          ref={addButton}
          onPick={(source) =>
            source === 'emulated' ? setAddingGame(true) : props.onAdd(source)
          }
        />
        <div className="view-toggle" role="group" aria-label="View">
          {VIEWS.map((option) => (
            <button
              key={option.id}
              aria-pressed={view === option.id}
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
      <NoticeView notice={props.notice} onDismiss={props.onDismissNotice} />
      {addingGame && (
        <AddEmulatedGame
          emulators={props.emulators}
          system={props.system}
          library={props.library}
          onSetUp={props.onSetUpEmulator}
          onAdd={props.onAddEmulated}
          onClose={() => {
            setAddingGame(false);
            addButton.current?.focus();
          }}
        />
      )}
      {!props.active ? null : library.length === 0 &&
        props.library.length > 0 &&
        !narrowed ? (
        <div className="empty">
          <p>Every item on this page is hidden.</p>
          <button className="button plain" onClick={() => setFilter('hidden')}>
            Show hidden items
          </button>
        </div>
      ) : library.length === 0 && narrowed ? (
        <div className="empty">
          <p>
            {search.trim()
              ? `Nothing here matches “${search.trim()}”.`
              : 'Nothing here to show.'}
          </p>
          <button
            className="button plain"
            onClick={() => {
              setSearch('');
              setFilter('all');
            }}
          >
            Show everything
          </button>
        </div>
      ) : library.length === 0 && props.libraryEmpty ? (
        <div className="empty">
          <p>
            Your library is empty. Scan this PC for your programs, games and
            emulators, or add them yourself. You can also drag them onto this
            window.
          </p>
          <div className="empty-actions">
            <button className="button glossy-text" onClick={props.onScan}>
              Scan this PC
            </button>
            <button
              className="button plain"
              onClick={() => addButton.current?.click()}
            >
              {addLabel(kind)}
            </button>
          </div>
        </div>
      ) : library.length === 0 ? (
        <div className="empty">
          <p>
            Nothing on this page yet. Use {addLabel(kind)} above, drag files
            onto the window, or move something here from another page with its ⋯
            menu.
          </p>
        </div>
      ) : view === 'coverflow' ? (
        <CoverFlow
          label={props.title}
          selected={coverIndex}
          setSelected={setCoverIndex}
          library={library}
          launching={props.launching}
          verb={verb}
          onLaunch={props.onLaunch}
          onRename={props.onRename}
          onFlag={props.onFlag}
          onShowInFolder={props.onShowInFolder}
          onCover={props.onCover}
          onRemove={(entry) => props.onRemove([entry.id])}
          onMove={sorted ? undefined : props.onMove}
        />
      ) : (
        <>
          <ul
            ref={grid}
            className="grid"
            onKeyDown={(event) => {
              if (!event.defaultPrevented) onGridArrow(event);
              onGridKey(event);
            }}
            onFocus={(event) => {
              const tile = (event.target as Element).closest('.grid > li');
              if (tile) {
                setFocusedAt([...event.currentTarget.children].indexOf(tile));
              }
            }}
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
            {tiles.map((entry, index) =>
              !drawn(index) ? (
                <li key={entry.id} className="tile tile-space" aria-hidden />
              ) : (
                <Tile
                  key={entry.id}
                  entry={entry}
                  ticked={selection ? selection.has(entry.id) : null}
                  dragged={entry.id === dragged}
                  movable={!sorted}
                  launching={props.launching?.id === entry.id}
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
                  onNudge={(step) => {
                    const row = (at: number) => Math.floor(at / step);
                    // Up from the top row or down from the bottom one goes
                    // nowhere; down into a shorter last row goes to its end.
                    if (
                      index + step < 0 ||
                      (step > 1 && row(index) === row(tiles.length - 1))
                    ) {
                      return;
                    }
                    props.onMove(entry.id, index + step);
                  }}
                  onClick={(event) => onTileClick(entry, event)}
                  onFlag={(flag, on) => props.onFlag(entry, flag, on)}
                  onRename={(name) => props.onRename(entry, name)}
                  onShowInFolder={() => props.onShowInFolder(entry)}
                  onCover={(how) => props.onCover(entry, how)}
                  onRemove={() => props.onRemove([entry.id])}
                />
              ),
            )}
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
                  <p>
                    Remove {countOf(ticked.length, shown)} from your library?
                    {ticked.some((entry) => folderOf(entry, folderList)) &&
                      ' Rescans of their folders leave them out.'}
                  </p>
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
                      aria-label="Move selected items to another page"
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
 * Unless the page is sorted, dragging it, or Alt and an arrow key, moves it
 * in the library; Up and Down move it a row.
 */
function Tile(props: {
  entry: Entry;
  ticked: boolean | null;
  dragged: boolean;
  movable: boolean;
  launching: boolean;
  onDragStart: () => void;
  onDragEnter: () => void;
  onDragEnd: () => void;
  onNudge: (step: number) => void;
  onClick: (event: MouseEvent) => void;
  onRename: (name: string) => void;
  onFlag: (flag: 'favorite' | 'hidden', on: boolean) => void;
  onShowInFolder: () => void;
  onCover: (how: CoverChoice) => void;
  onRemove: () => void;
}) {
  const { entry, ticked } = props;
  const launch = useRef<HTMLButtonElement>(null);
  const menu = useRef<EntryMenu>(null);
  const [renaming, setRenaming] = useState(false);
  const selecting = ticked !== null;

  return (
    <li
      className={`tile${renaming ? ' renaming' : ''}${ticked ? ' ticked' : ''}${props.dragged ? ' dragged' : ''}${props.launching ? ' launching' : ''}`}
      draggable={props.movable && !selecting && !renaming}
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
        aria-busy={props.launching}
        onClick={props.onClick}
        // Right-click, Shift+F10 and the menu key all open its menu.
        onContextMenu={(event) => {
          event.preventDefault();
          if (!selecting && !renaming) menu.current?.open(menuPointOf(event));
        }}
        onKeyDown={(event) => {
          const grid = event.currentTarget.closest('.grid');
          // The grid fits as many columns as the window allows.
          const columns = grid
            ? getComputedStyle(grid).gridTemplateColumns.split(' ').length
            : 1;
          const step =
            event.altKey && props.movable
              ? {
                  ArrowLeft: -1,
                  ArrowRight: 1,
                  ArrowUp: -columns,
                  ArrowDown: columns,
                }[event.key]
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
              {initial(entry.name)}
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
          ref={menu}
          entry={entry}
          placement="tile"
          returnFocus={() => launch.current?.focus()}
          onRename={() => setRenaming(true)}
          onFlag={props.onFlag}
          onShowInFolder={props.onShowInFolder}
          onCover={props.onCover}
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
  /** The whole library, to count each emulator's games. */
  library: Entry[];
  /** Sets up one not set up yet, then offers its games. */
  onSetUpEmulator: (kind: EmulatorKind) => void;
  /** Changes a set-up emulator's .exe. */
  onChooseEmulator: (kind: EmulatorKind) => void;
  onAddGamesFolder: (kind: EmulatorKind) => void;
  onClearEmulator: (kind: EmulatorKind) => void;
  onGetStarted: () => void;
  notice: Notice | null;
  onDismissNotice: () => void;
}) {
  const { accent, onAccent } = props;
  const isPreset = PRESETS.some((p) => p.value === accent);
  const folders = useContext(FoldersContext).list ?? [];
  // Set up, or disconnected with folders still remembered.
  const added = props.emulators.filter(
    (emulator) =>
      emulator.path ||
      folders.some((folder) => folder.emulator === emulator.kind),
  );
  return (
    <>
      <header className="toolbar">
        <h1>Settings</h1>
      </header>
      <NoticeView notice={props.notice} onDismiss={props.onDismissNotice} />
      <div className="settings-columns">
        {/* Two columns when there's room: what stays one size, then the pages
            and the emulators, whose list grows with nothing below it. */}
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
          <ThemeSetting />
          <fieldset className="setting">
            <legend>Find programs</legend>
            <p className="hint">
              Addedami looks for the programs you use most, your Store apps,
              Steam, Epic and GOG games, and emulators with their games folders,
              and offers what isn't in your library. Nothing leaves this PC.
            </p>
            <button
              className="button plain setting-action"
              onClick={props.onGetStarted}
            >
              Scan this PC
            </button>
          </fieldset>
          <StartupSetting />
          <UpdatesSetting />
        </div>
        <div className="settings-column">
          <PagesSettings
            pages={props.pages}
            library={props.library}
            emulators={props.emulators}
            onChange={props.onPages}
          />
          <EmulatorsSetting
            added={added}
            emulators={props.emulators}
            library={props.library}
            onSetUp={props.onSetUpEmulator}
            onChoose={props.onChooseEmulator}
            onAddGamesFolder={props.onAddGamesFolder}
            onClear={props.onClearEmulator}
          />
        </div>
      </div>
    </>
  );
}

/**
 * The set-up emulators, one short row each; a row opens to its .exe and
 * games folders. A console page's Add lists that console's folders too.
 * A disconnected one with folders stays, to be set up again.
 */
function EmulatorsSetting(props: {
  added: EmulatorInfo[];
  emulators: EmulatorInfo[];
  library: Entry[];
  onSetUp: (kind: EmulatorKind) => void;
  onChoose: (kind: EmulatorKind) => void;
  onAddGamesFolder: (kind: EmulatorKind) => void;
  onClear: (kind: EmulatorKind) => void;
}) {
  const folders = useContext(FoldersContext);
  const [open, setOpen] = useState<EmulatorKind | null>(null);
  // The emulator whose Disconnect is being asked about.
  const [asking, setAsking] = useState<EmulatorKind | null>(null);
  const [scanning, setScanning] = useState(false);
  const list = folders.list ?? [];

  async function rescan() {
    if (scanning) return;
    setScanning(true);
    try {
      await folders.rescan();
    } finally {
      setScanning(false);
    }
  }

  return (
    <fieldset className="setting">
      <legend>Emulators</legend>
      <p className="hint">
        Choose an emulator, then add its games from a folder or drag game files
        onto the window. Addedami looks through its folders each time it starts.
      </p>
      {list.length > 0 && (
        <button className="button plain setting-action" onClick={rescan}>
          {scanning ? 'Rescanning…' : 'Rescan all folders'}
        </button>
      )}
      <ul className="emulators compact">
        {props.added.map((emulator) => {
          const mine = list.filter(
            (folder) => folder.emulator === emulator.kind,
          );
          const shown = open === emulator.kind;
          const games = props.library.filter(
            (entry) => entry.emulator === emulator.kind,
          ).length;
          return (
            <li key={emulator.kind} className="emulator">
              <div className="emulator-row">
                <button
                  className="emulator-toggle"
                  aria-expanded={shown}
                  aria-controls={`emulator-${emulator.kind}`}
                  onClick={() => setOpen(shown ? null : emulator.kind)}
                >
                  <strong>{emulator.name}</strong>
                  <SystemLogos systems={emulator.systems} />
                  <span className="hint">
                    {[
                      !emulator.path && 'Disconnected',
                      mine.length === 1 ? '1 folder' : `${mine.length} folders`,
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  </span>
                </button>
                {emulator.path ? (
                  <button
                    className="button plain"
                    data-folder-fallback
                    onClick={() => props.onAddGamesFolder(emulator.kind)}
                  >
                    Add folder
                  </button>
                ) : (
                  <button
                    className="button plain"
                    data-folder-fallback
                    onClick={() => props.onChoose(emulator.kind)}
                  >
                    Set up again
                  </button>
                )}
              </div>
              {shown && (
                <div
                  id={`emulator-${emulator.kind}`}
                  className="emulator-details"
                >
                  <p
                    className="emulator-path"
                    title={emulator.path ?? undefined}
                  >
                    {emulator.path ??
                      `Not set up: its games won't start, and its folders aren't looked through, until it is.`}
                  </p>
                  {mine.length > 0 ? (
                    <FolderList folders={mine} onRemove={folders.remove} />
                  ) : (
                    folders.list && <p className="hint">{NO_FOLDERS}</p>
                  )}
                  {asking === emulator.kind ? (
                    <div
                      className="folder-confirm"
                      role="group"
                      aria-label={`Disconnect ${emulator.name}?`}
                      onKeyDown={(event) => {
                        if (event.key !== 'Escape') return;
                        event.preventDefault();
                        event.stopPropagation();
                        setAsking(null);
                      }}
                    >
                      <strong>Disconnect {emulator.name}?</strong>
                      <p className="hint">
                        {games === 0
                          ? 'No games in your library use it.'
                          : `${countOf(games, 'games')} stay in your library but won't start until you set it up again.`}
                        {mine.length === 1 &&
                          ' Its folder stays listed here, not looked through until then.'}
                        {mine.length > 1 &&
                          ` Its ${mine.length} folders stay listed here, not looked through until then.`}{' '}
                        Nothing is deleted from your PC.
                      </p>
                      <div className="folder-choices">
                        <button
                          className="button danger"
                          onClick={() => {
                            setAsking(null);
                            props.onClear(emulator.kind);
                          }}
                        >
                          Disconnect
                        </button>
                        {/* Focused, so a second press doesn't answer. */}
                        <button
                          className="button plain"
                          autoFocus
                          onClick={() => setAsking(null)}
                        >
                          Cancel
                        </button>
                      </div>
                    </div>
                  ) : (
                    <div className="emulator-actions">
                      <button
                        className="button plain"
                        onClick={() => props.onChoose(emulator.kind)}
                      >
                        {emulator.path ? 'Change .exe' : 'Set up again'}
                      </button>
                      {emulator.path && (
                        <button
                          className="button plain"
                          aria-label={`Disconnect ${emulator.name}`}
                          onClick={() => setAsking(emulator.kind)}
                        >
                          Disconnect
                        </button>
                      )}
                    </div>
                  )}
                </div>
              )}
            </li>
          );
        })}
        <AddEmulator emulators={props.emulators} onPick={props.onSetUp} />
      </ul>
    </fieldset>
  );
}

const THEME_NAMES: Record<Theme, string> = {
  system: 'Same as Windows',
  light: 'Light',
  dark: 'Dark',
};

function ThemeSetting() {
  const [theme, setTheme] = useChoice('addedami.theme', THEMES);
  return (
    <fieldset className="setting">
      <legend>Theme</legend>
      <div className="view-toggle words" role="group" aria-label="Theme">
        {THEMES.map((option) => (
          <button
            key={option}
            aria-pressed={theme === option}
            onClick={() => setTheme(option)}
          >
            {THEME_NAMES[option]}
          </button>
        ))}
      </div>
    </fieldset>
  );
}

function StartupSetting() {
  // Undefined until main answers; null when the app isn't installed.
  const [on, setOn] = useState<boolean | null>();
  useEffect(() => {
    window.addedami.openAtSignIn().then(setOn);
  }, []);
  return (
    <fieldset className="setting">
      <legend>Startup</legend>
      <label className="switch">
        <input
          type="checkbox"
          role="switch"
          checked={on === true}
          disabled={on == null}
          onChange={(event) =>
            window.addedami.setOpenAtSignIn(event.target.checked).then(setOn)
          }
        />
        <span className="switch-track" aria-hidden="true" />
        Open Addedami when you sign in to Windows
      </label>
      {on === null && (
        <p className="hint">Only the installed app can open at sign-in.</p>
      )}
    </fieldset>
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
        if (event.key === 'Escape' && !menuOpen) {
          event.preventDefault();
          close();
        }
      }}
    >
      <div className="console-picker-head">
        <h2>Choose a console</h2>
        <button className="picker-icon" title="Close" onClick={close}>
          <CloseIcon />
        </button>
      </div>
      <ConsoleGrid
        emulators={props.emulators}
        allowAdded={false}
        onPick={(kind) => {
          close();
          props.onPick(kind);
        }}
      />
    </li>
  );
}

/** What the logo opens: what Addedami is, and what it does for the app. */
export function WelcomeSection(props: {
  notice: Notice | null;
  onDismissNotice: () => void;
  onScan: () => void;
}) {
  return (
    <div className="welcome">
      <h1 className="welcome-title">
        Welcome to
        <span
          className="wordmark"
          role="img"
          aria-label="Addedami"
          style={{ maskImage: `url(${logo})` }}
        />
      </h1>
      <NoticeView notice={props.notice} onDismiss={props.onDismissNotice} />
      <p className="welcome-intro">
        Addedami keeps your games, emulators and everyday programs in one
        window. Add a program, a shortcut or a game file, or let Addedami scan
        this PC, and it finds what to run, its icon and its box art. After that,
        everything is one click away.
      </p>
      <div className="welcome-actions">
        <button className="button glossy-text" onClick={props.onScan}>
          Scan this PC
        </button>
        <button
          className="button plain"
          onClick={() => void window.addedami.openProjectPage()}
        >
          Addedami on GitHub
        </button>
      </div>
      <UpdatesSetting />
    </div>
  );
}

const UPDATE_STATUS: Record<UpdateState, string> = {
  unavailable: 'Only the installed app can update itself.',
  idle: '',
  checking: 'Checking for updates…',
  downloading: 'Downloading the update…',
  current: "It's the newest version.",
  ready: 'The update is ready. It starts the next time Addedami opens.',
  error: "Couldn't check for updates. Try again later.",
};

function UpdatesSetting() {
  const [version, setVersion] = useState('');
  const [state, setState] = useState<UpdateState>('idle');
  useEffect(() => {
    window.addedami.updates().then((now) => {
      setVersion(now.version);
      setState(now.state);
    });
    return window.addedami.onUpdateState(setState);
  }, []);
  return (
    <fieldset className="setting">
      <legend>Updates</legend>
      <p className="hint" role="status">
        Addedami {version}. {UPDATE_STATUS[state]}
      </p>
      {state === 'ready' ? (
        <button
          className="button glossy-text"
          onClick={() => window.addedami.restartToUpdate()}
        >
          Restart now
        </button>
      ) : (
        state !== 'unavailable' && (
          <button
            className="button plain"
            disabled={state === 'checking' || state === 'downloading'}
            onClick={() => window.addedami.checkForUpdates()}
          >
            Check for updates
          </button>
        )
      )}
    </fieldset>
  );
}
