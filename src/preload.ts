import { contextBridge, ipcRenderer } from 'electron';
import type { AddResult, Entry } from './library.ts';

// The renderer's only way to reach the system. Keep it small.
const api = {
  list: (): Promise<Entry[]> => ipcRenderer.invoke('library:list'),
  addPrograms: (): Promise<AddResult> =>
    ipcRenderer.invoke('library:add-programs'),
  importShortcuts: (): Promise<AddResult> =>
    ipcRenderer.invoke('library:import-shortcuts'),
  remove: (id: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:remove', id),
  /** Resolves to an error message, or null once the program has started. */
  launch: (id: string): Promise<string | null> =>
    ipcRenderer.invoke('library:launch', id),
};

contextBridge.exposeInMainWorld('addedami', api);

export type Api = typeof api;
