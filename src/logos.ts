import type { SystemId } from './emulators.ts';

// Every SVG in the folder, by file name: adding a console's logo is adding
// its file, and a console without one is shown by name.
const files = import.meta.glob<string>('./assets/systems/*.svg', {
  eager: true,
  query: '?url',
  import: 'default',
});

/** Each console's logo, shown beside the emulators that play it. */
export const LOGOS: Partial<Record<SystemId, string>> = Object.fromEntries(
  Object.entries(files).map(([file, url]) => [
    file.slice(file.lastIndexOf('/') + 1, -'.svg'.length),
    url,
  ]),
);
