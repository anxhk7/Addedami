import { Fragment, useRef, useState, type KeyboardEvent } from 'react';
import { MAX_NAME, type Entry } from './library.ts';
import { FolderIcon, MoreIcon, RemoveIcon, RenameIcon } from './icons.tsx';

/**
 * A program's ⋯ button and the icon bar it opens: rename, show in folder,
 * remove. Nothing destructive is one stray click away; removing asks first.
 * The bar is a popover, so Esc or an outside click closes it. `placement`
 * picks where it sits: over a grid tile, or above the cover flow caption.
 */
export function EntryActions(props: {
  entry: Entry;
  placement: 'tile' | 'cover';
  onRename: () => void;
  onShowInFolder: () => void;
  onRemove: () => void;
}) {
  const { entry, placement } = props;
  const bar = useRef<HTMLDivElement>(null);
  const [confirming, setConfirming] = useState(false);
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
        aria-label={`Options for ${entry.name}`}
        title="Options"
      >
        <MoreIcon />
      </button>
      <div
        id={id}
        ref={bar}
        popover="auto"
        className={`entry-actions ${placement}-actions${confirming ? ' confirming' : ''}`}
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
              className="entry-action"
              aria-label="Rename"
              title="Rename"
              autoFocus
              onClick={() => closeBar(props.onRename)}
            >
              <RenameIcon />
            </button>
            {/* A Steam game has no program file of its own to show. */}
            {!entry.steamAppId && (
              <button
                className="entry-action"
                aria-label="Show in folder"
                title="Show in folder"
                onClick={() => closeBar(props.onShowInFolder)}
              >
                <FolderIcon />
              </button>
            )}
            <button
              className="entry-action danger"
              aria-label="Remove from library"
              title="Remove from library"
              onClick={() => setConfirming(true)}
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
