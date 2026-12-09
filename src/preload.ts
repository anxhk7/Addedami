import {
  contextBridge,
  ipcRenderer,
  webUtils,
  type IpcRendererEvent,
} from 'electron';
import type {
  AddResult,
  Entry,
  LaunchProblem,
  LaunchResult,
} from './library.ts';
import type { EmulatorInfo, EmulatorKind, SystemId } from './emulators.ts';
import type { FolderInfo } from './folders.ts';
import type { Settings } from './settings.ts';
import type { FoundEmulator, FoundFolder, FoundProgram } from './discover.ts';

/**
 * Where updating stands. Unavailable: not installed, as in development.
 * Ready: downloaded, and it runs from the next start.
 */
export type UpdateState =
  | 'unavailable'
  | 'idle'
  | 'checking'
  | 'downloading'
  | 'current'
  | 'ready'
  | 'error';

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

// The renderer's only way to reach the system. Keep it small. Calls that
// take nothing still pass on what they're given (`none`), so main can
// refuse a call made with arguments instead of quietly running it.
const api = {
  /** Null until settings have been saved once. */
  settings: (...none: []): Promise<Settings | null> =>
    ipcRenderer.invoke('settings:get', ...none),
  /** Resolves once the setting is on disk. */
  setSetting: (key: string, value: string): Promise<void> =>
    ipcRenderer.invoke('settings:set', key, value),
  /** Whether Windows opens Addedami at sign-in; null if it isn't installed. */
  openAtSignIn: (...none: []): Promise<boolean | null> =>
    ipcRenderer.invoke('startup:get', ...none),
  setOpenAtSignIn: (on: boolean): Promise<boolean | null> =>
    ipcRenderer.invoke('startup:set', on),
  list: (...none: []): Promise<Entry[]> =>
    ipcRenderer.invoke('library:list', ...none),
  /** Calls back when main changes the library on its own. Returns an unsubscribe. */
  onLibrary: (listener: (library: Entry[]) => void) => {
    const relay = (_event: IpcRendererEvent, library: Entry[]) =>
      listener(library);
    ipcRenderer.on('library:changed', relay);
    return () => {
      ipcRenderer.off('library:changed', relay);
    };
  },
  /** Programs, Steam and Epic games and emulators on this PC, as far as new. */
  find: (
    ...none: []
  ): Promise<{ programs: FoundProgram[]; emulators: FoundEmulator[] }> =>
    ipcRenderer.invoke('discover:find', ...none),
  onDiscovery: (
    listener: (phase: string, programs: FoundProgram[]) => void,
  ) => {
    const receive = (
      _event: IpcRendererEvent,
      phase: string,
      programs: FoundProgram[],
    ) => listener(phase, programs);
    ipcRenderer.on('discover:progress', receive);
    return () => {
      ipcRenderer.off('discover:progress', receive);
    };
  },
  /**
   * The games folders a set-up emulator lists in its own settings, as far as
   * they hold new games; add them with `addFound`.
   */
  ownFolders: (kind: EmulatorKind): Promise<FoundFolder[]> =>
    ipcRenderer.invoke('discover:own-folders', kind),
  /** Asks main to pick another games folder for an emulator Get started shows. */
  pickFoundFolder: (kind: EmulatorKind): Promise<FoundFolder | string | null> =>
    ipcRenderer.invoke('discover:pick-folder', kind),
  /** Adds what `find` found, by ID; `game` sends a program to Games. */
  addFound: (choices: { id: string; game: boolean }[]): Promise<AddResult> =>
    ipcRenderer.invoke('discover:add', choices),
  /** Stops `addFound` after the item it's on; it resolves with what it kept. */
  stopAdding: (...none: []): Promise<void> =>
    ipcRenderer.invoke('discover:stop', ...none),
  /** Asks main to pick programs and shortcuts, or a store's game shortcuts. */
  addPrograms: (
    source: 'programs' | 'pc-game' | 'steam' | 'epic',
  ): Promise<AddResult> => ipcRenderer.invoke('library:add-programs', source),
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
  /** Marks entries as favorites or hidden, or takes the mark off. */
  setFlag: (
    ids: string[],
    flag: 'favorite' | 'hidden',
    on: boolean,
  ): Promise<Entry[]> => ipcRenderer.invoke('library:set-flag', ids, flag, on),
  /** Puts entries on a library page by hand. */
  setPage: (ids: string[], page: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:set-page', ids, page),
  /**
   * Resolves to what went wrong, or null once the program has started.
   * `again` starts one that's still open.
   */
  launch: (id: string, again = false): Promise<LaunchResult> =>
    ipcRenderer.invoke('library:launch', id, again),
  launchAsAdmin: (id: string): Promise<LaunchResult> =>
    ipcRenderer.invoke('library:launch-admin', id),
  /** Asks main to pick the moved program or game file. Null if canceled. */
  locate: (id: string): Promise<Entry[] | null> =>
    ipcRenderer.invoke('library:locate', id),
  /** Asks main to pick an image as the cover. Null if canceled. */
  chooseCover: (id: string): Promise<Entry[] | string | null> =>
    ipcRenderer.invoke('library:choose-cover', id),
  /** Goes back to the entry's own cover, or none. */
  resetCover: (id: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:reset-cover', id),
  /** The consoles whose cover a PC port can show, and the one it shows. */
  cancelCoverChoices: (id: string): Promise<void> =>
    ipcRenderer.invoke('library:cancel-cover-choices', id),
  coverChoices: (
    id: string,
  ): Promise<{
    systems: SystemId[];
    current: SystemId | null;
    failed: boolean;
  }> => ipcRenderer.invoke('library:cover-choices', id),
  /** Shows a PC port with its game's cover from one console. */
  coverFrom: (id: string, system: SystemId): Promise<Entry[]> =>
    ipcRenderer.invoke('library:cover-from', id, system),
  rename: (id: string, name: string): Promise<Entry[]> =>
    ipcRenderer.invoke('library:rename', id, name),
  /** Opens File Explorer on the program. Resolves to an error message or null. */
  showInFolder: (id: string): Promise<LaunchProblem | null> =>
    ipcRenderer.invoke('library:show', id),
  emulators: (...none: []): Promise<EmulatorInfo[]> =>
    ipcRenderer.invoke('emulators:list', ...none),
  /** Asks main to open a file picker for the emulator's .exe. */
  chooseEmulator: (kind: EmulatorKind): Promise<EmulatorInfo[]> =>
    ipcRenderer.invoke('emulators:choose', kind),
  /** Asks main to pick game files and add them, played by this emulator. */
  addGameFiles: (kind: EmulatorKind, system?: SystemId): Promise<AddResult> =>
    ipcRenderer.invoke('emulators:add-files', kind, system),
  /** The remembered games folders, a disconnected emulator's too. */
  folders: (...none: []): Promise<FolderInfo[]> =>
    ipcRenderer.invoke('folders:list', ...none),
  /**
   * Asks main to pick folders, remember them and add the emulator's games in
   * them. `system` is the console page it's asked from, if any.
   */
  addGamesFolder: (
    kind: EmulatorKind,
    system?: SystemId,
  ): Promise<AddResult & { folders: FolderInfo[] }> =>
    ipcRenderer.invoke('folders:add', kind, system),
  /** Forgets a folder; with `games`, its games leave the library too. */
  removeFolder: (
    folder: string,
    kind: EmulatorKind,
    games: boolean,
  ): Promise<{ library: Entry[]; folders: FolderInfo[] }> =>
    ipcRenderer.invoke('folders:remove', folder, kind, games),
  /**
   * Asks main to find where a folder moved to and take its games along.
   * `problem` says why nothing changed, if there's a reason to say.
   */
  locateFolder: (
    folder: string,
    kind: EmulatorKind,
  ): Promise<{
    problem: string | null;
    library: Entry[];
    folders: FolderInfo[];
  }> => ipcRenderer.invoke('folders:locate', folder, kind),
  /** Looks through the remembered folders for new games; `looked` counts them. */
  rescanFolders: (...none: []): Promise<AddResult & { looked: number }> =>
    ipcRenderer.invoke('folders:rescan', ...none),
  /** Lets a folder's removed games back into the library. */
  restoreFolder: (
    folder: string,
    kind: EmulatorKind,
  ): Promise<AddResult & { folders: FolderInfo[] }> =>
    ipcRenderer.invoke('folders:restore', folder, kind),
  clearEmulator: (kind: EmulatorKind): Promise<EmulatorInfo[]> =>
    ipcRenderer.invoke('emulators:clear', kind),
  updates: (...none: []): Promise<{ version: string; state: UpdateState }> =>
    ipcRenderer.invoke('updates:get', ...none),
  /** Calls back each time updating moves on. Returns an unsubscribe. */
  onUpdateState: (listener: (state: UpdateState) => void) => {
    const relay = (_event: IpcRendererEvent, state: UpdateState) =>
      listener(state);
    ipcRenderer.on('updates:state', relay);
    return () => {
      ipcRenderer.off('updates:state', relay);
    };
  },
  checkForUpdates: (...none: []): Promise<void> =>
    ipcRenderer.invoke('updates:check', ...none),
  /** Quits and starts the downloaded version. */
  restartToUpdate: (...none: []): Promise<void> =>
    ipcRenderer.invoke('updates:restart', ...none),
  /** Opens Addedami's GitHub page in the default browser. */
  openProjectPage: (...none: []): Promise<void> =>
    ipcRenderer.invoke('app:open-project-page', ...none),
};

contextBridge.exposeInMainWorld('addedami', api);

export type Api = typeof api;
