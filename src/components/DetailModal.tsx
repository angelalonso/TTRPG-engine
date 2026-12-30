import React, { useEffect, useState } from 'react';
import { loadCachedDatasetAsset, loadCachedDescription } from '../services/datasetAssetCache';
import type { GameState } from '../types/game';
import { formatCalendarDay } from '../utils/calendar';

interface DetailModalProps {
  title: string;
  descriptionPath: string;
  imagePath?: string;
  preferDescriptionImages?: boolean;
  onClose: () => void;
  message?: string;
  hideDescription?: boolean;
  questId?: string;
  gameState?: GameState;
  body?: React.ReactNode;
  children: React.ReactNode;
}

export const DetailModal: React.FC<DetailModalProps> = ({
  title,
  descriptionPath,
  imagePath,
  preferDescriptionImages = false,
  onClose,
  message,
  hideDescription = false,
  questId,
  gameState,
  body,
  children,
}) => {
  const [html, setHtml] = useState('');
  const [error, setError] = useState('');

  useEffect(() => {
    let cancelled = false;
    setHtml('');
    setError('');
    if (!descriptionPath && !imagePath) return;
    Promise.all([
      descriptionPath ? loadCachedDescription(descriptionPath) : Promise.resolve('<!doctype html><html><head></head><body></html>'),
      imagePath ? loadCachedDatasetAsset(imagePath) : Promise.resolve(''),
    ])
      .then(([description, image]) => {
        if (cancelled) return;
        if (image) {
          const document = new DOMParser().parseFromString(description, 'text/html');
          const picture = document.querySelector('.catalog-image img, .image-box img');
          if (picture && !preferDescriptionImages) {
            picture.setAttribute('src', image);
          } else if (!picture) {
            const picture = document.createElement('img');
            picture.src = image;
            picture.alt = title;
            picture.style.cssText = 'display:block;max-width:100%;max-height:40vh;object-fit:contain;margin:0 auto 1rem';
            document.body.prepend(picture);
          }
          description = `<!doctype html>\n${document.documentElement.outerHTML}`;
        }
        setHtml(description);
      })
      .catch((reason) => {
        if (!cancelled) setError(String(reason));
      });
    return () => { cancelled = true; };
  }, [descriptionPath, imagePath, preferDescriptionImages, title]);

  let description = html;
  if (questId && gameState && html) {
    const document = new DOMParser().parseFromString(html, 'text/html');
    fillChampionshipOverview(document, questId, gameState);
    description = `<!doctype html>\n${document.documentElement.outerHTML}`;
  }
  const styledHtml = description.includes('</head>')
    ? description.replace('</head>', `${embeddedStyles()}</head>`)
    : `${embeddedStyles()}${description}`;

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' || event.key === 'Enter') {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [onClose]);

  return (
    <div style={styles.overlay} onClick={onClose}>
      <div style={styles.modal} onClick={(event) => event.stopPropagation()}>
        <header style={styles.header}>
          <h2 style={styles.title}>{title}</h2>
          <button style={styles.close} onClick={onClose} aria-label="Close">×</button>
        </header>
        <div style={styles.content}>
          {body ? (
            <div style={styles.bodyWrapper}>{body}</div>
          ) : (
            <>
              {error && <p style={styles.error}>{error}</p>}
              {message && <p style={styles.error}>{message}</p>}
              {!hideDescription && !descriptionPath && !imagePath && <p style={styles.empty}>No description has been configured for this entry.</p>}
              {!hideDescription && (descriptionPath || imagePath) && !html && !error && <p style={styles.empty}>Loading description...</p>}
              {html && (
                <iframe
                  title={`${title} description`}
                  srcDoc={styledHtml}
                  sandbox=""
                  style={styles.frame}
                />
              )}
            </>
          )}
        </div>
        <footer style={styles.footer}>{children}</footer>
      </div>
    </div>
  );
};

