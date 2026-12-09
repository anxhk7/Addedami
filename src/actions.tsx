import {
  Fragment,
  useContext,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type KeyboardEvent,
  type Ref,
} from 'react';
import { createPortal, flushSync } from 'react-dom';
import { SYSTEMS, type SystemId } from './emulators.ts';
import { MAX_NAME, type Entry } from './library.ts';
import { LOGOS } from './logos.ts';
import { folderOf } from './folders.ts';
import { FoldersContext } from './folders-ui.tsx';
import {
  FolderIcon,
  HideIcon,
  ImageIcon,
  MoreIcon,
  MoveIcon,
  RemoveIcon,
  RenameIcon,
  StarIcon,
} from './icons.tsx';
import {
  ConsoleMark,
  logoOnly,
  PageMark,
  PageMoveContext,
} from './pages-ui.tsx';

/** Pick an image, go back to the entry's own cover, or a port's console. */
export type CoverChoice = 'choose' | 'reset' | SystemId;

/** Where a right-click was, for a menu to open at. */
export type MenuPoint = { x: number; y: number };

/** Opens an entry's menu from elsewhere: a right-click, or the menu key. */
export type EntryMenu = { open: (at?: MenuPoint) => void };

/**
 * A right-click's place. Shift+F10 and the menu key report button -1 and no
 * real place, so their menu opens where its ⋯ would open it.
 */
export const menuPointOf = (event: {
  button: number;
  clientX: number;
  clientY: number;
}): MenuPoint | undefined =>
  event.button === 2 ? { x: event.clientX, y: event.clientY } : undefined;

/**
 * A program's ⋯ button and the menu it opens: rename, show in folder,
 * change cover, move to another page, remove. Nothing destructive is one
 * stray click away; removing asks first.
 * The menu is a popover, so Esc or an outside click closes it. `placement`
 * picks where it sits: over a grid tile, or beside the cover flow caption;
 * opened by a right-click, it sits at the pointer instead.
 * Its buttons are made only while it's open: a page of hundreds of tiles
 * would otherwise hold hundreds of menus. `returnFocus` is where focus goes
 * when a menu opened by `ref` closes.
 */
