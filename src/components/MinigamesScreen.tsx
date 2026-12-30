import React, { useEffect, useRef, useState } from 'react';
import { cornerTimingScenario, runCornerTimingPage } from '../services/tauriApi';
import { MiniQuiz, type MiniQuizLevel } from './MiniQuiz';

interface MinigamesScreenProps {
  onBack: () => void;
}

interface CornerLevel {
  key: string;
  label: string;
  mode: string;
}

interface CornerPoolEntry {
  straight_in: number;
  corner_radius: number;
  corner_deg: number;
  corner_dir: number;
}

const QUIZ_LEVELS: MiniQuizLevel[] = [
  { key: 'rookie', label: 'Rookie', difficulty: 1, count: 10, seconds: 20 },
  { key: 'club', label: 'Club', difficulty: 2, count: 10, seconds: 15 },
  { key: 'pro', label: 'Pro', difficulty: 3, count: 10, seconds: 12 },
];

const CORNER_LEVELS: CornerLevel[] = [
  { key: 'level0', label: 'Level 0 · beginner', mode: '0' },
  { key: 'level1', label: 'Level 1 · rookie', mode: '1' },
  { key: 'level2', label: 'Level 2 · amateur', mode: '2' },
  { key: 'level3', label: 'Level 3 · pro', mode: '3' },
  { key: 'level4', label: 'Level 4 · ace', mode: '4' },
  { key: 'level5', label: 'Level 5 · legend', mode: '5' },
  { key: 'endurance', label: 'Endurance', mode: 'endurance' },
  { key: 'free', label: 'Free practice', mode: 'free' },
];

const quizBestKey = (key: string) => `minigameQuizBest:${key}`;

const readQuizBest = (level: MiniQuizLevel): number | null => {
  try {
    const saved = Number(localStorage.getItem(quizBestKey(level.key)));
    return Number.isFinite(saved) && saved > 0 ? Math.floor(saved) : null;
  } catch { return null; }
};

