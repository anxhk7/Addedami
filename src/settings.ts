/**
 * The renderer's settings (accent, theme, pages, the open page, each page's
 * view and sort),
 * kept by main in settings.json under the names they had in localStorage.
 * Each value is checked where it's read; main only bounds what it stores.
 */
export type Settings = Record<string, string>;

/** A page's view and sort are under its ID, as PAGE_ID in library.ts. */
const KEY =
  /^addedami\.(accent|theme|pages|open|libraryView|librarySort|folderView|getStarted|(view|sort)\.[\w-]{1,64})$/;
/** Room for every page at the longest name, many times over. */
export const MAX_VALUE = 64 * 1024;

export const isSettingKey = (key: unknown): key is string =>
  typeof key === 'string' && KEY.test(key);

export const isSettingValue = (value: unknown): value is string =>
  typeof value === 'string' && value.length <= MAX_VALUE;

export const THEMES = ['system', 'light', 'dark'] as const;
export type Theme = (typeof THEMES)[number];

/** The saved theme; anything else follows Windows. */
export const themeOf = (settings: Settings | null): Theme =>
  THEMES.find((theme) => theme === settings?.['addedami.theme']) ?? 'system';

/** Room for a view for each of far more pages than anyone makes. */
export const MAX_KEYS = 256;

/** The settings with one set, or null if it isn't a setting or won't fit. */
export function withSetting(
  settings: Settings | null,
  key: unknown,
  value: unknown,
): Settings | null {
  if (!isSettingKey(key) || !isSettingValue(value)) return null;
  const current = settings ?? {};
  if (!Object.hasOwn(current, key) && Object.keys(current).length >= MAX_KEYS) {
    return null;
  }
  return { ...current, [key]: value };
}

/** The settings in settings.json; anything not a setting is dropped. */
export function parseSettings(text: string): Settings {
  const data: unknown = JSON.parse(text);
  if (typeof data !== 'object' || data === null || Array.isArray(data)) {
    throw new Error('Settings must be an object.');
  }
  return Object.fromEntries(
    Object.entries(data).filter(
      ([key, value]) => isSettingKey(key) && isSettingValue(value),
    ),
  );
}