export function EntryActions(props: {
  entry: Entry;
  placement: 'tile' | 'cover';
  ref?: Ref<EntryMenu>;
  returnFocus?: () => void;
  onRename: () => void;
  onFlag: (flag: 'favorite' | 'hidden', on: boolean) => void;
  onShowInFolder: () => void;
  onCover: (how: CoverChoice) => void;
  onRemove: () => void;
}) {
  const { entry, placement } = props;
  const bar = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [point, setPoint] = useState<MenuPoint | null>(null);
  useImperativeHandle(props.ref, () => ({
    open: (at) => {
      flushSync(() => setPoint(at ?? null));
      if (!bar.current?.matches(':popover-open')) bar.current?.showPopover();
    },
  }));
  // The bar's view: its icons, the pages to move to, or confirming removal.
  const [mode, setMode] = useState<'actions' | 'move' | 'cover' | 'confirm'>(
    'actions',
  );
  // A PC port's consoles with a cover, and the one it shows.
  const [ports, setPorts] = useState<{
    systems: SystemId[];
    current: SystemId | null;
  }>({ systems: [], current: null });
  // Other consoles' covers come from an online catalog, so they're looked
  // up behind the menu rather than before it.
  const [looking, setLooking] = useState<'no' | 'yes' | 'failed'>('no');
  const consoles = ports.systems.length > 1 ? ports.systems : [];
  const move = useContext(PageMoveContext);
  const folders = useContext(FoldersContext);
  const others = move
    ? move.pages.filter((page) => page.id !== move.pageOf(entry))
    : [];
  const id = `actions-${placement}-${entry.id}`;

  const lookup = useRef(0);
  useEffect(() => {
    if (mode !== 'cover' || !open) return;
    return () => {
      lookup.current++;
      void window.addedami.cancelCoverChoices(entry.id).catch(() => {});
    };
  }, [entry.id, open, mode]);

  async function findCovers() {
    const attempt = ++lookup.current;
    setLooking('yes');
    try {
      const found = await window.addedami.coverChoices(entry.id);
      if (attempt !== lookup.current) return;
      setPorts(found);
      setLooking(found.failed ? 'failed' : 'no');
    } catch {
      if (attempt === lookup.current) setLooking('failed');
    }
  }

  function closeBar(then: () => void) {
    bar.current?.hidePopover();
    then();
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
    <>
      <button
        className={`${placement}-more`}
        popoverTarget={id}
        aria-label={`More actions for ${entry.name}`}
        title="More actions"
      >
        <MoreIcon />
      </button>
      {/* In the body: a transformed case would move a fixed child with it. */}
      {point &&
        createPortal(
          <span
            className="menu-point"
            style={{ left: point.x, top: point.y }}
          />,
          document.body,
        )}
      <div
        id={id}
        ref={bar}
        popover="auto"
        className={`entry-actions ${placement}-actions${mode === 'actions' ? ' listing' : ' confirming'}${mode === 'move' || (mode === 'cover' && consoles.length) ? ' moving' : ''}${point ? ' at-point' : ''}`}
        role="group"
        aria-label={`More actions for ${entry.name}`}
        onKeyDown={onBarKey}
        onToggle={(event) => {
          if (event.newState === 'open') {
            flushSync(() => setOpen(true));
            event.currentTarget.querySelector('button')?.focus();
            return;
          }
          // Unless an action took focus somewhere, such as into Rename.
          const at = document.activeElement;
          if (!at || at === document.body || bar.current?.contains(at)) {
            props.returnFocus?.();
          }
          setMode('actions');
          setOpen(false);
          setPoint(null);
        }}
      >
        {/* Keyed views, so React mounts fresh buttons: reusing the trash
            button for Remove would carry its focus and make a second press
            remove without reading the question. */}
        {open &&
          (mode === 'move' && move ? (
            <Fragment key="move">
              <p>Move to</p>
              {others.map((page, i) => (
                <button
                  key={page.id}
                  className="page-choice"
                  autoFocus={i === 0}
                  onClick={() =>
                    closeBar(() => move.onMove([entry.id], page.id))
                  }
                >
                  <PageMark page={page} />
                  <span
                    className={logoOnly(page) ? 'visually-hidden' : undefined}
                  >
                    {page.name}
                  </span>
                </button>
              ))}
              <button
                className="button plain"
                onClick={() => setMode('actions')}
              >
                Cancel
              </button>
            </Fragment>
          ) : mode === 'cover' ? (
            <Fragment key="cover">
              <p>Cover</p>
              <button
                className="button plain"
                autoFocus
                onClick={() => closeBar(() => props.onCover('choose'))}
              >
                Choose another image
              </button>
              {entry.cover && (
                <button
                  className="button plain"
                  onClick={() => closeBar(() => props.onCover('reset'))}
                >
                  Use the original
                </button>
              )}
              {consoles.map((system) => (
                <button
                  key={system}
                  className="page-choice"
                  aria-pressed={system === ports.current}
                  onClick={() => closeBar(() => props.onCover(system))}
                >
                  <ConsoleMark system={system} />
                  <span
                    className={LOGOS[system] ? 'visually-hidden' : undefined}
                  >
                    {SYSTEMS[system].name}
                  </span>
                </button>
              ))}
              {looking === 'yes' && (
                <p role="status">Looking for other covers…</p>
              )}
              {looking === 'failed' && (
                <>
                  <p role="status">Couldn't reach the cover catalog.</p>
                  <button className="button plain" onClick={findCovers}>
                    Try again
                  </button>
                </>
              )}
              <button
                className="button plain"
                onClick={() => setMode('actions')}
              >
                Cancel
              </button>
            </Fragment>
          ) : mode === 'confirm' ? (
            <Fragment key="confirm">
              <p>
                Remove from library?
                {folderOf(entry, folders.list ?? []) &&
                  ' Rescans of its folder leave it out.'}
              </p>
              <button
                className="button plain"
                autoFocus
                onClick={() => setMode('actions')}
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
                className="entry-action"
                autoFocus
                onClick={() => closeBar(props.onRename)}
              >
                <RenameIcon />
                Rename
              </button>
              <button
                className="entry-action"
                onClick={() => closeBar(props.onShowInFolder)}
              >
                <FolderIcon />
                Show in folder
              </button>
              {/* With a chosen cover, it also offers to go back to the
                original; a port, to show its game's box from another
                console. */}
              <button
                className="entry-action"
                onClick={() => {
                  setMode('cover');
                  void findCovers();
                }}
              >
                <ImageIcon />
                Change cover
              </button>
              <button
                className="entry-action"
                aria-pressed={Boolean(entry.favorite)}
                onClick={() =>
                  closeBar(() => props.onFlag('favorite', !entry.favorite))
                }
              >
                <StarIcon />
                {entry.favorite ? 'Remove from favorites' : 'Add to favorites'}
              </button>
              <button
                className="entry-action"
                onClick={() =>
                  closeBar(() => props.onFlag('hidden', !entry.hidden))
                }
              >
                <HideIcon />
                {entry.hidden ? 'Show again' : 'Hide'}
              </button>
              {others.length > 0 && (
                <button
                  className="entry-action"
                  onClick={() => setMode('move')}
                >
                  <MoveIcon />
                  Move to…
                </button>
              )}
              <button
                className="entry-action danger"
                onClick={() => setMode('confirm')}
              >
                <RemoveIcon />
                Remove…
              </button>
            </Fragment>
          ))}
      </div>
    </>
  );
}

/**
 * Edits a program's name where it's shown. Enter or clicking away saves, Esc
 * cancels, and a blank name changes nothing. `returnFocus` is where focus goes
 * after Enter or Esc.
 */
export function RenameField(props: {
  entry: Entry;
  className: string;
  returnFocus: () => void;
  onRename: (name: string) => void;
  onClose: () => void;
}) {
  const { entry } = props;
  return (
    <input
      className={props.className}
      aria-label={`Rename ${entry.name}`}
      defaultValue={entry.name}
      maxLength={MAX_NAME}
      autoFocus
      onFocus={(event) => event.currentTarget.select()}
      onBlur={(event) => {
        const name = event.currentTarget.value;
        props.onClose();
        if (name.trim() && name !== entry.name) props.onRename(name);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') event.currentTarget.value = entry.name;
        if (event.key === 'Escape' || event.key === 'Enter') {
          event.preventDefault();
          props.returnFocus();
          event.currentTarget.blur();
        }
      }}
    />
  );
}
