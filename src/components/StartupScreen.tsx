import React, { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  getDefaultDatasetDialogPath,
  getAppConfig,
  getLatestSaveSlot,
  getRememberedDatasetPaths,
  forgetDatasetPath,
  isDatasetPath,
  listSaveSlots,
  deleteSaveSlot,
  exportSaveGame,
  importSaveGame,
  selectSaveFile,
  chooseSaveExportPath,
  loadGameFrom,
  loadSaveGameAtOwnRisk,
  migrateSaveGameFrom,
  type SaveSlot,
  rememberDatasetPath,
  selectDatasetFolder,
  startNewGame,
  updatePlayerProfile,
} from '../services/tauriApi';
import type { GameState } from '../types/game';
import { SaveSlotsModal } from './SaveSlotsModal';
import { MinigamesScreen } from './MinigamesScreen';

interface StartupScreenProps {
  onStarted: (state: GameState, showIntro: boolean) => Promise<void>;
  onEditor: (datasetPath: string) => void;
}

type Mode = 'menu' | 'new' | 'minigames' | 'editor';

export const StartupScreen: React.FC<StartupScreenProps> = ({ onStarted, onEditor }) => {
  const [mode, setMode] = useState<Mode>('menu');
  const [datasets, setDatasets] = useState<string[]>([]);
  const [selectedDataset, setSelectedDataset] = useState('');
  const [playerName, setPlayerName] = useState('');
  const [playerPortrait, setPlayerPortrait] = useState<string | null>(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);
  const [loadSlots, setLoadSlots] = useState<SaveSlot[]>([]);
  const [loadModalOpen, setLoadModalOpen] = useState(false);
  const [hasSavedGame, setHasSavedGame] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      if (settingsOpen) {
        event.preventDefault();
        setSettingsOpen(false);
        return;
      }
      if (mode === 'new' || mode === 'minigames' || mode === 'editor') {
        event.preventDefault();
        setMode('menu');
        setError('');
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [mode, settingsOpen]);

  useEffect(() => {
    let cancelled = false;
    const dataset = datasets[0];
    if (!dataset) {
      setHasSavedGame(false);
      return;
    }
    getLatestSaveSlot(dataset)
      .then((slot) => {
        if (!cancelled) setHasSavedGame(Boolean(slot));
      })
      .catch(() => {
        if (!cancelled) setHasSavedGame(false);
      });
    return () => { cancelled = true; };
  }, [datasets]);

  useEffect(() => {
    let cancelled = false;
    const loadDatasets = async () => {
      const config = await getAppConfig();
      const remembered = getRememberedDatasetPaths();
      const fallback = await getDefaultDatasetDialogPath();
      const candidates = Array.from(new Set(
        [config.dataset_path, ...remembered, fallback]
          .filter((path): path is string => typeof path === 'string' && path.trim().length > 0)
          .map((path) => path.trim()),
      ));
      const validity = await Promise.all(candidates.map(async (path) => ({
        path,
        valid: await isDatasetPath(path),
      })));
      const paths = validity.filter((entry) => entry.valid).map((entry) => entry.path);
      remembered
        .filter((path) => !paths.includes(path))
        .forEach(forgetDatasetPath);
      if (!cancelled) {
        setDatasets(paths);
        setSelectedDataset(paths[0] || '');
      }
    };
    void loadDatasets().catch((caught) => {
      if (!cancelled) setError(String(caught));
    });
    return () => { cancelled = true; };
  }, []);

  const addDataset = async () => {
    setLoading(true);
    setError('');
    try {
      const selected = await selectDatasetFolder(selectedDataset || await getDefaultDatasetDialogPath());
      if (selected) {
        rememberDatasetPath(selected);
        setDatasets((current) => [selected, ...current.filter((path) => path !== selected)]);
        setSelectedDataset(selected);
      }
    } catch (caught) {
      setError(String(caught));
    } finally {
      setLoading(false);
    }
  };

  const continueGame = async () => {
    const dataset = datasets[0];
    if (!dataset) {
      setError('No dataset has been configured yet.');
      return;
    }
    setLoading(true);
    setError('');
    try {
      const latest = await getLatestSaveSlot(dataset);
      if (!latest) {
        setError('No saved game was found for the latest dataset.');
        return;
      }
      const state = await loadGameFrom(dataset, latest.name);
      rememberDatasetPath(dataset);
      await onStarted(state, false);
    } catch (caught) {
      setError(String(caught));
    } finally {
      setLoading(false);
    }
  };

  const openLoadGame = async () => {
    const dataset = datasets[0];
    if (!dataset) {
      setError('No dataset has been configured yet.');
      return;
    }
    setLoading(true);
    setError('');
    try {
      const slots = await listSaveSlots(dataset);
      if (!slots.length) {
        setError('No saved game was found for the latest dataset.');
        return;
      }
      setLoadSlots(slots);
      setLoadModalOpen(true);
    } catch (caught) {
      setError(String(caught));
    } finally {
      setLoading(false);
    }
  };

  const createGame = async () => {
    const name = playerName.trim();
    if (!selectedDataset) {
      setError('Choose a dataset before starting a new game.');
      return;
    }
    if (!name) {
      setError('Enter a player name before starting the game.');
      return;
    }
    setLoading(true);
    setError('');
    try {
      let state = await startNewGame(selectedDataset, name);
      if (playerPortrait) {
        state = await updatePlayerProfile(name, playerPortrait);
      }
      rememberDatasetPath(selectedDataset);
      await onStarted(state, true);
    } catch (caught) {
      setError(String(caught));
    } finally {
      setLoading(false);
    }
  };

  const chooseNewDataset = (path: string) => {
    setSelectedDataset(path);
    rememberDatasetPath(path);
    setDatasets((current) => [path, ...current.filter((entry) => entry !== path)]);
  };

  if (mode === 'minigames') {
    return <MinigamesScreen onBack={() => { setMode('menu'); setError(''); }} />;
  }

  return (
    <div style={styles.startup}>
      <div style={styles.card}>
        <h1 style={{ textAlign: 'center' }}>{mode === 'new' ? 'New Game' : 'Broke+Fast'}</h1>
        {mode === 'menu' ? (
          <div style={styles.choices}>
            {hasSavedGame && (
              <button className="startup-choice" style={styles.choice} onClick={() => void continueGame()} disabled={loading}>
                Continue
              </button>
            )}
            <button className="startup-choice" style={styles.choice} onClick={() => { setMode('new'); setError(''); }} disabled={loading}>
              New Game
            </button>
            <button className="startup-choice" style={styles.choice} onClick={() => void openLoadGame()} disabled={loading}>
              Load Game
            </button>
            <button className="startup-choice" style={styles.choice} onClick={() => { setSettingsOpen(true); setError(''); }} disabled={loading}>
              Settings
            </button>
            <button className="startup-choice" style={styles.choice} onClick={() => { setMode('minigames'); setError(''); }} disabled={loading}>
              Minigames
            </button>
            <button className="startup-choice startup-choice-exit danger-ghost" style={styles.choice} onClick={() => void getCurrentWindow().close()} disabled={loading}>
              Quit
            </button>
          </div>
        ) : mode === 'new' ? (
          <div style={styles.newGame}>
            <label style={styles.nameField}>
              <span style={styles.nameLabel}>Player Name</span>
              <input
                className="new-game-name"
                style={styles.nameInput}
                autoFocus
                value={playerName}
                onChange={(event) => setPlayerName(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault();
                    if (!loading) void createGame();
                  }
                }}
                placeholder="Your name"
                disabled={loading}
              />
            </label>
            <label style={styles.nameField}>
              <span style={styles.nameLabel}>Profile Picture</span>
              <input
                type="file"
                accept="image/*"
                onChange={(event) => {
                  const file = event.target.files?.[0];
                  if (!file) return;
                  if (file.size > 2 * 1024 * 1024) {
                    setError('Choose an image no larger than 2 MB.');
                    return;
                  }
                  const reader = new FileReader();
                  reader.onload = () => {
                    setError('');
                    setPlayerPortrait(String(reader.result));
                  };
                  reader.onerror = () => setError('The selected image could not be read.');
                  reader.readAsDataURL(file);
                }}
                disabled={loading}
              />
              <img
                src={playerPortrait || '/img/race_driver_grey.jpeg'}
                alt="Profile preview"
                style={styles.profilePreview}
              />
              {playerPortrait && (
                <button className="startup-choice" type="button" style={styles.secondaryButton} onClick={() => setPlayerPortrait(null)} disabled={loading}>
                  Use default picture
                </button>
              )}
            </label>
            <h2>Choose a dataset</h2>
            <div style={styles.datasetList}>
              {datasets.map((path) => (
                <div key={path} style={styles.datasetRow}>
                  <button
                    className={`startup-choice dataset-choice${path === selectedDataset ? ' dataset-choice-selected' : ''}`}
                    style={path === selectedDataset ? styles.datasetSelected : styles.dataset}
                    onClick={() => chooseNewDataset(path)}
                    disabled={loading}
                  >
                    {path}
                  </button>
                  <button
                    className="startup-choice danger-ghost"
                    type="button"
                    style={styles.removeDataset}
                    onClick={() => {
                      forgetDatasetPath(path);
                      setDatasets((current) => {
                        const next = current.filter((entry) => entry !== path);
                        if (selectedDataset === path) setSelectedDataset(next[0] || '');
                        return next;
                      });
                    }}
                    disabled={loading}
                    aria-label={`Remove ${path} from the dataset list`}
                  >
                    Remove
                  </button>
                </div>
              ))}
            </div>
            <button className="startup-choice" style={styles.secondaryButton} onClick={() => void addDataset()} disabled={loading}>
              Add dataset from file browser
            </button>
            <div style={styles.newGameActions}>
              <button className="startup-choice danger-ghost" style={styles.secondaryButton} onClick={() => setMode('menu')} disabled={loading}>
                Back
              </button>
              <button className="startup-choice" style={styles.primaryButton} onClick={() => void createGame()} disabled={loading}>
                Create Game
              </button>
            </div>
          </div>
        ) : (
          <div style={styles.newGame}>
            <h2>Edit a dataset</h2>
            <div style={styles.datasetList}>
              {datasets.map((path) => (
                <button
                  key={path}
                  className={`startup-choice dataset-choice${path === selectedDataset ? ' dataset-choice-selected' : ''}`}
                  style={path === selectedDataset ? styles.datasetSelected : styles.dataset}
                  onClick={() => chooseNewDataset(path)}
                  disabled={loading}
                >
                  {path}
                </button>
              ))}
            </div>
            <button className="startup-choice" style={styles.secondaryButton} onClick={() => void addDataset()} disabled={loading}>
              Add dataset from file browser
            </button>
            <div style={styles.newGameActions}>
              <button className="startup-choice danger-ghost" style={styles.secondaryButton} onClick={() => setMode('menu')} disabled={loading}>
                Back
              </button>
              <button
                style={styles.editorButton}
                onClick={() => selectedDataset && onEditor(selectedDataset)}
                disabled={loading || !selectedDataset}
              >
                Open Editor
              </button>
            </div>
          </div>
        )}
        {loading && <p>Loading...</p>}
        {error && <p role="alert" style={styles.error}>{error}</p>}
      </div>
      {settingsOpen && (
        <div style={styles.settingsOverlay} onClick={() => setSettingsOpen(false)}>
          <div
            style={styles.settingsModal}
            role="dialog"
            aria-modal="true"
            aria-label="Settings"
            onClick={(event) => event.stopPropagation()}
          >
            <h2 style={{ textAlign: 'center' }}>Settings</h2>
            <div style={styles.settingsActions}>
              <button
                className="danger-ghost"
                style={styles.secondaryButton}
                onClick={() => setSettingsOpen(false)}
              >
                Close
              </button>
              <button
                className="startup-choice"
                style={styles.primaryButton}
                onClick={() => {
                  setSettingsOpen(false);
                  setMode('editor');
                  setError('');
                }}
              >
                Open Dataset Editor
              </button>
            </div>
          </div>
        </div>
      )}
      {loadModalOpen && datasets[0] && (
        <SaveSlotsModal
          mode="load"
          slots={loadSlots}
          onSave={async () => {}}
          onLoad={async (slot) => {
            const state = await loadGameFrom(datasets[0], slot);
            rememberDatasetPath(datasets[0]);
            setLoadModalOpen(false);
            await onStarted(state, false);
          }}
          onMigrate={async (slot) => {
            const state = await migrateSaveGameFrom(datasets[0], slot);
            rememberDatasetPath(datasets[0]);
            setLoadModalOpen(false);
            await onStarted(state, false);
          }}
          onLoadAtOwnRisk={async (slot) => {
            const state = await loadSaveGameAtOwnRisk(datasets[0], slot);
            rememberDatasetPath(datasets[0]);
            setLoadModalOpen(false);
            await onStarted(state, false);
          }}
          onExport={async (slot) => {
            const destination = await chooseSaveExportPath(`${slot}.db`);
            if (destination) await exportSaveGame(datasets[0], slot, destination);
          }}
          onImport={async () => {
            const source = await selectSaveFile();
            if (!source) return;
            const defaultName = source.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') || 'imported-save';
            const importedName = window.prompt('Name for the imported save slot:', defaultName)?.trim();
            if (!importedName) return;
            if (loadSlots.some((save) => save.name === importedName) &&
                !window.confirm(`Save slot '${importedName}' already exists. Replace it?`)) return;
            await importSaveGame(datasets[0], source, importedName);
            setLoadSlots(await listSaveSlots(datasets[0]));
          }}
          onDelete={async (slot) => {
            await deleteSaveSlot(datasets[0], slot);
            setLoadSlots(await listSaveSlots(datasets[0]));
          }}
          onClose={() => setLoadModalOpen(false)}
        />
      )}
    </div>
  );
};