function fillChampionshipOverview(document: Document, questId: string, state: GameState): void {
  const events = state.catalog.events.filter((event) => event.quest_id === questId);
  const quest = state.catalog.quests.find((entry) => entry.id === questId);
  const results = state.championship_results.filter((result) => events.some((event) => event.id === result.event_id));
  const labels = state.catalog.labels.values;
  const label = (key: string, fallback: string) => labels[key] || fallback;
  const points = new Map<string, number>();
  const addPoints = (name: string, position: number, event: (typeof events)[number]) => {
    if (!name.trim() || position <= 0) return;
    const configuredPlaces = event.position_rewards.split(';')
      .map((entry) => Number(entry.split(':')[0]?.trim()))
      .filter((value) => Number.isInteger(value) && value > 0);
    const maxPlace = configuredPlaces.length > 0 ? Math.max(...configuredPlaces) : 1;
    if (position > maxPlace) return;
    const maximumPoints = quest && quest.success_points > 0 ? quest.success_points : events.length;
    const awarded = Math.max(1, maximumPoints - position + 1);
    points.set(name, (points.get(name) || 0) + awarded);
  };
  results.forEach((result) => {
    const event = events.find((candidate) => candidate.id === result.event_id);
    if (!event) return;
    addPoints(state.player.name || 'You', result.player_position, event);
    result.competitors.forEach((competitor) => addPoints(competitor.name, competitor.position, event));
  });
  const standings = Array.from(points.entries())
    .map(([name, total]) => ({ name, total }))
    .sort((left, right) => right.total - left.total || left.name.localeCompare(right.name));

  const standingsSlot = document.querySelector<HTMLElement>('[data-engine-slot="quest-standings"]');
  if (standingsSlot) {
    standingsSlot.replaceChildren();
    const heading = document.createElement('h2');
    heading.textContent = label('standings_name', 'Standings');
    standingsSlot.append(heading);
    const wrapper = document.createElement('div');
    wrapper.className = 'championship-standings-scroll';
    const table = document.createElement('table');
    table.className = 'championship-standings';
    table.innerHTML = `<thead><tr><th>${label('position_name', 'Position')}</th><th>${label('driver_name', 'Driver')}</th><th>${label('points_name', 'Points')}</th></tr></thead>`;
    const body = document.createElement('tbody');
    standings.forEach((standing, index) => {
      const row = document.createElement('tr');
      row.innerHTML = `<td>${index + 1}</td><td></td><td>${standing.total}</td>`;
      row.children[1].textContent = standing.name;
      body.append(row);
    });
    if (!standings.length) {
      const row = document.createElement('tr');
      row.innerHTML = `<td colspan="3">${label('no_results_message', 'No results recorded yet.')}</td>`;
      body.append(row);
    }
    table.append(body);
    wrapper.append(table);
    standingsSlot.append(wrapper);
  }

  const calendarSlot = document.querySelector<HTMLElement>('[data-engine-slot="quest-calendar"]');
  if (calendarSlot) {
    calendarSlot.replaceChildren();
    const heading = document.createElement('h2');
    heading.textContent = label('calendar_name', 'Calendar');
    calendarSlot.append(heading);
    const list = document.createElement('ol');
    list.className = 'championship-calendar';
    events.forEach((event) => {
      const result = [...results].reverse().find((entry) => entry.event_id === event.id);
      const history = [...state.event_history].reverse().find((entry) => entry.event_id === event.id);
      const status = result
        ? `${label('result_name', 'Result')}: ${result.player_position > 0 ? `${result.player_position} (${label('position_name', 'Position').toLowerCase()})` : label('not_classified_name', 'Not classified')}`
        : history
        ? `${label('result_name', 'Result')}: ${history.result || history.outcome}`
        : event.day_of_year < state.current_day ? label('result_pending_name', 'Result pending') : label('upcoming_name', 'Upcoming');
      const item = document.createElement('li');
      item.textContent = `${event.name} — ${formatCalendarDay(event.day_of_year, state.days_per_year, state.catalog.labels.values)} — ${status}`;
      list.append(item);
    });
    calendarSlot.append(list);
  }

  const infoSlot = document.querySelector<HTMLElement>('[data-engine-slot="quest-info"]');
  if (infoSlot) {
    infoSlot.replaceChildren();
    const heading = document.createElement('h2');
    heading.textContent = label('info_name', 'Info');
    infoSlot.append(heading);
    const wrapper = document.createElement('div');
    wrapper.className = 'championship-info-scroll';
    events.forEach((event) => {
      const details = document.createElement('details');
      const summary = document.createElement('summary');
      summary.textContent = event.name;
      details.append(summary);
      const table = document.createElement('table');
      table.className = 'championship-info-table';
      table.innerHTML = `<thead><tr><th>${label('position_name', 'Position')}</th><th>${label('points_name', 'Points')}</th><th>${label('money_name', 'Money')}</th></tr></thead>`;
      const body = document.createElement('tbody');
      const rewards = event.position_rewards.split(';')
        .map((entry) => {
          const [positionText, amountText] = entry.split(':').map((part) => part.trim());
          return { position: Number(positionText), amount: Number(amountText) };
        })
        .filter((entry) => Number.isInteger(entry.position) && entry.position > 0 && Number.isFinite(entry.amount));
      const sortedRewards = rewards.sort((left, right) => left.position - right.position);
      const maxPlace = sortedRewards.length > 0 ? Math.max(...sortedRewards.map((entry) => entry.position)) : 0;
      const maximumPoints = quest && quest.success_points > 0 ? quest.success_points : events.length;
      sortedRewards.forEach((reward) => {
        const row = document.createElement('tr');
        row.innerHTML = `<td>${reward.position}</td><td>${Math.max(1, maximumPoints - reward.position + 1)}</td><td>${reward.amount.toLocaleString()}</td>`;
        body.append(row);
      });
      if (maxPlace === 0) {
        const row = document.createElement('tr');
        row.innerHTML = `<td colspan="3">${label('no_position_rewards_message', 'No position rewards configured.')}</td>`;
        body.append(row);
      }
      table.append(body);
      details.append(table);
      wrapper.append(details);
    });
    infoSlot.append(wrapper);
  }
}

