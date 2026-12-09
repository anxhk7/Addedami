import type { SystemId } from './emulators.ts';
import type { Page } from './pages.ts';

// Every SVG in the folder, by file name: adding a console's logo is adding
// its file, and a console without one is shown by name.
const files = import.meta.glob<string>('./assets/systems/*.svg', {
  eager: true,
  query: '?url',
  import: 'default',
});

const stores = import.meta.glob<string>('./assets/stores/*.svg', {
  eager: true,
  query: '?url',
  import: 'default',
});

const byName = (
  urls: Record<string, string>,
): Partial<Record<string, string>> =>
  Object.fromEntries(
    Object.entries(urls).map(([file, url]) => [
      file.slice(file.lastIndexOf('/') + 1, -'.svg'.length),
      url,
    ]),
  );

/** Each console's logo, shown beside the emulators that play it. */
export const LOGOS: Partial<Record<SystemId, string>> = byName(files);

const STORE_LOGOS = byName(stores);

const BADGES = new Set([
  STORE_LOGOS.steam,
  STORE_LOGOS.epic,
  LOGOS.genesis,
  LOGOS.gba,
]);
const LETTERED = new Set([LOGOS.nes]);

/**
 * How a logo shows on a dark tab. Most are drawn in the tab's text color; a
 * badge, on a backing of its own, keeps its colors; a lettered one, a badge
 * with black lettering beside it, is inverted in grey.
 */
export const darkLook = (logo: string) =>
  BADGES.has(logo) ? 'badge' : LETTERED.has(logo) ? 'lettered' : 'mono';

/** A console or store page's logo, which stands in for a page icon. */
export const pageLogo = (page: Page): string | undefined =>
  page.system
    ? LOGOS[page.system]
    : page.steam
      ? STORE_LOGOS.steam
      : page.epic
        ? STORE_LOGOS.epic
        : undefined;
