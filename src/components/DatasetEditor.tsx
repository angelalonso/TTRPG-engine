import { useEffect, useMemo, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ConfirmModal } from './ConfirmModal';
import {
  getDatasetEditorCatalog,
  loadDatasetAsset,
  deleteDatasetEntry,
  saveDatasetCar,
  saveDatasetChampionship,
  saveDatasetJob,
  saveDatasetVenture,
  saveDatasetSponsor,
  saveDatasetProgressionEdge,
  saveDatasetProgressionLayout,
  saveDatasetProgressionEdgesDraft,
  applyDatasetProgressionDraft,
  saveDatasetRace,
  listDatasetAddons,
  importDatasetAddon,
  selectDatasetAddonArchive,
  type DatasetAddonInfo,
  type DatasetCarRequest,
  type DatasetChampionshipRequest,
  type DatasetEditorCar,
  type DatasetEditorCatalog,
  type DatasetEditorRound,
  type DatasetEditorProgressionEdge,
  type DatasetEditorProgressionLayout,
  type DatasetEditorChampionship,
  type DatasetEditorRace,
  type DatasetEditorJob,
  type DatasetJobRequest,
  type DatasetVentureRequest,
  type DatasetEditorSponsor,
  type DatasetSponsorRequest,
  type DatasetProgressionEdgeRequest,
  type DatasetRaceRequest,
} from '../services/tauriApi';

type FormState = {
  name: string;
  price: string;
  weight_kg: string;
  max_power_hp: string;
  trailer_id: string;
};

type CostValues = Record<string, string>;
type RaceForm = {
  event_type: string;
  name: string;
  day_of_year: string;
  entry_fee: string;
  reward_pool: string;
  tags: string;
  required_license_id: string;
  required_object_ids: string;
  quest_id: string;
  position_rewards: RewardRow[];
  description: string;
  venue_name: string;
  race_class: string;
  qualifying_sessions: string;
  race_distance_laps: string;
  start_grid: string;
  opponent_count: string;
};
type ChampionshipForm = {
  name: string;
  join_fee: string;
  required_license_id: string;
  championship_rewards: RewardRow[];
  level: string;
  description: string;
  rounds: DatasetEditorRound[];
};
type JobForm = {
  name: string;
  success_rate: string;
  attempt_stamina: string;
  workday_stamina: string;
  payout: string;
  payout_freq_type: string;
  payout_freq: string;
  payout_freq_unit: string;
  tags: string;
  description: string;
};
type VentureForm = Omit<JobForm, 'workday_stamina'> & {
  activity_type: 'trade' | 'finance';
  repayment_amount: string;
  repayment_interval: string;
  repayment_interval_unit: string;
  repayment_max_payments: string;
};
type SponsorForm = {
  name: string;
  tier: string;
  interested_race_tiers: string;
  preferred_categories: string;
  base_cash: string;
  monthly_payment: string;
  repair_value: string;
  brand: string;
  minimum_xp: string;
  required_license_id: string;
  requires_manager: boolean;
  feeder_win_required: boolean;
  maximum_feeder_level: string;
  feeder_championship_id: string;
  feeder_car_object_id: string;
  feeder_position_car_object_ids: string;
  target_championship_id: string;
  target_car_object_id: string;
  renewal_top_position: string;
};
type ProgressionEdgeForm = Omit<DatasetProgressionEdgeRequest, 'dataset_path' | 'edit_id' | 'id' | 'minimum_position' | 'priority'> & {
  minimum_position: string;
  priority: string;
};
type RewardRow = {
  position: string;
  amount: string;
};

const COST_RATES = [
  ['tires', 'Tires', 0.025],
  ['oil', 'Oil', 0.0075],
  ['engine', 'Engine rebuild', 0.12],
  ['gearbox', 'Gearbox rebuild', 0.08],
  ['brakes', 'Brakes', 0.03],
  ['cosmetic', 'Cosmetic repair', 0.01],
  ['bolt_on', 'Bolt-on repair', 0.06],
  ['factory', 'Factory rebuild', 0.2],
] as const;

const emptyForm: FormState = {
  name: '',
  price: '',
  weight_kg: '',
  max_power_hp: '',
  trailer_id: '',
};
const emptyRaceForm: RaceForm = {
  event_type: 'race', name: '', day_of_year: '', entry_fee: '', reward_pool: '', tags: 'race',
  required_license_id: '', required_object_ids: '', quest_id: '', position_rewards: [], description: '',
  venue_name: '', race_class: '', qualifying_sessions: '1', race_distance_laps: '10',
  start_grid: 'Rolling', opponent_count: '19',
};
const emptyChampionshipForm: ChampionshipForm = {
  name: '', join_fee: '', required_license_id: '', championship_rewards: [],
  level: '1', description: '', rounds: [],
};
const emptyJobForm: JobForm = {
  name: '', success_rate: '0.5', attempt_stamina: '20', workday_stamina: '20',
  payout: '0', payout_freq_type: 'once', payout_freq: '0', payout_freq_unit: 'day',
  tags: 'activity', description: '',
};
const emptyVentureForm: VentureForm = {
  activity_type: 'trade',
  name: '', success_rate: '0.5', attempt_stamina: '2', payout: '0',
  payout_freq_type: 'once', payout_freq: '0', payout_freq_unit: 'day',
  tags: 'activity;trade', description: '',
  repayment_amount: '0', repayment_interval: '0', repayment_interval_unit: 'month',
  repayment_max_payments: '0',
};
const emptySponsorForm: SponsorForm = {
  name: '', tier: 'local', interested_race_tiers: 'local', preferred_categories: 'race;championship;year',
  base_cash: '0', monthly_payment: '0', repair_value: '0', brand: '', minimum_xp: '0',
  required_license_id: '', requires_manager: false,
  feeder_win_required: false, maximum_feeder_level: '0',
  feeder_championship_id: '', feeder_car_object_id: '', feeder_position_car_object_ids: '',
  target_championship_id: '', target_car_object_id: '', renewal_top_position: '0',
};
const emptyProgressionEdgeForm: ProgressionEdgeForm = {
  source_id: '', target_id: '', edge_type: 'promotion', minimum_position: '0',
  priority: '50', reason: '', required_tags: '', blocked_tags: '', car_used: '',
};
const PLACEHOLDER_PREVIEW = 'data:image/svg+xml,%3Csvg xmlns="http://www.w3.org/2000/svg" width="800" height="600" viewBox="0 0 800 600"%3E%3Crect width="800" height="600" fill="%23263238"/%3E%3Ctext x="400" y="310" text-anchor="middle" fill="%23ECEFF1" font-family="sans-serif" font-size="32"%3EPLACEHOLDER IMAGE%3C/text%3E%3C/svg%3E';

const progressionEdgeBaseId = (sourceId: string, targetId: string) =>
  `${sourceId}_to_${targetId}`
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_+|_+$/g, '');

const nextProgressionEdgeId = (
  edges: DatasetEditorProgressionEdge[],
  sourceId: string,
  targetId: string,
) => {
  const base = progressionEdgeBaseId(sourceId, targetId) || 'progression_edge';
  if (!edges.some((edge) => edge.id === base)) return base;
  let suffix = 2;
  while (edges.some((edge) => edge.id === `${base}_${suffix}`)) suffix += 1;
  return `${base}_${suffix}`;
};

const mixHexColor = (hex: string, amount: number) => {
  const normalized = hex.replace('#', '');
  if (!/^[0-9a-f]{6}$/i.test(normalized)) return hex;
  const value = Number.parseInt(normalized, 16);
  const mix = (channel: number) => Math.round(
    amount >= 0
      ? channel + (255 - channel) * amount
      : channel + channel * amount,
  );
  const red = mix((value >> 16) & 255);
  const green = mix((value >> 8) & 255);
  const blue = mix(value & 255);
  return `#${[red, green, blue].map((channel) => channel.toString(16).padStart(2, '0')).join('')}`;
};

const progressionBundleColor = (base: string, index: number) => {
  const variants = [0, 0.28, -0.22, 0.5, -0.38, 0.68, -0.52, 0.8];
  return mixHexColor(base, variants[index % variants.length]);
};

const PROGRESSION_EDGE_TYPES = ['retry', 'lateral', 'promotion', 'brand', 'stretch', 'fallback'] as const;

const championshipCarOptions = (
  championship: DatasetEditorChampionship | undefined,
  cars: DatasetEditorCar[],
  races: DatasetEditorRace[],
) => {
  if (!championship) return [];
  const raceCarIds = new Set(
    races
      .filter((race) => race.quest_id === championship.id)
      .flatMap((race) => race.required_object_ids.split(';').map((id) => id.trim()).filter(Boolean)),
  );
  const direct = cars.filter((car) => raceCarIds.has(car.id));
  if (direct.length > 0) return direct;
  const roundCarIds = championship.rounds
    .flatMap((round) => round.cars.split(';').map((id) => id.trim()).filter(Boolean));
  return cars.filter((car) =>
    roundCarIds.some((alias) => car.id === alias || car.id.endsWith(`_${alias}`)),
  );
};


const styles: Record<string, React.CSSProperties> = {
  progressionMapViewport: { position: 'relative', width: '100%', height: '100%', boxSizing: 'border-box', overflow: 'auto', border: '1px solid var(--surface-border)', background: 'var(--app-background)', padding: '0.5rem' },
  progressionMap: { position: 'relative', minWidth: '900px' },
  progressionLines: { position: 'absolute', inset: 0, pointerEvents: 'none' },
  progressionMapOverlay: { position: 'fixed', inset: 0, zIndex: 3000, width: '100vw', height: '100vh', boxSizing: 'border-box', display: 'flex', flexDirection: 'column', padding: '1.25rem', background: 'var(--app-background-gradient)', color: 'var(--primary-text)', overflow: 'hidden' },
  progressionMapHeader: { display: 'flex', justifyContent: 'space-between', alignItems: 'start', gap: '1rem', paddingBottom: '1rem', borderBottom: '1px solid var(--surface-border)' },
  progressionMapHeaderActions: { display: 'flex', gap: '0.6rem', alignItems: 'center' },
  progressionMapFullArea: { flex: 1, minHeight: 0, width: '100%', paddingTop: '1rem', overflow: 'hidden' },
  progressionSlot: { position: 'absolute', width: 183, height: 104, border: '2px dashed #5f7894', borderRadius: '8px', background: 'rgb(86 132 180 / 14%)', zIndex: 0, cursor: 'pointer' },
  progressionSlotHighlighted: { borderColor: '#f5d6a4', background: 'rgb(245 214 164 / 28%)', boxShadow: '0 0 0 2px rgb(245 214 164 / 45%)' },
  progressionEdgeControls: { position: 'absolute', zIndex: 4, display: 'flex', gap: '0.2rem' },
  progressionRightControls: { position: 'absolute', zIndex: 5, top: 8, right: 12, display: 'flex', gap: '0.2rem' },
  progressionContextMenu: { position: 'fixed', zIndex: 20, left: '50%', top: '50%', transform: 'translate(-50%, -50%)', minWidth: 220, maxWidth: 360, maxHeight: 'calc(100vh - 2rem)', overflowY: 'auto', display: 'grid', gap: '0.45rem', padding: '0.7rem', border: '1px solid var(--control-border)', borderRadius: '6px', background: 'var(--surface-background)', color: 'var(--primary-text)', boxShadow: '0 12px 30px rgb(0 0 0 / 45%)', textAlign: 'left' },
  progressionRelationsSubmenu: { display: 'grid', gap: '0.35rem', maxHeight: 240, overflowY: 'auto', padding: '0.45rem', borderLeft: '2px solid var(--link-text)', background: 'var(--app-background)' },
  progressionRelationItem: { display: 'grid', gap: '0.1rem', fontSize: '0.8rem' },
  progressionRelationRow: { display: 'flex', alignItems: 'center', gap: '0.4rem', padding: '0.2rem 0.25rem', borderRadius: '4px', cursor: 'pointer' },
  progressionHint: { color: 'var(--muted-text)', fontSize: '0.78rem' },
  progressionEditBackdrop: { position: 'fixed', inset: 0, zIndex: 4000, display: 'grid', placeItems: 'center', padding: '1rem', background: 'rgb(0 0 0 / 70%)' },
  progressionDialogError: { margin: 0, color: 'var(--danger-text)' },
  progressionRelationEditor: { display: 'grid', gap: '0.25rem', paddingBottom: '0.4rem', borderBottom: '1px solid var(--surface-border)' },
  progressionEdgeButton: { width: 28, height: 28, minWidth: 28, padding: 0, border: '1px solid var(--control-border)', borderRadius: '4px', fontSize: '1.2rem', lineHeight: 1 },
  progressionSaveButton: { position: 'absolute', zIndex: 5, top: 8, left: '50%', transform: 'translateX(-50%)' },
  progressionNode: { position: 'absolute', width: 183, minHeight: 104, padding: '0.75rem', display: 'flex', flexDirection: 'column', gap: '0.25rem', border: '1px solid var(--control-border)', borderRadius: '8px', background: 'var(--surface-background)', color: 'var(--primary-text)', zIndex: 1 },
  progressionNodeSelected: { borderColor: '#f5d6a4', background: '#3b3021', boxShadow: '0 0 0 3px rgb(245 214 164 / 55%)' },
  progressionNodeRelated: { borderColor: '#7eb7ff', background: 'rgb(126 183 255 / 14%)', boxShadow: '0 0 0 2px rgb(126 183 255 / 35%)' },
};