const embeddedStyles = () => {
  const themeVariableNames = [
    'app-background', 'surface-background', 'primary-text', 'secondary-text', 'surface-border',
    'control-border', 'control-background', 'white-text', 'muted-text',
    'primary-accent', 'primary-accent-border',
  ];
  const themeVariables = themeVariableNames
    .map((name) => `--${name}: ${getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim()};`)
    .join('');
  return `<style>
:root {
  color-scheme: dark;
  ${themeVariables}
  --gtr-black: #08090b;
  --gtr-panel: #111316;
  --gtr-panel-light: #1c2024;
  --gtr-line: #3b4045;
  --gtr-red: #e5232b;
  --gtr-white: #f3f4f5;
  --gtr-muted: #aeb4b9;
  --gtr-yellow: #fff59d;
}
@font-face {
  font-family: 'Rajdhani';
  src: url('/fonts/rajdhani-400.ttf') format('truetype');
  font-weight: 400;
}
@font-face {
  font-family: 'Rajdhani';
  src: url('/fonts/rajdhani-700.ttf') format('truetype');
  font-weight: 700;
}
* { box-sizing: border-box; }
body {
  position: relative; min-height: 100vh; margin: 0; padding: 2rem 1rem;
  background: #303438;
  color: var(--gtr-white); font: 16px/1.45 'Rajdhani', 'Arial Narrow', sans-serif;
  letter-spacing: .025em;
}
body::before {
  display: none;
}
h1, h2, h3, h4, dt, th, strong {
  color: var(--gtr-white); font-family: 'Rajdhani', 'Arial Narrow', sans-serif;
  font-weight: 700; letter-spacing: .05em; text-transform: uppercase;
}
h1 { margin-top: 0; font-size: 1.7rem; }
h2 { margin-top: 1.35rem; border-bottom: 1px solid var(--gtr-red); padding-bottom: .35rem; font-size: 1.1rem; }
p, ul, ol, dl { max-width: 72ch; }
a, a:visited { color: var(--gtr-yellow); }
button, .button, a.button {
  display: inline-block; border: 1px solid #737b82; border-radius: 0;
  background: #272c31; color: var(--gtr-white);
  padding: .55rem 1rem; font: 600 1rem 'Rajdhani', 'Arial Narrow', sans-serif;
  letter-spacing: .055em; text-transform: uppercase; cursor: pointer; text-decoration: none;
}
button:hover, .button:hover, a.button:hover {
  border-color: #ff5960; background: #3a2023;
}
button:disabled, .button:disabled { cursor: not-allowed; opacity: .55; }
select, input, textarea {
  border: 1px solid #596168; border-radius: 0; background: rgb(8 10 12 / 88%);
  color: var(--gtr-white); padding: .55rem .7rem; font: inherit;
}
.tag, .pill {
  display: inline-block; border: 1px solid #737b82; border-radius: 0;
  background: var(--gtr-panel-light); color: var(--gtr-white); padding: .15rem .55rem; font-size: .85rem;
}
body.vehicle-page { padding: 0 !important; }
body.vehicle-page .fact-file {
  background: #171a1d !important;
  color: var(--gtr-white) !important;
}
body.vehicle-page .fact-file-title,
body.vehicle-page .fact-file-list {
  color: var(--gtr-white) !important;
}
body.vehicle-page .fact-file-list li {
  border-bottom-color: var(--gtr-line) !important;
}
body.vehicle-page .info-panel {
  justify-content: flex-start !important;
}
body.vehicle-page .info-panel h2 {
  margin-top: 0 !important;
  color: var(--gtr-white) !important;
}
.championship-live { margin-top: 1rem; }
.championship-standings-scroll { max-height: 40vh; overflow-y: auto; border: 1px solid var(--gtr-line); }
.championship-standings { width: 100%; border-collapse: separate; border-spacing: 0; }
.championship-standings th, .championship-standings td { padding: .3rem .45rem; border-bottom: 1px solid var(--gtr-line); text-align: left; }
.championship-standings th { position: sticky; top: 0; z-index: 1; background: var(--gtr-panel); }
.championship-standings th:last-child, .championship-standings td:last-child { text-align: right; }
.championship-calendar { max-height: 13rem; overflow-y: auto; margin: 0; padding-left: 1.4rem; }
.championship-calendar li { padding: .18rem 0; }
.championship-info-scroll { max-height: 16rem; overflow-y: auto; }
.championship-info-scroll details { margin: .35rem 0; border: 1px solid var(--gtr-line); }
.championship-info-scroll summary { padding: .35rem .5rem; cursor: pointer; }
.championship-info-table { width: 100%; border-collapse: collapse; }
.championship-info-table th, .championship-info-table td { padding: .25rem .45rem; border-top: 1px solid var(--gtr-line); text-align: left; }
.championship-info-table th:not(:first-child), .championship-info-table td:not(:first-child) { text-align: right; }
</style>`;
};

