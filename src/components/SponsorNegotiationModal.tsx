import React, { useEffect, useMemo, useState } from 'react';
import {
  closeSponsorNegotiation,
  listSponsors,
  sponsorNegotiationAction,
  type SponsorNegotiationState,
} from '../services/tauriApi';
import type { GameState } from '../types/game';
import { formatShortCalendarDay } from '../utils/calendar';
import { loadCachedDatasetAsset } from '../services/datasetAssetCache';
import { datasetAssetPath } from '../utils/assets';

interface SponsorNegotiationModalProps {
  initialState: SponsorNegotiationState;
  playerName: string;
  daysPerYear: number;
  currentDay: number;
  calendarLabels: Record<string, string>;
  sponsorLogoPath?: string;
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
  currentDay,
  calendarLabels,
  sponsorLogoPath,
  onGameState,
  onClose,
}) => {
  const [state, setState] = useState(initialState);
  const [proposal, setProposal] = useState<Proposal>(initialState.proposal || {});
  const [target, setTarget] = useState(initialState.selected_target || '');
  const [car, setCar] = useState(initialState.selected_car || 'No car included');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [logoSrc, setLogoSrc] = useState('');
  const [draftDirty, setDraftDirty] = useState(false);
  const terminal = ['SIGNED', 'REJECTED', 'BANNED'].includes(state.status);
  const activationDate = state.activation_day
    ? formatShortCalendarDay(state.activation_day, daysPerYear, calendarLabels)
    : 'the first day';
  const proposalSent = state.cold_call ? state.round > 0 : true;
  const expiryDay = Number(state.proposal_expires || 0);
  const daysRemaining = expiryDay > 0 ? Math.max(0, expiryDay - currentDay) : null;
  const vehicleOptions = state.vehicle_options || [];
  const selectedCarValue = vehicleOptions.find((option) => option.name === car)?.price || 0;
  const dnfPenaltyCap = selectedCarValue > 0 ? selectedCarValue / 2 : undefined;
  const editableProposal = useMemo<Proposal>(() => ({
    initial_money: Number(proposal.initial_money || 0),
    monthly_payment: Number(proposal.monthly_payment || 0),
    maintenance: Boolean(proposal.maintenance),
    entry_fees: Boolean(proposal.entry_fees),
    gear: Boolean(proposal.gear),
    result_bonus: Number(proposal.result_bonus || 0),
    dnf_penalty: Number(proposal.dnf_penalty || 0),
    car: car !== 'No car included',
  }), [proposal, car]);

  const proposalValue = useMemo(() => {
    const initial = Number(editableProposal.initial_money || 0);
    const monthly = Number(editableProposal.monthly_payment || 0) * 12;
    const bonuses = Number(editableProposal.result_bonus || 0) * 3;
    const penalties = Number(editableProposal.dnf_penalty || 0) * 2;
    return initial
      + monthly
      + bonuses
      - penalties
      + (editableProposal.gear ? 3000 : 0)
      + (editableProposal.car ? selectedCarValue || 17000 : 0)
      + (editableProposal.maintenance ? 5000 : 0)
      + (editableProposal.entry_fees ? 2500 : 0);
  }, [editableProposal, selectedCarValue]);

  const lastResponseProposal = state.proposal || {};
  const proposalChanged = [
    'initial_money', 'monthly_payment', 'maintenance', 'entry_fees',
    'gear', 'result_bonus', 'dnf_penalty', 'car',
  ].some((key) => editableProposal[key] !== lastResponseProposal[key]);
  const draftChanged = draftDirty || proposalChanged;

  const sponsorOfferValue = Number(state.sponsor_offer_value || 0);
  const playerWalkaway = Number(state.player_walkaway || 0);
  const sponsorWalkaway = Number(state.sponsor_walkaway || 0);
  const sponsorFlexibility = sponsorWalkaway > 0
    ? sponsorOfferValue / sponsorWalkaway > 0.9 ? 'Limited' : sponsorOfferValue / sponsorWalkaway > 0.75 ? 'Moderate' : 'Room to improve'
    : 'Unknown';
  useEffect(() => {
    let cancelled = false;
    setLogoSrc('');
    const loadLogo = async () => {
      let path = sponsorLogoPath?.trim() || '';
      if (!path && state.sponsor_id) {
        try {
          const sponsors = await listSponsors();
          path = sponsors.find((sponsor) => sponsor.id === state.sponsor_id)?.logo_image_path?.trim() || '';
        } catch {
          path = '';
        }
      }
      if (!path || cancelled) return;
      return loadCachedDatasetAsset(datasetAssetPath(path));
    };
    loadLogo()
      .then((src) => { if (!cancelled) setLogoSrc(src); })
      .catch(() => { if (!cancelled) setLogoSrc(''); });
    return () => { cancelled = true; };
  }, [sponsorLogoPath]);

  const applyResponse = (nextState: SponsorNegotiationState, gameState: GameState, proposalSubmitted = false) => {
    const mergedState = { ...state, ...nextState };
    setState(mergedState);
    onGameState(gameState);
    // Terminal/error responses may omit proposal. Keep the player's draft so
    // a rejected counter-proposal does not erase the controls they just set.
    setProposal((current) => {
      const returnedProposal = nextState.proposal;
      return returnedProposal && Object.keys(returnedProposal).length > 0
        ? returnedProposal
        : current;
    });
    if (proposalSubmitted) setDraftDirty(false);
    setTarget(nextState.selected_target || target);
    setCar(nextState.selected_car || car);
    setError(nextState.error || '');
  };

  const act = async (action: Record<string, unknown>) => {
    setBusy(true);
    setError('');
    try {
      const response = await sponsorNegotiationAction(action);
      applyResponse(response.state, response.game_state, action.action === 'counter_proposal' || action.action === 'accept_proposal');
    } catch (caught) {
      setError(String(caught));
    } finally {
      setBusy(false);
    }
  };

  const selectCar = (nextCar: string) => {
    setDraftDirty(true);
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
            <h2 style={styles.title}>Fund your racing</h2>
          </div>
        </header>
        {error && (
          <div role="alert" style={styles.error}>
            <p style={{ margin: 0 }}>{error}</p>
            {typeof state.proposal_value === 'number' && (
              <small>Backend-calculated package value: £{Number(state.proposal_value).toLocaleString()}</small>
            )}
          </div>
        )}
        <section style={{
          ...styles.contractArea,
          ...(state.status === 'SIGNED' ? styles.signed : {}),
          ...(state.status === 'REJECTED' ? styles.rejected : {}),
          ...(state.status === 'BELOW_RESERVATION' ? styles.needsValue : {}),
        }}>
          <div style={styles.contractHeader}>
            <div>
              <h3 style={styles.paperTitle}>{state.sponsor_name}</h3>
              <span style={styles.contractKicker}>{state.sponsor_tier.toUpperCase()} / {state.sponsor_brand || 'PARTNERSHIP'}</span>
            </div>
            <div style={styles.logoColumn}>
              {logoSrc ? <img src={logoSrc} alt={`${state.sponsor_name} logo`} style={styles.sponsorLogo} /> : <span style={styles.logoFallback}>{state.sponsor_name.slice(0, 2).toUpperCase()}</span>}
              <strong>{daysRemaining === null ? 'Open negotiation' : `${daysRemaining} day${daysRemaining === 1 ? '' : 's'} left`}</strong>
            </div>
          </div>
          <div style={styles.contractPaper}>
            <p><strong>{state.sponsor_name}</strong> agrees to sponsor <strong>{playerName}</strong> for <strong>{state.selected_target || (state.scope === 'career' ? 'the career programme' : state.scope)}</strong>{state.applies_next_year ? <> starting next <strong>{activationDate}</strong></> : null}.</p>
            <p><strong>{state.sponsor_name}</strong> will provide:</p>
            <ul style={styles.contractList}>
              <li>Vehicle: <select value={car} disabled={busy || terminal || (state.scope !== 'year' && state.scope !== 'career' && !target)} onChange={(event) => selectCar(event.target.value)}><option value="No car included">No car included</option>{vehicleOptions.map((option) => <option key={option.id} value={option.name}>{option.name}</option>)}</select></li>
              <li>Maintenance for the car: <input type="checkbox" checked={Boolean(proposal.maintenance)} disabled={busy || terminal} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, maintenance: event.target.checked })); }} /></li>
              <li>Race gear needed: <input type="checkbox" checked={Boolean(proposal.gear)} disabled={busy || terminal} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, gear: event.target.checked })); }} /></li>
              <li>Event(s) entry fees: <input type="checkbox" checked={Boolean(proposal.entry_fees)} disabled={busy || terminal} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, entry_fees: event.target.checked })); }} /></li>
              <li>Upfront amount: <input type="number" min="0" step="25" value={Number(proposal.initial_money || 0)} disabled={busy || terminal} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, initial_money: Number(event.target.value || 0) })); }} /></li>
              <li>Monthly salary: <input type="number" min="0" step="25" value={Number(proposal.monthly_payment || 0)} disabled={busy || terminal || !['year', 'career'].includes(state.scope)} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, monthly_payment: Number(event.target.value || 0) })); }} /></li>
            </ul>
            <p>This agreement depends on the following:</p>
            <ul style={styles.contractList}>
              <li>{playerName} will receive a bonus of <input type="number" min="0" step="25" value={Number(proposal.result_bonus || 0)} disabled={busy || terminal} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, result_bonus: Number(event.target.value || 0) })); }} /> for each event won.</li>
              <li>{playerName} will receive a monetary penalty of <input type="number" min="0" step="25" max={dnfPenaltyCap} value={Number(proposal.dnf_penalty || 0)} disabled={busy || terminal} onChange={(event) => { setDraftDirty(true); setProposal((current) => ({ ...current, dnf_penalty: dnfPenaltyCap !== undefined ? Math.min(Number(event.target.value || 0), dnfPenaltyCap) : Number(event.target.value || 0) })); }} /> for each event failed to finish.</li>
            </ul>
            {dnfPenaltyCap !== undefined && <small>Maximum DNF penalty: £{dnfPenaltyCap.toLocaleString()}</small>}
          </div>
          {(state.scope_penalty || 0) > 0 && <p style={styles.notice}>Out-of-band assignment: manager influence is reduced by {Math.round((state.scope_penalty || 0) * 100)}%.</p>}
        </section>
        <section style={styles.dealBar} aria-label="Deal quality">
          <span><small>My minimum</small><strong>£{playerWalkaway.toLocaleString()}</strong></span>
          <span style={styles.dealCurrent}><small>Deal</small><strong>£{proposalValue.toLocaleString()}</strong></span>
          <span><small>Sponsor potential</small><strong>{sponsorFlexibility}</strong></span>
        </section>
        <section style={styles.detailsArea}>
          <div style={styles.metrics}>
            <Metric label="Fit" value={`${Number(state.attraction_score || 0).toFixed(0)}%`} />
            {Number(state.manager_commission_percent || 0) > 0 && (
              <p style={styles.managerCommission}>
                {state.manager_level === 1 ? 'Regional' : state.manager_level === 2 ? 'National UK' : 'International'} Manager&apos;s commission: £{Math.round(proposalValue * Number(state.manager_commission_percent || 0)).toLocaleString()} ({Math.round(Number(state.manager_commission_percent || 0) * 100)}%)
              </p>
            )}
          </div>
          <NegotiationMeter label="Negotiation position" value={Number(state.player_leverage || 0)} maximum={Number(state.player_leverage_max || 100)} tone="success" />
          <NegotiationMeter label="Sponsor confidence" value={Number(state.sponsor_skepticism || 0)} maximum={Number(state.sponsor_skepticism_max || 100)} tone="warning" />
          <p style={state.status === 'REJECTED' ? styles.rejectedLog : styles.log}>{state.final_log || state.last_action_log || ''}</p>
          {state.agreement && <p style={styles.success}>Agreement signed. Close this panel to return to the game.</p>}
        </section>
        <section style={styles.actionArea}>
          <div style={styles.actions}>
            <button
              type="button"
              disabled={busy || terminal}
              onClick={() => void act({
                action: 'counter_proposal',
                car_object_id: vehicleOptions.find((option) => option.name === car)?.id || '',
                proposal: editableProposal,
              })}
            >
              {state.cold_call ? 'Send proposal' : 'Send counter-proposal'}
            </button>
            <button
              type="button"
              disabled={busy || terminal || !proposalSent || draftChanged}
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
  contractArea: { marginTop: '1rem', padding: '1rem', background: '#F3E4C7', color: '#5A3925', border: '1px solid #C5A477', boxShadow: '0 5px 14px rgb(0 0 0 / 24%)' },
  contractHeader: { display: 'flex', justifyContent: 'space-between', gap: '1rem', alignItems: 'start', paddingBottom: '0.8rem', borderBottom: '1px solid #b49770' },
  contractKicker: { color: '#755437', fontSize: '0.72rem', letterSpacing: '0.12em' },
  paperTitle: { margin: '0.3rem 0', color: '#5A3925', fontFamily: 'Georgia, serif', fontSize: '1.5rem' },
  logoColumn: { minWidth: '120px', display: 'grid', justifyItems: 'center', gap: '0.35rem', color: '#5A3925', fontSize: '0.8rem', textAlign: 'center' },
  sponsorLogo: { width: '180px', height: '51px', aspectRatio: '512 / 144', objectFit: 'contain', background: '#fff', border: '1px solid #C5A477', padding: '0.25rem' },
  logoFallback: { display: 'grid', placeItems: 'center', width: '180px', height: '51px', aspectRatio: '512 / 144', background: '#e2c89b', border: '1px solid #C5A477', color: '#5A3925', fontSize: '1.5rem', fontWeight: 700 },
  contractIntro: { display: 'grid', gridTemplateColumns: 'minmax(0, 1.25fr) minmax(260px, 0.75fr)', gap: '1rem', margin: '0.9rem 0', padding: '0.85rem', background: '#F3E4C7', color: '#5A3925', border: '1px solid #C5A477' },
  paperHeading: { margin: '0 0 0.35rem', fontFamily: 'Georgia, serif' },
  contractFacts: { display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: '0.5rem' },
  contractNote: { color: '#755437', fontSize: '0.88rem' },
  managerCommission: { alignSelf: 'center', margin: 0, color: '#d4d7da', fontSize: '0.88rem' },
  dealBar: { display: 'grid', gridTemplateColumns: '1fr auto 1fr', alignItems: 'center', gap: '1rem', marginTop: '0.8rem', padding: '0.75rem 1rem', background: '#18231a', border: '1px solid #55785a', color: '#d4d7da' },
  dealCurrent: { padding: '0.35rem 1.2rem', borderLeft: '1px solid #8ed081', borderRight: '1px solid #8ed081', color: '#fff' },
  detailsArea: { marginTop: '0.8rem', padding: '1rem', background: '#111316', border: '1px solid #3b4045' },
  actionArea: { marginTop: '0.8rem', padding: '1rem', background: '#111316', border: '1px solid #3b4045' },
  packagePanel: { marginTop: '1rem' },
  contractPaper: {
    padding: '1.4rem 1.6rem',
    background: '#F3E4C7',
    color: '#5A3925',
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