const ProgressionMap: React.FC<{
  championships: DatasetEditorChampionship[];
  cars: DatasetEditorCar[];
  races: DatasetEditorRace[];
  edges: DatasetEditorProgressionEdge[];
  initialLayout: DatasetEditorProgressionLayout[];
  onSaveLayout: (layouts: DatasetEditorProgressionLayout[]) => Promise<void>;
  onSaveEdges: (edges: DatasetEditorProgressionEdge[]) => Promise<void>;
  saveRequest: number;
}> = ({ championships, cars, races, edges, initialLayout, onSaveLayout, onSaveEdges, saveRequest }) => {
  const nodeWidth = 183;
  const nodeHeight = 104;
  const columnGap = 86;
  const rowGap = 69;
  const columnWidth = nodeWidth + columnGap;
  const rowHeight = nodeHeight + rowGap;
  const minimumStepCount = Math.max(
    5,
    ...championships.map((championship) => Math.max(1, championship.level || 1)),
    ...initialLayout.map((layout) => Math.max(1, layout.step)),
  );
  const minimumRowCount = Math.max(
    3,
    Math.ceil(championships.length / minimumStepCount),
    ...initialLayout.map((layout) => Math.max(0, layout.row) + 1),
  ) + 1;
  const [stepCount, setStepCount] = useState(minimumStepCount);
  const [rowCount, setRowCount] = useState(minimumRowCount);
  const grouped = new Map<number, DatasetEditorChampionship[]>();
  championships.forEach((championship) => {
    const step = Math.max(1, championship.level || 1);
    grouped.set(step, [...(grouped.get(step) || []), championship]);
  });
  const buildInitialSlots = () => Object.fromEntries(
    championships.map((championship) => {
      const step = Math.max(1, championship.level || 1);
      const row = (grouped.get(step) || []).findIndex((item) => item.id === championship.id);
    return [championship.id, { step: Math.min(step, stepCount), row }];
    }),
  ) as Record<string, { step: number; row: number }>;
  const savedSlots = Object.fromEntries(initialLayout.map((layout) => [layout.id, { step: layout.step, row: layout.row }])) as Record<string, { step: number; row: number }>;
  const [slots, setSlots] = useState<Record<string, { step: number; row: number }>>({ ...buildInitialSlots(), ...savedSlots });
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [hoveredSlot, setHoveredSlot] = useState<{ step: number; row: number } | null>(null);
  const [contextMenu, setContextMenu] = useState<{ championshipId: string } | null>(null);
  const [workingEdges, setWorkingEdges] = useState(edges);
  const [relationTargetId, setRelationTargetId] = useState('');
  const [editingEdgeId, setEditingEdgeId] = useState<string | null>(null);
  const [editEdgeForm, setEditEdgeForm] = useState<ProgressionEdgeForm>(emptyProgressionEdgeForm);
  const [edgeEditorError, setEdgeEditorError] = useState('');
  useEffect(() => setSlots({ ...buildInitialSlots(), ...savedSlots }), [championships, initialLayout]);
  useEffect(() => setWorkingEdges(edges), [edges]);
  useEffect(() => {
    if (saveRequest <= 0) return;
    void Promise.all([
      onSaveLayout(Object.entries(slots).map(([id, slot]) => ({ id, step: slot.step, row: slot.row }))),
      onSaveEdges(workingEdges),
    ]);
  }, [saveRequest]);
  const openEdgeEditor = (edge: DatasetEditorProgressionEdge) => {
    setEditingEdgeId(edge.id);
    setEditEdgeForm({
      source_id: edge.source_id,
      target_id: edge.target_id,
      edge_type: edge.edge_type,
      minimum_position: String(edge.minimum_position),
      priority: String(edge.priority),
      reason: edge.reason,
      required_tags: edge.required_tags,
      blocked_tags: edge.blocked_tags,
      car_used: edge.car_used,
    });
    setEdgeEditorError('');
    setContextMenu(null);
  };
  const closeEdgeEditor = () => {
    setEditingEdgeId(null);
    setEdgeEditorError('');
  };
  const saveEdgeEditor = () => {
    if (!editingEdgeId) return;
    const minimumPosition = Number(editEdgeForm.minimum_position);
    const priority = Number(editEdgeForm.priority);
    if (!editEdgeForm.source_id.trim()
      || !editEdgeForm.target_id.trim()
      || !editEdgeForm.edge_type.trim()
      || !Number.isInteger(minimumPosition)
      || minimumPosition < 0
      || !Number.isInteger(priority)
      || priority < 0) {
      setEdgeEditorError('Enter source, target, type, and non-negative whole position/priority values.');
      return;
    }
    setWorkingEdges((current) => current.map((edge) => edge.id === editingEdgeId ? {
      ...edge,
      source_id: editEdgeForm.source_id.trim(),
      target_id: editEdgeForm.target_id.trim(),
      edge_type: editEdgeForm.edge_type.trim(),
      minimum_position: minimumPosition,
      priority,
      reason: editEdgeForm.reason.trim(),
      required_tags: editEdgeForm.required_tags.trim(),
      blocked_tags: editEdgeForm.blocked_tags.trim(),
      car_used: editEdgeForm.car_used,
    } : edge));
    closeEdgeEditor();
  };
  const removeEdgeEditor = () => {
    if (!editingEdgeId) return;
    setWorkingEdges((current) => current.filter((edge) => edge.id !== editingEdgeId));
    closeEdgeEditor();
  };
  const addRelation = (sourceId: string) => {
    if (!relationTargetId) return;
    const id = nextProgressionEdgeId(workingEdges, sourceId, relationTargetId);
    setWorkingEdges((current) => [...current, {
      id,
      source_id: sourceId,
      target_id: relationTargetId,
      edge_type: 'promotion',
      minimum_position: 0,
      priority: 50,
      reason: '',
      required_tags: '',
      blocked_tags: '',
      car_used: '',
    }]);
  };
  const connectedIds = new Set<string>();
  if (selectedId) {
    const pending = [selectedId];
    while (pending.length > 0) {
      const current = pending.pop()!;
      if (connectedIds.has(current)) continue;
      connectedIds.add(current);
      workingEdges.forEach((edge) => {
        if (edge.source_id === current && !connectedIds.has(edge.target_id)) pending.push(edge.target_id);
      });
    }
  }
  const relatedEdgeIds = new Set<string>();
  if (selectedId) {
    workingEdges.forEach((edge) => {
      const connected = connectedIds.has(edge.source_id) && connectedIds.has(edge.target_id);
      const incident = edge.source_id === selectedId || edge.target_id === selectedId;
      if (connected || incident) relatedEdgeIds.add(edge.id);
    });
  }
  const nodes = new Map(championships.map((championship) => {
    const slot = slots[championship.id] || { step: 1, row: 0 };
    return [championship.id, { x: slot.step * columnWidth + 180, y: slot.row * rowHeight + 38, championship }];
  }));
  const width = Math.max(1500, (stepCount + 2) * columnWidth + 80);
  const height = Math.max(520, rowCount * rowHeight + 90);
  const edgeColor: Record<string, string> = {
    promotion: '#8ed081',
    lateral: '#7eb7ff',
    brand: '#f5d6a4',
    stretch: '#ff9fa9',
    retry: '#c4b5fd',
  };
  const edgeHighlightColor: Record<string, string> = {
    promotion: '#b9f0ab',
    lateral: '#b4d7ff',
    brand: '#fff0c4',
    stretch: '#ffbfc6',
    retry: '#ddd0ff',
  };
  const edgePairKey = (edge: DatasetEditorProgressionEdge) =>
    [edge.source_id, edge.target_id].sort().join('|');
  const edgeBundles = new Map<string, DatasetEditorProgressionEdge[]>();
  workingEdges.forEach((edge) => {
    const key = edgePairKey(edge);
    edgeBundles.set(key, [...(edgeBundles.get(key) || []), edge]);
  });
  const edgeSourceGroups = new Map<string, DatasetEditorProgressionEdge[]>();
  workingEdges.forEach((edge) => {
    edgeSourceGroups.set(edge.source_id, [...(edgeSourceGroups.get(edge.source_id) || []), edge]);
  });
  const edgeSourceColors = new Map<string, { color: string; highlightColor: string }>();
  edgeSourceGroups.forEach((group) => {
    group.forEach((edge, index) => {
      const base = edgeColor[edge.edge_type] || '#aeb4b9';
      const highlightBase = edgeHighlightColor[edge.edge_type] || base;
      edgeSourceColors.set(edge.id, {
        color: group.length > 1 ? progressionBundleColor(base, index) : base,
        highlightColor: group.length > 1
          ? progressionBundleColor(highlightBase, index)
          : highlightBase,
      });
    });
  });
  const edgeRender = new Map<string, {
    index: number;
    count: number;
    color: string;
    highlightColor: string;
  }>();
  edgeBundles.forEach((bundle) => {
    bundle.forEach((edge, index) => {
      const colors = edgeSourceColors.get(edge.id);
      edgeRender.set(edge.id, {
        index,
        count: bundle.length,
        color: colors?.color || edgeColor[edge.edge_type] || '#aeb4b9',
        highlightColor: colors?.highlightColor || edgeHighlightColor[edge.edge_type] || colors?.color || '#aeb4b9',
      });
    });
  });
  const sameColumnGroups = new Map<number, DatasetEditorProgressionEdge[]>();
  workingEdges.forEach((edge) => {
    const source = nodes.get(edge.source_id);
    const target = nodes.get(edge.target_id);
    if (!source || !target || Math.abs(source.x - target.x) >= 1) return;
    sameColumnGroups.set(source.x, [...(sameColumnGroups.get(source.x) || []), edge]);
  });
  const sameColumnLanes = new Map<string, { index: number; count: number }>();
  sameColumnGroups.forEach((group) => {
    group.forEach((edge, index) => {
      sameColumnLanes.set(edge.id, { index, count: group.length });
    });
  });
  const sourcePortGroups = new Map<string, DatasetEditorProgressionEdge[]>();
  const targetPortGroups = new Map<string, DatasetEditorProgressionEdge[]>();
  workingEdges.forEach((edge) => {
    sourcePortGroups.set(edge.source_id, [...(sourcePortGroups.get(edge.source_id) || []), edge]);
    targetPortGroups.set(edge.target_id, [...(targetPortGroups.get(edge.target_id) || []), edge]);
  });
  const portSpacing = 4;
  const portGap = 4;
  const portOffset = (index: number, count: number, hasOpposite: boolean, direction: 'in' | 'out') => {
    if (!hasOpposite) return (index - (count - 1) / 2) * portSpacing;
    if (direction === 'in') return -portGap / 2 + (index - (count - 1)) * portSpacing;
    return portGap / 2 + index * portSpacing;
  };
  const sourcePortOffsets = new Map<string, number>();
  sourcePortGroups.forEach((group, nodeId) => {
    const hasIncoming = (targetPortGroups.get(nodeId)?.length || 0) > 0;
    group.forEach((edge, index) => {
      sourcePortOffsets.set(edge.id, portOffset(index, group.length, hasIncoming, 'out'));
    });
  });
  const targetPortOffsets = new Map<string, number>();
  targetPortGroups.forEach((group, nodeId) => {
    const hasOutgoing = (sourcePortGroups.get(nodeId)?.length || 0) > 0;
    group.forEach((edge, index) => {
      targetPortOffsets.set(edge.id, portOffset(index, group.length, hasOutgoing, 'in'));
    });
  });
  const editSourceChampionship = championships.find((championship) => championship.id === editEdgeForm.source_id);
  const editCarOptions = championshipCarOptions(editSourceChampionship, cars, races);
  return (
    <div className="dataset-editor-progression-map" style={styles.progressionMapViewport} onClick={() => contextMenu && setContextMenu(null)}>
      <div style={styles.progressionRightControls}>
        <button type="button" style={styles.progressionEdgeButton} aria-label="Add progression column to the right" onClick={() => setStepCount((current) => current + 1)}>+</button>
        <button type="button" style={styles.progressionEdgeButton} aria-label="Remove empty progression column from the right" disabled={stepCount <= minimumStepCount || Object.values(slots).some((slot) => slot.step === stepCount + 1)} onClick={() => setStepCount((current) => current - 1)}>−</button>
      </div>
      <div
        style={{ ...styles.progressionMap, width, height }}
      >
        <div style={{ ...styles.progressionEdgeControls, left: 12, top: 8 }}>
          <button type="button" style={styles.progressionEdgeButton} aria-label="Add progression column to the left" onClick={() => {
            setStepCount((current) => current + 1);
            setSlots((current) => Object.fromEntries(Object.entries(current).map(([id, slot]) => [id, { ...slot, step: slot.step + 1 }])));
          }}>+</button>
          <button type="button" style={styles.progressionEdgeButton} aria-label="Remove empty progression column from the left" disabled={stepCount <= minimumStepCount || Object.values(slots).some((slot) => slot.step === 0)} onClick={() => {
            setStepCount((current) => current - 1);
            setSlots((current) => Object.fromEntries(Object.entries(current).map(([id, slot]) => [id, { ...slot, step: Math.max(0, slot.step - 1) }])));
          }}>−</button>
        </div>
        <div style={{ ...styles.progressionEdgeControls, left: 12, top: height - 48 }}>
          <button type="button" style={styles.progressionEdgeButton} aria-label="Add progression row at the bottom" onClick={() => setRowCount((current) => current + 1)}>+</button>
          <button type="button" style={styles.progressionEdgeButton} aria-label="Remove empty progression row from the bottom" disabled={rowCount <= minimumRowCount || Object.values(slots).some((slot) => slot.row === rowCount - 1)} onClick={() => setRowCount((current) => current - 1)}>−</button>
        </div>
        {Array.from({ length: (stepCount + 2) * rowCount }, (_, index) => {
          const step = Math.floor(index / rowCount);
          const row = index % rowCount;
          return (
            <div
              key={`slot-${step}-${row}`}
               style={{ ...styles.progressionSlot, ...(selectedId && hoveredSlot?.step === step && hoveredSlot.row === row ? styles.progressionSlotHighlighted : {}), left: step * columnWidth + 180, top: row * rowHeight + 38 }}
               onMouseEnter={() => selectedId && setHoveredSlot({ step, row })}
               onMouseLeave={() => setHoveredSlot(null)}
               onClick={() => {
                 if (!selectedId) return;
                 console.info('[progression-map] move championship', selectedId, 'to slot', { step, row });
                 setSlots((current) => ({ ...current, [selectedId]: { step, row } }));
                 setSelectedId(null);
                 setHoveredSlot(null);
               }}
            />
          );
        })}
        <svg style={styles.progressionLines} width={width} height={height}>
          <defs>
            {workingEdges.map((edge) => {
              if (selectedId && !relatedEdgeIds.has(edge.id)) return null;
              const highlighted = Boolean(selectedId && connectedIds.has(edge.source_id) && connectedIds.has(edge.target_id));
              const render = edgeRender.get(edge.id);
              const color = render?.color || edgeColor[edge.edge_type] || '#aeb4b9';
              const markerColor = highlighted
                ? (render?.highlightColor || edgeHighlightColor[edge.edge_type] || color)
                : color;
              const markerId = `progression-arrow-${edge.id.replace(/[^a-zA-Z0-9_-]/g, '-')}`;
              return (
                <marker key={markerId} id={markerId} markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" refX="9" refY="5" orient="auto">
                  <path d="M0,0 L10,5 L0,10 z" fill={markerColor} />
                </marker>
              );
            })}
          </defs>
          {workingEdges.map((edge) => {
            if (selectedId && !relatedEdgeIds.has(edge.id)) return null;
            const source = nodes.get(edge.source_id);
            const target = nodes.get(edge.target_id);
            if (!source || !target) return null;
            const render = edgeRender.get(edge.id);
            const x1 = source.x + nodeWidth;
            const y1 = source.y + nodeHeight / 2 + (sourcePortOffsets.get(edge.id) || 0);
            const x2 = target.x;
            const y2 = target.y + nodeHeight / 2 + (targetPortOffsets.get(edge.id) || 0);
            const color = render?.color || edgeColor[edge.edge_type] || '#aeb4b9';
            const highlighted = Boolean(selectedId && connectedIds.has(edge.source_id) && connectedIds.has(edge.target_id));
            const stroke = highlighted
              ? (render?.highlightColor || edgeHighlightColor[edge.edge_type] || color)
              : color;
            const offset = render
              ? (render.index - (render.count - 1) / 2) * 9
              : 0;
            const lane = sameColumnLanes.get(edge.id);
            const laneCount = lane?.count || 1;
            const laneSpacing = laneCount > 1
              ? Math.min(14, (columnWidth - nodeWidth - 20) / (laneCount - 1))
              : 0;
            const laneOffset = lane
              ? (lane.index - (lane.count - 1) / 2) * laneSpacing
              : 0;
            const carName = edge.car_used
              ? cars.find((car) => car.id === edge.car_used)?.name || edge.car_used
              : '';
            const tooltip = `${edge.edge_type} · priority ${edge.priority}${edge.minimum_position ? ` · min pos ${edge.minimum_position}` : ''}${carName ? ` · car ${carName}` : ''}${edge.reason ? ` · ${edge.reason}` : ''}`;
            if (Math.abs(source.x - target.x) < 1) {
              const routeX = source.x + nodeWidth + (columnWidth - nodeWidth) / 2 + laneOffset;
              const path = `M ${x1} ${y1} H ${routeX} V ${y2} H ${x2 + nodeWidth}`;
              return (
                <g key={edge.id}>
                  <path
                    d={path}
                    fill="none"
                    stroke={stroke}
                    strokeWidth={highlighted ? '4' : '2'}
                    markerEnd={`url(#progression-arrow-${edge.id.replace(/[^a-zA-Z0-9_-]/g, '-')})`}
                  >
                    <title>{tooltip}</title>
                  </path>
                  <path
                    d={path}
                    fill="none"
                    stroke="transparent"
                    strokeWidth="14"
                    style={{ pointerEvents: 'stroke', cursor: 'pointer' }}
                    role="button"
                    tabIndex={0}
                    aria-label={`Edit ${edge.edge_type} progression relation`}
                    onClick={() => openEdgeEditor(edge)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' || event.key === ' ') {
                        event.preventDefault();
                        openEdgeEditor(edge);
                      }
                    }}
                  />
                </g>
              );
            }
            const dx = x2 - x1;
            const dy = y2 - y1;
            const length = Math.hypot(dx, dy) || 1;
            const offsetX = (-dy / length) * offset;
            const offsetY = (dx / length) * offset;
            return (
              <g key={edge.id}>
                <line
                  x1={x1 + offsetX}
                  y1={y1 + offsetY}
                  x2={x2 + offsetX}
                  y2={y2 + offsetY}
                  stroke={stroke}
                  strokeWidth={highlighted ? '4' : '2'}
                  markerEnd={`url(#progression-arrow-${edge.id.replace(/[^a-zA-Z0-9_-]/g, '-')})`}
                >
                  <title>{tooltip}</title>
                </line>
                <line
                  x1={x1 + offsetX}
                  y1={y1 + offsetY}
                  x2={x2 + offsetX}
                  y2={y2 + offsetY}
                  stroke="transparent"
                  strokeWidth="14"
                  style={{ pointerEvents: 'stroke', cursor: 'pointer' }}
                  role="button"
                  tabIndex={0}
                  aria-label={`Edit ${edge.edge_type} progression relation`}
                  onClick={() => openEdgeEditor(edge)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter' || event.key === ' ') {
                      event.preventDefault();
                      openEdgeEditor(edge);
                    }
                  }}
                />
              </g>
            );
          })}
        </svg>
        {Array.from(nodes.values()).map(({ championship, x, y }) => (
          <div
            key={championship.id}
             style={{ ...styles.progressionNode, ...(selectedId === championship.id ? styles.progressionNodeSelected : connectedIds.has(championship.id) ? styles.progressionNodeRelated : {}), left: x, top: y, cursor: 'pointer' }}
            onClick={() => {
              const next = selectedId === championship.id ? null : championship.id;
              setSelectedId(next);
              setHoveredSlot(null);
              console.info('[progression-map] championship selection', next || 'cleared');
            }}
            onContextMenu={(event) => {
              event.preventDefault();
              event.stopPropagation();
              setSelectedId(championship.id);
              setRelationTargetId(championships.find((item) => item.id !== championship.id)?.id || '');
              setContextMenu({ championshipId: championship.id });
            }}
          >
            <strong>{championship.name}</strong>
            <span>Level {championship.level}</span>
            <small>{championship.required_license_id || 'No licence requirement'}</small>
          </div>
        ))}
      </div>
      {contextMenu && (() => {
        const championship = championships.find((item) => item.id === contextMenu.championshipId);
        if (!championship) return null;
        const relations = workingEdges.filter((edge) => edge.source_id === championship.id || edge.target_id === championship.id);
        return (
          <div
            style={styles.progressionContextMenu}
            onClick={(event) => event.stopPropagation()}
          >
            <strong>{championship.name}</strong>
            <div style={styles.progressionRelationsSubmenu}>
              {relations.length === 0 ? (
                <small>No configured relations.</small>
              ) : relations.map((edge) => {
                const outgoing = edge.source_id === championship.id;
                const other = championships.find((item) => item.id === (outgoing ? edge.target_id : edge.source_id));
                return (
                  <div
                    key={edge.id}
                    role="button"
                    tabIndex={0}
                    title="Edit relationship"
                    style={styles.progressionRelationRow}
                    onClick={() => openEdgeEditor(edge)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' || event.key === ' ') {
                        event.preventDefault();
                        openEdgeEditor(edge);
                      }
                    }}
                  >
                    <span style={{ display: 'inline-block', width: '0.7rem', height: '0.7rem', flex: '0 0 auto', borderRadius: '2px', background: edgeRender.get(edge.id)?.color || '#aeb4b9' }} />
                    <span>{outgoing ? 'to' : 'from'}: {other?.name || (outgoing ? edge.target_id : edge.source_id)}</span>
                  </div>
                );
              })}
            </div>
            <label style={styles.progressionRelationEditor}>
              Add relation to
              <select value={relationTargetId} onChange={(event) => setRelationTargetId(event.target.value)}>
                {championships.filter((item) => item.id !== championship.id).map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
              </select>
              <button type="button" onClick={() => addRelation(championship.id)}>Add</button>
            </label>
            <small style={styles.progressionHint}>Click a relation or line to edit its details.</small>
          </div>
        );
      })()}
      {editingEdgeId && (
        <div style={styles.progressionEditBackdrop} role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="progression-map-edge-title">
            <h2 id="progression-map-edge-title">Edit progression relationship</h2>
            <label>Source championship
              <select
                value={editEdgeForm.source_id}
                onChange={(event) => {
                  const sourceId = event.target.value;
                  const nextOptions = championshipCarOptions(championships.find((championship) => championship.id === sourceId), cars, races);
                  setEditEdgeForm((current) => ({
                    ...current,
                    source_id: sourceId,
                    car_used: nextOptions.some((car) => car.id === current.car_used) ? current.car_used : '',
                  }));
                }}
              >
                <option value="">Select championship…</option>
                {championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
              </select>
            </label>
            <label>Target championship
              <select value={editEdgeForm.target_id} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, target_id: event.target.value })}>
                <option value="">Select championship…</option>
                {championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
              </select>
            </label>
            <label>Relationship type
              <select value={editEdgeForm.edge_type} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, edge_type: event.target.value })}>
                {PROGRESSION_EDGE_TYPES.map((type) => <option key={type} value={type}>{type}</option>)}
              </select>
            </label>
            <label>Minimum final position<input type="number" min="0" step="1" value={editEdgeForm.minimum_position} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, minimum_position: event.target.value })} /></label>
            <label>Car used
              <select value={editEdgeForm.car_used} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, car_used: event.target.value })}>
                <option value="">No car requirement</option>
                {editCarOptions.map((car) => <option key={car.id} value={car.id}>{car.name}</option>)}
              </select>
            </label>
            <label>Priority<input type="number" min="0" step="1" value={editEdgeForm.priority} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, priority: event.target.value })} /></label>
            <label>Reason shown to the player<textarea value={editEdgeForm.reason} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, reason: event.target.value })} /></label>
            <label>Required tags<input value={editEdgeForm.required_tags} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, required_tags: event.target.value })} placeholder="renault;professional_funding" /></label>
            <label>Blocked tags<input value={editEdgeForm.blocked_tags} onChange={(event) => setEditEdgeForm({ ...editEdgeForm, blocked_tags: event.target.value })} /></label>
            {edgeEditorError && <p style={styles.progressionDialogError}>{edgeEditorError}</p>}
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={closeEdgeEditor}>Cancel</button>
              <button type="button" className="danger-ghost" onClick={removeEdgeEditor}>Remove</button>
              <button type="button" onClick={saveEdgeEditor}>Save relationship</button>
            </div>
            <small style={styles.progressionHint}>Saved to the draft when you use Save changes on the map.</small>
          </section>
        </div>
      )}
    </div>
  );
};

