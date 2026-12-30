import React, { useState, useEffect } from 'react';
import {
  exportTrajectory,
  saveAppConfig,
  selectDatasetFolder,
  startTrajectoryRecording,
  stopTrajectoryRecording,
} from '../services/tauriApi';

interface ConfigModalProps {
  isOpen: boolean;
  currentPath: string;
  gameDirectory: string;
  resultsDirectory: string;
  onClose: () => void;
  popupCategories?: string[];
  onPopupCategoriesChange?: (categories: string[]) => Promise<void>;
  showHints: boolean;
  onShowHintsChange: (showHints: boolean) => void;
  debugMode: boolean;
  onDebugModeChange: (debugMode: boolean) => void;
  fullscreen: boolean;
  onFullscreenChange: (fullscreen: boolean) => Promise<void>;
  windowWidth: number;
  windowHeight: number;
  onWindowSizeChange: (width: number, height: number) => Promise<void>;
  onGameDirectoryChange: (directory: string) => void;
  onResultsDirectoryChange: (directory: string) => void;
}

export const ConfigModal: React.FC<ConfigModalProps> = ({
  isOpen,
  currentPath,
  gameDirectory,
  resultsDirectory,
  onClose,
  popupCategories = [],
  onPopupCategoriesChange,
  showHints,
  onShowHintsChange,
  debugMode,
  onDebugModeChange,
  fullscreen,
  onFullscreenChange,
  windowWidth,
  windowHeight,
  onWindowSizeChange,
  onGameDirectoryChange,
  onResultsDirectoryChange,
}) => {
  const [draftGameDirectory, setDraftGameDirectory] = useState(gameDirectory);
  const [draftResultsDirectory, setDraftResultsDirectory] = useState(resultsDirectory);
  const [draftPopupCategories, setDraftPopupCategories] = useState(popupCategories);
  const [draftShowHints, setDraftShowHints] = useState(showHints);
  const [draftDebugMode, setDraftDebugMode] = useState(debugMode);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [draftFullscreen, setDraftFullscreen] = useState(fullscreen);
  const [draftWindowWidth, setDraftWindowWidth] = useState(windowWidth);
  const [draftWindowHeight, setDraftWindowHeight] = useState(windowHeight);
  const [trajectoryPath, setTrajectoryPath] = useState('trajectory.json');
  const [recordingTrajectory, setRecordingTrajectory] = useState(false);

  useEffect(() => {
    if (isOpen) {
      setDraftGameDirectory(gameDirectory);
      setDraftResultsDirectory(resultsDirectory);
      setDraftPopupCategories(popupCategories);
      setDraftShowHints(showHints);
      setDraftDebugMode(debugMode);
      setDraftFullscreen(fullscreen);
      setDraftWindowWidth(windowWidth);
      setDraftWindowHeight(windowHeight);
      setError('');
    }
  }, [isOpen, currentPath, gameDirectory, resultsDirectory, popupCategories, showHints, debugMode, fullscreen, windowWidth, windowHeight]);

  if (!isOpen) return null;

  const handleBrowseResultsFolder = async () => {
    try {
      const selectedFolder = await selectDatasetFolder(draftResultsDirectory || draftGameDirectory);
      if (selectedFolder) {
        setDraftResultsDirectory(selectedFolder);
      }
    } catch (caught) {
      setError(`Unable to choose the GTR2 results folder: ${String(caught)}`);
    }
  };

  const handleSaveSettings = async () => {
    setLoading(true);
    setError('');
    try {
      await onPopupCategoriesChange?.(draftPopupCategories);
      await saveAppConfig({
        dataset_path: currentPath || './gtr2career',
        game_directory: draftGameDirectory.trim(),
        results_directory: draftResultsDirectory.trim(),
        fullscreen: draftFullscreen,
        window_width: draftWindowWidth,
        window_height: draftWindowHeight,
        popup_categories: draftPopupCategories,
        show_hints: draftShowHints,
        debug_mode: draftDebugMode,
      });
      await onFullscreenChange(draftFullscreen);
      await onWindowSizeChange(draftWindowWidth, draftWindowHeight);
      onGameDirectoryChange(draftGameDirectory.trim());
      onResultsDirectoryChange(draftResultsDirectory.trim());
      onShowHintsChange(draftShowHints);
      onDebugModeChange(draftDebugMode);
      onClose();
    } catch (caught) {
      setError(String(caught));
    } finally {
      setLoading(false);
    }
  };

  const handleStartTrajectory = async () => {
    setError('');
    try {
      await startTrajectoryRecording();
      setRecordingTrajectory(true);
    } catch (caught) {
      setError(`Unable to start RL recording: ${String(caught)}`);
    }
  };

  const handleStopTrajectory = async () => {
    setError('');
    try {
      await exportTrajectory(trajectoryPath.trim() || 'trajectory.json');
      await stopTrajectoryRecording();
      setRecordingTrajectory(false);
    } catch (caught) {
      setError(`Unable to export RL recording: ${String(caught)}`);
    }
  };

  return (
    <div style={styles.overlay}>
      <div style={styles.modal}>
        <div style={styles.header}>
          <h3 style={{ margin: 0 }}>⚙️ Configuration Settings</h3>
          <button style={styles.closeBtn} onClick={onClose}>
            ✕
          </button>
        </div>
        <div style={styles.body}>
          <label style={styles.label}>
            <strong>GTR2 Installation Folder:</strong>
          </label>
          <div style={styles.inputGroup}>
            <input
              type="text"
              value={draftGameDirectory}
              onChange={(event) => setDraftGameDirectory(event.target.value)}
              style={styles.input}
              placeholder="C:\Program Files (x86)\Steam\steamapps\common\GTR 2 - FIA GT Racing Game"
            />
            <button
              type="button"
              style={styles.browseBtn}
              onClick={async () => {
                const selectedFolder = await selectDatasetFolder(draftGameDirectory);
                if (selectedFolder) setDraftGameDirectory(selectedFolder);
              }}
              disabled={loading}
            >
              📂 Browse
            </button>
          </div>
          <p style={styles.hint}>
            Results are read from this folder's <code>UserData\Log\Results</code> directory.
          </p>
          <label style={styles.label}>
            <strong>GTR2 Results Folder:</strong>
          </label>
          <div style={styles.inputGroup}>
            <input
              type="text"
              value={draftResultsDirectory}
              onChange={(event) => setDraftResultsDirectory(event.target.value)}
              style={styles.input}
              placeholder="C:\Program Files (x86)\Steam\steamapps\common\GTR 2 - FIA GT Racing Game\UserData\Log\Results"
            />
            <button
              type="button"
              style={styles.browseBtn}
              onClick={handleBrowseResultsFolder}
              disabled={loading}
            >
              📂 Browse
            </button>
          </div>
          <p style={styles.hint}>
            The newest <code>.txt</code> file in this folder is used by GTR2 autodetection.
          </p>
          <strong>Popup and pause categories</strong>
          {['Income', 'Costs applied', 'Event incoming', 'My Alarms'].map((category) => (
            <label key={category} style={styles.checkbox}>
              <input
                type="checkbox"
                checked={draftPopupCategories.includes(category)}
                onChange={(event) => {
                  const next = event.target.checked
                    ? [...draftPopupCategories, category]
                    : draftPopupCategories.filter((entry) => entry !== category);
                  setDraftPopupCategories(next);
                }}
              />
              {category}
            </label>
          ))}
          <label style={styles.checkbox}>
            <input
              type="checkbox"
              checked={draftShowHints}
              onChange={(event) => setDraftShowHints(event.target.checked)}
            />
            Show tutorial hints
          </label>
          <label style={styles.checkbox}>
            <input
              type="checkbox"
              checked={draftDebugMode}
              onChange={(event) => setDraftDebugMode(event.target.checked)}
            />
            Debug mode (show extra diagnostic detail in plugin views)
          </label>
          <label style={styles.checkbox}>
            <input
              type="checkbox"
              checked={draftFullscreen}
              onChange={(event) => setDraftFullscreen(event.target.checked)}
            />
            Fullscreen
          </label>
          <div style={styles.windowSize}>
            <label>
              Window width
              <input
                type="number"
                min={800}
                value={draftWindowWidth}
                onChange={(event) => setDraftWindowWidth(Math.max(800, Number(event.target.value) || 800))}
                style={styles.sizeInput}
              />
            </label>
            <label>
              Window height
              <input
                type="number"
                min={600}
                value={draftWindowHeight}
                onChange={(event) => setDraftWindowHeight(Math.max(600, Number(event.target.value) || 600))}
                style={styles.sizeInput}
              />
            </label>
          </div>
          <strong>Reinforcement-learning recording</strong>
          <p style={styles.hint}>
            Record compatible in-game actions for replay with <code>replay_trajectory</code>.
          </p>
          <div style={styles.inputGroup}>
            <input
              type="text"
              value={trajectoryPath}
              onChange={(event) => setTrajectoryPath(event.target.value)}
              style={styles.input}
              disabled={recordingTrajectory}
              placeholder="trajectory.json"
            />
            <button
              type="button"
              style={styles.browseBtn}
              onClick={() => void (recordingTrajectory ? handleStopTrajectory() : handleStartTrajectory())}
              disabled={loading}
            >
              {recordingTrajectory ? 'Stop and Export' : 'Start Recording'}
            </button>
          </div>
          {recordingTrajectory && <p style={styles.hint}>Recording actions until stopped.</p>}
          {error && <p role="alert" style={styles.error}>{error}</p>}
        </div>
        <div style={styles.footer}>
          <button className="danger-ghost" style={styles.cancelBtn} onClick={onClose} disabled={loading}>
            Cancel
          </button>
          <button style={styles.cancelBtn} onClick={() => void handleSaveSettings()} disabled={loading}>
            Save Changes
          </button>
        </div>
      </div>
    </div>
  );
};