export const MinigamesScreen: React.FC<MinigamesScreenProps> = ({ onBack }) => {
  const [game, setGame] = useState<'quiz' | 'corner' | null>(null);
  const [quizLevel, setQuizLevel] = useState<MiniQuizLevel | null>(null);
  const [cornerHtml, setCornerHtml] = useState<string | null>(null);
  const [cornerLevel, setCornerLevel] = useState<CornerLevel | null>(null);
  const [cornerLoading, setCornerLoading] = useState(false);
  const [cornerError, setCornerError] = useState('');
  const [bestTimesOpen, setBestTimesOpen] = useState(false);
  const [bestTimesRows, setBestTimesRows] = useState<
    { label: string; best: number | null }[]
  >([]);
  const [bestTimesError, setBestTimesError] = useState('');
  const cornerFrameRef = useRef<HTMLIFrameElement | null>(null);

  const startCorner = async (level: CornerLevel) => {
    setCornerLoading(true);
    setCornerError('');
    try {
      const html = await runCornerTimingPage(level.mode);
      setCornerLevel(level);
      setCornerHtml(html);
    } catch (caught) {
      setCornerError(String(caught));
    } finally {
      setCornerLoading(false);
    }
  };

  useEffect(() => {
    if (!cornerHtml) return;
    const frame = cornerFrameRef.current;
    if (!frame) return;
    frame.focus();
    try { frame.contentWindow?.focus(); } catch { /* ignore */ }
    const refocus = () => {
      frame.focus();
      try { frame.contentWindow?.focus(); } catch { /* ignore */ }
    };
    window.addEventListener('pointerdown', refocus);
    window.addEventListener('focus', refocus);
    return () => {
      window.removeEventListener('pointerdown', refocus);
      window.removeEventListener('focus', refocus);
    };
  }, [cornerHtml]);

  const closeCorner = () => {
    setCornerLevel(null);
    setCornerHtml(null);
  };

  const cornerBestKey = (entry: CornerPoolEntry) =>
    `cornerTimingBest:c:${entry.corner_dir}:${entry.straight_in}:`
    + `${entry.corner_radius}:${entry.corner_deg}`;

  const cornerLabel = (entry: CornerPoolEntry) =>
    (entry.corner_dir === -1 ? 'Left' : 'Right')
    + ` · R${entry.corner_radius} · ${entry.corner_deg}° · ${entry.straight_in} m`;

  const openBestTimes = async () => {
    setBestTimesError('');
    try {
      // the plugin scenario carries the corner pool the best-times screen
      // lists; bests themselves live in local storage per corner
      const raw = await cornerTimingScenario();
      const parsed = JSON.parse(raw) as { game?: { corner_pool?: CornerPoolEntry[] } };
      const pool = parsed.game?.corner_pool || [];
      setBestTimesRows(pool.map((entry) => {
        let best: number | null = null;
        try {
          const saved = Number(localStorage.getItem(cornerBestKey(entry)));
          best = Number.isFinite(saved) && saved > 0 ? saved : null;
        } catch { best = null; }
        return { label: cornerLabel(entry), best };
      }));
      setBestTimesOpen(true);
    } catch (caught) {
      setBestTimesError(String(caught));
    }
  };

  const backToGames = () => {
    setGame(null);
    setQuizLevel(null);
  };

  const title = "Mini-games";
  const sub =
    game === null
      ? "Choose a game, then a level to try. Best scores are kept for each level."
      : game === 'quiz'
        ? "Quiz — answer quickly for a time bonus."
        : "Corner timing — brake, turn, power. Fastest finish wins.";

  return (
    <div style={styles.startup}>
      <div style={styles.card}>
        <h1 style={{ textAlign: 'center' }}>{title}</h1>
        <p style={styles.sub}>{sub}</p>

        {game === null && (
          <div style={styles.choices}>
            <button className="startup-choice" style={styles.choice} onClick={() => setGame('quiz')}>
              Quiz
            </button>
            <button className="startup-choice" style={styles.choice} onClick={() => setGame('corner')}>
              Corner Timing
            </button>
            <button className="startup-choice" style={styles.back} onClick={onBack}>
              Back
            </button>
          </div>
        )}

        {game === 'quiz' && (
          <div>
            <div style={styles.choices}>
              {QUIZ_LEVELS.map((level) => {
                const best = readQuizBest(level);
                return (
                  <button
                    key={level.key}
                    className="startup-choice"
                    style={styles.choice}
                    onClick={() => setQuizLevel(level)}
                  >
                    <strong>{level.label}</strong>&nbsp;&middot;&nbsp;
                    {best === null ? 'no best yet' : `best ${best}/${level.count}`}
                  </button>
                );
              })}
            </div>
            <button className="startup-choice" style={styles.back} onClick={backToGames}>
              Back
            </button>
            {quizLevel && (
              <MiniQuiz
                level={quizLevel}
                onComplete={(result) => {
                  try {
                    const previous = Number(localStorage.getItem(quizBestKey(quizLevel.key)));
                    if (result.correct > (Number.isFinite(previous) ? previous : 0)) {
                      localStorage.setItem(quizBestKey(quizLevel.key), String(result.correct));
                    }
                  } catch { /* ignore */ }
                }}
                onClose={() => setQuizLevel(null)}
              />
            )}
          </div>
        )}

        {game === 'corner' && (
          <div>
            <div style={styles.choices}>
              {CORNER_LEVELS.map((level) => (
                <button
                  key={level.key}
                  className="startup-choice"
                  style={styles.choice}
                  onClick={() => void startCorner(level)}
                  disabled={cornerLoading}
                >
                  <strong>{level.label}</strong>
                </button>
              ))}
            </div>
            {cornerError && <p role="alert" style={styles.error}>{cornerError}</p>}
            <div style={styles.choices}>
              <button
                className="startup-choice"
                style={styles.choice}
                onClick={() => void openBestTimes()}
              >
                <strong>Best times</strong>&nbsp;&middot;&nbsp;by corner
              </button>
            </div>
            <button className="startup-choice" style={styles.back} onClick={backToGames}>
              Back
            </button>

            {bestTimesOpen && (
              <div style={styles.overlay} onClick={() => setBestTimesOpen(false)}>
                <section style={styles.bestTimesCard} role="dialog" aria-modal="true">
                  <h2 style={{ textAlign: 'center', marginTop: 0 }}>Best times — by corner</h2>
                  <table style={styles.bestTable}>
                    <thead>
                      <tr><th style={styles.bestTh}>Corner</th><th style={styles.bestTh}>Best</th></tr>
                    </thead>
                    <tbody>
                      {bestTimesRows.map((row) => (
                        <tr key={row.label}>
                          <td style={styles.bestTd}>{row.label}</td>
                          <td style={styles.bestTd}>{row.best === null ? '—' : `${row.best.toFixed(2)} s`}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <div style={styles.actions}>
                    <button className="startup-choice" style={styles.back} onClick={() => setBestTimesOpen(false)}>
                      Close
                    </button>
                  </div>
                </section>
              </div>
            )}

            {cornerHtml && cornerLevel && (
              <div style={styles.overlay}>
                <section style={styles.gameFrame} role="dialog" aria-modal="true">
                  <div style={styles.pluginHeader}>
                    <span>Corner Timing · {cornerLevel.label}</span>
                    <button type="button" style={styles.quitButton} onClick={closeCorner}>
                      Close
                    </button>
                  </div>
                  <iframe
                    ref={cornerFrameRef}
                    title={`Corner timing mini-game · ${cornerLevel.label}`}
                    srcDoc={cornerHtml}
                    sandbox="allow-scripts allow-same-origin"
                    scrolling="no"
                    style={styles.iframe}
                  />
                </section>
              </div>
            )}
          </div>
        )}

        {cornerLoading && <p style={styles.muted}>Loading corner timing page…</p>}
      </div>
    </div>
  );
};

const styles: Record<string, React.CSSProperties> = {
  startup: {
    minHeight: '100vh',
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'center',
    padding: '2rem',
    boxSizing: 'border-box',
  },
  card: {
    width: 'min(560px, 100%)',
    background: 'var(--surface-background, #1b1d22)',
    border: '1px solid var(--border-color, #333)',
    borderRadius: 8,
    padding: '2rem',
    display: 'flex',
    flexDirection: 'column',
    gap: '1rem',
  },
  sub: { textAlign: 'center', margin: 0, color: '#8a93a5' },
  choices: {
    display: 'flex',
    flexDirection: 'column',
    gap: '0.6rem',
  },
  choice: {
    padding: '0.75rem 1rem',
    width: '100%',
    fontSize: 14,
    textAlign: 'center',
    border: '1px solid var(--border-color, #333)',
    borderRadius: 6,
    background: 'var(--surface-background, #14161a)',
    color: 'inherit',
    cursor: 'pointer',
  },
  back: {
    padding: '0.6rem 1rem',
    width: '100%',
    fontSize: 13,
    border: 'none',
    background: 'transparent',
    color: '#8a93a5',
    cursor: 'pointer',
    textDecoration: 'underline',
  },
  muted: { textAlign: 'center', color: '#8a93a5', margin: 0 },
  error: { textAlign: 'center', color: '#ff7b6e', margin: 0 },
  overlay: {
    position: 'fixed',
    inset: 0,
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'center',
    background: 'rgba(0,0,0,0.6)',
    zIndex: 100,
  },
  gameFrame: {
    width: '98vw',
    height: '96vh',
    background: '#14161a',
    borderRadius: 8,
    overflow: 'hidden',
    display: 'flex',
    flexDirection: 'column',
  },
  pluginHeader: {
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'space-between',
    padding: '0.5rem 0.75rem',
    background: '#23262c',
    color: '#d8dce4',
    fontSize: 13,
  },
  quitButton: {
    padding: '0.3rem 0.6rem',
    borderRadius: 4,
    border: 'none',
    background: '#2a2e36',
    color: 'inherit',
    cursor: 'pointer',
  },
  iframe: {
    flex: 1,
    border: 'none',
    width: '100%',
    background: '#14161a',
  },
  bestTimesCard: {
    width: 'min(560px, 92vw)',
    maxHeight: '86vh',
    overflowY: 'auto',
    background: '#14161a',
    border: '1px solid #737b82',
    borderRadius: 8,
    padding: '1.1rem 1.4rem',
    color: '#f3f4f5',
  },
  bestTable: {
    width: '100%',
    borderCollapse: 'collapse',
    fontVariantNumeric: 'tabular-nums',
  },
  bestTh: {
    textAlign: 'left',
    padding: '4px 8px',
    borderBottom: '2px solid #e5232b',
    textTransform: 'uppercase',
    fontSize: '0.8rem',
    letterSpacing: '0.08em',
    color: '#aeb4b9',
  },
  bestTd: {
    textAlign: 'left',
    padding: '4px 8px',
    borderBottom: '1px solid #2a2e36',
  },
};

export default MinigamesScreen;
