import { contextBridge, ipcRenderer, webUtils } from 'electron';
import type { AddResult, Entry } from './library.ts';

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
  importShortcuts: (): Promise<AddResult> =>
    ipcRenderer.invoke('library:import-shortcuts'),
  /** Calls back with the result of each drop. Returns an unsubscribe. */
  onDrop: (listener: DropListener) => {
    dropListeners.add(listener);
    return () => {
      dropListeners.delete(listener);
    };
  },
  remove: (id: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:remove', id),
  /** Resolves to an error message, or null once the program has started. */
  launch: (id: string): Promise<string | null> =>
    ipcRenderer.invoke('library:launch', id),
};

contextBridge.exposeInMainWorld('addedami', api);

export type Api = typeof api;