const styles: Record<string, React.CSSProperties> = {
  overlay: {
    position: 'fixed', inset: 0, zIndex: 2000, display: 'flex',
    alignItems: 'center', justifyContent: 'center', padding: '15px',
    background: 'var(--modal-overlay)', backdropFilter: 'blur(4px)',
  },
  modal: {
    width: 'calc(100vw - 30px)', height: 'calc(100vh - 30px)', display: 'flex',
    flexDirection: 'column', background: 'var(--surface-background)', border: '1px solid var(--control-border)',
    borderRadius: '10px', boxShadow: '0 24px 50px var(--modal-overlay-dark)',
  },
  header: {
    display: 'flex', alignItems: 'center', justifyContent: 'space-between',
    padding: '1rem 1.25rem', borderBottom: '1px solid var(--surface-border)',
  },
  title: { margin: 0, fontSize: '1.25rem' },
  close: {
    border: 0, background: 'transparent', color: 'var(--subtle-text)',
    fontSize: '1.8rem', lineHeight: 1, cursor: 'pointer',
  },
  content: { flex: 1, minHeight: 0, padding: '1rem', background: 'var(--surface-background)' },
  bodyWrapper: { display: 'flex', flexDirection: 'column', height: '100%', minHeight: 0 },
  frame: { width: '100%', height: '100%', border: 0, background: 'var(--surface-background)' },
  empty: { color: 'var(--control-border)', margin: 0 },
  error: { color: 'var(--danger-text)', margin: 0, whiteSpace: 'pre-wrap' },
  footer: {
    display: 'flex', flexWrap: 'wrap', gap: '0.75rem', alignItems: 'center',
    justifyContent: 'flex-end', padding: '1rem 1.25rem',
    borderTop: '1px solid var(--surface-border)',
  },
};

export default DetailModal;
