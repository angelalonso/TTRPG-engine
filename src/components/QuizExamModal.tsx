import React, { useEffect, useRef, useState } from 'react';
import { runQuizPlugin, type QuizSession } from '../services/tauriApi';

interface QuizExamModalProps {
  licenceName: string;
  objectId: string;
  set: string;
  questionCount: number;
  passThreshold: number;
  secondsPerQuestion: number;
  /** When set, the theory quiz is only the first stage: continuing moves on
   *  to a practical corner-timing drive at this level. */
  hasPractical?: boolean;
  feeLabel?: string;
  onAttemptComplete: (result: { correct: number; total: number; passed: boolean }) => void | Promise<void>;
  onClose: () => void;
}

const DIFF_NAMES: Record<number, string> = { 1: 'Rookie', 2: 'Club', 3: 'Pro' };
const LETTERS = ['A', 'B', 'C', 'D'];

type Phase = 'loading' | 'error' | 'question' | 'feedback' | 'end';

const clamp = (value: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, value));
const pyRound = (value: number) => Math.round(value);

export const QuizExamModal: React.FC<QuizExamModalProps> = ({
  licenceName,
  objectId: _objectId,
  set,
  questionCount,
  passThreshold,
  secondsPerQuestion,
  hasPractical,
  feeLabel,
  onAttemptComplete,
  onClose,
}) => {
  const [phase, setPhase] = useState<Phase>('loading');
  const [session, setSession] = useState<QuizSession | null>(null);
  const [error, setError] = useState('');
  const [pendingResult, setPendingResult] = useState<{
    correct: number; total: number; passed: boolean;
  } | null>(null);
  const [continueError, setContinueError] = useState('');
  const [qi, setQi] = useState(0);
  const [score, setScore] = useState(0);
  const [correctN, setCorrectN] = useState(0);
  const [wrongN, setWrongN] = useState(0);
  const [missedN, setMissedN] = useState(0);
  const [streak, setStreak] = useState(0);
  const [bestStreak, setBestStreak] = useState(0);
  // the keyboard handler is registered once per session, so every value it
  // reaches through its closures must come from refs to stay fresh
  const correctRef = useRef(0);
  const [remaining, setRemaining] = useState(secondsPerQuestion);
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const [lastGain, setLastGain] = useState(0);
  const [attempt, setAttempt] = useState(0);

  const intervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const shownAtRef = useRef<number>(0);
  const qiRef = useRef(0);
  const phaseRef = useRef<Phase>('loading');

  useEffect(() => {
    phaseRef.current = phase;
    qiRef.current = qi;
  }, [phase, qi]);

  const stopTimer = () => {
    if (intervalRef.current !== null) {
      clearInterval(intervalRef.current);
      intervalRef.current = null;
    }
  };

  const fetchSession = async () => {
    setPhase('loading');
    setError('');
    try {
      const next = await runQuizPlugin({
        action: 'new_session',
        set,
        question_count: questionCount,
        session_seconds: secondsPerQuestion,
        with_answers: true,
      });
      setSession(next);
      // the exam was already explained before the plugin opened: go straight
      // to the first question instead of showing another intro
      begin();
    } catch (caught) {
      setError(String(caught));
      setPhase('error');
    }
  };

  useEffect(() => {
    void fetchSession();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attempt]);

  useEffect(() => () => stopTimer(), []);

  const begin = () => {
    setQi(0); setScore(0); setCorrectN(0); setWrongN(0); setMissedN(0);
    setStreak(0); setBestStreak(0);
    correctRef.current = 0;
    showQuestion(0);
  };

  const startTimer = () => {
    stopTimer();
    shownAtRef.current = Date.now();
    setRemaining(secondsPerQuestion);
    const tick = () => {
      const elapsed = (Date.now() - shownAtRef.current) / 1000;
      const remain = Math.max(0, secondsPerQuestion - elapsed);
      // re-render only when the displayed second changes, not every tick
      setRemaining((previous) => {
        if (Math.ceil(previous) === Math.ceil(remain)) return previous;
        return remain;
      });
      if (remain <= 0) {
        stopTimer();
        onTimeout();
      }
    };
    tick();
    intervalRef.current = setInterval(tick, 100);
  };

  const showQuestion = (index: number) => {
    stopTimer();
    setQi(index);
    setSelectedIndex(null);
    setLastGain(0);
    setPhase('question');
    startTimer();
  };

  const earnings = (difficulty: number, secs: number) => {
    const perLevel = session?.points.per_level || {};
    const bonusMax = session?.points.time_bonus_max || {};
    const fabricated = clamp(1 - secs / secondsPerQuestion, 0, 1);
    return (perLevel[difficulty] || 0) + pyRound(fabricated * (bonusMax[difficulty] || 0));
  };

  const pick = (index: number) => {
    if (phaseRef.current !== 'question' || !session) return;
    stopTimer();
    const question = session.questions[qiRef.current];
    const right = index === question.answer;
    const elapsed = (Date.now() - shownAtRef.current) / 1000;
    const gained = right ? earnings(question.difficulty, elapsed) : 0;
    if (right) {
      correctRef.current += 1;
      setCorrectN((value) => value + 1);
      setStreak((value) => {
        const next = value + 1;
        setBestStreak((best) => Math.max(best, next));
        return next;
      });
    } else {
      setWrongN((value) => value + 1);
      setStreak(0);
    }
    setScore((value) => value + gained);
    setLastGain(gained);
    setSelectedIndex(index);
    setPhase('feedback');
  };

  const onTimeout = () => {
    if (phaseRef.current !== 'question') return;
    setMissedN((value) => value + 1);
    setStreak(0);
    setSelectedIndex(null);
    setPhase('feedback');
  };

  const next = () => {
    if (!session) return;
    if (qiRef.current + 1 < session.questions.length) {
      // once not enough questions remain to reach the pass mark, the exam
      // is over: no more questions, the whole two-part process is finished
      const remainingAfter = session.questions.length - qiRef.current - 1;
      if (correctRef.current + remainingAfter < passThreshold) {
        finish();
        return;
      }
      showQuestion(qiRef.current + 1);
    } else {
      finish();
    }
  };

  const finish = () => {
    stopTimer();
    if (!session) { setPhase('end'); return; }
    const result = {
      correct: correctRef.current, total: session.questions.length,
      passed: correctRef.current >= passThreshold,
    };
    if (!result.passed) {
      // a failed sitting is submitted right away (the fee is charged and
      // the licence is not issued); the player can retry from the result
      void onAttemptComplete(result);
      setPhase('end');
      return;
    }
    // a passed theory is submitted when the player continues (which opens
    // the practical drive on two-part exams)
    setPendingResult(result);
    setPhase('end');
  };

  const continueExam = () => {
    if (!pendingResult) return;
    try {
      const outcome = onAttemptComplete(pendingResult);
      if (outcome instanceof Promise) {
        outcome.catch((caught) => { setContinueError(String(caught)); });
      }
    } catch (caught) {
      setContinueError(String(caught));
    }
  };

  const retry = () => {
    stopTimer();
    setSession(null);
    setAttempt((value) => value + 1);
  };

  const question = session?.questions[qi] || null;
  const total = correctN + wrongN + missedN;
  const passed = phase === 'end' && correctN >= passThreshold;
  const accuracy = total > 0 ? Math.round((correctN / total) * 100) : 0;
  // during the feedback of an answered question: can the pass mark still be
  // reached with the questions that remain?
  const unwinnable = session !== null
    && correctN + (session.questions.length - qi - 1) < passThreshold;

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (phaseRef.current === 'question') {
        const map: Record<string, number> = { a: 0, b: 1, c: 2, d: 3, '1': 0, '2': 1, '3': 2, '4': 3 };
        const key = event.key.toLowerCase();
        if (key in map) { pick(map[key]); return; }
      }
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        if (phaseRef.current === 'feedback') next();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session]);

  const headerTitle = phase === 'error' ? 'Exam unavailable'
    : phase === 'end' ? 'Exam complete'
      : 'Licence theory exam';

  return (
    <div style={styles.overlay} onClick={() => {
      if (phase === 'question' || phase === 'feedback' || phase === 'end') return;
      onClose();
    }}>
      <section style={styles.modal} onClick={(event) => event.stopPropagation()}>
        <header style={styles.header}>
          <div>
            <div style={styles.eyebrow}>TTRPG ENGINE / PLUGIN SERVICES</div>
            <h2 style={styles.title}>{headerTitle}</h2>
            <div style={styles.subtitle}>{licenceName}</div>
          </div>
          {phase !== 'loading' && phase !== 'error' && (
            <div style={styles.hud}>
              <span style={styles.hudItem}><span style={styles.hudKey}>Correct</span><strong style={{ ...styles.hudValue, color: passed ? '#7ce38b' : undefined }}>{correctN}</strong></span>
              <span style={styles.hudItem}><span style={styles.hudKey}>Wrong</span><strong style={styles.hudValue}>{wrongN}</strong></span>
              <span style={styles.hudItem}><span style={styles.hudKey}>Timed out</span><strong style={styles.hudValue}>{missedN}</strong></span>
              <span style={styles.hudItem}><span style={styles.hudKey}>Streak</span><strong style={styles.hudValue}>{streak}</strong></span>
            </div>
          )}
        </header>

        {phase === 'loading' && <section style={styles.body}><p>Preparing your exam questions…</p></section>}

        {phase === 'error' && (
          <section style={styles.body} role="alert">
            <p style={styles.errorBox}>{error}</p>
            <div style={styles.actions}>
              <button style={styles.button} type="button" onClick={retry}>Try again</button>
              <button style={{ ...styles.button, ...styles.ghost }} type="button" onClick={onClose}>Close</button>
            </div>
          </section>
        )}

        {(phase === 'question' || phase === 'feedback') && session && question && (
          <section style={styles.body}>
            <div style={styles.metaRow}>
              <span style={styles.badge}>Question {qi + 1} / {session.questions.length}</span>
              <span style={styles.badge}>{question.category.toUpperCase()}</span>
              <span style={{ ...styles.badge, ...styles.diffBadge }}>{DIFF_NAMES[question.difficulty] || `Lv ${question.difficulty}`}</span>
              <span style={{ ...styles.badge, ...styles.diffBadge }}>
                {correctN} correct · need {passThreshold}
              </span>
              <span style={styles.filler} />
              <span style={{ ...styles.timeLeft, color: remaining <= 5 ? '#ff6b5e' : '#f3f4f5' }}>
                {Math.ceil(remaining)}s
              </span>
            </div>
            <div style={styles.timerTrack}>
              <div style={{ ...styles.timerFill, width: `${clamp((remaining / secondsPerQuestion) * 100, 0, 100)}%`, background: remaining <= 5 ? '#ff6b5e' : remaining <= 10 ? '#ffd25e' : '#2f7a43' }} />
            </div>
            <h3 style={styles.questionText}>{question.question}</h3>
            <div style={styles.options}>
              {question.options.map((option, index) => {
                const isAnswer = index === question.answer;
                const isPicked = index === selectedIndex;
                const revealed = phase === 'feedback';
                let optionStyle = styles.option;
                if (revealed) {
                  if (isAnswer) optionStyle = { ...optionStyle, ...styles.optionRight };
                  else if (isPicked) optionStyle = { ...optionStyle, ...styles.optionWrong };
                  else optionStyle = { ...optionStyle, ...styles.optionFaded };
                }
                return (
                  <button
                    key={`${index}-${option}`}
                    type="button"
                    style={optionStyle}
                    disabled={revealed}
                    onClick={() => pick(index)}
                  >
                    <span style={styles.optionKey}>{LETTERS[index]}</span>{option}
                    {revealed && isAnswer && <span style={styles.check}>✓</span>}
                  </button>
                );
              })}
            </div>
            {phase === 'feedback' && (
              <div style={{ ...styles.feedback, borderLeft: selectedIndex !== null && selectedIndex === question.answer ? '3px solid #2f7a43' : '3px solid #e5232b' }}>
                <div style={{ ...styles.feedbackHead, color: selectedIndex !== null && selectedIndex === question.answer ? '#7ce38b' : '#ff7b6e' }}>
                  {selectedIndex !== null && selectedIndex === question.answer
                    ? `✓ CORRECT  +${lastGain} pts`
                    : selectedIndex === null ? '⏱ OUT OF TIME' : '✗ WRONG'}
                </div>
                {question.explanation && <div style={styles.explanation}>{question.explanation}</div>}
                {unwinnable && (
                  <div style={styles.explanation}>
                    Even with every remaining question correct you can no
                    longer reach {passThreshold} - the exam ends here.
                  </div>
                )}
                <div style={styles.actions}>
                  <button style={styles.button} type="button" onClick={next}>
                    Continue
                  </button>
                </div>
              </div>
            )}
          </section>
        )}

        {phase === 'end' && session && (
          <section style={styles.body}>
            <h2 style={{ ...styles.resultTitle, color: passed ? '#7ce38b' : '#ff7b6e' }}>
              {passed ? 'PASSED' : 'YOU FAILED'}
            </h2>
            <p style={styles.lead}>
              You scored <strong>{correctN} / {session.questions.length}</strong> correct.
              {passed
                ? ` You needed ${passThreshold}.`
                  + (hasPractical
                    ? ' Continue for the practical corner-timing drive.'
                    : ' Continue to have the licence issued.')
                : ` You needed ${passThreshold} to pass, so the exam is over`
                  + (hasPractical ? ' and the practical drive does not take place.' : '.')}
            </p>
            <div style={styles.resultGrid}>
              <div style={styles.resultStat}><span style={styles.resultStatValue}>{correctN}</span><span style={styles.resultStatLabel}>Correct</span></div>
              <div style={styles.resultStat}><span style={styles.resultStatValue}>{wrongN}</span><span style={styles.resultStatLabel}>Wrong</span></div>
              <div style={styles.resultStat}><span style={styles.resultStatValue}>{missedN}</span><span style={styles.resultStatLabel}>Timed out</span></div>
              <div style={styles.resultStat}><span style={styles.resultStatValue}>{accuracy}%</span><span style={styles.resultStatLabel}>Accuracy</span></div>
              <div style={styles.resultStat}><span style={styles.resultStatValue}>{score} / {session.max_points}</span><span style={styles.resultStatLabel}>Points</span></div>
              <div style={styles.resultStat}><span style={styles.resultStatValue}>{bestStreak}</span><span style={styles.resultStatLabel}>Best streak</span></div>
            </div>
            {feeLabel && (
              <p style={styles.perq}>
                Exam fee {feeLabel} deducted
                {passed ? '' : ' - you can retry the exam for a new fee'}.
              </p>
            )}
            {continueError && <p role="alert" style={styles.errorBox}>{continueError}</p>}
            <div style={styles.actions}>
              {passed
                ? <button style={styles.button} type="button" onClick={continueExam}>Continue</button>
                : <button style={styles.button} type="button" onClick={onClose}>Close</button>}
            </div>
          </section>
        )}
      </section>
    </div>
  );
};

