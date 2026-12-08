import { createContext, Fragment, useId, useRef, useState } from 'react';
import { SYSTEMS, type EmulatorInfo, type SystemId } from './emulators.ts';
import { cleanName, MAX_NAME, moveEntry, type Entry } from './library.ts';
import {
  followers,
  PAGE_ICONS,
  removalNote,
  removePage,
  withConsolePages,
  type Page,
  type PageIcon,
  type Pages,
} from './pages.ts';
import { PAGE_ICON_VIEWS, PlusIcon } from './icons.tsx';
import { LOGOS, pageLogo } from './logos.ts';

/** What an entry's ⋯ menu needs to move it to another page. */
export type PageMove = {
  pages: Page[];
  pageOf: (entry: Entry) => string;
  onMove: (ids: string[], page: string) => void;
};

/** Set while the library is split into more than one page. */
export const PageMoveContext = createContext<PageMove | null>(null);

export function PageIconView({ icon }: { icon: PageIcon }) {
  const Glyph = PAGE_ICON_VIEWS[icon];
  return <Glyph />;
}

const label = (icon: PageIcon) => icon.charAt(0).toUpperCase() + icon.slice(1);

export function PagesSettings(props: {
  pages: Pages;
  library: Entry[];
  /** Console pages can be made for the consoles of the ones set up. */
  emulators: EmulatorInfo[];
  onChange: (pages: Pages) => void;
}) {
  const { pages, onChange } = props;
  const following = followers(props.library, pages);
  // A page is named before it's added; renaming, moving and removing pages
  // happen on their tabs.
  const [naming, setNaming] = useState(false);
  const addButton = useRef<HTMLButtonElement>(null);

  function addPage(name: string) {
    onChange({
      ...pages,
      list: [...pages.list, { id: crypto.randomUUID(), name, icon: 'star' }],
    });
  }

  function addStorePage(store: 'steam' | 'epic') {
    onChange({
      ...pages,
      list: [
        ...pages.list,
        {
          id: crypto.randomUUID(),
          name: STORE_NAMES[store],
          icon: 'games',
          [store]: true,
        },
      ],
    });
  }

  const consoles = [
    ...new Set(
      props.emulators
        .filter((emulator) => emulator.path)
        .flatMap((emulator) => emulator.systems.map((system) => system.id)),
    ),
  ].filter((id) => !pages.list.some((page) => page.system === id));

  return (
    <fieldset className="setting">
      <legend>Library pages</legend>
      <label className="switch">
        <input
          type="checkbox"
          role="switch"
          checked={pages.split}
          onChange={(event) =>
            onChange({ ...pages, split: event.target.checked })
          }
        />
        <span className="switch-track" aria-hidden="true" />
        Split the library into pages
      </label>
      {pages.split && (
        <>
          <div className="add-pages">
            {naming ? (
              <input
                className="page-name"
                aria-label="New page's name"
                placeholder="Page name"
                maxLength={MAX_NAME}
                autoFocus
                onBlur={(event) => {
                  setNaming(false);
                  const name = cleanName(event.currentTarget.value);
                  if (name) addPage(name);
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Escape') event.currentTarget.value = '';
                  if (event.key !== 'Escape' && event.key !== 'Enter') return;
                  event.preventDefault();
                  event.currentTarget.blur();
                  requestAnimationFrame(() => addButton.current?.focus());
                }}
              />
            ) : (
              <button
                ref={addButton}
                className="button plain add-page"
                onClick={() => setNaming(true)}
              >
                <PlusIcon />
                Add page
              </button>
            )}
            {(['steam', 'epic'] as const)
              .filter((store) => !pages.list.some((page) => page[store]))
              .map((store) => (
                <button
                  key={store}
                  className="button plain add-page"
                  onClick={() => addStorePage(store)}
                >
                  <PlusIcon />
                  Add {STORE_NAMES[store]} page
                </button>
              ))}
            <ConsolePageButton
              consoles={consoles}
              anySetUp={props.emulators.some((emulator) => emulator.path)}
              onPick={(system) =>
                onChange(
                  withConsolePages(pages, [system], () => crypto.randomUUID()),
                )
              }
            />
          </div>
          <div className="page-targets">
            {(['games', 'apps'] as const).map((kind) => (
              <label key={kind} className="page-target">
                {kind === 'games'
                  ? 'Games not moved by hand go to'
                  : 'Programs not moved by hand go to'}
                <select
                  value={pages[kind]}
                  onChange={(event) =>
                    onChange({ ...pages, [kind]: event.target.value })
                  }
                >
                  {pages.list.map((page) => (
                    <option key={page.id} value={page.id}>
                      {page.name}
                    </option>
                  ))}
                </select>
              </label>
            ))}
          </div>
          <p className="hint">
            {following.games} {following.games === 1 ? 'game' : 'games'} and{' '}
            {following.apps} {following.apps === 1 ? 'program' : 'programs'}{' '}
            follow these now, as will new ones: changing a page moves them.
            Console games go to their console page, and Steam and Epic games to
            their store's page, when there is one. To rename, move or remove a
            page, right-click its tab or use the ⋯ beside the open one; drag
            tabs to reorder. To move items, use More actions or Select in grid
            view.
          </p>
        </>
      )}
    </fieldset>
  );
}

