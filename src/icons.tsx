import { useState, type JSX, type SVGProps } from 'react';
import type { Entry } from './library.ts';
import type { PageIcon } from './pages.ts';

/**
 * An entry's small icon. An emulator game shows its save icon once it has a
 * save, and its emulator's icon until then.
 */
/**
 * A game's save icon or a program's large icon, served by main, else the
 * small icon kept in the library. A program's large icon is 256px, so it's
 * marked for cases to show it bigger.
 */
export function EntryIcon({ entry }: { entry: Entry }) {
  const [served, setServed] = useState(
    !entry.steamAppId && !entry.epicApp && !entry.appId,
  );
  return (
    <img
      // Keyed by the file too, so a program located elsewhere isn't shown
      // with the icon the page cached for its old file.
      src={
        served
          ? `cover://${entry.id}/icon?${encodeURIComponent(entry.target)}`
          : entry.icon
      }
      className={served && !entry.emulator ? 'large' : undefined}
      alt=""
      draggable={false}
      onError={() => setServed(false)}
    />
  );
}

// One icon family: 24px grid, 1.75 stroke, round joins.
function Icon(props: SVGProps<SVGSVGElement>) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      {...props}
    />
  );
}

export const LibraryIcon = () => (
  <Icon>
    <rect x="4" y="4" width="7" height="7" rx="1.5" />
    <rect x="13" y="4" width="7" height="7" rx="1.5" />
    <rect x="4" y="13" width="7" height="7" rx="1.5" />
    <rect x="13" y="13" width="7" height="7" rx="1.5" />
  </Icon>
);

/** A gear: eight teeth around a hub. */
export const SettingsIcon = () => (
  <Icon>
    <path d="M10.3 3.5h3.4l.5 2.4 1.6.9 2.3-.8 1.7 2.9-1.8 1.6v1.9l1.8 1.6-1.7 2.9-2.3-.8-1.6.9-.5 2.4h-3.4l-.5-2.4-1.6-.9-2.3.8-1.7-2.9 1.8-1.6v-1.9L4.2 8.9l1.7-2.9 2.3.8 1.6-.9z" />
    <circle cx="12" cy="12" r="2.75" />
  </Icon>
);

/** Filled, so it reads at button size. */
export const PlayIcon = () => (
  <Icon fill="currentColor">
    <path d="M8 5.8v12.4a.8.8 0 0 0 1.2.7l9.8-6.2a.8.8 0 0 0 0-1.4L9.2 5.1a.8.8 0 0 0-1.2.7z" />
  </Icon>
);

export const AlertIcon = () => (
  <Icon>
    <circle cx="12" cy="12" r="8.5" />
    <path d="M12 7.5v5.5M12 16.5v.01" />
  </Icon>
);

export const PlusIcon = () => (
  <Icon>
    <path d="M12 5.5v13M5.5 12h13" />
  </Icon>
);

export const CloseIcon = () => (
  <Icon>
    <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
  </Icon>
);

export const MoreIcon = () => (
  <Icon fill="currentColor" stroke="none">
    <circle cx="6" cy="12" r="1.6" />
    <circle cx="12" cy="12" r="1.6" />
    <circle cx="18" cy="12" r="1.6" />
  </Icon>
);

export const RenameIcon = () => (
  <Icon>
    <path d="M14.5 5.5l4 4M4.5 19.5l1-4.5L15.8 4.7a1.4 1.4 0 0 1 2 0l1.5 1.5a1.4 1.4 0 0 1 0 2L9 18.5z" />
  </Icon>
);

export const FolderIcon = () => (
  <Icon>
    <path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" />
  </Icon>
);

export const RemoveIcon = () => (
  <Icon>
    <path d="M5 7h14M10 7V5h4v2M7 7l.8 11.2a1.5 1.5 0 0 0 1.5 1.3h5.4a1.5 1.5 0 0 0 1.5-1.3L17 7M10.5 11v5M13.5 11v5" />
  </Icon>
);

/** A five-pointed star: a favorite. */
export const StarIcon = () => (
  <Icon>
    <path d="m12 4 2.4 4.9 5.4.8-3.9 3.8.9 5.4L12 16.4l-4.8 2.5.9-5.4-3.9-3.8 5.4-.8z" />
  </Icon>
);

/** An eye struck through: hidden. */
export const HideIcon = () => (
  <Icon>
    <path d="M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6z" />
    <circle cx="12" cy="12" r="2.5" />
    <path d="M4 4l16 16" />
  </Icon>
);

/** A picture: a frame with a sun over hills. */
export const ImageIcon = () => (
  <Icon>
    <rect x="4" y="5" width="16" height="14" rx="2" />
    <circle cx="9" cy="10" r="1.5" />
    <path d="M4.5 17.5 10 13l3 2.5 3-2.5 3.5 3" />
  </Icon>
);

export const CheckIcon = () => (
  <Icon>
    <path d="M5.5 12.5 10 17l8.5-9" />
  </Icon>
);

/** A cover facing front between two turned inward. */
export const CoverFlowIcon = () => (
  <Icon>
    <rect x="9" y="5" width="6" height="12" rx="1" />
    <path d="M6.5 7.5 3 9v8l3.5 1.5M17.5 7.5 21 9v8l-3.5 1.5" />
  </Icon>
);

export const MoveIcon = () => (
  <Icon>
    <path d="M4.5 12h10M11 8.5l3.5 3.5-3.5 3.5" />
    <path d="M14 5.5h3.5a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H14" />
  </Icon>
);

/** The icons a library page can have, by the name saved with the page. */
export const PAGE_ICON_VIEWS: Record<PageIcon, () => JSX.Element> = {
  library: LibraryIcon,
  games: () => (
    <Icon>
      <path d="M7.5 8.5h9a4 4 0 0 1 3.9 4.8l-.7 3.4a2 2 0 0 1-3.4 1l-2.1-2.2h-4.4l-2.1 2.2a2 2 0 0 1-3.4-1l-.7-3.4A4 4 0 0 1 7.5 8.5z" />
      <path d="M8 11v3M6.5 12.5h3" />
      <circle cx="15.5" cy="11.5" r="0.9" fill="currentColor" stroke="none" />
      <circle cx="17" cy="13.5" r="0.9" fill="currentColor" stroke="none" />
    </Icon>
  ),
  apps: () => (
    <Icon>
      <rect x="3.5" y="5" width="17" height="14" rx="2" />
      <path d="M3.5 9h17M6.5 7h.01M9 7h.01" />
    </Icon>
  ),
  work: () => (
    <Icon>
      <rect x="3.5" y="7.5" width="17" height="11.5" rx="2" />
      <path d="M9 7.5V6a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 6v1.5M3.5 12.5h17" />
    </Icon>
  ),
  star: () => (
    <Icon>
      <path d="M12 4.5l2.3 4.7 5.2.8-3.8 3.7.9 5.2L12 16.4l-4.6 2.5.9-5.2-3.8-3.7 5.2-.8z" />
    </Icon>
  ),
  music: () => (
    <Icon>
      <path d="M9 17.5V6.5l10-2v11" />
      <circle cx="7" cy="17.5" r="2" />
      <circle cx="17" cy="15.5" r="2" />
    </Icon>
  ),
  film: () => (
    <Icon>
      <rect x="4" y="4.5" width="16" height="15" rx="2" />
      <path d="M8 4.5v15M16 4.5v15M4 9h4M4 15h4M16 9h4M16 15h4" />
    </Icon>
  ),
  code: () => (
    <Icon>
      <path d="M9 8l-4 4 4 4M15 8l4 4-4 4" />
    </Icon>
  ),
};