const styles: Record<string, React.CSSProperties> = {
  overlay: { position: 'fixed', inset: 0, zIndex: 3000, display: 'grid', placeItems: 'center', padding: '1rem', background: 'rgb(0 0 0 / 76%)' },
  modal: { width: 'min(760px, 96vw)', maxHeight: '94vh', overflowY: 'auto', padding: '1.25rem', background: 'rgb(15 17 20 / 98%)', border: '1px solid #737b82', color: '#f3f4f5', boxShadow: '0 24px 60px rgb(0 0 0 / 55%)' },
  header: { display: 'flex', justifyContent: 'space-between', alignItems: 'end', gap: '1rem', borderBottom: '1px solid #e5232b', paddingBottom: '0.8rem' },
  eyebrow: { color: '#aeb4b9', fontSize: '0.85rem', letterSpacing: '0.14em' },
  title: { margin: '0.15rem 0 0', fontSize: '1.6rem' },
  subtitle: { color: '#aeb4b9', fontSize: '0.95rem', marginTop: '0.2rem' },
  hud: { display: 'flex', gap: '0.9rem', flexWrap: 'wrap' },
  hudItem: { display: 'grid', justifyItems: 'center' },
  hudKey: { color: '#8a93a5', fontSize: '0.7rem', textTransform: 'uppercase', letterSpacing: '0.08em' },
  hudValue: { fontVariantNumeric: 'tabular-nums', color: '#f3f4f5' },
  body: { padding: '1rem 0.25rem' },
  lead: { color: '#d4d7da', lineHeight: 1.55 },
  facts: { color: '#cfd6e2', paddingLeft: '1.2rem', lineHeight: 1.7 },
  metaRow: { display: 'flex', alignItems: 'center', gap: '0.5rem', flexWrap: 'wrap' },
  badge: { padding: '0.15rem 0.55rem', borderRadius: 3, background: '#2a2e36', color: '#cfd6e2', fontSize: '0.75rem', fontWeight: 700, letterSpacing: '0.06em' },
  diffBadge: { background: '#5a2d2d', color: '#ffd9d2' },
  filler: { flex: 1 },
  timeLeft: { fontWeight: 700, fontVariantNumeric: 'tabular-nums', fontSize: '1.05rem' },
  timerTrack: { height: '0.5rem', background: '#2b3035', border: '1px solid #3b4045', marginTop: '0.5rem', overflow: 'hidden' },
  timerFill: { height: '100%', transition: 'width 180ms linear' },
  questionText: { margin: '1rem 0 1rem', color: '#eef1f5', fontSize: '1.15rem', lineHeight: 1.45 },
  options: { display: 'grid', gap: '0.55rem' },
  option: { display: 'flex', alignItems: 'baseline', gap: '0.6rem', textAlign: 'left', background: '#22262c', color: '#e8ebef', border: '1px solid #4a515b', padding: '0.65rem 0.8rem', cursor: 'pointer', font: 'inherit', fontSize: '0.98rem' },
  optionKey: { color: '#8a93a5', fontWeight: 800, fontSize: '0.85rem', width: 16 },
  optionRight: { background: '#1d4a2b', borderColor: '#2f7a43', color: '#d9ffe2' },
  optionWrong: { background: '#57211c', borderColor: '#8a3429', color: '#ffd9d2' },
  optionFaded: { opacity: 0.55 },
  check: { marginLeft: 'auto', fontWeight: 800 },
  feedback: { marginTop: '1rem', background: '#16181d', padding: '0.8rem 0.9rem' },
  feedbackHead: { fontWeight: 800, marginBottom: '0.3rem' },
  explanation: { color: '#cfd6e2', fontSize: '0.95rem', lineHeight: 1.5 },
  actions: { display: 'flex', justifyContent: 'flex-end', gap: '0.6rem', marginTop: '1rem', flexWrap: 'wrap' },
  button: { border: '1px solid #737b82', padding: '0.6rem 1rem', background: '#e5232b', borderColor: '#e5232b', color: '#fff', cursor: 'pointer', font: 'inherit', fontWeight: 600 },
  ghost: { background: 'transparent', borderColor: '#737b82', color: '#f3f4f5' },
  errorBox: { border: '1px solid #ff5960', background: '#3a1518', padding: '0.7rem', color: '#fff' },
  resultTitle: { margin: '0 0 0.4rem', fontSize: '2rem', letterSpacing: '0.12em' },
  resultGrid: { display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: '0.6rem', marginTop: '1rem' },
  resultStat: { display: 'grid', justifyItems: 'center', padding: '0.7rem 0.4rem', background: '#16181d', border: '1px solid #3b4045' },
  resultStatValue: { fontSize: '1.4rem', fontWeight: 800, fontVariantNumeric: 'tabular-nums' },
  resultStatLabel: { color: '#8a93a5', fontSize: '0.72rem', textTransform: 'uppercase', letterSpacing: '0.07em' },
  perq: { color: '#aeb4b9', fontSize: '0.9rem', margin: '0.9rem 0 0' },
};

export default QuizExamModal;
