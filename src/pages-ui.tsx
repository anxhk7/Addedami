import { createContext, useId, useRef, useState } from 'react';
import { SYSTEMS, type EmulatorInfo, type SystemId } from './emulators.ts';
import { cleanName, MAX_NAME, moveEntry, type Entry } from './library.ts';
import {
  PAGE_ICONS,
  removePage,
  withConsolePages,
  type Page,
  type PageIcon,
  type Pages,
} from './pages.ts';
import {
  GripIcon,
  LeftIcon,
  PAGE_ICON_VIEWS,
  PlusIcon,
  RightIcon,
} from './icons.tsx';
import { LOGOS, pageLogo } from './logos.ts';
import { dragToReorder } from './drag-reorder.ts';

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
  /** Console pages can be made for the consoles of the ones set up. */
  emulators: EmulatorInfo[];
  onChange: (pages: Pages) => void;
}) {
  const { pages, onChange } = props;
  // A page just added, so its name field takes focus to be named.
  const [added, setAdded] = useState<string | null>(null);

  function update(id: string, change: Partial<Page>) {
    onChange({
      ...pages,
      list: pages.list.map((page) =>
        page.id === id ? { ...page, ...change } : page,
      ),
    });
  }

  // Tabs follow this order, so left and right here are left and right there.
  function move(id: string, step: -1 | 1) {
    const at = pages.list.findIndex((page) => page.id === id);
    onChange({ ...pages, list: moveEntry(pages.list, id, at + step) });
    // React may move the row's node, which drops focus; put it back, on the
    // other arrow if this one is now disabled at the end of the list.
    requestAnimationFrame(() => {
      const row = document.getElementById(`page-row-${id}`);
      const arrow = (selector: string) =>
        row?.querySelector<HTMLButtonElement>(selector);
      (
        arrow(`.page-move[data-step="${step}"]:enabled`) ??
        arrow('.page-move:enabled')
      )?.focus();
    });
  }

  function addPage() {
    const id = crypto.randomUUID();
    onChange({
      ...pages,
      list: [...pages.list, { id, name: 'New page', icon: 'star' }],
    });
    setAdded(id);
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
          <ul className="page-list">
            {pages.list.map((page, index) => (
              <PageRow
                key={page.id}
                page={page}
                focus={page.id === added}
                canRemove={pages.list.length > 1}
                first={index === 0}
                last={index === pages.list.length - 1}
                onMove={(step) => move(page.id, step)}
                onChange={(change) => update(page.id, change)}
                onRemove={() => onChange(removePage(pages, page.id))}
                onNamed={() => setAdded(null)}
                onDrop={(to) =>
                  onChange({
                    ...pages,
                    list: moveEntry(pages.list, page.id, to),
                  })
                }
              />
            ))}
          </ul>
          <div className="add-pages">
            <button className="button plain add-page" onClick={addPage}>
              <PlusIcon />
              Add page
            </button>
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
                {kind === 'games' ? 'New games go to' : 'New programs go to'}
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
            Console games go to their console page, and Steam and Epic games to
            their store's page, when there is one. Drag a page by its dots to
            reorder. To move items, use More actions or Select in grid view.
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

function PageRow(props: {
  page: Page;
  focus: boolean;
  canRemove: boolean;
  first: boolean;
  last: boolean;
  onMove: (step: -1 | 1) => void;
  onChange: (change: Partial<Page>) => void;
  onRemove: () => void;
  onNamed: () => void;
  /** Dropped after being dragged to a new place in the list. */
  onDrop: (to: number) => void;
}) {
  const { page } = props;
  const choices = useRef<HTMLDivElement>(null);
  const id = `page-icons-${page.id}`;
  const fixed = madeName(page);
  return (
    <li className="page-row" id={`page-row-${page.id}`}>
      {/* Only the dots drag, so the name stays selectable. Mouse and touch:
          the arrows do the same for keyboard and controller. */}
      <span
        className="page-grip"
        aria-hidden="true"
        title="Drag to move"
        onPointerDown={(event) => {
          const row = event.currentTarget.closest('li')!;
          dragToReorder(
            event.nativeEvent,
            row,
            [...row.parentElement!.querySelectorAll('li')],
            row.closest<HTMLElement>('.panel')!,
            props.onDrop,
          );
        }}
      >
        <GripIcon />
      </span>
      {/* A console or store page shows its logo where a page icon goes. */}
      {!fixed && (
        <>
          <button
            className="page-icon"
            popoverTarget={id}
            aria-label={`Icon for ${page.name}`}
            title="Change icon"
          >
            <PageIconView icon={page.icon} />
          </button>
          <div
            id={id}
            ref={choices}
            popover="auto"
            className="icon-choices"
            role="group"
            aria-label={`Icon for ${page.name}`}
          >
            {PAGE_ICONS.map((icon) => (
              <button
                key={icon}
                className="icon-choice"
                aria-pressed={icon === page.icon}
                title={label(icon)}
                onClick={() => {
                  choices.current?.hidePopover();
                  props.onChange({ icon });
                }}
              >
                <PageIconView icon={icon} />
              </button>
            ))}
          </div>
        </>
      )}
      {fixed && (
        <span className="page-console" title={`Holds ${fixed} games`}>
          <PageMark page={page} />
          <span className="visually-hidden">{fixed} games</span>
        </span>
      )}
      <input
        // Keyed by the name, so a saved rename shows if it was tidied.
        key={page.name}
        className="page-name"
        aria-label="Page name"
        defaultValue={page.name}
        maxLength={MAX_NAME}
        autoFocus={props.focus}
        onFocus={(event) => event.currentTarget.select()}
        onBlur={(event) => {
          props.onNamed();
          const name = cleanName(event.currentTarget.value);
          if (!name) event.currentTarget.value = page.name;
          else if (name !== page.name) props.onChange({ name });
        }}
        onKeyDown={(event) => {
          if (event.key === 'Escape') event.currentTarget.value = page.name;
          if (event.key === 'Escape' || event.key === 'Enter') {
            event.preventDefault();
            event.currentTarget.blur();
          }
        }}
      />
      <button
        className="page-move"
        data-step={-1}
        disabled={props.first}
        aria-label={`Move ${page.name} left`}
        title="Move left"
        onClick={() => props.onMove(-1)}
      >
        <LeftIcon />
      </button>
      <button
        className="page-move"
        data-step={1}
        disabled={props.last}
        aria-label={`Move ${page.name} right`}
        title="Move right"
        onClick={() => props.onMove(1)}
      >
        <RightIcon />
      </button>
      <button
        className="button plain"
        disabled={!props.canRemove}
        aria-label={`Remove page ${page.name}`}
        onClick={props.onRemove}
      >
        Remove page
      </button>
    </li>
  );
}