const styles: Record<string, React.CSSProperties> = {
  startup: { minHeight: '100vh', display: 'grid', placeItems: 'center', padding: '1.5rem', boxSizing: 'border-box', background: 'var(--app-background)', color: 'var(--primary-text)' },
  card: { width: 'min(560px, 94vw)', padding: '2rem', background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '14px', boxShadow: '0 18px 45px var(--modal-overlay)' },
  choices: { display: 'grid', gap: '1rem', margin: '2rem auto 0', width: 'min(320px, 100%)' },
  choice: { minHeight: 58, padding: '1rem', border: '1px solid var(--control-border)', borderRadius: '10px', background: 'var(--control-background)', color: 'var(--primary-text)', cursor: 'pointer', fontSize: '1.05rem', fontWeight: 700 },
  newGame: { display: 'grid', gap: '0.75rem', marginTop: '1.5rem' },
  datasetList: { display: 'grid', gap: '0.5rem', maxHeight: 220, overflowY: 'auto' },
  datasetRow: { display: 'flex', gap: '0.5rem', alignItems: 'center' },
  dataset: { padding: '0.75rem', textAlign: 'left', cursor: 'pointer' },
  datasetSelected: { padding: '0.75rem', textAlign: 'left', cursor: 'pointer', border: '2px solid var(--primary-accent)' },
  removeDataset: { padding: '0.35rem 0.5rem', cursor: 'pointer', color: 'var(--danger-text)' },
  nameField: { display: 'grid', gap: '0.4rem' },
  nameLabel: { fontWeight: 700, fontSize: '1.1rem' },
  nameInput: { height: '3.5rem', padding: '0.5rem 0.65rem', boxSizing: 'border-box' },
  newGameActions: { display: 'flex', justifyContent: 'flex-end', gap: '0.75rem', marginTop: '0.75rem' },
  secondaryButton: { padding: '0.6rem 0.9rem', cursor: 'pointer' },
  primaryButton: { padding: '0.6rem 0.9rem', cursor: 'pointer', fontWeight: 'bold' },
  editorButton: { padding: '0.6rem 0.9rem', cursor: 'pointer', fontWeight: 'bold', color: 'var(--white-text)', background: 'var(--danger-action)', border: 0, borderRadius: 5 },
  profilePreview: { width: 140, height: 140, objectFit: 'cover', borderRadius: '10px', border: '1px solid var(--surface-border)' },
  settingsOverlay: { position: 'fixed', inset: 0, zIndex: 2200, display: 'grid', placeItems: 'center', padding: '1rem', background: 'var(--modal-overlay)' },
  settingsModal: { width: 'min(420px, 94vw)', padding: '1.5rem', background: 'var(--surface-background)', border: '1px solid var(--control-border)', borderRadius: '10px', color: 'var(--primary-text)' },
  settingsActions: { display: 'flex', justifyContent: 'flex-end', gap: '0.75rem', marginTop: '1rem' },
  error: { background: 'var(--error-background)', border: '1px solid var(--error-border)', borderRadius: '8px', padding: '0.75rem', color: 'var(--error-light-text)' },
};