/** Drops down the consoles that can have a page of their own. */
function ConsolePageButton(props: {
  consoles: SystemId[];
  anySetUp: boolean;
  onPick: (system: SystemId) => void;
}) {
  const id = `console-pages-${useId()}`;
  const menu = useRef<HTMLDivElement>(null);
  return (
    <span className="add-anchor">
      <button
        className="button plain add-page add-button"
        popoverTarget={id}
        aria-haspopup="menu"
      >
        <PlusIcon />
        Add console page
      </button>
      <div
        id={id}
        ref={menu}
        popover="auto"
        className="add-menu console-pages"
        role="menu"
        aria-label="Add console page"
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
          items[(at + step + items.length) % items.length]?.focus();
        }}
      >
        {props.consoles.length === 0 ? (
          <p className="hint">
            {props.anySetUp
              ? "Every console you've set up has a page."
              : 'Set up an emulator under Emulators first.'}
          </p>
        ) : (
          props.consoles.map((system) => (
            <button
              key={system}
              className="add-menu-item console-page-item"
              role="menuitem"
              onClick={() => {
                menu.current?.hidePopover();
                props.onPick(system);
              }}
            >
              <ConsoleMark system={system} />
              <strong>{SYSTEMS[system].name}</strong>
            </button>
          ))
        )}
      </div>
    </span>
  );
}

const STORE_NAMES = { steam: 'Steam', epic: 'Epic' };

/** What a console or store page is named when it's made. */
const madeName = (page: Page) =>
  page.system
    ? SYSTEMS[page.system].name
    : page.steam
      ? STORE_NAMES.steam
      : page.epic
        ? STORE_NAMES.epic
        : undefined;

/**
 * A console or store page still named as it was made shows only the logo, in
 * its tab and in the Move list; renamed, its name goes beside the logo.
 */
export const logoOnly = (page: Page) =>
  Boolean(pageLogo(page)) && page.name === madeName(page);

/** The logo, or the name where there's no logo. Decoration: the name is
 * always written out beside it for screen readers. */
function LogoMark({ logo, name }: { logo?: string; name: string }) {
  return (
    <span className="console-mark" aria-hidden="true">
      {logo ? <img src={logo} alt="" /> : name}
    </span>
  );
}

export const ConsoleMark = ({ system }: { system: SystemId }) => (
  <LogoMark logo={LOGOS[system]} name={SYSTEMS[system].name} />
);

/** What stands for a page: its logo if it has one, else its icon. */
export const PageMark = ({ page }: { page: Page }) =>
  madeName(page) ? (
    <LogoMark logo={pageLogo(page)} name={madeName(page)!} />
  ) : (
    <PageIconView icon={page.icon} />
  );

/** The one page menu, opened from a tab; see PageMenu. */
export const PAGE_MENU = 'page-menu';

/**
 * A page's menu, from its tab: rename it, change its icon, move it, remove
 * it. Removing asks first and says where what's on the page goes; nothing
 * leaves the library. `onDone` puts focus back on the page's tab.
 */
