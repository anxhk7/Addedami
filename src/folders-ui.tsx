import { createContext, useContext, useState } from 'react';
import type { SystemId } from './emulators.ts';
import { folderCountText, removalCount, type FolderInfo } from './folders.ts';

/** What the folder lists need from the app. */
export type Folders = {
  /** Null until main has answered once. */
  list: FolderInfo[] | null;
  remove: (folder: FolderInfo, takeGames: boolean) => Promise<void>;
  /** Resolves to why the folder wasn't moved, or null. */
  locate: (folder: FolderInfo) => Promise<string | null>;
  /** Resolves to false if there was nothing to report. */
  rescan: () => Promise<boolean>;
  /** Brings a folder's removed games back. */
  restore: (folder: FolderInfo) => Promise<void>;
  /** Looks again at which folders can be reached. */
  refresh: () => void;
};

export const FoldersContext = createContext<Folders>({
  list: null,
  remove: async () => {},
  locate: async () => null,
  rescan: async () => false,
  restore: async () => {},
  refresh: () => {},
});

export const NO_FOLDERS =
  'No games folders yet. Choose one and Addedami adds every game in it, now and when new ones appear.';

const STATUS = { missing: 'Not found', unreadable: "Can't be read" };

export function FolderList(props: {
  folders: FolderInfo[];
  /** Counts are this console's, on a console page. */
  system?: SystemId;
  onRemove: (folder: FolderInfo, takeGames: boolean) => Promise<void>;
}) {
  return (
    <ul className="folders">
      {props.folders.map((folder) => (
        <FolderRow
          key={`${folder.emulator}/${folder.path}`}
          folder={folder}
          system={props.system}
          onRemove={props.onRemove}
        />
      ))}
    </ul>
  );
}

function FolderRow(props: {
  folder: FolderInfo;
  system?: SystemId;
  onRemove: (folder: FolderInfo, takeGames: boolean) => Promise<void>;
}) {
  const { folder } = props;
  const { restore, locate } = useContext(FoldersContext);
  const [confirming, setConfirming] = useState(false);
  const removed = folder.removed?.length ?? 0;
  const [problem, setProblem] = useState<string | null>(null);
  // The last part of the path stays; what's before it gives way.
  const cut = folder.path.replace(/\\$/, '').lastIndexOf('\\');
  const games = removalCount(folder, Boolean(props.system));

  // Focus goes to the row that took this one's place, else back to where
  // folders are added.
  async function remove(row: Element, takeGames: boolean) {
    const card = row.closest('dialog, .emulator')!;
    const setting = card.closest('dialog, .setting')!;
    const at = [...card.querySelectorAll('.folder-row')].indexOf(row);
    await props.onRemove(folder, takeGames);
    requestAnimationFrame(() => {
      const next =
        card.querySelectorAll('.folder-row')[at]?.querySelector('button') ??
        card.querySelector('[data-folder-fallback]') ??
        setting.querySelector('[data-folder-fallback]');
      (next as HTMLElement | null)?.focus();
    });
  }

  return (
    <li
      className={folder.status === 'ok' ? 'folder-row' : 'folder-row missing'}
      data-nav-row={confirming ? undefined : ''}
    >
      {confirming ? (
        <div
          className="folder-confirm"
          role="group"
          aria-label={`Stop using ${folder.path}?`}
          onKeyDown={(event) => {
            // Esc takes the question back, not the dialog it's in.
            if (event.key !== 'Escape') return;
            event.preventDefault();
            event.stopPropagation();
            setConfirming(false);
          }}
        >
          <strong>Stop using {folder.path}?</strong>
          <p className="hint">Nothing is deleted from your PC.</p>
          <div className="folder-choices">
            <button
              className="button glossy-text"
              onClick={(event) =>
                remove(event.currentTarget.closest('.folder-row')!, false)
              }
            >
              {folder.games === 0 ? 'Stop using it' : `Keep its ${games}`}
            </button>
            {folder.games > 0 && (
              <button
                className="button plain"
                onClick={(event) =>
                  remove(event.currentTarget.closest('.folder-row')!, true)
                }
              >
                Also take its {games} out of Addedami
              </button>
            )}
            {/* Focused, so a second press of Remove doesn't answer. */}
            <button
              className="button plain"
              autoFocus
              onClick={() => setConfirming(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : (
        <>
          <div className="folder-text">
            <span className="folder-path" title={folder.path}>
              <span>{folder.path.slice(0, cut)}</span>
              <span>{folder.path.slice(cut)}</span>
            </span>
            <span className="hint">
              {[
                folder.status === 'ok' ? null : STATUS[folder.status],
                folderCountText(folder, props.system),
                removed > 0 && `${removed} removed`,
              ]
                .filter(Boolean)
                .join(' · ')}
            </span>
            {problem && (
              <span className="hint" role="status">
                {problem}
              </span>
            )}
          </div>
          {removed > 0 && (
            <button
              className="button plain"
              aria-label={`Bring back the ${removed} removed from ${folder.path}`}
              onClick={() => restore(folder)}
            >
              Bring back
            </button>
          )}
          {folder.status === 'missing' && (
            <button
              className="button plain"
              aria-label={`Locate folder ${folder.path}`}
              onClick={async () => setProblem(await locate(folder))}
            >
              Locate
            </button>
          )}
          <button
            className="button plain folder-remove"
            aria-label={`Remove folder ${folder.path}`}
            onClick={() => setConfirming(true)}
          >
            Remove
          </button>
        </>
      )}
    </li>
  );
}
