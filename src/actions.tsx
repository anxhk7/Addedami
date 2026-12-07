import {
  Fragment,
  useContext,
  useRef,
  useState,
  type KeyboardEvent,
} from 'react';
import { MAX_NAME, type Entry } from './library.ts';
import {
  FolderIcon,
  ImageIcon,
  MoreIcon,
  MoveIcon,
  RemoveIcon,
  RenameIcon,
} from './icons.tsx';
import {
  ConsoleMark,
  logoOnly,
  PageIconView,
  PageMoveContext,
} from './pages-ui.tsx';

/**
 * A program's ⋯ button and the icon bar it opens: rename, show in folder,
 * change cover, move to another page, remove. Nothing destructive is one stray click away;
 * removing asks first.
 * The bar is a popover, so Esc or an outside click closes it. `placement`
 * picks where it sits: over a grid tile, or above the cover flow caption.
 */
export function EntryActions(props: {
  entry: Entry;
  placement: 'tile' | 'cover';
  onRename: () => void;
  onShowInFolder: () => void;
  /** Pick an image as the cover, or go back to the entry's own. */
  onCover: (how: 'choose' | 'reset') => void;
  onRemove: () => void;
}) {
  const { entry, placement } = props;
  const bar = useRef<HTMLDivElement>(null);
  // The bar's view: its icons, the pages to move to, or confirming removal.
  const [mode, setMode] = useState<'actions' | 'move' | 'cover' | 'confirm'>(
    'actions',
  );
  const move = useContext(PageMoveContext);
  const others = move
    ? move.pages.filter((page) => page.id !== move.pageOf(entry))
    : [];
  const id = `actions-${placement}-${entry.id}`;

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
      <div
        id={id}
        ref={bar}
        popover="auto"
        className={`entry-actions ${placement}-actions${mode === 'actions' ? '' : ' confirming'}${mode === 'move' ? ' moving' : ''}`}
        role="group"
        aria-label={`More actions for ${entry.name}`}
        onKeyDown={onBarKey}
        onToggle={(event) => {
          if (event.newState === 'open') {
            event.currentTarget.querySelector('button')?.focus();
          } else {
            setMode('actions');
          }
        }}
      >
        {/* Keyed views, so React mounts fresh buttons: reusing the trash
            button for Remove would carry its focus and make a second press
            remove without reading the question. */}
        {mode === 'move' && move ? (
          <Fragment key="move">
            <p>Move to</p>
            {others.map((page, i) => (
              <button
                key={page.id}
                className="page-choice"
                autoFocus={i === 0}
                onClick={() => closeBar(() => move.onMove([entry.id], page.id))}
              >
                {page.system ? (
                  <ConsoleMark system={page.system} />
                ) : (
                  <PageIconView icon={page.icon} />
                )}
                <span
                  className={logoOnly(page) ? 'visually-hidden' : undefined}
                >
                  {page.name}
                </span>
              </button>
            ))}
            <button className="button plain" onClick={() => setMode('actions')}>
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
            <button
              className="button plain"
              onClick={() => closeBar(() => props.onCover('reset'))}
            >
              Use the original
            </button>
            <button className="button plain" onClick={() => setMode('actions')}>
              Cancel
            </button>
          </Fragment>
        ) : mode === 'confirm' ? (
          <Fragment key="confirm">
            <p>Remove from library?</p>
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
              aria-label="Rename"
              title="Rename"
              autoFocus
              onClick={() => closeBar(props.onRename)}
            >
              <RenameIcon />
            </button>
            <button
              className="entry-action"
              aria-label="Show in folder"
              title="Show in folder"
              onClick={() => closeBar(props.onShowInFolder)}
            >
              <FolderIcon />
            </button>
            {/* With a chosen cover, it also offers to go back to the original. */}
            <button
              className="entry-action"
              aria-label="Change cover"
              title="Change cover"
              onClick={() =>
                entry.cover
                  ? setMode('cover')
                  : closeBar(() => props.onCover('choose'))
              }
            >
              <ImageIcon />
            </button>
            {others.length > 0 && (
              <button
                className="entry-action"
                aria-label="Move to another page"
                title="Move to another page"
                onClick={() => setMode('move')}
              >
                <MoveIcon />
              </button>
            )}
            <button
              className="entry-action danger"
              aria-label="Remove from library"
              title="Remove from library"
              onClick={() => setMode('confirm')}
            >
              <RemoveIcon />
            </button>
          </Fragment>
        )}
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