export default ConfigModal;

const styles: Record<string, React.CSSProperties> = {
  overlay: {
    position: 'fixed',
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    backgroundColor: 'var(--modal-overlay-dark)',
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'center',
    zIndex: 10000,
  },
  modal: {
    backgroundColor: 'var(--surface-background)',
    color: 'var(--primary-text)',
    borderRadius: '8px',
    border: '1px solid var(--surface-border)',
    width: '90%',
    maxWidth: '520px',
    padding: '1.5rem',
    boxShadow: '0 20px 25px -5px var(--modal-overlay-dark)',
  },
  header: {
    display: 'flex',
    justifyContent: 'space-between',
    alignItems: 'center',
    borderBottom: '1px solid var(--surface-border)',
    paddingBottom: '0.75rem',
    marginBottom: '1rem',
  },
  closeBtn: {
    background: 'none',
    border: 'none',
    color: 'var(--muted-text)',
    fontSize: '1.2rem',
    cursor: 'pointer',
  },
  body: {
    display: 'flex',
    flexDirection: 'column',
    gap: '0.5rem',
  },
  label: {
    color: 'var(--primary-text)',
    fontSize: '0.95rem',
  },
  inputGroup: {
    display: 'flex',
    gap: '0.5rem',
  },
  input: {
    flex: 1,
    backgroundColor: 'var(--app-background)',
    border: '1px solid var(--surface-border)',
    borderRadius: '4px',
    color: 'var(--primary-text)',
    padding: '0.6rem 0.8rem',
    fontSize: '0.95rem',
    outline: 'none',
  },
  browseBtn: {
    backgroundColor: 'var(--control-background)',
    color: 'var(--white-text)',
    border: '1px solid var(--control-border)',
    borderRadius: '4px',
    padding: '0.6rem 0.9rem',
    cursor: 'pointer',
    fontWeight: 'bold',
    fontSize: '0.85rem',
    whiteSpace: 'nowrap',
  },
  hint: {
    fontSize: '0.8rem',
    color: 'var(--muted-text)',
    marginTop: '0.25rem',
    marginBottom: 0,
  },
  checkbox: { display: 'flex', gap: '0.5rem', alignItems: 'center', color: 'var(--secondary-text)' },
  windowSize: {
    display: 'grid',
    gridTemplateColumns: '1fr 1fr',
    gap: '0.75rem',
    marginTop: '0.75rem',
  },
  sizeInput: {
    display: 'block',
    width: '100%',
    boxSizing: 'border-box',
    marginTop: '0.35rem',
  },
  footer: {
    display: 'flex',
    justifyContent: 'flex-end',
    gap: '0.75rem',
    marginTop: '1.5rem',
    paddingTop: '0.75rem',
    borderTop: '1px solid var(--surface-border)',
  },
  cancelBtn: {
    backgroundColor: 'var(--control-background)',
    color: 'var(--white-text)',
    border: 'none',
    padding: '0.5rem 1rem',
    borderRadius: '4px',
    cursor: 'pointer',
    fontWeight: 'bold',
  },
  saveBtn: {
    backgroundColor: 'var(--primary-accent)',
    color: 'var(--white-text)',
    border: 'none',
    padding: '0.5rem 1rem',
    borderRadius: '4px',
    cursor: 'pointer',
    fontWeight: 'bold',
  },
  error: {
    margin: 0,
    padding: '0.6rem',
    borderRadius: '4px',
    backgroundColor: 'var(--error-background)',
    color: 'var(--error-light-text)',
  },
};
