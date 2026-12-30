import React, { useEffect, useRef, useState } from 'react';
import { runCornerTimingPage } from '../services/tauriApi';

interface LicencePracticalModalProps {
  licenceName: string;
  level: string;
  onFinish: (passed: boolean) => void | Promise<void>;
  onClose: () => void;
}

const CORNER_RESULT_SOURCE = 'cornerTiming';

export const LicencePracticalModal: React.FC<LicencePracticalModalProps> = ({
  licenceName,
  level,
  onFinish,
  onClose,
}) => {
  const [html, setHtml] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [passed, setPassed] = useState(false);
  const iframeRef = useRef<HTMLIFrameElement | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError('');
    runCornerTimingPage(level)
      .then((pageHtml) => { if (!cancelled) setHtml(pageHtml); })
      .catch((caught) => { if (!cancelled) setError(String(caught)); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [level]);

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const data = event.data;
      if (!data || data.source !== CORNER_RESULT_SOURCE) return;
      // the plugin judges the attempt against its own level requirements
      // (any finish on levels 0-1, within the level's time window above)
      if (data.passed === true || (data.passed === undefined && data.verdict === 'win')) {
        setPassed(true);
      }
    };
    window.addEventListener('message', onMessage);
    return () => window.removeEventListener('message', onMessage);
  }, []);

  // the embedded game listens for keys on its own window: keep the iframe
  // focused so SPACE works without clicking inside first
  useEffect(() => {
    if (!html) return;
    const frame = iframeRef.current;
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
  }, [html]);

  return (
    <div style={styles.overlay}>
      <section style={styles.panel} role="dialog" aria-modal="true">
        <div style={styles.header}>
          <span>Practical exam · {licenceName}</span>
          <button type="button" style={styles.closeButton} onClick={onClose} aria-label="Cancel practical exam">
            ✕
          </button>
        </div>
        <p style={styles.status}>
          {passed
            ? 'Practical passed ✓ — the licence is yours.'
            : 'Practical: corner timing — '
              + (Number(level) <= 1
                ? 'reach the finish line to pass.'
                : 'finish within the level\u2019s time limit to pass.')
              + ' Click inside the game, then SPACE to drive.'}
        </p>
        {loading && <p style={styles.muted}>Loading the practical exam…</p>}
        {error && <p role="alert" style={styles.error}>{error}</p>}
        {html && (
          <iframe
            ref={iframeRef}
            title={`Practical exam · ${licenceName}`}
            srcDoc={html}
            sandbox="allow-scripts allow-same-origin"
            scrolling="no"
            style={styles.iframe}
          />
        )}
        <div style={styles.actions}>
          {passed ? (
            <button type="button" style={styles.primaryButton} onClick={() => void onFinish(true)}>
              Take your licence
            </button>
          ) : (
            <button type="button" style={styles.giveUpButton} onClick={() => void onFinish(false)}>
              Give up (fail the exam)
            </button>
          )}
        </div>
      </section>
    </div>
  );
};

const styles: Record<string, React.CSSProperties> = {
  overlay: {
    position: 'fixed',
    inset: 0,
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'center',
    background: 'rgba(0,0,0,0.6)',
    zIndex: 120,
    padding: '1rem',
  },
  panel: {
    width: '98vw',
    height: '96vh',
    background: 'var(--surface-background, #14161a)',
    border: '1px solid var(--border-color, #333)',
    borderRadius: 8,
    display: 'flex',
    flexDirection: 'column',
    overflow: 'hidden',
  },
  header: {
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'space-between',
    padding: '0.6rem 0.85rem',
    background: '#23262c',
    color: '#d8dce4',
    fontSize: 14,
    fontWeight: 700,
  },
  closeButton: {
    padding: '0.25rem 0.6rem',
    borderRadius: 4,
    border: 'none',
    background: 'transparent',
    color: '#8a93a5',
    cursor: 'pointer',
    fontSize: 14,
  },
  status: {
    margin: 0,
    padding: '0.55rem 0.85rem',
    background: '#1d2229',
    color: '#cfd6e2',
    fontSize: 13,
    borderBottom: '1px solid var(--border-color, #333)',
  },
  iframe: {
    flex: 1,
    border: 'none',
    width: '100%',
    background: '#14161a',
    minHeight: 0,
  },
  actions: {
    display: 'flex',
    justifyContent: 'flex-end',
    gap: '0.6rem',
    padding: '0.7rem 0.85rem',
    background: '#1b1d22',
  },
  primaryButton: {
    padding: '0.55rem 1rem',
    borderRadius: 6,
    border: '1px solid var(--border-color, #555)',
    background: '#2d7a3f',
    color: '#fff',
    cursor: 'pointer',
  },
  giveUpButton: {
    padding: '0.55rem 1rem',
    borderRadius: 6,
    border: '1px solid var(--border-color, #555)',
    background: 'transparent',
    color: '#ff7b6e',
    cursor: 'pointer',
  },
  muted: { padding: '0.5rem 0.85rem', margin: 0, color: '#8a93a5' },
  error: { padding: '0.5rem 0.85rem', margin: 0, color: '#ff7b6e' },
};

export default LicencePracticalModal;
