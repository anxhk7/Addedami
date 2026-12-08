/** Serializes library and watched-folder edits, including changes to both files. */
export function catalogEdits<L, F>(
  current: () => { library: L; folders: F },
  publish: (next: { library: L; folders: F }) => void,
  saveLibrary: (library: L) => Promise<void>,
  saveFolders: (folders: F) => Promise<void>,
  begin: (before: { library: L; folders: F }) => Promise<void>,
  finish: () => Promise<void>,
) {
  type State = { library: L; folders: F };
  let queue: Promise<unknown> = Promise.resolve();
  let repair: (() => Promise<void>) | undefined;
  return (change: (before: State) => State) => {
    const run = queue.then(async () => {
      if (repair) {
        await repair();
        repair = undefined;
      }
      const before = current();
      const next = change(before);
      const libraryChanged = next.library !== before.library;
      const foldersChanged = next.folders !== before.folders;
      const both = libraryChanged && foldersChanged;
      if (both) await begin(before);
      let wroteLibrary = false;
      let wroteFolders = false;
      try {
        if (libraryChanged) {
          await saveLibrary(next.library);
          wroteLibrary = true;
        }
        if (foldersChanged) {
          await saveFolders(next.folders);
          wroteFolders = true;
        }
        if (both) await finish();
      } catch (error) {
        if (both) {
          repair = async () => {
            if (wroteLibrary) await saveLibrary(before.library);
            if (wroteFolders) await saveFolders(before.folders);
            await finish();
          };
          await repair();
          repair = undefined;
        }
        throw error;
      }
      publish(next);
      return next;
    });
    queue = run.catch(() => {});
    return run;
  };
}
