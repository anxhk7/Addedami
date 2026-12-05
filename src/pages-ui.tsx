import { createContext, useRef, useState } from 'react';
import { cleanName, MAX_NAME, type Entry } from './library.ts';
import {
  PAGE_ICONS,
  removePage,
  type Page,
  type PageIcon,
  type Pages,
} from './pages.ts';
import { PAGE_ICON_VIEWS, PlusIcon } from './icons.tsx';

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

  function addPage() {
    const id = crypto.randomUUID();
    onChange({
      ...pages,
      list: [...pages.list, { id, name: 'New page', icon: 'star' }],
    });
    setAdded(id);
  }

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
            {pages.list.map((page) => (
              <PageRow
                key={page.id}
                page={page}
                focus={page.id === added}
                canRemove={pages.list.length > 1}
                onChange={(change) => update(page.id, change)}
                onRemove={() => onChange(removePage(pages, page.id))}
                onNamed={() => setAdded(null)}
              />
            ))}
          </ul>
          <button className="button plain add-page" onClick={addPage}>
            <PlusIcon />
            Add page
          </button>
          <div className="page-targets">
            {(['games', 'apps'] as const).map((kind) => (
              <label key={kind} className="page-target">
                {kind === 'games' ? 'Games go to' : 'Programs go to'}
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
            Games are emulator and Steam games. Move a single one to another
            page with its ⋯ menu.
          </p>
        </>
      )}
    </fieldset>
  );
}

function PageRow(props: {
  page: Page;
  focus: boolean;
  canRemove: boolean;
  onChange: (change: Partial<Page>) => void;
  onRemove: () => void;
  onNamed: () => void;
}) {
  const { page } = props;
  const choices = useRef<HTMLDivElement>(null);
  const id = `page-icons-${page.id}`;
  return (
    <li className="page-row">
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
            aria-label={label(icon)}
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
            event.currentTarget.blur();
          }
        }}
      />
      <button
        className="button plain"
        disabled={!props.canRemove}
        aria-label={`Remove ${page.name}`}
        onClick={props.onRemove}
      >
        Remove
      </button>
    </li>
  );
}
