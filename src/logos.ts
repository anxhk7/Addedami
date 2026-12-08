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

/** A console or store page's logo, which stands in for a page icon. */
export const pageLogo = (page: Page): string | undefined =>
  page.system
    ? LOGOS[page.system]
    : page.steam
      ? STORE_LOGOS.steam
      : page.epic
        ? STORE_LOGOS.epic
        : undefined;
