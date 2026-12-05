import { contextBridge, ipcRenderer, webUtils } from 'electron';
import type { AddResult, Entry } from './library.ts';
import type { EmulatorInfo, EmulatorKind } from './emulators.ts';

type DropListener = (result: AddResult) => void;
const dropListeners = new Set<DropListener>();

// Drops are read here, not in the page: a page script can't fabricate a File
// with a real disk path, so only files the user actually drops get added.
window.addEventListener('dragover', (event) => event.preventDefault());
window.addEventListener('drop', (event) => {
  event.preventDefault();
  const paths = Array.from(event.dataTransfer?.files ?? [], (file) =>
    webUtils.getPathForFile(file),
  ).filter(Boolean);
  if (paths.length === 0) return;
  ipcRenderer
    .invoke('library:add-dropped', paths)
    .then((result: AddResult) => dropListeners.forEach((l) => l(result)));
});

// The renderer's only way to reach the system. Keep it small.
const api = {
  list: (): Promise<Entry[]> => ipcRenderer.invoke('library:list'),
  addPrograms: (): Promise<AddResult> =>
    ipcRenderer.invoke('library:add-programs'),
  /** Calls back with the result of each drop. Returns an unsubscribe. */
  onDrop: (listener: DropListener) => {
    dropListeners.add(listener);
    return () => {
      dropListeners.delete(listener);
    };
  },
  remove: (ids: string[]): Promise<Entry[]> =>
    ipcRenderer.invoke('library:remove', ids),
  /** Moves an entry to a new place in the library order. */
  move: (id: string, to: number): Promise<Entry[]> =>
    ipcRenderer.invoke('library:move', id, to),
  /** Puts entries on a library page by hand. */
  setPage: (ids: string[], page: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:set-page', ids, page),
  /** Resolves to an error message, or null once the program has started. */
  launch: (id: string): Promise<string | null> =>
    ipcRenderer.invoke('library:launch', id),
  rename: (id: string, name: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:rename', id, name),
  /** Opens File Explorer on the program. Resolves to an error message or null. */
  showInFolder: (id: string): Promise<string | null> =>
    ipcRenderer.invoke('library:show', id),
  emulators: (): Promise<EmulatorInfo[]> =>
    ipcRenderer.invoke('emulators:list'),
  /** Asks main to open a file picker for the emulator's .exe. */
  chooseEmulator: (kind: EmulatorKind): Promise<EmulatorInfo[]> =>
    ipcRenderer.invoke('emulators:choose', kind),
  /** Asks main to pick a folder and add the emulator's games found in it. */
  addGamesFolder: (kind: EmulatorKind): Promise<AddResult> =>
    ipcRenderer.invoke('emulators:add-folder', kind),
  clearEmulator: (kind: EmulatorKind): Promise<EmulatorInfo[]> =>
    ipcRenderer.invoke('emulators:clear', kind),
};

contextBridge.exposeInMainWorld('addedami', api);

export type Api = typeof api;
