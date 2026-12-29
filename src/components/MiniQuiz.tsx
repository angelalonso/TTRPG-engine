import React, { useEffect, useRef, useState } from 'react';
import { runQuizPlugin, type QuizSession } from '../services/tauriApi';

export interface MiniQuizLevel {
  key: string;
  label: string;
  difficulty: number;
  count: number;
  seconds: number;
}

interface MiniQuizProps {
  level: MiniQuizLevel;
  onComplete: (result: { correct: number; total: number }) => void;
  onClose: () => void;
}

const LETTERS = ['A', 'B', 'C', 'D'];

type Phase = 'loading' | 'error' | 'intro' | 'question' | 'end';

const clamp = (value: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, value));

export const MiniQuiz: React.FC<MiniQuizProps> = ({ level, onComplete, onClose }) => {
  const [phase, setPhase] = useState<Phase>('loading');
  const [session, setSession] = useState<QuizSession | null>(null);
  const [error, setError] = useState('');
  const [qi, setQi] = useState(0);
  const [correctN, setCorrectN] = useState(0);
  const [remaining, setRemaining] = useState(level.seconds);

  const intervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const shownAtRef = useRef<number>(0);

  const stopTimer = () => {
    if (intervalRef.current !== null) {
      clearInterval(intervalRef.current);
      intervalRef.current = null;
    }
  };

  useEffect(() => {
    let cancelled = false;
    setPhase('loading');
    setError('');
    runQuizPlugin({
      action: 'new_session',
      difficulty: level.difficulty,
      question_count: level.count,
      session_seconds: level.seconds,
      with_answers: true,
    })
      .then((next) => {
        if (cancelled) return;
        setSession(next);
        setPhase('intro');
      })
      .catch((caught) => {
        if (cancelled) return;
        setError(String(caught));
        setPhase('error');
      });
    return () => { cancelled = true; };
  }, [level]);

  useEffect(() => () => stopTimer(), []);

  const startTimer = () => {
    stopTimer();
    shownAtRef.current = Date.now();
    setRemaining(level.seconds);
    const tick = () => {
      const elapsed = (Date.now() - shownAtRef.current) / 1000;
      const remain = Math.max(0, level.seconds - elapsed);
      setRemaining(remain);
      if (remain <= 0) {
        stopTimer();
        nextQuestion(false);
      }
    };
    tick();
    intervalRef.current = setInterval(tick, 100);
  };

  const begin = () => {
    setQi(0); setCorrectN(0);
    setPhase('question');
    startTimer();
  };

  const nextQuestion = (answeredCorrect: boolean) => {
    stopTimer();
    if (answeredCorrect) setCorrectN((value) => value + 1);
    const total = session?.questions.length ?? level.count;
    const next = qi + 1;
    if (next >= total) {
      setPhase('end');
      const finalCorrect = correctN + (answeredCorrect ? 1 : 0);
      onComplete({ correct: finalCorrect, total });
      return;
    }
    setQi(next);
    startTimer();
  };

  const question = session?.questions[qi];
  const total = session?.questions.length ?? level.count;

  if (phase === 'loading') {
    return (
      <div style={styles.overlay}>
        <section style={styles.panel}>
          <p style={styles.muted}>Preparing your quiz…</p>
        </section>
      </div>
    );
  }
  if (phase === 'error') {
    return (
      <div style={styles.overlay}>
        <section style={styles.panel} role="alert">
          <h2>Quiz unavailable</h2>
          <p style={styles.error}>{error}</p>
          <div style={styles.actions}>
            <button type="button" style={styles.button} onClick={onClose}>Close</button>
          </div>
        </section>
      </div>
    );
  }
  if (phase === 'intro') {
    return (
      <div style={styles.overlay}>
        <section style={styles.panel}>
          <h2 style={{ margin: '0 0 0.5rem' }}>Mini quiz · {level.label}</h2>
          <p style={styles.muted}>
            {total} questions · {level.seconds}s each · answer against the clock.
          </p>
          <div style={styles.actions}>
            <button type="button" style={styles.button} onClick={begin}>Start quiz</button>
            <button type="button" style={styles.button2} onClick={onClose}>Cancel</button>
          </div>
        </section>
      </div>
    );
  }
  if (phase === 'end') {
    return (
      <div style={styles.overlay}>
        <section style={styles.panel}>
          <h2 style={{ margin: '0 0 0.5rem' }}>{correctN >= Math.ceil(total / 2) ? 'Nice run!' : 'Quiz over'}</h2>
          <p style={styles.score}>
            {correctN} / {total} correct
          </p>
          <div style={styles.actions}>
            <button type="button" style={styles.button} onClick={onClose}>Done</button>
          </div>
        </section>
      </div>
    );
  }
  if (!session || !question) return null;

  return (
    <div style={styles.overlay}>
      <section style={styles.panel}>
        <div style={styles.hud}>
          <span>Question {qi + 1} / {total}</span>
          <span>Correct {correctN}</span>
          <span>Time {remaining.toFixed(1)}s</span>
        </div>
        <h2 style={{ margin: '0 0 1rem' }}>{question.question}</h2>
        <div style={styles.options}>
          {question.options.map((option, index) => (
            <button
              key={`${qi}-${index}`}
              type="button"
              style={styles.option}
              onClick={() => nextQuestion(index === question.answer)}
            >
              <span style={styles.letter}>{LETTERS[index]}</span> {option}
            </button>
          ))}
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
    width: 'min(560px, 100%)',
    background: 'var(--surface-background, #1b1d22)',
    border: '1px solid var(--border-color, #333)',
    borderRadius: 8,
    padding: '1.5rem',
    maxHeight: '90vh',
    overflowY: 'auto',
  },
  hud: {
    display: 'flex',
    justifyContent: 'space-between',
    gap: '1rem',
    marginBottom: '1rem',
    color: '#8a93a5',
    fontSize: 13,
  },
  options: { display: 'flex', flexDirection: 'column', gap: '0.6rem' },
  option: {
    display: 'flex',
    alignItems: 'center',
    gap: '0.6rem',
    padding: '0.65rem 0.85rem',
    textAlign: 'left',
    background: 'var(--surface-background, #14161a)',
    border: '1px solid var(--border-color, #333)',
    borderRadius: 6,
    color: 'inherit',
    cursor: 'pointer',
    fontSize: 14,
  },
  letter: {
    fontWeight: 700,
    color: '#ffd25e',
    minWidth: '1.1rem',
  },
  actions: {
    display: 'flex',
    gap: '0.6rem',
    marginTop: '1rem',
    justifyContent: 'flex-end',
  },
  button: {
    padding: '0.55rem 1rem',
    borderRadius: 6,
    border: '1px solid var(--border-color, #555)',
    background: 'var(--surface-background, #2a2e36)',
    color: 'inherit',
    cursor: 'pointer',
  },
  button2: {
    padding: '0.55rem 1rem',
    borderRadius: 6,
    border: 'none',
    background: 'transparent',
    color: '#8a93a5',
    cursor: 'pointer',
  },
  score: { fontSize: 22, fontWeight: 700, margin: '0.5rem 0 0', textAlign: 'center' },
  muted: { color: '#8a93a5' },
  error: { color: '#ff7b6e' },
};

export default MiniQuiz;
