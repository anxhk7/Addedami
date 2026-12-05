import type { Settings } from './settings.ts';

// Main keeps the settings in settings.json, which a killed app can't lose
// the way it can lose localStorage writes. This copy lets them be read
// synchronously, as the first render needs.
let values: Settings = {};

/**
 * Loads the settings; the app renders once this resolves. The first start
 * without a settings file brings over what localStorage held.
 */
export async function loadSettings() {
  const saved = await window.addedami.settings();
  if (saved) {
    values = saved;
    return;
  }
  for (const key of Object.keys(localStorage)) {
    const value = localStorage.getItem(key);
    if (key.startsWith('addedami.') && value !== null) setSetting(key, value);
  }
}

export const getSetting = (key: string): string | null =>
  Object.hasOwn(values, key) ? values[key] : null;

export function setSetting(key: string, value: string) {
  if (getSetting(key) === value) return;
  values = { ...values, [key]: value };
  void window.addedami.setSetting(key, value);
}
