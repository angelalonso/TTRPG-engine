import React, { useMemo, useState } from 'react';
import {
  closeSponsorNegotiation,
  sponsorNegotiationAction,
  type SponsorNegotiationState,
} from '../services/tauriApi';
import type { GameState } from '../types/game';
import { formatShortCalendarDay } from '../utils/calendar';

interface SponsorNegotiationModalProps {
  initialState: SponsorNegotiationState;
  playerName: string;
  daysPerYear: number;
  calendarLabels: Record<string, string>;
  onGameState: (state: GameState) => void;
  onClose: () => void;
}

const booleanFields = ['entry_fees', 'gear', 'maintenance'] as const;
const numberFields = ['initial_money', 'monthly_payment', 'result_bonus', 'dnf_penalty'] as const;
const fieldLabels: Record<string, string> = {
  entry_fees: 'Entry fees covered',
  gear: 'Race gear included',
  maintenance: 'Maintenance covered',
  initial_money: 'Cash up front',
  monthly_payment: 'Monthly payment',
  result_bonus: 'Result bonus',
  dnf_penalty: 'Penalty if you fail to finish',
};

type Proposal = Record<string, number | boolean>;

export const SponsorNegotiationModal: React.FC<SponsorNegotiationModalProps> = ({
  initialState,
  playerName,
  daysPerYear,
  calendarLabels,
  onGameState,
  onClose,
}) => {
  const [state, setState] = useState(initialState);
  const [proposal, setProposal] = useState<Proposal>(initialState.proposal || {});
  const [target, setTarget] = useState(initialState.selected_target || '');
  const [car, setCar] = useState(initialState.selected_car || 'No car included');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const terminal = ['SIGNED', 'REJECTED', 'BANNED'].includes(state.status);
  const activationDate = state.activation_day
    ? formatShortCalendarDay(state.activation_day, daysPerYear, calendarLabels)
    : 'the first day';
  const proposalSent = state.cold_call ? state.round > 0 : true;
  const vehicleOptions = state.vehicle_options || [];
  const selectedCarValue = vehicleOptions.find((option) => option.name === car)?.price || 0;
  const dnfPenaltyCap = selectedCarValue > 0 ? selectedCarValue / 2 : undefined;

  const proposalValue = useMemo(() => {
    const initial = Number(proposal.initial_money || 0);
    const monthly = Number(proposal.monthly_payment || 0) * 12;
    const bonuses = Number(proposal.result_bonus || 0) * 3;
    const penalties = Number(proposal.dnf_penalty || 0) * 2;
    return initial
      + monthly
      + bonuses
      - penalties
      + (proposal.gear ? 3000 : 0)
      + (car !== 'No car included' || proposal.car ? selectedCarValue || 17000 : 0)
      + (proposal.maintenance ? 5000 : 0)
      + (proposal.entry_fees ? 2500 : 0);
  }, [proposal, selectedCarValue, car]);

  const sponsorOfferValue = Number(state.sponsor_offer_value || 0);
  const playerWalkaway = Number(state.player_walkaway || 0);
  const sponsorWalkaway = Number(state.sponsor_walkaway || 0);
  const sponsorFlexibility = sponsorWalkaway > 0
    ? sponsorOfferValue / sponsorWalkaway > 0.9 ? 'Limited' : sponsorOfferValue / sponsorWalkaway > 0.75 ? 'Moderate' : 'Room to improve'
    : 'Unknown';
  const sponsorGoal = state.sponsor_brand === 'vehicle maintenance'
    ? 'They want visible, reliable racing that puts their vehicle-support brand in front of other drivers.'
    : state.sponsor_brand === 'hospitality'
      ? 'They want positive race-weekend visibility and a driver who represents their brand well.'
      : `They want visibility and positive results from your ${state.race_tier}-level racing.`;

  const applyResponse = (nextState: SponsorNegotiationState, gameState: GameState) => {
    const mergedState = { ...state, ...nextState };
    setState(mergedState);
    onGameState(gameState);
    setProposal(nextState.proposal || {});
    setTarget(nextState.selected_target || target);
    setCar(nextState.selected_car || car);
    setError(nextState.error || '');
  };

  const act = async (action: Record<string, unknown>) => {
    setBusy(true);
    setError('');
    try {
      const response = await sponsorNegotiationAction(action);
      applyResponse(response.state, response.game_state);
    } catch (caught) {
      setError(String(caught));
    } finally {
      setBusy(false);
    }
  };

  const selectCar = (nextCar: string) => {
    setCar(nextCar);
    void act({
      action: 'select_car',
      car_name: nextCar,
      car_object_id: vehicleOptions.find((option) => option.name === nextCar)?.id || '',
    });
  };

  const close = async () => {
    try {
      await closeSponsorNegotiation();
    } finally {
      onClose();
    }
  };

  return (
    <div style={styles.overlay} onClick={() => void close()}>
      <section style={styles.modal} onClick={(event) => event.stopPropagation()}>
        <header style={styles.header}>
          <div>
            <span style={styles.eyebrow}>TTRPG ENGINE / DRIVER SERVICES</span>
            <h2 style={styles.title}>Fund your racing</h2>
          </div>
          <div style={styles.tier}>{state.sponsor_tier.toUpperCase()} / {state.sponsor_brand || 'PARTNERSHIP'}</div>
        </header>
        {error && <p role="alert" style={styles.error}>{error}</p>}
        <div style={styles.columns}>
          <section style={styles.panel}>
            <h3 style={styles.sectionTitle}>{state.sponsor_name}</h3>
            <p style={styles.dialogue}>{state.sponsor_dialogue}</p>
            <div style={styles.metrics}>
              <Metric label="Why they are interested" value={`${Number(state.attraction_score || 0).toFixed(0)}% fit`} />
              <Metric label="Racing reach" value={`${state.race_tier} level`} />
              <Metric label="Conversation" value={`Round ${String(state.round || 0)}`} />
              <Metric label="Status" value={state.status === 'BELOW_RESERVATION' ? 'Needs more value' : state.status} />
            </div>
            <NegotiationMeter
              label="Your negotiating position"
              value={Number(state.player_leverage || 0)}
              maximum={Number(state.player_leverage_max || 100)}
              tone="success"
            />
            <NegotiationMeter
              label="Sponsor confidence"
              value={Number(state.sponsor_skepticism || 0)}
              maximum={Number(state.sponsor_skepticism_max || 100)}
              tone="warning"
            />
            <p style={state.status === 'REJECTED' ? styles.rejectedLog : styles.log}>
              {state.final_log || state.last_action_log || ''}
            </p>
          </section>
          <aside style={styles.panel}>
            <h3 style={styles.sectionTitle}>Sponsor brief</h3>
            <p>{sponsorGoal}</p>
            <p style={styles.muted}>{state.objection}</p>
            <div style={styles.metrics}>
              <Metric label="Their current offer" value={`£${sponsorOfferValue.toLocaleString()}`} />
              <Metric label="Sponsor flexibility" value={sponsorFlexibility} />
              <Metric label="Your minimum deal" value={`£${playerWalkaway.toLocaleString()}`} />
              <Metric
                label="Offer expiry"
                value={state.proposal_expires ? String(state.proposal_expires) : 'Open negotiation'}
              />
            </div>
            <p style={styles.muted}>
              Manager contribution: {state.manager_level
                ? `${state.manager_level === 1 ? 'regional' : state.manager_level === 2 ? 'national UK' : 'international'} manager support is active; higher leverage and better sponsor access`
                : 'no manager support; negotiate directly'}
            </p>
            {Number(state.manager_commission_percent || 0) > 0 && (
              <p style={styles.muted}>
                Manager commission: {Math.round(Number(state.manager_commission_percent || 0) * 100)}%
                of the sponsor&apos;s gross £{Number(state.sponsor_budget_gross || 0).toLocaleString()}
                budget (£{Number(state.manager_commission || 0).toLocaleString()}) is paid by the sponsor.
                Your package is capped by the remaining £{Number(state.sponsor_budget || 0).toLocaleString()}.
              </p>
            )}
            {(state.scope_penalty || 0) > 0 && (
              <p style={styles.notice}>
                Out-of-band assignment: manager influence is reduced by {Math.round((state.scope_penalty || 0) * 100)}%.
              </p>
            )}
            <p style={styles.muted}>Your deal must cover at least your minimum acceptable value. The sponsor&apos;s exact limit is not revealed.</p>
            {state.applies_next_year && (
              <p style={styles.notice}>
                This agreement applies from next year ({activationDate}).
                Any included car is unavailable until then.
              </p>
            )}
            {state.agreement && <p style={styles.success}>Agreement signed. Close this panel to return to the game.</p>}
          </aside>
        </div>
        <div style={styles.toolbar}>
          <span style={styles.toolbarLabel}>
            Sponsorship period
            <strong>{state.scope === 'career' ? 'Career / factory programme' : state.scope}</strong>
          </span>
          {state.selected_target && (
            <span style={styles.toolbarLabel}>
              Racing opportunity
              <strong>{state.selected_target}</strong>
            </span>
          )}
          <span style={styles.manager}>{state.manager_level ? `MANAGER · ${state.manager_level === 1 ? 'REGIONAL' : state.manager_level === 2 ? 'NATIONAL UK' : 'INTERNATIONAL'}` : 'NO MANAGER'}</span>
        </div>
         <section style={{
           ...styles.panel,
           ...styles.packagePanel,
           ...(state.status === 'SIGNED' ? styles.signed : {}),
           ...(state.status === 'REJECTED' ? styles.rejected : {}),
           ...(state.status === 'BELOW_RESERVATION' ? styles.needsValue : {}),
         }}>
           <div style={styles.contractPaper}>
             <p><strong>{state.sponsor_name}</strong> agrees to sponsor <strong>{playerName}</strong> for <strong>{state.selected_target || (state.scope === 'career' ? 'the career programme' : state.scope)}</strong>.</p>
             <p>As agreed, <strong>{state.sponsor_name}</strong> will provide:</p>
             <ul style={styles.contractList}>
               <li>Vehicle: <select value={car} disabled={busy || terminal || (state.scope !== 'year' && state.scope !== 'career' && !target)} onChange={(event) => selectCar(event.target.value)}><option value="No car included">No car included</option>{vehicleOptions.map((option) => <option key={option.id} value={option.name}>{option.name}</option>)}</select></li>
               <li>Maintenance for the car: <input type="checkbox" checked={Boolean(proposal.maintenance)} disabled={busy || terminal} onChange={(event) => setProposal((current) => ({ ...current, maintenance: event.target.checked }))} /></li>
               <li>Race gear needed: <input type="checkbox" checked={Boolean(proposal.gear)} disabled={busy || terminal} onChange={(event) => setProposal((current) => ({ ...current, gear: event.target.checked }))} /></li>
               <li>Event(s) entry fees: <input type="checkbox" checked={Boolean(proposal.entry_fees)} disabled={busy || terminal} onChange={(event) => setProposal((current) => ({ ...current, entry_fees: event.target.checked }))} /></li>
               <li>Upfront amount: <input type="number" min="0" step="25" value={Number(proposal.initial_money || 0)} disabled={busy || terminal} onChange={(event) => setProposal((current) => ({ ...current, initial_money: Number(event.target.value || 0) }))} /></li>
               <li>Monthly salary: <input type="number" min="0" step="25" value={Number(proposal.monthly_payment || 0)} disabled={busy || terminal || !['year', 'career'].includes(state.scope)} onChange={(event) => setProposal((current) => ({ ...current, monthly_payment: Number(event.target.value || 0) }))} /></li>
             </ul>
             <p>This agreement depends on the following:</p>
             <ul style={styles.contractList}>
               <li>{playerName} will receive a bonus of <input type="number" min="0" step="25" value={Number(proposal.result_bonus || 0)} disabled={busy || terminal} onChange={(event) => setProposal((current) => ({ ...current, result_bonus: Number(event.target.value || 0) }))} /> for each event won.</li>
               <li>{playerName} will receive a monetary penalty of <input type="number" min="0" step="25" max={dnfPenaltyCap} value={Number(proposal.dnf_penalty || 0)} disabled={busy || terminal} onChange={(event) => setProposal((current) => ({ ...current, dnf_penalty: dnfPenaltyCap !== undefined ? Math.min(Number(event.target.value || 0), dnfPenaltyCap) : Number(event.target.value || 0) }))} /> for each event failed to finish.</li>
             </ul>
             {dnfPenaltyCap !== undefined && <small>Maximum DNF penalty: £{dnfPenaltyCap.toLocaleString()}</small>}
           </div>
           <p style={styles.total}>Estimated deal value: £{proposalValue.toLocaleString()} <span style={styles.muted}>(cash, support, bonuses and expected costs)</span></p>
          <div style={styles.actions}>
            <button
              type="button"
              disabled={busy || terminal}
              onClick={() => void act({
                action: 'counter_proposal',
                car_object_id: vehicleOptions.find((option) => option.name === car)?.id || '',
                proposal: { ...proposal, car: car !== 'No car included' },
              })}
            >
              {state.cold_call ? 'Send proposal' : 'Send counter-proposal'}
            </button>
            <button
              type="button"
              disabled={busy || terminal || !proposalSent}
              onClick={() => void act({ action: 'accept_proposal' })}
            >
              Accept current offer
            </button>
            <button
              type="button"
              disabled={busy || terminal}
              onClick={() => void act({ action: 'walk_away' })}
            >
              Walk away
            </button>
            <button type="button" disabled={busy} onClick={() => void close()}>Close</button>
          </div>
        </section>
      </section>
    </div>
  );
};

