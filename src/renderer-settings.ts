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

const pending = new Map<string, { value: string; failed: boolean }>();
let report: (() => void) | undefined;

export function onSettingsFailure(listener: () => void) {
  report = listener;
  if ([...pending.values()].some((item) => item.failed)) listener();
  return () => {
    if (report === listener) report = undefined;
  };
}

export function retrySettings() {
  for (const [key, item] of pending) if (item.failed) save(key, item.value);
}

function save(key: string, value: string) {
  const attempt = { value, failed: false };
  pending.set(key, attempt);
  window.addedami.setSetting(key, value).then(
    () => {
      if (pending.get(key) === attempt) pending.delete(key);
    },
    () => {
      if (pending.get(key) !== attempt) return;
      attempt.failed = true;
      report?.();
    },
  );
}

export function setSetting(key: string, value: string) {
  if (getSetting(key) === value && !pending.get(key)?.failed) return;
  values = { ...values, [key]: value };
  save(key, value);
}