export function PageMenu(props: {
  page: Page | undefined;
  pages: Pages;
  library: Entry[];
  onChange: (pages: Pages) => void;
  onRename: (id: string) => void;
  onDone: (id: string) => void;
}) {
  const [mode, setMode] = useState<'menu' | 'icons' | 'remove'>('menu');
  const { page, pages } = props;

  function view(page: Page) {
    const at = pages.list.findIndex((p) => p.id === page.id);
    const close = (then: () => void) => {
      document.getElementById(PAGE_MENU)?.hidePopover();
      then();
      props.onDone(page.id);
    };
    const change = (list: Page[]) =>
      close(() => props.onChange({ ...pages, list }));
    // Keyed views, so React mounts fresh buttons and Remove isn't pressed
    // by the same press that asked for it.
    if (mode === 'remove') {
      const note = removalNote(props.library, pages, page.id);
      return (
        <Fragment key="remove">
          <p className="page-menu-note">
            <strong>Remove the {page.name} page?</strong>
            {note && ` ${note}`}
          </p>
          <div className="page-menu-buttons">
            <button
              className="button plain"
              autoFocus
              onClick={() => setMode('menu')}
            >
              Cancel
            </button>
            <button
              className="button danger"
              onClick={() =>
                close(() => props.onChange(removePage(pages, page.id)))
              }
            >
              Remove
            </button>
          </div>
        </Fragment>
      );
    }
    if (mode === 'icons') {
      return (
        <div key="icons" className="page-menu-icons" role="group">
          {PAGE_ICONS.map((icon) => (
            <button
              key={icon}
              className="icon-choice"
              aria-pressed={icon === page.icon}
              title={label(icon)}
              autoFocus={icon === page.icon}
              onClick={() =>
                change(
                  pages.list.map((p) =>
                    p.id === page.id ? { ...p, icon } : p,
                  ),
                )
              }
            >
              <PageIconView icon={icon} />
            </button>
          ))}
        </div>
      );
    }
    return (
      <Fragment key="menu">
        {/* Focused when Cancel brings the menu back. */}
        <button
          className="add-menu-item"
          role="menuitem"
          autoFocus
          onClick={() => close(() => props.onRename(page.id))}
        >
          Rename
        </button>
        {/* A console or store page shows its logo, not an icon. */}
        {!madeName(page) && (
          <button
            className="add-menu-item"
            role="menuitem"
            onClick={() => setMode('icons')}
          >
            Change icon
          </button>
        )}
        <button
          className="add-menu-item"
          role="menuitem"
          disabled={at === 0}
          onClick={() => change(moveEntry(pages.list, page.id, at - 1))}
        >
          Move left
        </button>
        <button
          className="add-menu-item"
          role="menuitem"
          disabled={at === pages.list.length - 1}
          onClick={() => change(moveEntry(pages.list, page.id, at + 1))}
        >
          Move right
        </button>
        <button
          className="add-menu-item danger"
          role="menuitem"
          disabled={pages.list.length < 2}
          onClick={() => setMode('remove')}
        >
          Remove page…
        </button>
      </Fragment>
    );
  }

  return (
    <div
      id={PAGE_MENU}
      popover="auto"
      className="add-menu page-menu"
      role="menu"
      aria-label={page ? `${page.name} page` : 'Page'}
      onToggle={(event) => {
        if (event.newState === 'open') {
          event.currentTarget
            .querySelector<HTMLElement>('button:enabled')
            ?.focus();
        } else {
          setMode('menu');
        }
      }}
      onKeyDown={(event) => {
        const step = {
          ArrowDown: 1,
          ArrowRight: 1,
          ArrowUp: -1,
          ArrowLeft: -1,
        }[event.key];
        if (!step) return;
        event.preventDefault();
        const items = [
          ...event.currentTarget.querySelectorAll<HTMLElement>(
            'button:enabled',
          ),
        ];
        const now = items.indexOf(document.activeElement as HTMLElement);
        items[(now + step + items.length) % items.length]?.focus();
      }}
    >
      {page && view(page)}
    </div>
  );
}
