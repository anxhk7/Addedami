import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import type { AddResult, Entry } from './library.ts';
import logo from './assets/branding/Addedami-Pearl.png';
import './index.css';

const api = window.addedami;

function App() {
  const [library, setLibrary] = useState<Entry[]>([]);
  const [errors, setErrors] = useState<string[]>([]);

  useEffect(() => {
    api.list().then(setLibrary);
  }, []);

  async function add(pick: () => Promise<AddResult>) {
    const result = await pick();
    setLibrary(result.library);
    setErrors(result.errors);
  }

  async function launch(entry: Entry) {
    const error = await api.launch(entry.id);
    setErrors(error ? [error] : []);
  }

  async function remove(entry: Entry) {
    setLibrary(await api.remove(entry.id));
  }

  return (
    <>
      <header>
        <img className="logo" src={logo} alt="Addedami" />
        <div className="actions">
          <button className="primary" onClick={() => add(api.addPrograms)}>
            Add Program
          </button>
          <button onClick={() => add(api.importShortcuts)}>
            Import Shortcuts
          </button>
        </div>
      </header>

      {errors.length > 0 && (
        <div className="errors" role="alert">
          {errors.map((error, i) => (
            <p key={i}>{error}</p>
          ))}
        </div>
      )}

      {library.length === 0 ? (
        <p className="empty">
          Nothing here yet. Add a program, or import shortcuts from your
          desktop.
        </p>
      ) : (
        <ul className="grid">
          {library.map((entry) => (
            <li key={entry.id} className="tile">
              <button
                className="launch"
                title={entry.target}
                onClick={() => launch(entry)}
              >
                {entry.icon ? (
                  <img src={entry.icon} alt="" />
                ) : (
                  <span className="no-icon" aria-hidden="true">
                    {entry.name.charAt(0)}
                  </span>
                )}
                <span className="name">{entry.name}</span>
              </button>
              <button
                className="remove"
                aria-label={`Remove ${entry.name}`}
                title="Remove from library"
                onClick={() => remove(entry)}
              >
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