const Metric: React.FC<{ label: string; value: string }> = ({ label, value }) => (
  <div style={styles.metric}>
    <small>{label}</small>
    <strong>{value}</strong>
  </div>
);

const NegotiationMeter: React.FC<{
  label: string;
  value: number;
  maximum: number;
  tone: 'success' | 'warning';
}> = ({ label, value, maximum, tone }) => {
  const safeMaximum = Math.max(1, maximum);
  const percentage = Math.max(0, Math.min(100, (value / safeMaximum) * 100));
  return (
    <div style={styles.meter}>
      <div style={styles.meterHeader}>
        <span>{label}</span>
        <span>{Math.round(value)} / {Math.round(safeMaximum)}</span>
      </div>
      <div
        style={styles.meterTrack}
        aria-label={`${label}: ${Math.round(value)} of ${Math.round(safeMaximum)}`}
      >
        <div
          style={{
            ...styles.meterFill,
            width: `${percentage}%`,
            background: tone === 'success' ? '#8ed081' : '#fff59d',
          }}
        />
      </div>
    </div>
  );
};

const styles: Record<string, React.CSSProperties> = {
  overlay: { position: 'fixed', inset: 0, zIndex: 3000, display: 'grid', placeItems: 'center', padding: '1rem', background: 'rgb(0 0 0 / 76%)', backdropFilter: 'blur(4px)' },
  modal: { width: 'min(980px, 96vw)', maxHeight: '94vh', overflowY: 'auto', padding: '1.25rem', background: 'rgb(15 17 20 / 98%)', border: '1px solid #737b82', color: '#f3f4f5', boxShadow: '0 24px 60px rgb(0 0 0 / 55%)' },
  header: { display: 'flex', justifyContent: 'space-between', alignItems: 'end', gap: '1rem', borderBottom: '1px solid #e5232b', paddingBottom: '0.8rem' },
  eyebrow: { color: '#aeb4b9', fontSize: '0.85rem', letterSpacing: '0.14em' },
  title: { margin: '0.15rem 0 0', fontSize: '1.8rem' },
  tier: { color: '#fff59d', fontSize: '1.05rem' },
  toolbar: { display: 'flex', flexWrap: 'wrap', alignItems: 'end', gap: '0.75rem', margin: '1rem 0', padding: '0.8rem', border: '1px solid #3b4045', background: '#111316' },
  toolbarLabel: { display: 'grid', gap: '0.3rem', color: '#d4d7da' },
  manager: { marginLeft: 'auto', color: '#aeb4b9' },
  columns: { display: 'grid', gridTemplateColumns: 'minmax(0, 1.3fr) minmax(240px, 0.7fr)', gap: '1rem' },
  panel: { padding: '1rem', background: '#111316', border: '1px solid #3b4045' },
  sectionTitle: { marginTop: 0 },
  dialogue: { minHeight: '3.5rem', color: '#d4d7da' },
  metrics: { display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: '0.65rem' },
  metric: { borderLeft: '3px solid #e5232b', background: '#1c2024', padding: '0.65rem 0.75rem' },
  meter: { marginTop: '0.8rem' },
  meterHeader: { display: 'flex', justifyContent: 'space-between', color: '#aeb4b9', fontSize: '0.85rem', marginBottom: '0.3rem' },
  meterTrack: { height: '0.55rem', overflow: 'hidden', background: '#2b3035', border: '1px solid #3b4045' },
  meterFill: { height: '100%', transition: 'width 180ms ease' },
  log: { minHeight: '2rem', marginBottom: 0, borderTop: '1px solid #3b4045', paddingTop: '0.75rem', color: '#aeb4b9', whiteSpace: 'pre-wrap' },
  rejectedLog: { minHeight: '2rem', marginBottom: 0, borderTop: '1px solid #ff5960', paddingTop: '0.75rem', color: '#ff5960', fontSize: '1.2rem', fontWeight: 700, whiteSpace: 'pre-wrap' },
  muted: { color: '#aeb4b9' },
  notice: { border: '1px solid #d6b85a', background: '#2b2613', padding: '0.7rem', color: '#fff59d' },
  success: { color: '#b9f0ab' },
  error: { border: '1px solid #ff5960', background: '#3a1518', padding: '0.7rem', color: '#fff' },
  packagePanel: { marginTop: '1rem' },
  contractPaper: {
    padding: '1.4rem 1.6rem',
    background: '#F3E4C7',
    color: '#5A3925',
    border: '1px solid #C5A477',
    boxShadow: '0 5px 14px rgb(0 0 0 / 24%)',
    fontFamily: '"Segoe Print", "Bradley Hand", "Comic Sans MS", cursive',
    lineHeight: 1.55,
  },
  contractList: { margin: '0.5rem 0 1rem', paddingLeft: '1.5rem' },
  packageHeading: { display: 'flex', justifyContent: 'space-between', alignItems: 'start', gap: '1rem' },
  offerBox: { minWidth: '180px', padding: '0.65rem 0.8rem', border: '1px solid #fff59d', background: '#2b2613', color: '#fff59d' },
  comparisonRow: { display: 'flex', justifyContent: 'space-between', gap: '1rem', margin: '0.8rem 0', padding: '0.65rem 0.75rem', borderLeft: '3px solid #8ed081', background: '#18231a', color: '#d4d7da' },
  signed: { borderColor: '#8ed081', boxShadow: '0 0 22px rgb(71 170 85 / 18%)' },
  rejected: { borderColor: '#ff5960', boxShadow: '0 0 22px rgb(255 89 96 / 18%)' },
  needsValue: { borderColor: '#fff59d', boxShadow: '0 0 22px rgb(255 245 157 / 12%)' },
  packageGrid: { display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: '0.7rem 1rem' },
  field: { display: 'grid', gridTemplateColumns: '1fr auto', gap: '0.35rem', alignItems: 'center', color: '#d4d7da' },
  counter: { gridColumn: '1 / -1', color: '#fff59d' },
  total: { color: '#aeb4b9' },
  actions: { display: 'flex', flexWrap: 'wrap', gap: '0.7rem' },
};