function parseRewards(value: string): RewardRow[] {
  return value.split(';').flatMap((entry) => {
    const [position, amount] = entry.split(':', 2);
    return position && amount ? [{ position, amount }] : [];
  });
}

function serializeRewards(rewards: RewardRow[]): string {
  return rewards
    .filter((reward) => reward.position.trim() || reward.amount.trim())
    .map((reward) => `${reward.position.trim()}:${reward.amount.trim()}`)
    .join(';');
}

function selectedIds(value: string): string[] {
  return value.split(';').map((item) => item.trim()).filter(Boolean);
}

function rewardsAreValid(rewards: RewardRow[]): boolean {
  const positions = rewards.map((reward) => Number(reward.position));
  return rewards.every((reward) =>
    Number.isInteger(Number(reward.position)) &&
    Number(reward.position) > 0 &&
    Number.isInteger(Number(reward.amount)) &&
    Number(reward.amount) >= 0,
  ) && new Set(positions).size === positions.length;
}

function costsFor(price: string): CostValues {
  const parsed = Number(price);
  return Object.fromEntries(
    COST_RATES.map(([key, _label, rate]) => [key, Number.isFinite(parsed) && parsed >= 0 ? String(Math.ceil(parsed * rate)) : '']),
  );
}

function imagePair(file: File | undefined, contain = false, outputWidth = 800, outputHeight = 600): Promise<{ image_base64: string; thumbnail_base64: string }> {
  return new Promise((resolve, reject) => {
    const canvas = document.createElement('canvas');
     canvas.width = outputWidth;
     canvas.height = outputHeight;
    const context = canvas.getContext('2d');
    if (!context) {
      reject(new Error('Image processing is unavailable'));
      return;
    }
    const draw = (image: HTMLImageElement) => {
       const scale = (contain ? Math.min : Math.max)(outputWidth / image.naturalWidth, outputHeight / image.naturalHeight);
      const width = image.naturalWidth * scale;
      const height = image.naturalHeight * scale;
      context.fillStyle = '#263238';
       context.fillRect(0, 0, outputWidth, outputHeight);
       context.drawImage(image, (outputWidth - width) / 2, (outputHeight - height) / 2, width, height);
      const imageBase64 = canvas.toDataURL('image/jpeg', 0.92).split(',', 2)[1];
      const thumbnail = document.createElement('canvas');
      thumbnail.width = 400;
      thumbnail.height = 300;
      const thumbContext = thumbnail.getContext('2d');
      if (!thumbContext) {
        reject(new Error('Thumbnail processing is unavailable'));
        return;
      }
      thumbContext.drawImage(canvas, 0, 0, 400, 300);
      resolve({
        image_base64: imageBase64,
        thumbnail_base64: thumbnail.toDataURL('image/jpeg', 0.85).split(',', 2)[1],
      });
    };
    if (!file) {
      context.fillStyle = '#263238';
      context.fillRect(0, 0, 800, 600);
      context.fillStyle = '#ECEFF1';
      context.font = '32px sans-serif';
      context.fillText('CAR IMAGE', 290, 310);
      const imageBase64 = canvas.toDataURL('image/jpeg', 0.92).split(',', 2)[1];
      const thumbnail = document.createElement('canvas');
      thumbnail.width = 400;
      thumbnail.height = 300;
      thumbnail.getContext('2d')?.drawImage(canvas, 0, 0, 400, 300);
      resolve({
        image_base64: imageBase64,
        thumbnail_base64: thumbnail.toDataURL('image/jpeg', 0.85).split(',', 2)[1],
      });
      return;
    }
    const image = new Image();
    image.onload = () => draw(image);
    image.onerror = () => reject(new Error('The selected image could not be read'));
    image.src = URL.createObjectURL(file);
  });
}

interface DatasetEditorProps {
  datasetPath: string;
  onExitToMain: () => void;
}

export const DatasetEditor = ({ datasetPath, onExitToMain }: DatasetEditorProps) => {
  const [catalog, setCatalog] = useState<DatasetEditorCatalog>({
    cars: [], trailers: [], requirement_options: [], event_options: [], races: [], championships: [], jobs: [], ventures: [], sponsors: [], progression_edges: [], progression_layout: [],
  });
  const [selectedId, setSelectedId] = useState('');
  const [addons, setAddons] = useState<DatasetAddonInfo[]>([]);
  const [form, setForm] = useState<FormState>(emptyForm);
  const [imageFile, setImageFile] = useState<File>();
  const [imagePreview, setImagePreview] = useState('');
  const [costValues, setCostValues] = useState<CostValues>(costsFor(''));
  const [selectedRaceId, setSelectedRaceId] = useState('');
  const [selectedChampionshipId, setSelectedChampionshipId] = useState('');
  const [raceForm, setRaceForm] = useState<RaceForm>(emptyRaceForm);
  const [championshipForm, setChampionshipForm] = useState<ChampionshipForm>(emptyChampionshipForm);
  const [selectedJobId, setSelectedJobId] = useState('');
  const [jobForm, setJobForm] = useState<JobForm>(emptyJobForm);
  const [jobImageFile, setJobImageFile] = useState<File>();
  const [jobLogoFile, setJobLogoFile] = useState<File>();
  const [jobDialogOpen, setJobDialogOpen] = useState(false);
  const [selectedVentureId, setSelectedVentureId] = useState('');
  const [ventureForm, setVentureForm] = useState<VentureForm>(emptyVentureForm);
  const [ventureImageFile, setVentureImageFile] = useState<File>();
  const [ventureDialogOpen, setVentureDialogOpen] = useState(false);
  const [selectedSponsorId, setSelectedSponsorId] = useState('');
  const [sponsorForm, setSponsorForm] = useState<SponsorForm>(emptySponsorForm);
  const [sponsorDialogOpen, setSponsorDialogOpen] = useState(false);
  const [selectedProgressionEdgeId, setSelectedProgressionEdgeId] = useState('');
  const [progressionEdgeForm, setProgressionEdgeForm] = useState<ProgressionEdgeForm>(emptyProgressionEdgeForm);
  const [progressionEdgeDialogOpen, setProgressionEdgeDialogOpen] = useState(false);
  const [progressionMapOpen, setProgressionMapOpen] = useState(false);
  const [progressionSaveRequest, setProgressionSaveRequest] = useState(0);
  const [sponsorLogoFile, setSponsorLogoFile] = useState<File>();
  const [sponsorLogoPreview, setSponsorLogoPreview] = useState('');
  const [racingDialog, setRacingDialog] = useState<'race' | 'championship' | null>(null);
  const [racingImageFile, setRacingImageFile] = useState<File>();
  const [racingImagePreview, setRacingImagePreview] = useState('');
  const [organizerImageFile, setOrganizerImageFile] = useState<File>();
  const [organizerImagePreview, setOrganizerImagePreview] = useState('');
  const [returnToChampionship, setReturnToChampionship] = useState(false);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [exitConfirmOpen, setExitConfirmOpen] = useState(false);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    const handleEscape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      if (exitConfirmOpen) {
        setExitConfirmOpen(false);
        return;
      }
       if (progressionMapOpen) {
         event.preventDefault();
         setProgressionMapOpen(false);
         setProgressionSaveRequest(0);
         return;
       }
       if (dialogOpen || racingDialog || jobDialogOpen || ventureDialogOpen || sponsorDialogOpen || progressionEdgeDialogOpen) return;
      event.preventDefault();
      setExitConfirmOpen(true);
    };
    window.addEventListener('keydown', handleEscape);
    return () => window.removeEventListener('keydown', handleEscape);
  }, [dialogOpen, exitConfirmOpen, jobDialogOpen, racingDialog, sponsorDialogOpen, progressionEdgeDialogOpen, progressionMapOpen, ventureDialogOpen]);

  const deleteEntry = async (kind: 'car' | 'race' | 'championship' | 'job' | 'venture' | 'sponsor' | 'progression_edge', id: string, label: string) => {
    if (!id || !window.confirm(`Delete ${label}? This cannot be undone.`)) return;
    setSaving(true);
    try {
      await deleteDatasetEntry(datasetPath, kind, id);
      if (kind === 'car') {
        setSelectedId('');
        setDialogOpen(false);
      } else if (kind === 'race') {
        setSelectedRaceId('');
        setRacingDialog(null);
      } else if (kind === 'championship') {
        setSelectedChampionshipId('');
        setRacingDialog(null);
      } else if (kind === 'job') {
        setSelectedJobId('');
        setJobDialogOpen(false);
      } else if (kind === 'venture') {
        setSelectedVentureId('');
        setVentureDialogOpen(false);
      } else {
        setSelectedSponsorId('');
        setSponsorDialogOpen(false);
      }
      if (kind === 'progression_edge') {
        setSelectedProgressionEdgeId('');
        setProgressionEdgeDialogOpen(false);
      }
      await refresh();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const selectedCar = useMemo(
    () => catalog.cars.find((car) => car.id === selectedId),
    [catalog.cars, selectedId],
  );
  const selectedRace = useMemo(
    () => catalog.races.find((race) => race.id === selectedRaceId),
    [catalog.races, selectedRaceId],
  );
  const selectedChampionship = useMemo(
    () => catalog.championships.find((championship) => championship.id === selectedChampionshipId),
    [catalog.championships, selectedChampionshipId],
  );
  const selectedJob = useMemo(
    () => catalog.jobs.find((job) => job.id === selectedJobId),
    [catalog.jobs, selectedJobId],
  );
  const selectedVenture = useMemo(
    () => catalog.ventures.find((venture) => venture.id === selectedVentureId),
    [catalog.ventures, selectedVentureId],
  );
  const selectedSponsor = useMemo<DatasetEditorSponsor | undefined>(
    () => catalog.sponsors.find((sponsor) => sponsor.id === selectedSponsorId),
    [catalog.sponsors, selectedSponsorId],
  );
  const selectedProgressionEdge = useMemo<DatasetEditorProgressionEdge | undefined>(
    () => catalog.progression_edges.find((edge) => edge.id === selectedProgressionEdgeId),
    [catalog.progression_edges, selectedProgressionEdgeId],
  );
  const progressionSourceChampionship = catalog.championships.find(
    (championship) => championship.id === progressionEdgeForm.source_id,
  );
  const progressionCarOptions = championshipCarOptions(progressionSourceChampionship, catalog.cars, catalog.races);
  const refresh = async (): Promise<DatasetEditorCatalog | null> => {
    try {
      const nextCatalog = await getDatasetEditorCatalog(datasetPath);
      setCatalog(nextCatalog);
      setAddons(await listDatasetAddons(datasetPath));
      setError('');
      return nextCatalog;
    } catch (reason) {
      setError(String(reason));
      return null;
    }
  };

  useEffect(() => {
    void refresh();
  }, [datasetPath]);

  useEffect(() => {
    let objectUrl: string | undefined;
    let cancelled = false;
    const loadPreview = async () => {
      if (imageFile) {
        objectUrl = URL.createObjectURL(imageFile);
        setImagePreview(objectUrl);
      } else if (dialogOpen && selectedCar?.image_path) {
        try {
          setImagePreview(await loadDatasetAsset(selectedCar.image_path));
        } catch {
          if (!cancelled) setImagePreview('');
        }
      } else if (dialogOpen) {
        setImagePreview(PLACEHOLDER_PREVIEW);
      } else {
        setImagePreview('');
      }
    };
    void loadPreview();
    return () => {
      cancelled = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [dialogOpen, imageFile, selectedCar]);

  useEffect(() => {
    let objectUrl: string | undefined;
    let cancelled = false;
    const selectedImagePath = racingDialog === 'race'
      ? selectedRace?.image_path
      : selectedChampionship?.image_path;
    const loadPreview = async () => {
      if (racingImageFile) {
        objectUrl = URL.createObjectURL(racingImageFile);
        setRacingImagePreview(objectUrl);
      } else if (racingDialog && selectedImagePath) {
        try {
          setRacingImagePreview(await loadDatasetAsset(selectedImagePath));
        } catch {
          if (!cancelled) setRacingImagePreview('');
        }
      } else if (racingDialog) {
        setRacingImagePreview(PLACEHOLDER_PREVIEW);
      } else {
        setRacingImagePreview('');
      }
    };
    void loadPreview();
    return () => {
      cancelled = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [racingDialog, racingImageFile, selectedRace, selectedChampionship]);

  useEffect(() => {
    let objectUrl: string | undefined;
    let cancelled = false;
    const selectedImagePath = racingDialog === 'race'
      ? selectedRace?.organizer_image_path
      : selectedChampionship?.organizer_image_path;
    const loadPreview = async () => {
      if (organizerImageFile) {
        objectUrl = URL.createObjectURL(organizerImageFile);
        setOrganizerImagePreview(objectUrl);
      } else if (racingDialog && selectedImagePath) {
        try {
          setOrganizerImagePreview(await loadDatasetAsset(selectedImagePath));
        } catch {
          if (!cancelled) setOrganizerImagePreview('');
        }
      } else if (racingDialog) {
        setOrganizerImagePreview(PLACEHOLDER_PREVIEW);
      } else {
        setOrganizerImagePreview('');
      }
    };
    void loadPreview();
    return () => {
      cancelled = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [racingDialog, organizerImageFile, selectedRace, selectedChampionship]);

  useEffect(() => {
    let objectUrl: string | undefined;
    let cancelled = false;
    const loadPreview = async () => {
      if (sponsorLogoFile) {
        objectUrl = URL.createObjectURL(sponsorLogoFile);
        setSponsorLogoPreview(objectUrl);
      } else if (sponsorDialogOpen && selectedSponsor?.logo_image_path) {
        try {
          setSponsorLogoPreview(await loadDatasetAsset(selectedSponsor.logo_image_path));
        } catch {
          if (!cancelled) setSponsorLogoPreview('');
        }
      } else if (sponsorDialogOpen) {
        setSponsorLogoPreview(PLACEHOLDER_PREVIEW);
      } else {
        setSponsorLogoPreview('');
      }
    };
    void loadPreview();
    return () => {
      cancelled = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [selectedSponsor, sponsorDialogOpen, sponsorLogoFile]);

  const openCreate = () => {
    setSelectedId('');
    setForm(emptyForm);
    setCostValues(costsFor(''));
    setImageFile(undefined);
    setImagePreview('');
    setDialogOpen(true);
    setError('');
  };

  const openEdit = () => {
    if (!selectedCar) {
      setError('Select a car to edit.');
      return;
    }
    setForm({
      name: selectedCar.name,
      price: String(selectedCar.price),
      weight_kg: String(selectedCar.weight_kg),
      max_power_hp: String(selectedCar.max_power_hp),
      trailer_id: selectedCar.trailer_id,
    });
    setCostValues(
      Object.fromEntries(
        COST_RATES.map(([key, _label, rate]) => [
          key,
          String(selectedCar.maintenance_costs[key] ?? Math.ceil(selectedCar.price * rate)),
        ]),
      ),
    );
    setImageFile(undefined);
    setDialogOpen(true);
    setError('');
  };

  const update = (key: keyof FormState, value: string) => {
    setForm((current) => ({ ...current, [key]: value }));
  };

  const updatePrice = (value: string) => {
    update('price', value);
    setCostValues(costsFor(value));
  };

  const openCreateRace = () => {
    setSelectedRaceId('');
    setReturnToChampionship(false);
    setRaceForm(emptyRaceForm);
    setRacingImageFile(undefined);
    setRacingImagePreview('');
    setOrganizerImageFile(undefined);
    setOrganizerImagePreview('');
    setRacingDialog('race');
    setError('');
  };
  const openEditRace = (raceId = selectedRaceId, fromChampionship = false) => {
    const race = catalog.races.find((item) => item.id === raceId);
    if (!race) { setError('Select a race to edit.'); return; }
    setSelectedRaceId(race.id);
    setReturnToChampionship(fromChampionship);
    setRaceForm({
      event_type: race.event_type,
      name: race.name,
      day_of_year: String(race.day_of_year),
      entry_fee: String(race.entry_fee),
      reward_pool: String(race.reward_pool),
      tags: race.tags,
      required_license_id: race.required_license_id,
      required_object_ids: race.required_object_ids,
      quest_id: race.quest_id,
      position_rewards: parseRewards(race.position_rewards),
      description: race.description_html,
      venue_name: race.venue_name,
      race_class: race.race_class,
      qualifying_sessions: String(race.qualifying_sessions || 1),
      race_distance_laps: String(race.race_distance_laps || 10),
      start_grid: race.start_grid || 'Rolling',
      opponent_count: String(race.opponent_count || 19),
    });
    setRacingImageFile(undefined);
    setOrganizerImageFile(undefined);
    setRacingDialog('race');
    setError('');
  };
  const openCreateChampionship = () => {
    setSelectedChampionshipId('');
    setReturnToChampionship(false);
    setChampionshipForm(emptyChampionshipForm);
    setRacingImageFile(undefined);
    setRacingImagePreview('');
    setOrganizerImageFile(undefined);
    setOrganizerImagePreview('');
    setRacingDialog('championship');
    setError('');
  };
  const openCreateJob = () => {
    setSelectedJobId('');
    setJobForm(emptyJobForm);
    setJobImageFile(undefined);
    setJobLogoFile(undefined);
    setJobDialogOpen(true);
    setError('');
  };
  const openEditJob = () => {
    if (!selectedJob) { setError('Select a job to edit.'); return; }
    setJobForm({
      name: selectedJob.name,
      success_rate: String(selectedJob.success_rate),
      attempt_stamina: String(selectedJob.attempt_stamina),
      workday_stamina: String(selectedJob.workday_stamina),
      payout: String(selectedJob.payout),
      payout_freq_type: selectedJob.payout_freq_type,
      payout_freq: String(selectedJob.payout_freq),
      payout_freq_unit: selectedJob.payout_freq_unit,
      tags: selectedJob.tags,
      description: selectedJob.description,
    });
    setJobImageFile(undefined);
    setJobLogoFile(undefined);
    setJobDialogOpen(true);
    setError('');
  };
  const openCreateVenture = () => {
    setSelectedVentureId('');
    setVentureForm(emptyVentureForm);
    setVentureImageFile(undefined);
    setVentureDialogOpen(true);
    setError('');
  };
  const openEditVenture = () => {
    if (!selectedVenture) { setError('Select a venture to edit.'); return; }
    setVentureForm({
      activity_type: selectedVenture.activity_type === 'finance' ? 'finance' : 'trade',
      name: selectedVenture.name,
      success_rate: String(selectedVenture.success_rate),
      attempt_stamina: String(selectedVenture.attempt_stamina),
      payout: String(selectedVenture.payout),
      payout_freq_type: selectedVenture.payout_freq_type,
      payout_freq: String(selectedVenture.payout_freq),
      payout_freq_unit: selectedVenture.payout_freq_unit,
      tags: selectedVenture.tags,
      description: selectedVenture.description,
      repayment_amount: String(selectedVenture.repayment_amount),
      repayment_interval: String(selectedVenture.repayment_interval),
      repayment_interval_unit: selectedVenture.repayment_interval_unit,
      repayment_max_payments: String(selectedVenture.repayment_max_payments),
    });
    setVentureImageFile(undefined);
    setVentureDialogOpen(true);
    setError('');
  };
  const openCreateSponsor = () => {
    setSelectedSponsorId('');
    setSponsorForm(emptySponsorForm);
    setSponsorLogoFile(undefined);
    setSponsorLogoPreview('');
    setSponsorDialogOpen(true);
    setError('');
  };
  const openEditSponsor = () => {
    if (!selectedSponsor) { setError('Select a sponsor to edit.'); return; }
    setSponsorForm({
      name: selectedSponsor.name,
      tier: selectedSponsor.tier,
      interested_race_tiers: selectedSponsor.interested_race_tiers,
      preferred_categories: selectedSponsor.preferred_categories,
      base_cash: String(selectedSponsor.base_cash),
      monthly_payment: String(selectedSponsor.monthly_payment),
      repair_value: String(selectedSponsor.repair_value),
      brand: selectedSponsor.brand,
      minimum_xp: String(selectedSponsor.minimum_xp),
      required_license_id: selectedSponsor.required_license_id,
      requires_manager: selectedSponsor.requires_manager,
      feeder_win_required: selectedSponsor.feeder_win_required,
      maximum_feeder_level: String(selectedSponsor.maximum_feeder_level),
      feeder_championship_id: selectedSponsor.feeder_championship_id,
      feeder_car_object_id: selectedSponsor.feeder_car_object_id,
      feeder_position_car_object_ids: selectedSponsor.feeder_position_car_object_ids,
      target_championship_id: selectedSponsor.target_championship_id,
      target_car_object_id: selectedSponsor.target_car_object_id,
      renewal_top_position: String(selectedSponsor.renewal_top_position),
    });
    setSponsorLogoFile(undefined);
    setSponsorDialogOpen(true);
    setError('');
  };
  const openCreateProgressionEdge = () => {
    setSelectedProgressionEdgeId('');
    setProgressionEdgeForm(emptyProgressionEdgeForm);
    setProgressionEdgeDialogOpen(true);
    setError('');
  };
  const openEditProgressionEdge = () => {
    if (!selectedProgressionEdge) { setError('Select a progression relationship to edit.'); return; }
    setProgressionEdgeForm({
      source_id: selectedProgressionEdge.source_id,
      target_id: selectedProgressionEdge.target_id,
      edge_type: selectedProgressionEdge.edge_type,
      minimum_position: String(selectedProgressionEdge.minimum_position),
      priority: String(selectedProgressionEdge.priority),
      reason: selectedProgressionEdge.reason,
      required_tags: selectedProgressionEdge.required_tags,
      blocked_tags: selectedProgressionEdge.blocked_tags,
      car_used: selectedProgressionEdge.car_used,
    });
    setProgressionEdgeDialogOpen(true);
    setError('');
  };
  const openEditChampionship = () => {
    if (!selectedChampionship) { setError('Select a championship to edit.'); return; }
    setReturnToChampionship(false);
    setChampionshipForm({
      name: selectedChampionship.name,
      join_fee: String(selectedChampionship.join_fee),
      required_license_id: selectedChampionship.required_license_id,
      championship_rewards: parseRewards(selectedChampionship.championship_rewards),
      level: String(selectedChampionship.level),
      description: selectedChampionship.description_html,
      rounds: selectedChampionship.rounds,
    });
    setRacingImageFile(undefined);
    setOrganizerImageFile(undefined);
    setRacingDialog('championship');
    setError('');
  };

  const saveRaceOrChampionship = async () => {
    setSaving(true);
    try {
       const image = racingImageFile
         ? (await imagePair(racingImageFile, racingDialog === 'championship')).image_base64
         : undefined;
      const organizerImage = organizerImageFile
         ? (await imagePair(organizerImageFile, true)).image_base64
        : undefined;
      if (racingDialog === 'race') {
        if (!rewardsAreValid(raceForm.position_rewards)) {
          setError('Enter each race reward as a unique positive position and non-negative whole amount.');
          return;
        }
        const positionRewards = serializeRewards(raceForm.position_rewards);
        const request: DatasetRaceRequest = {
          dataset_path: datasetPath, edit_id: selectedRaceId || undefined,
          name: raceForm.name, day_of_year: Number(raceForm.day_of_year),
          entry_fee: Number(raceForm.entry_fee), reward_pool: Number(raceForm.reward_pool),
          tags: raceForm.tags, required_license_id: raceForm.required_license_id,
          required_object_ids: raceForm.required_object_ids, quest_id: raceForm.quest_id,
          position_rewards: positionRewards,
          organizer_image_base64: organizerImage,
          description: raceForm.description, image_base64: image,
          event_type: raceForm.event_type,
          venue_name: raceForm.venue_name,
          race_class: raceForm.race_class,
          qualifying_sessions: Number(raceForm.qualifying_sessions),
          race_distance_laps: Number(raceForm.race_distance_laps),
          start_grid: raceForm.start_grid,
          opponent_count: Number(raceForm.opponent_count),
        };
        if (!request.name.trim() || !Number.isInteger(request.day_of_year) || request.day_of_year < 0 ||
            !Number.isInteger(request.entry_fee) || request.entry_fee < 0 ||
            !Number.isInteger(request.reward_pool) || request.reward_pool < 0 ||
            !Number.isInteger(request.qualifying_sessions) || (request.qualifying_sessions ?? 0) < 1 ||
            !Number.isInteger(request.race_distance_laps) || (request.race_distance_laps ?? 0) < 1 ||
            !Number.isInteger(request.opponent_count) || (request.opponent_count ?? 0) < 1) {
          setError('Enter a race name, non-negative day, entry fee, reward pool, and positive qualifying/lap/opponent values.');
          return;
        }
        await saveDatasetRace(request);
      } else if (racingDialog === 'championship') {
        if (!rewardsAreValid(championshipForm.championship_rewards)) {
          setError('Enter each championship reward as a unique positive position and non-negative whole amount.');
          return;
        }
        const championshipRewards = serializeRewards(championshipForm.championship_rewards);
        const request: DatasetChampionshipRequest = {
          dataset_path: datasetPath, edit_id: selectedChampionshipId || undefined,
          name: championshipForm.name, join_fee: Number(championshipForm.join_fee),
          required_license_id: championshipForm.required_license_id,
          championship_rewards: championshipRewards,
          level: Number(championshipForm.level), description: championshipForm.description,
          organizer_image_base64: organizerImage,
          image_base64: image,
          rounds: championshipForm.rounds,
        };
        if (!request.name.trim() || !Number.isInteger(request.join_fee) || request.join_fee < 0 ||
            !Number.isInteger(request.level) || request.level < 0) {
          setError('Enter a championship name, non-negative join fee, and level.');
          return;
        }
        await saveDatasetChampionship(request);
      }
      const updatedCatalog = await refresh();
      if (racingDialog === 'race' && returnToChampionship && updatedCatalog) {
        const updatedChampionship = updatedCatalog.championships.find(
          (championship) => championship.id === selectedChampionshipId,
        );
        if (updatedChampionship) {
          setChampionshipForm({
            name: updatedChampionship.name,
            join_fee: String(updatedChampionship.join_fee),
            required_license_id: updatedChampionship.required_license_id,
            championship_rewards: parseRewards(updatedChampionship.championship_rewards),
            level: String(updatedChampionship.level),
            description: updatedChampionship.description_html,
            rounds: updatedChampionship.rounds,
          });
          setRacingDialog('championship');
        } else {
          setRacingDialog(null);
        }
      } else {
        setRacingDialog(null);
      }
      setReturnToChampionship(false);
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveJob = async () => {
    const request: DatasetJobRequest = {
      dataset_path: datasetPath,
      edit_id: selectedJobId || undefined,
      name: jobForm.name,
      success_rate: Number(jobForm.success_rate),
      attempt_stamina: Number(jobForm.attempt_stamina),
      workday_stamina: Number(jobForm.workday_stamina),
      payout: Number(jobForm.payout),
      payout_freq_type: jobForm.payout_freq_type,
      payout_freq: Number(jobForm.payout_freq),
      payout_freq_unit: jobForm.payout_freq_unit,
      tags: jobForm.tags,
      description: jobForm.description,
    };
    if (!request.name.trim() || !Number.isFinite(request.success_rate) || request.success_rate < 0 ||
        request.success_rate > 1 || !Number.isFinite(request.attempt_stamina) || request.attempt_stamina < 0 ||
        !Number.isFinite(request.workday_stamina) || request.workday_stamina < 0 ||
        !Number.isFinite(request.payout) || request.payout < 0 ||
        !Number.isInteger(request.payout_freq) || request.payout_freq < 0) {
      setError('Enter a job name, a success rate from 0 to 1, non-negative stamina costs and payout, and a valid frequency.');
      return;
    }
    setSaving(true);
    try {
      if (jobImageFile) {
        const pair = await imagePair(jobImageFile);
        request.image_base64 = pair.image_base64;
      }
      if (jobLogoFile) request.logo_image_base64 = (await imagePair(jobLogoFile, true)).image_base64;
      const saved = await saveDatasetJob(request);
      await refresh();
      setSelectedJobId(saved.id);
      setJobDialogOpen(false);
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveVenture = async () => {
    const request: DatasetVentureRequest = {
      dataset_path: datasetPath,
      edit_id: selectedVentureId || undefined,
      activity_type: ventureForm.activity_type,
      name: ventureForm.name,
      success_rate: Number(ventureForm.success_rate),
      attempt_stamina: Number(ventureForm.attempt_stamina),
      payout: Number(ventureForm.payout),
      payout_freq_type: ventureForm.payout_freq_type,
      payout_freq: Number(ventureForm.payout_freq),
      payout_freq_unit: ventureForm.payout_freq_unit,
      tags: ventureForm.tags,
      description: ventureForm.description,
      repayment_amount: Number(ventureForm.repayment_amount),
      repayment_interval: Number(ventureForm.repayment_interval),
      repayment_interval_unit: ventureForm.repayment_interval_unit,
      repayment_max_payments: Number(ventureForm.repayment_max_payments),
    };
    if (!request.name.trim() || !['trade', 'finance'].includes(request.activity_type) ||
      (!selectedVentureId && request.activity_type === 'finance') ||
      !Number.isFinite(request.success_rate) || request.success_rate < 0 ||
        request.success_rate > 1 || !Number.isFinite(request.attempt_stamina) || request.attempt_stamina < 0 ||
        !Number.isFinite(request.payout) || request.payout < 0 ||
        !Number.isInteger(request.payout_freq) || request.payout_freq < 0 ||
        !Number.isFinite(request.repayment_amount) || request.repayment_amount < 0 ||
        !Number.isInteger(request.repayment_interval) || request.repayment_interval < 0 ||
        !Number.isInteger(request.repayment_max_payments) || request.repayment_max_payments < 0 ||
        (request.activity_type === 'finance' &&
          (request.repayment_amount <= 0 || request.repayment_interval <= 0 ||
            !request.repayment_interval_unit.trim() || request.repayment_max_payments <= 0))) {
      setError('Enter a venture name, a success rate from 0 to 1, non-negative stamina and payout, and a valid frequency.');
      return;
    }
    setSaving(true);
    try {
      if (ventureImageFile) request.image_base64 = (await imagePair(ventureImageFile)).image_base64;
      const saved = await saveDatasetVenture(request);
      await refresh();
      setSelectedVentureId(saved.id);
      setVentureDialogOpen(false);
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveSponsor = async () => {
    const request: DatasetSponsorRequest = {
      dataset_path: datasetPath,
      edit_id: selectedSponsorId || undefined,
      name: sponsorForm.name,
      tier: sponsorForm.tier,
      interested_race_tiers: sponsorForm.interested_race_tiers,
      preferred_categories: sponsorForm.preferred_categories,
      base_cash: Number(sponsorForm.base_cash),
      monthly_payment: Number(sponsorForm.monthly_payment),
      repair_value: Number(sponsorForm.repair_value),
      brand: sponsorForm.brand,
      minimum_xp: Number(sponsorForm.minimum_xp),
      required_license_id: sponsorForm.required_license_id,
      requires_manager: sponsorForm.requires_manager,
      feeder_win_required: sponsorForm.feeder_win_required,
      maximum_feeder_level: Number(sponsorForm.maximum_feeder_level),
      feeder_championship_id: sponsorForm.feeder_championship_id,
      feeder_car_object_id: sponsorForm.feeder_car_object_id,
      feeder_position_car_object_ids: sponsorForm.feeder_position_car_object_ids,
      target_championship_id: sponsorForm.target_championship_id,
      target_car_object_id: sponsorForm.target_car_object_id,
      renewal_top_position: Number(sponsorForm.renewal_top_position),
    };
    if (!request.name.trim() || !request.tier.trim() ||
        [request.base_cash, request.monthly_payment, request.repair_value, request.minimum_xp,
          request.maximum_feeder_level, request.renewal_top_position].some((value) => !Number.isFinite(value) || value < 0)) {
      setError('Enter a sponsor name, tier, and non-negative numeric values.');
      return;
    }
    setSaving(true);
    try {
      if (sponsorLogoFile) request.logo_image_base64 = (await imagePair(sponsorLogoFile, true, 512, 144)).image_base64;
      const saved = await saveDatasetSponsor(request);
      await refresh();
      setSelectedSponsorId(saved.id);
      setSponsorDialogOpen(false);
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveProgressionEdge = async () => {
    const request: DatasetProgressionEdgeRequest = {
      dataset_path: datasetPath,
      edit_id: selectedProgressionEdgeId || undefined,
      source_id: progressionEdgeForm.source_id,
      target_id: progressionEdgeForm.target_id,
      edge_type: progressionEdgeForm.edge_type,
      minimum_position: Number(progressionEdgeForm.minimum_position),
      priority: Number(progressionEdgeForm.priority),
      reason: progressionEdgeForm.reason,
      required_tags: progressionEdgeForm.required_tags,
      blocked_tags: progressionEdgeForm.blocked_tags,
      car_used: progressionEdgeForm.car_used,
    };
    if (!request.source_id.trim() || !request.target_id.trim() || !request.edge_type.trim()
      || !Number.isInteger(request.minimum_position) || request.minimum_position < 0
      || !Number.isInteger(request.priority) || request.priority < 0) {
      setError('Enter source and target championships, edge type, and valid non-negative position/priority values.');
      return;
    }
    setSaving(true);
    try {
      const saved = await saveDatasetProgressionEdge(request);
      await refresh();
      setSelectedProgressionEdgeId(saved.id);
      setProgressionEdgeDialogOpen(false);
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveProgressionLayout = async (layouts: DatasetEditorProgressionLayout[]) => {
    setSaving(true);
    try {
      await saveDatasetProgressionLayout(datasetPath, layouts);
      await refresh();
      setError('Progression layout saved.');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveProgressionEdgesDraft = async (edges: DatasetEditorProgressionEdge[]) => {
    setSaving(true);
    try {
      await saveDatasetProgressionEdgesDraft(datasetPath, edges);
      await refresh();
      setError('Progression relationship draft saved.');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const applyProgressionDraft = async () => {
    if (!window.confirm('Apply the progression draft and overwrite progression_edges.csv?')) return;
    setSaving(true);
    try {
      await applyDatasetProgressionDraft(datasetPath);
      await refresh();
      setError('Progression relationships applied to the dataset.');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const save = async () => {
    const price = Number(form.price);
    const weight = Number(form.weight_kg);
    const power = Number(form.max_power_hp);
    if (!form.name.trim() || !Number.isInteger(price) || price < 0 ||
        !Number.isInteger(weight) || weight <= 0 ||
        !Number.isInteger(power) || power <= 0) {
      setError('Enter a name, non-negative whole price, and positive whole weight and power.');
      return;
    }
    const maintenanceCosts = Object.fromEntries(
      COST_RATES.map(([key, label]) => {
        const amount = Number(costValues[key]);
        return [key, amount];
      }),
    );
    if (Object.values(maintenanceCosts).some((amount) => !Number.isInteger(amount) || amount < 0)) {
      setError('Enter a non-negative whole number for every maintenance cost.');
      return;
    }
    const summary = COST_RATES
      .map(([key, label]) => `${label}: ${maintenanceCosts[key].toLocaleString()}`)
      .join('\n');
    if (!window.confirm(`Calculated maintenance costs:\n\n${summary}\n\nSave this car?`)) return;
    setSaving(true);
    try {
      const pair = imageFile || !selectedId ? await imagePair(imageFile) : undefined;
      const request: DatasetCarRequest = {
        dataset_path: datasetPath,
        edit_id: selectedId || undefined,
        name: form.name,
        price,
        weight_kg: weight,
        max_power_hp: power,
        trailer_id: form.trailer_id,
        maintenance_costs: maintenanceCosts,
        image_base64: pair?.image_base64,
        thumbnail_base64: pair?.thumbnail_base64,
      };
      const saved = await saveDatasetCar(request);
      await refresh();
      setSelectedId(saved.id);
      setDialogOpen(false);
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const importAddon = async () => {
    const archive = await selectDatasetAddonArchive();
    if (!archive) return;
    setSaving(true);
    try {
      const installed = await importDatasetAddon(datasetPath, archive);
      await refresh();
      setError('');
      window.alert(`Add-on installed: ${installed.name}${installed.version ? ` (${installed.version})` : ''}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  };

  const saveChanges = async () => {
    if (dialogOpen) {
      await save();
    } else if (racingDialog) {
      await saveRaceOrChampionship();
    } else if (jobDialogOpen) {
      await saveJob();
    } else if (ventureDialogOpen) {
      await saveVenture();
    } else if (sponsorDialogOpen) {
      await saveSponsor();
    } else if (progressionEdgeDialogOpen) {
      await saveProgressionEdge();
    } else {
      setError('Open an editor before saving changes.');
    }
  };

  return (
    <div className="dataset-editor-screen" data-testid="dataset-editor">
      <header className="dataset-editor-header">
        <h1>Dataset Editor</h1>
        <div className="dataset-editor-header-actions">
          <button
            type="button"
            onClick={() => void saveChanges()}
            disabled={saving || (!dialogOpen && !racingDialog && !jobDialogOpen && !ventureDialogOpen && !sponsorDialogOpen)}
          >
            {saving ? 'Saving…' : 'Save changes'}
          </button>
          <button type="button" onClick={() => setExitConfirmOpen(true)}>
            Exit
          </button>
        </div>
      </header>
      {error && <p role="alert" className="dataset-editor-error">{error}</p>}
      <div className="dataset-editor-sections">
        <section className="dataset-editor-section dataset-editor-car-section">
          <h2>Cars</h2>
          <div className="dataset-editor-car-controls">
            <label className="dataset-editor-selector">
              Existing cars
              <select value={selectedId} onChange={(event) => setSelectedId(event.target.value)}>
                <option value="">Select a car</option>
                {catalog.cars.map((car) => <option key={car.id} value={car.id}>{car.name}</option>)}
              </select>
            </label>
            <div className="dataset-editor-section-actions">
              <button type="button" onClick={openCreate}>Add car</button>
              <button type="button" onClick={openEdit} disabled={!selectedCar}>Edit car</button>
              <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('car', selectedId, selectedCar?.name || 'car')} disabled={!selectedCar || saving}>Delete car</button>
            </div>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-future-section">
          <h2>Races</h2>
          <label className="dataset-editor-selector">
            Existing races
            <select value={selectedRaceId} onChange={(event) => setSelectedRaceId(event.target.value)}>
              <option value="">Select a race or event</option>
              {catalog.races.map((race) => <option key={race.id} value={race.id}>{race.name}</option>)}
            </select>
          </label>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={openCreateRace}>Add race</button>
            <button type="button" onClick={() => openEditRace()} disabled={!selectedRace}>Edit race</button>
            <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('race', selectedRaceId, selectedRace?.name || 'race')} disabled={!selectedRace || saving}>Delete race</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-future-section">
          <h2>Championships</h2>
          <label className="dataset-editor-selector">
            Existing championships
            <select value={selectedChampionshipId} onChange={(event) => setSelectedChampionshipId(event.target.value)}>
              <option value="">Select a championship</option>
              {catalog.championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
            </select>
          </label>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={openCreateChampionship}>Add championship</button>
            <button type="button" onClick={openEditChampionship} disabled={!selectedChampionship}>Edit championship</button>
            <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('championship', selectedChampionshipId, selectedChampionship?.name || 'championship')} disabled={!selectedChampionship || saving}>Delete championship</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-jobs-section">
          <h2>Jobs</h2>
          <label className="dataset-editor-selector">
            Existing jobs
            <select value={selectedJobId} onChange={(event) => setSelectedJobId(event.target.value)}>
              <option value="">Select a job</option>
              {catalog.jobs.map((job) => <option key={job.id} value={job.id}>{job.name}</option>)}
            </select>
          </label>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={openCreateJob}>Add job</button>
            <button type="button" onClick={openEditJob} disabled={!selectedJob}>Edit job</button>
            <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('job', selectedJobId, selectedJob?.name || 'job')} disabled={!selectedJob || saving}>Delete job</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-ventures-section">
          <h2>Ventures</h2>
          <label className="dataset-editor-selector">
            Existing ventures
            <select value={selectedVentureId} onChange={(event) => setSelectedVentureId(event.target.value)}>
              <option value="">Select a venture</option>
              {catalog.ventures.map((venture) => <option key={venture.id} value={venture.id}>{venture.name}</option>)}
            </select>
          </label>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={openCreateVenture}>Add venture</button>
            <button type="button" onClick={openEditVenture} disabled={!selectedVenture}>Edit venture</button>
            <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('venture', selectedVentureId, selectedVenture?.name || 'venture')} disabled={!selectedVenture || saving}>Delete venture</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-sponsors-section">
          <h2>Sponsors</h2>
          <label className="dataset-editor-selector">
            Existing sponsors
            <select value={selectedSponsorId} onChange={(event) => setSelectedSponsorId(event.target.value)}>
              <option value="">Select a sponsor</option>
              {catalog.sponsors.map((sponsor) => <option key={sponsor.id} value={sponsor.id}>{sponsor.name}</option>)}
            </select>
          </label>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={openCreateSponsor}>Add sponsor</button>
            <button type="button" onClick={openEditSponsor} disabled={!selectedSponsor}>Edit sponsor</button>
            <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('sponsor', selectedSponsorId, selectedSponsor?.name || 'sponsor')} disabled={!selectedSponsor || saving}>Delete sponsor</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-progression-section">
          <h2>Progression relationships</h2>
          <label className="dataset-editor-selector">
            Existing relationships
            <select value={selectedProgressionEdgeId} onChange={(event) => setSelectedProgressionEdgeId(event.target.value)}>
              <option value="">Select a relationship</option>
              {catalog.progression_edges.map((edge) => <option key={edge.id} value={edge.id}>{edge.source_id} → {edge.target_id} ({edge.edge_type})</option>)}
            </select>
          </label>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={openCreateProgressionEdge}>Add relationship</button>
            <button type="button" onClick={openEditProgressionEdge} disabled={!selectedProgressionEdge}>Edit relationship</button>
            <button className="dataset-editor-delete-button" type="button" onClick={() => void deleteEntry('progression_edge', selectedProgressionEdgeId, selectedProgressionEdge?.id || 'relationship')} disabled={!selectedProgressionEdge || saving}>Delete relationship</button>
            <button type="button" onClick={() => void applyProgressionDraft()} disabled={saving || catalog.progression_edges.length === 0}>Apply progression changes</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-progression-map-section">
          <h2>Progression map</h2>
          <p>Open the temporary map to arrange championship boxes and inspect their live relationships. Layout changes are not saved.</p>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={() => { setProgressionSaveRequest(0); setProgressionMapOpen(true); }}>Open progression map</button>
          </div>
        </section>
        <section className="dataset-editor-section dataset-editor-addons-section">
          <h2>Add-on packs</h2>
          <p>
            Add-ons add new cars, races, championships, events, images, and HTML on top of this
            dataset. Packs must be additive and cannot replace existing stable IDs or assets.
          </p>
          <div className="dataset-editor-section-actions">
            <button type="button" onClick={() => void importAddon()} disabled={saving}>Import add-on (.zip)</button>
          </div>
          {addons.length > 0 ? (
            <ul>
              {addons.map((addon) => (
                <li key={addon.id}>
                  <strong>{addon.name}</strong>
                  {addon.version ? ` (${addon.version})` : ''}
                  {addon.description ? ` — ${addon.description}` : ''}
                </li>
              ))}
            </ul>
          ) : (
            <p>No add-on packs are installed.</p>
          )}
        </section>
      </div>
      {dialogOpen && (
        <div className="dataset-editor-dialog-backdrop" role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="car-dialog-title">
            <h2 id="car-dialog-title">{selectedId ? 'Edit car' : 'Add car'}</h2>
            <label>Name<input value={form.name} onChange={(event) => update('name', event.target.value)} /></label>
            <label>Price<input type="number" min="0" step="1" value={form.price} onChange={(event) => updatePrice(event.target.value)} /></label>
            <label>Weight (kg)<input type="number" min="1" step="1" value={form.weight_kg} onChange={(event) => update('weight_kg', event.target.value)} /></label>
            <label>Power (hp)<input type="number" min="1" step="1" value={form.max_power_hp} onChange={(event) => update('max_power_hp', event.target.value)} /></label>
            <label>Required trailer
              <select value={form.trailer_id} onChange={(event) => update('trailer_id', event.target.value)}>
                <option value="">No trailer required</option>
                {catalog.trailers.map((trailer) => <option key={trailer.id} value={trailer.id}>{trailer.name}</option>)}
              </select>
            </label>
            <label>Picture (normalized to 800×600)<input type="file" accept="image/*" onChange={(event) => setImageFile(event.target.files?.[0])} /></label>
            {selectedCar?.image_path && <p>Current image path: <code>{selectedCar.image_path}</code></p>}
            {imagePreview && <img className="dataset-editor-image-preview" src={imagePreview} alt="Car preview" />}
            <p>Without a picture, a placeholder JPEG is used.</p>
            <h3>Calculated maintenance costs</h3>
            <ul className="dataset-editor-cost-list">
              {COST_RATES.map(([key, label]) => (
                <li key={key}>
                  <label>{label}
                    <input
                      type="number"
                      min="0"
                      step="1"
                      value={costValues[key]}
                      onChange={(event) => setCostValues((current) => ({ ...current, [key]: event.target.value }))}
                    />
                  </label>
                </li>
              ))}
            </ul>
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={() => setDialogOpen(false)} disabled={saving} className="danger-ghost">Cancel</button>
              <button type="button" onClick={() => void save()} disabled={saving}>{saving ? 'Saving…' : 'Save car'}</button>
            </div>
          </section>
        </div>
      )}
      {jobDialogOpen && (
        <div className="dataset-editor-dialog-backdrop" role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="job-dialog-title">
            <h2 id="job-dialog-title">{selectedJobId ? 'Edit job' : 'Add job'}</h2>
            <label>Name<input value={jobForm.name} onChange={(event) => setJobForm({ ...jobForm, name: event.target.value })} /></label>
            <label>Success rate<input type="number" min="0" max="1" step="0.01" value={jobForm.success_rate} onChange={(event) => setJobForm({ ...jobForm, success_rate: event.target.value })} /></label>
            <label>Stamina to apply<input type="number" min="0" step="1" value={jobForm.attempt_stamina} onChange={(event) => setJobForm({ ...jobForm, attempt_stamina: event.target.value })} /></label>
            <label>Stamina per workday<input type="number" min="0" step="1" value={jobForm.workday_stamina} onChange={(event) => setJobForm({ ...jobForm, workday_stamina: event.target.value })} /></label>
            <label>Payout<input type="number" min="0" step="1" value={jobForm.payout} onChange={(event) => setJobForm({ ...jobForm, payout: event.target.value })} /></label>
            <label>Payout frequency type<input value={jobForm.payout_freq_type} onChange={(event) => setJobForm({ ...jobForm, payout_freq_type: event.target.value })} /></label>
            <label>Payout frequency<input type="number" min="0" step="1" value={jobForm.payout_freq} onChange={(event) => setJobForm({ ...jobForm, payout_freq: event.target.value })} /></label>
            <label>Payout frequency unit<input value={jobForm.payout_freq_unit} onChange={(event) => setJobForm({ ...jobForm, payout_freq_unit: event.target.value })} /></label>
            <label>Tags<input value={jobForm.tags} onChange={(event) => setJobForm({ ...jobForm, tags: event.target.value })} /></label>
            <label>Description<textarea value={jobForm.description} onChange={(event) => setJobForm({ ...jobForm, description: event.target.value })} /></label>
            <label>Job picture<input type="file" accept="image/*" onChange={(event) => setJobImageFile(event.target.files?.[0])} /></label>
            {selectedJob?.image_path && <p>Current image path: <code>{selectedJob.image_path}</code></p>}
            <label>Employer/logo picture<input type="file" accept="image/*" onChange={(event) => setJobLogoFile(event.target.files?.[0])} /></label>
            {selectedJob?.logo_image_path && <p>Current logo path: <code>{selectedJob.logo_image_path}</code></p>}
            <p>The 400×300 thumbnail is regenerated from the saved job picture on every save.</p>
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={() => setJobDialogOpen(false)} disabled={saving} className="danger-ghost">Cancel</button>
              <button type="button" onClick={() => void saveJob()} disabled={saving}>{saving ? 'Saving…' : 'Save job'}</button>
            </div>
          </section>
        </div>
      )}
      {ventureDialogOpen && (
        <div className="dataset-editor-dialog-backdrop" role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="venture-dialog-title">
            <h2 id="venture-dialog-title">{selectedVentureId ? 'Edit venture' : 'Add venture'}</h2>
            <label>Activity type
              <select
                value={ventureForm.activity_type}
                onChange={(event) => setVentureForm({
                  ...ventureForm,
                  activity_type: event.target.value as VentureForm['activity_type'],
                })}
                disabled={Boolean(!selectedVentureId)}
              >
                <option value="trade">Trade</option>
                <option value="finance">Finance / loan</option>
              </select>
            </label>
            <label>Name<input value={ventureForm.name} onChange={(event) => setVentureForm({ ...ventureForm, name: event.target.value })} /></label>
            <label>Success rate<input type="number" min="0" max="1" step="0.01" value={ventureForm.success_rate} onChange={(event) => setVentureForm({ ...ventureForm, success_rate: event.target.value })} /></label>
            <label>Stamina to apply<input type="number" min="0" step="1" value={ventureForm.attempt_stamina} onChange={(event) => setVentureForm({ ...ventureForm, attempt_stamina: event.target.value })} /></label>
            <label>Payout<input type="number" min="0" step="1" value={ventureForm.payout} onChange={(event) => setVentureForm({ ...ventureForm, payout: event.target.value })} /></label>
            <label>Payout frequency type<input value={ventureForm.payout_freq_type} onChange={(event) => setVentureForm({ ...ventureForm, payout_freq_type: event.target.value })} /></label>
            <label>Payout frequency<input type="number" min="0" step="1" value={ventureForm.payout_freq} onChange={(event) => setVentureForm({ ...ventureForm, payout_freq: event.target.value })} /></label>
            <label>Payout frequency unit<input value={ventureForm.payout_freq_unit} onChange={(event) => setVentureForm({ ...ventureForm, payout_freq_unit: event.target.value })} /></label>
            {ventureForm.activity_type === 'finance' && (
              <>
                <h3>Loan repayment</h3>
                <label>Payment amount<input type="number" min="0" step="0.01" value={ventureForm.repayment_amount} onChange={(event) => setVentureForm({ ...ventureForm, repayment_amount: event.target.value })} /></label>
                <label>Payment interval<input type="number" min="1" step="1" value={ventureForm.repayment_interval} onChange={(event) => setVentureForm({ ...ventureForm, repayment_interval: event.target.value })} /></label>
                <label>Payment interval unit<input value={ventureForm.repayment_interval_unit} onChange={(event) => setVentureForm({ ...ventureForm, repayment_interval_unit: event.target.value })} /></label>
                <label>Number of payments<input type="number" min="1" step="1" value={ventureForm.repayment_max_payments} onChange={(event) => setVentureForm({ ...ventureForm, repayment_max_payments: event.target.value })} /></label>
              </>
            )}
            <label>Tags<input value={ventureForm.tags} onChange={(event) => setVentureForm({ ...ventureForm, tags: event.target.value })} /></label>
            <label>Description<textarea value={ventureForm.description} onChange={(event) => setVentureForm({ ...ventureForm, description: event.target.value })} /></label>
            <label>Venture picture<input type="file" accept="image/*" onChange={(event) => setVentureImageFile(event.target.files?.[0])} /></label>
            {selectedVenture?.image_path && <p>Current image path: <code>{selectedVenture.image_path}</code></p>}
            <p>The source image path is retained when no replacement is selected; the 400×300 thumbnail is regenerated when a raster image is available. Finance / loan activities update their repayment obligation here.</p>
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={() => setVentureDialogOpen(false)} disabled={saving} className="danger-ghost">Cancel</button>
              <button type="button" onClick={() => void saveVenture()} disabled={saving}>{saving ? 'Saving…' : 'Save venture'}</button>
            </div>
          </section>
        </div>
      )}
      {sponsorDialogOpen && (
        <div className="dataset-editor-dialog-backdrop" role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="sponsor-dialog-title">
            <h2 id="sponsor-dialog-title">{selectedSponsorId ? 'Edit sponsor' : 'Add sponsor'}</h2>
            <label>Name<input value={sponsorForm.name} onChange={(event) => setSponsorForm({ ...sponsorForm, name: event.target.value })} /></label>
            <label>Sponsor tier<input value={sponsorForm.tier} onChange={(event) => setSponsorForm({ ...sponsorForm, tier: event.target.value })} placeholder="local, regional, national…" /></label>
            <label>Interested race tiers<input value={sponsorForm.interested_race_tiers} onChange={(event) => setSponsorForm({ ...sponsorForm, interested_race_tiers: event.target.value })} placeholder="local;regional;national" /></label>
            <label>Preferred categories<input value={sponsorForm.preferred_categories} onChange={(event) => setSponsorForm({ ...sponsorForm, preferred_categories: event.target.value })} placeholder="race;championship;year" /></label>
            <label>Brand / sponsor motivation<input value={sponsorForm.brand} onChange={(event) => setSponsorForm({ ...sponsorForm, brand: event.target.value })} /></label>
            <label>Base cash<input type="number" min="0" step="25" value={sponsorForm.base_cash} onChange={(event) => setSponsorForm({ ...sponsorForm, base_cash: event.target.value })} /></label>
            <label>Monthly payment<input type="number" min="0" step="25" value={sponsorForm.monthly_payment} onChange={(event) => setSponsorForm({ ...sponsorForm, monthly_payment: event.target.value })} /></label>
            <label>Repair value<input type="number" min="0" step="25" value={sponsorForm.repair_value} onChange={(event) => setSponsorForm({ ...sponsorForm, repair_value: event.target.value })} /></label>
            <label>Minimum XP<input type="number" min="0" step="1" value={sponsorForm.minimum_xp} onChange={(event) => setSponsorForm({ ...sponsorForm, minimum_xp: event.target.value })} /></label>
            <label>Required licence ID<input value={sponsorForm.required_license_id} onChange={(event) => setSponsorForm({ ...sponsorForm, required_license_id: event.target.value })} /></label>
            <label>Sponsor logo<input type="file" accept="image/*" onChange={(event) => setSponsorLogoFile(event.target.files?.[0])} /></label>
            {selectedSponsor?.logo_image_path && <p>Current logo path: <code>{selectedSponsor.logo_image_path}</code></p>}
            {sponsorLogoPreview && <img className="dataset-editor-image-preview" src={sponsorLogoPreview} alt="Sponsor logo preview" />}
            <fieldset className="dataset-editor-sponsor-programme">
              <legend>Optional sporting and programme conditions</legend>
              <p>Leave these fields inactive for a regular sponsor. Combining them creates a conditional programme, such as a factory-driver offer.</p>
              <label><input type="checkbox" checked={sponsorForm.requires_manager} onChange={(event) => setSponsorForm({ ...sponsorForm, requires_manager: event.target.checked })} /> Requires an active manager</label>
              <label><input type="checkbox" checked={sponsorForm.feeder_win_required} onChange={(event) => setSponsorForm({ ...sponsorForm, feeder_win_required: event.target.checked })} /> Requires a previous championship win</label>
              <label>Maximum feeder championship level<input type="number" min="0" step="1" value={sponsorForm.maximum_feeder_level} onChange={(event) => setSponsorForm({ ...sponsorForm, maximum_feeder_level: event.target.value })} /></label>
              <label>Feeder championship
                <select value={sponsorForm.feeder_championship_id} onChange={(event) => setSponsorForm({ ...sponsorForm, feeder_championship_id: event.target.value })}>
                  <option value="">No specific feeder championship</option>
                  {catalog.championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
                </select>
              </label>
              <label>Feeder car
                <select value={sponsorForm.feeder_car_object_id} onChange={(event) => setSponsorForm({ ...sponsorForm, feeder_car_object_id: event.target.value })}>
                  <option value="">Any feeder car</option>
                  {catalog.cars.map((car) => <option key={car.id} value={car.id}>{car.name}</option>)}
                </select>
              </label>
              <label>Finishing positions to supplied car
                <input value={sponsorForm.feeder_position_car_object_ids} onChange={(event) => setSponsorForm({ ...sponsorForm, feeder_position_car_object_ids: event.target.value })} placeholder="1:car_id;2-5:other_car_id" />
              </label>
              <label>Target championship
                <select value={sponsorForm.target_championship_id} onChange={(event) => setSponsorForm({ ...sponsorForm, target_championship_id: event.target.value })}>
                  <option value="">No target championship</option>
                  {catalog.championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
                </select>
              </label>
              <label>Target car
                <select value={sponsorForm.target_car_object_id} onChange={(event) => setSponsorForm({ ...sponsorForm, target_car_object_id: event.target.value })}>
                  <option value="">No target car</option>
                  {catalog.cars.map((car) => <option key={car.id} value={car.id}>{car.name}</option>)}
                </select>
              </label>
              <label>Renewal top position<input type="number" min="0" step="1" value={sponsorForm.renewal_top_position} onChange={(event) => setSponsorForm({ ...sponsorForm, renewal_top_position: event.target.value })} /></label>
            </fieldset>
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={() => setSponsorDialogOpen(false)} disabled={saving} className="danger-ghost">Cancel</button>
              <button type="button" onClick={() => void saveSponsor()} disabled={saving}>{saving ? 'Saving…' : 'Save sponsor'}</button>
            </div>
          </section>
        </div>
      )}
      {progressionEdgeDialogOpen && (
        <div className="dataset-editor-dialog-backdrop" role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="progression-edge-dialog-title">
            <h2 id="progression-edge-dialog-title">{selectedProgressionEdgeId ? 'Edit progression relationship' : 'Add progression relationship'}</h2>
            <label>Source championship
              <select
                value={progressionEdgeForm.source_id}
                onChange={(event) => {
                  const sourceId = event.target.value;
                  const nextOptions = championshipCarOptions(catalog.championships.find((championship) => championship.id === sourceId), catalog.cars, catalog.races);
                  setProgressionEdgeForm((current) => ({
                    ...current,
                    source_id: sourceId,
                    car_used: nextOptions.some((car) => car.id === current.car_used) ? current.car_used : '',
                  }));
                }}
              >
                <option value="">Select championship…</option>
                {catalog.championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
              </select>
            </label>
            <label>Target championship
              <select value={progressionEdgeForm.target_id} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, target_id: event.target.value })}>
                <option value="">Select championship…</option>
                {catalog.championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
              </select>
            </label>
            <label>Relationship type
              <select value={progressionEdgeForm.edge_type} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, edge_type: event.target.value })}>
                {PROGRESSION_EDGE_TYPES.map((type) => <option key={type} value={type}>{type}</option>)}
              </select>
            </label>
            <label>Minimum final position<input type="number" min="0" step="1" value={progressionEdgeForm.minimum_position} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, minimum_position: event.target.value })} /></label>
            <label>Car used
              <select value={progressionEdgeForm.car_used} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, car_used: event.target.value })}>
                <option value="">No car requirement</option>
                {progressionCarOptions.map((car) => <option key={car.id} value={car.id}>{car.name}</option>)}
              </select>
            </label>
            <label>Priority<input type="number" min="0" step="1" value={progressionEdgeForm.priority} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, priority: event.target.value })} /></label>
            <label>Reason shown to the player<textarea value={progressionEdgeForm.reason} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, reason: event.target.value })} /></label>
            <label>Required tags<input value={progressionEdgeForm.required_tags} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, required_tags: event.target.value })} placeholder="renault;professional_funding" /></label>
            <label>Blocked tags<input value={progressionEdgeForm.blocked_tags} onChange={(event) => setProgressionEdgeForm({ ...progressionEdgeForm, blocked_tags: event.target.value })} /></label>
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={() => setProgressionEdgeDialogOpen(false)} disabled={saving} className="danger-ghost">Cancel</button>
              <button type="button" onClick={() => void saveProgressionEdge()} disabled={saving}>{saving ? 'Saving…' : 'Save relationship'}</button>
            </div>
          </section>
        </div>
      )}
      {progressionMapOpen && (
        <div style={styles.progressionMapOverlay} role="dialog" aria-modal="true" aria-labelledby="progression-map-title">
          <header style={styles.progressionMapHeader}>
            <div>
              <h2 id="progression-map-title">Championship progression map</h2>
              <p>Right-click a championship to manage its relations. Click a relation line to edit it.</p>
            </div>
            <div style={styles.progressionMapHeaderActions}>
              <button type="button" onClick={() => setProgressionSaveRequest((current) => current + 1)} disabled={saving}>Save changes</button>
              <button type="button" onClick={() => { setProgressionMapOpen(false); setProgressionSaveRequest(0); }}>Close</button>
            </div>
          </header>
          <div style={styles.progressionMapFullArea}>
            <ProgressionMap
              championships={catalog.championships}
              cars={catalog.cars}
              races={catalog.races}
              edges={catalog.progression_edges}
              initialLayout={catalog.progression_layout}
              onSaveLayout={saveProgressionLayout}
              onSaveEdges={saveProgressionEdgesDraft}
              saveRequest={progressionSaveRequest}
            />
          </div>
        </div>
      )}
      {racingDialog && (
        <div className="dataset-editor-dialog-backdrop" role="presentation">
          <section className="dataset-editor-dialog" role="dialog" aria-modal="true" aria-labelledby="racing-dialog-title">
            <h2 id="racing-dialog-title">
              {racingDialog === 'race'
                ? (selectedRaceId ? 'Edit race' : 'Add race')
                : (selectedChampionshipId ? 'Edit championship' : 'Add championship')}
            </h2>
            {racingDialog === 'race' ? (
              <>
                <label>Event type<input value={raceForm.event_type} onChange={(event) => setRaceForm({ ...raceForm, event_type: event.target.value })} /></label>
                <label>Name<input value={raceForm.name} onChange={(event) => setRaceForm({ ...raceForm, name: event.target.value })} /></label>
                <label>Circuit / venue<input value={raceForm.venue_name} onChange={(event) => setRaceForm({ ...raceForm, venue_name: event.target.value })} placeholder="Derived from the event name when empty" /></label>
                <label>Class<input value={raceForm.race_class} onChange={(event) => setRaceForm({ ...raceForm, race_class: event.target.value })} placeholder="Derived from the championship when empty" /></label>
                <label>Qualifying sessions<input type="number" min="1" step="1" value={raceForm.qualifying_sessions} onChange={(event) => setRaceForm({ ...raceForm, qualifying_sessions: event.target.value })} /></label>
                <label>Distance (laps)<input type="number" min="1" step="1" value={raceForm.race_distance_laps} onChange={(event) => setRaceForm({ ...raceForm, race_distance_laps: event.target.value })} /></label>
                <label>Start grid<input value={raceForm.start_grid} onChange={(event) => setRaceForm({ ...raceForm, start_grid: event.target.value })} /></label>
                <label>Opponents<input type="number" min="1" step="1" value={raceForm.opponent_count} onChange={(event) => setRaceForm({ ...raceForm, opponent_count: event.target.value })} /></label>
                <label>Day of year<input type="number" min="0" step="1" value={raceForm.day_of_year} onChange={(event) => setRaceForm({ ...raceForm, day_of_year: event.target.value })} /></label>
                <label>Entry fee<input type="number" min="0" step="1" value={raceForm.entry_fee} onChange={(event) => setRaceForm({ ...raceForm, entry_fee: event.target.value })} /></label>
                <label>Reward pool<input type="number" min="0" step="1" value={raceForm.reward_pool} onChange={(event) => setRaceForm({ ...raceForm, reward_pool: event.target.value })} /></label>
                <label>Tags<input value={raceForm.tags} onChange={(event) => setRaceForm({ ...raceForm, tags: event.target.value })} /></label>
                <label>Required licence IDs
                  <select multiple value={selectedIds(raceForm.required_license_id)} onChange={(event) => setRaceForm({
                    ...raceForm,
                    required_license_id: Array.from(event.target.selectedOptions).map((option) => option.value).join(';'),
                  })}>
                    {catalog.requirement_options.filter((option) => option.object_type === 'license').map((option) => (
                      <option key={option.id} value={option.id}>{option.name} ({option.id})</option>
                    ))}
                  </select>
                </label>
                <label>Required vehicle/equipment IDs
                  <select multiple value={selectedIds(raceForm.required_object_ids)} onChange={(event) => setRaceForm({
                    ...raceForm,
                    required_object_ids: Array.from(event.target.selectedOptions).map((option) => option.value).join(';'),
                  })}>
                    {catalog.requirement_options.filter((option) => option.object_type === 'vehicle' || option.object_type === 'equipment').map((option) => (
                      <option key={option.id} value={option.id}>{option.name} ({option.id})</option>
                    ))}
                  </select>
                </label>
                <label>Championship ID
                  <select value={raceForm.quest_id} onChange={(event) => setRaceForm({ ...raceForm, quest_id: event.target.value })}>
                    <option value="">No championship</option>
                    {catalog.championships.map((championship) => <option key={championship.id} value={championship.id}>{championship.name}</option>)}
                  </select>
                </label>
                <fieldset className="dataset-editor-rewards">
                  <legend>Position rewards</legend>
                  {raceForm.position_rewards.map((reward, index) => (
                    <div className="dataset-editor-reward-row" key={`race-reward-${index}`}>
                      <input
                        type="number"
                        min="1"
                        step="1"
                        aria-label={`Race reward position ${index + 1}`}
                        placeholder="Position"
                        value={reward.position}
                        onChange={(event) => setRaceForm((current) => ({
                          ...current,
                          position_rewards: current.position_rewards.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, position: event.target.value } : item),
                        }))}
                      />
                      <input
                        type="number"
                        min="0"
                        step="1"
                        aria-label={`Race reward amount ${index + 1}`}
                        placeholder="Amount"
                        value={reward.amount}
                        onChange={(event) => setRaceForm((current) => ({
                          ...current,
                          position_rewards: current.position_rewards.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, amount: event.target.value } : item),
                        }))}
                      />
                      <button type="button" onClick={() => setRaceForm((current) => ({
                        ...current,
                        position_rewards: current.position_rewards.filter((_item, itemIndex) => itemIndex !== index),
                      }))}>Remove</button>
                    </div>
                  ))}
                  <button type="button" onClick={() => setRaceForm((current) => ({
                    ...current,
                    position_rewards: [...current.position_rewards, { position: String(current.position_rewards.length + 1), amount: '' }],
                  }))}>Add position reward</button>
                </fieldset>
                <label>Description<textarea value={raceForm.description} onChange={(event) => setRaceForm({ ...raceForm, description: event.target.value })} /></label>
              </>
            ) : (
              <>
                <label>Name<input value={championshipForm.name} onChange={(event) => setChampionshipForm({ ...championshipForm, name: event.target.value })} /></label>
                <label>Join fee<input type="number" min="0" step="1" value={championshipForm.join_fee} onChange={(event) => setChampionshipForm({ ...championshipForm, join_fee: event.target.value })} /></label>
                <label>Required licence IDs
                  <select multiple value={selectedIds(championshipForm.required_license_id)} onChange={(event) => setChampionshipForm({
                    ...championshipForm,
                    required_license_id: Array.from(event.target.selectedOptions).map((option) => option.value).join(';'),
                  })}>
                    {catalog.requirement_options.filter((option) => option.object_type === 'license').map((option) => (
                      <option key={option.id} value={option.id}>{option.name} ({option.id})</option>
                    ))}
                  </select>
                </label>
                <fieldset className="dataset-editor-rounds">
                  <legend>Championship events</legend>
                  {championshipForm.rounds.map((round, index) => (
                    <div className="dataset-editor-round-row" key={`${round.event_id}-${index}`}>
                      <select value={round.event_id} onChange={(event) => setChampionshipForm((current) => ({
                        ...current,
                        rounds: current.rounds.map((item, itemIndex) => itemIndex === index
                          ? { ...item, event_id: event.target.value, event_name: catalog.event_options.find((option) => option.id === event.target.value)?.name || '' }
                          : item),
                      }))}>
                        {catalog.event_options.map((option) => <option key={option.id} value={option.id}>{option.name} ({option.event_type})</option>)}
                      </select>
                      <button type="button" onClick={() => openEditRace(round.event_id, true)}>Edit event</button>
                      <button type="button" disabled={index === 0} onClick={() => setChampionshipForm((current) => {
                        const rounds = [...current.rounds]; [rounds[index - 1], rounds[index]] = [rounds[index], rounds[index - 1]]; return { ...current, rounds };
                      })}>Up</button>
                      <button type="button" disabled={index === championshipForm.rounds.length - 1} onClick={() => setChampionshipForm((current) => {
                        const rounds = [...current.rounds]; [rounds[index], rounds[index + 1]] = [rounds[index + 1], rounds[index]]; return { ...current, rounds };
                      })}>Down</button>
                      <button type="button" onClick={() => setChampionshipForm((current) => ({ ...current, rounds: current.rounds.filter((_item, itemIndex) => itemIndex !== index) }))}>Remove</button>
                    </div>
                  ))}
                  <button type="button" onClick={() => setChampionshipForm((current) => {
                    const event = catalog.event_options[0];
                    if (!event) return current;
                    return { ...current, rounds: [...current.rounds, { round: current.rounds.length + 1, event_id: event.id, event_name: event.name, day_of_year: 0, entry_fee: 0, reward_pool: 0, cars: '', points_awarded: 'no' }] };
                  })}>Add event</button>
                </fieldset>
                <fieldset className="dataset-editor-rewards">
                  <legend>Rewards</legend>
                  {championshipForm.championship_rewards.map((reward, index) => (
                    <div className="dataset-editor-reward-row" key={`championship-reward-${index}`}>
                      <input
                        type="number"
                        min="1"
                        step="1"
                        aria-label={`Championship reward position ${index + 1}`}
                        placeholder="Position"
                        value={reward.position}
                        onChange={(event) => setChampionshipForm((current) => ({
                          ...current,
                          championship_rewards: current.championship_rewards.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, position: event.target.value } : item),
                        }))}
                      />
                      <input
                        type="number"
                        min="0"
                        step="1"
                        aria-label={`Championship reward amount ${index + 1}`}
                        placeholder="Amount"
                        value={reward.amount}
                        onChange={(event) => setChampionshipForm((current) => ({
                          ...current,
                          championship_rewards: current.championship_rewards.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, amount: event.target.value } : item),
                        }))}
                      />
                      <button type="button" onClick={() => setChampionshipForm((current) => ({
                        ...current,
                        championship_rewards: current.championship_rewards.filter((_item, itemIndex) => itemIndex !== index),
                      }))}>Remove</button>
                    </div>
                  ))}
                  <button type="button" onClick={() => setChampionshipForm((current) => ({
                    ...current,
                    championship_rewards: [...current.championship_rewards, { position: String(current.championship_rewards.length + 1), amount: '' }],
                  }))}>Add reward</button>
                </fieldset>
                <label>Level<input type="number" min="0" step="1" value={championshipForm.level} onChange={(event) => setChampionshipForm({ ...championshipForm, level: event.target.value })} /></label>
                <label>Description<textarea value={championshipForm.description} onChange={(event) => setChampionshipForm({ ...championshipForm, description: event.target.value })} /></label>
              </>
            )}
            <label>Picture<input type="file" accept="image/*" onChange={(event) => setRacingImageFile(event.target.files?.[0])} /></label>
            {(racingDialog === 'race' ? selectedRace?.image_path : selectedChampionship?.image_path) && (
              <p>Current image path: <code>{racingDialog === 'race' ? selectedRace?.image_path : selectedChampionship?.image_path}</code></p>
            )}
            {racingImagePreview && (
              <img
                className="dataset-editor-image-preview"
                src={racingImagePreview}
                alt={racingDialog === 'race' ? 'Race preview' : 'Championship preview'}
              />
            )}
            <label>Organiser picture<input type="file" accept="image/*" onChange={(event) => setOrganizerImageFile(event.target.files?.[0])} /></label>
            {(racingDialog === 'race' ? selectedRace?.organizer_image_path : selectedChampionship?.organizer_image_path) && (
              <p>Current organiser image path: <code>{racingDialog === 'race' ? selectedRace?.organizer_image_path : selectedChampionship?.organizer_image_path}</code></p>
            )}
            {organizerImagePreview && (
              <img
                className="dataset-editor-image-preview"
                src={organizerImagePreview}
                alt="Organiser preview"
              />
            )}
            <div className="dataset-editor-dialog-actions">
              <button type="button" onClick={() => setRacingDialog(null)} disabled={saving} className="danger-ghost">Cancel</button>
              <button type="button" onClick={() => void saveRaceOrChampionship()} disabled={saving}>{saving ? 'Saving…' : 'Save'}</button>
            </div>
          </section>
        </div>
      )}
      {exitConfirmOpen && (
        <ConfirmModal
          title="Exit game?"
          message="Are you sure you want to exit the game?"
          secondaryLabel="Back to main"
          confirmLabel="Exit"
          onSecondary={() => {
            setExitConfirmOpen(false);
            onExitToMain();
          }}
          onConfirm={() => void getCurrentWindow().close()}
          onCancel={() => setExitConfirmOpen(false)}
        />
      )}
    </div>
  );
};
