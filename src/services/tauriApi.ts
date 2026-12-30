import { invoke } from '@tauri-apps/api/core';
import { open, save as saveFile } from '@tauri-apps/plugin-dialog';
import type {
  EventStartResult,
  EventEligibility,
  ObjectTransactionEligibility,
  ChampionshipCompetitor,
  EventResult,
  GameCatalog,
  GameState,
  ServiceType,
  TimeSpeed,
  EncounterState,
  EncounterResult,
  SponsorData,
  ResourceForecast,
  CommitmentPreview,
  QuestEntryPlan,
  QuestJoinEligibility,
  ManagerAdvice,
} from '../types/game';
import type { ThemeColors } from '../types/theme';

const DATASET_PATHS_STORAGE_KEY = 'ttrpg-engine.dataset-paths';

export interface AppConfig {
  dataset_path: string;
  fullscreen: boolean;
  window_width: number;
  window_height: number;
  game_directory?: string;
  results_directory?: string;
  driver_names?: string[];
  popup_categories?: string[];
  show_hints?: boolean;
  debug_mode?: boolean;
}

export interface RaceResultsPluginResponse {
  result: string;
  player_position: number;
  competitors: ChampionshipCompetitor[];
  damage_type: string;
  pole_position?: boolean;
  standings: Array<{ name: string; points: number }>;
  detected_file?: string;
  track_id?: string;
  racers?: Array<Record<string, string | number>>;
  driver_name?: string;
  aidb?: string;
  import_error?: string;
}

export function getRememberedDatasetPath(): string | null {
  return getRememberedDatasetPaths()[0] || null;
}

export function getRememberedDatasetPaths(): string[] {
  try {
    const paths = JSON.parse(localStorage.getItem(DATASET_PATHS_STORAGE_KEY) || '[]');
    return Array.isArray(paths)
      ? paths.filter((entry): entry is string => typeof entry === 'string' && entry.trim().length > 0)
      : [];
  } catch {
    return [];
  }
}

export function rememberDatasetPath(path: string): void {
  const normalized = path.trim();
  if (!normalized) return;
  try {
    const stored = JSON.parse(localStorage.getItem(DATASET_PATHS_STORAGE_KEY) || '[]');
    const paths = Array.isArray(stored) ? stored.filter((entry): entry is string => typeof entry === 'string') : [];
    localStorage.setItem(
      DATASET_PATHS_STORAGE_KEY,
      JSON.stringify([normalized, ...paths.filter((entry) => entry !== normalized)].slice(0, 20)),
    );
  } catch {
    localStorage.setItem(DATASET_PATHS_STORAGE_KEY, JSON.stringify([normalized]));
  }
}

export function forgetDatasetPath(path: string): void {
  try {
    const stored = JSON.parse(localStorage.getItem(DATASET_PATHS_STORAGE_KEY) || '[]');
    const paths = Array.isArray(stored) ? stored.filter((entry): entry is string => typeof entry === 'string') : [];
    localStorage.setItem(
      DATASET_PATHS_STORAGE_KEY,
      JSON.stringify(paths.filter((entry) => entry !== path)),
    );
  } catch {
    localStorage.removeItem(DATASET_PATHS_STORAGE_KEY);
  }
}

export const getGameState = () => invoke<GameState>('get_game_state');
export const startTrajectoryRecording = () => invoke<void>('start_trajectory_recording');
export const stopTrajectoryRecording = () => invoke<unknown | null>('stop_trajectory_recording');
export const exportTrajectory = (path: string) => invoke<void>('export_trajectory', { path });
export const getResourceForecast = (days = 30) =>
  invoke<ResourceForecast>('get_resource_forecast', { days });
export const getCommitmentPreview = (eventId: string) =>
  invoke<CommitmentPreview>('get_commitment_preview', { eventId });
export const getQuestEntryPlan = (questId: string) =>
  invoke<QuestEntryPlan>('get_quest_entry_plan', { questId });
export interface ManagerOfferMetrics {
  activity_id: string;
  season_cost: number;
  support_value: number;
  sponsor_budget: number;
  coverage: number;
  manager_penalty: number;
  effective_coverage: number;
}
export const getManagerSponsorOfferMetrics = () =>
  invoke<ManagerOfferMetrics[]>('get_manager_sponsor_offer_metrics');
export const getQuestJoinEligibility = () =>
  invoke<QuestJoinEligibility[]>('get_quest_join_eligibility');
export interface ManagerView {
  html: string;
}
export const getManagerView = (companionId: string) =>
  invoke<ManagerView>('get_manager_view', { companionId });
export const getManagerAdvice = () => invoke<ManagerAdvice>('get_manager_advice');
export const getAppConfig = () => invoke<AppConfig>('get_app_config');
export const saveAppConfig = (config: AppConfig) => invoke<AppConfig>('save_app_config', { config });
export const getThemeColors = () => invoke<ThemeColors>('get_theme_colors');
export const fetchCatalog = () => invoke<GameCatalog>('get_catalog');
export const listSponsors = () => invoke<SponsorData[]>('list_sponsors');
export const getDefaultDatasetDialogPath = () => invoke<string>('default_dataset_dialog_path');
export const isDatasetPath = (path: string) => invoke<boolean>('is_dataset_path', { path });
export const saveGame = () => invoke<string>('save_game');
export const loadGame = () => invoke<GameState>('load_game');
export interface SaveSlot {
  name: string;
  dataset_revision_number: number;
  current_dataset_revision_number: number;
  dataset_revision_matches: boolean;
  can_migrate: boolean;
  can_load_at_own_risk: boolean;
  migration_steps: number;
}
export const listSaveSlots = (datasetPath: string) =>
  invoke<SaveSlot[]>('list_save_slots', { datasetPath });
export const getLatestSaveSlot = (datasetPath: string) =>
  invoke<SaveSlot | null>('latest_save_slot', { datasetPath });
export const startNewGame = (datasetPath: string, playerName: string) =>
  invoke<GameState>('start_new_game', { datasetPath, playerName });
export const updatePlayerProfile = (name: string, portraitDataUrl?: string | null) =>
  invoke<GameState>('update_player_profile', {
    name,
    portraitDataUrl: portraitDataUrl ?? null,
  });
export const saveGameAs = (slot: string) =>
  invoke<string>('save_game_as', { slot });
export const loadGameFrom = (datasetPath: string, slot: string) =>
  invoke<GameState>('load_game_from', { datasetPath, slot });
export const loadSaveGameAtOwnRisk = (datasetPath: string, slot: string) =>
  invoke<GameState>('load_save_game_at_own_risk', { datasetPath, slot });
export const migrateSaveGameFrom = (datasetPath: string, slot: string) =>
  invoke<GameState>('migrate_save_game_from', { datasetPath, slot });
export const deleteSaveSlot = (datasetPath: string, slot: string) =>
  invoke<void>('delete_save_slot', { datasetPath, slot });
export const exportSaveGame = (datasetPath: string, slot: string, destination: string) =>
  invoke<string>('export_save_game', { datasetPath, slot, destination });
export const importSaveGame = (datasetPath: string, source: string, slot: string) =>
  invoke<string>('import_save_game', { datasetPath, source, slot });
export const setTimeSpeed = (speed: TimeSpeed) => invoke<GameState>('set_time_speed', { speed });
export const tickGameDay = () => invoke<GameState>('tick_game_day');
export const buyObject = (objectId: string) => invoke<GameState>('buy_object', { objectId });
export const switchInsurance = (objectId: string) =>
  invoke<GameState>('switch_insurance', { objectId });
export const terminateInsurance = (objectId: string) =>
  invoke<GameState>('terminate_insurance', { objectId });
export const joinQuest = (questId: string) =>
  invoke<GameState>('join_quest', { questId });
export const sellObject = (objectId: string) => invoke<GameState>('sell_object', { objectId });
export const serviceObject = (objectId: string, serviceType: ServiceType) =>
  invoke<GameState>('service_object', { objectId, serviceType });
export const performEvent = (eventId: string) =>
  invoke<EventStartResult>('perform_event', { eventId });
export const quitEvent = (eventId: string) =>
  invoke<GameState>('quit_event', { eventId });
export const enterEvent = (objectId: string, eventId: string) =>
  invoke<GameState>('enter_event', { objectId, eventId });
export const getEventEligibility = (eventId: string) =>
  invoke<EventEligibility[]>('get_event_eligibility', { eventId });
export const getObjectTransactionEligibility = () =>
  invoke<ObjectTransactionEligibility[]>('get_object_transaction_eligibility');
export const rentEvent = (objectId: string, eventId: string) =>
  invoke<GameState>('rent_event', { objectId, eventId });
export const submitEventResult = (
  entryId: string,
  result: string,
  damageType: string,
  playerPosition?: number,
  competitors: ChampionshipCompetitor[] = [],
  pluginResponse?: RaceResultsPluginResponse,
  polePosition = false,
) => invoke<EventResult>('submit_event_result', {
  entryId,
  result,
  damageType,
  playerPosition,
  competitors,
  pluginResponse,
  polePosition,
});
export const editChampionshipResult = (
  eventId: string,
  raceDay: number,
  playerPosition: number,
  competitors: ChampionshipCompetitor[],
  polePosition: boolean,
) => invoke<GameState>('edit_championship_result', {
  eventId,
  raceDay,
  playerPosition,
  competitors,
  polePosition,
});
export const openRaceResultsPlugin = (entryId: string) =>
  invoke<RaceResultsPluginResponse>('open_race_results_plugin', { entryId });
export const autodetectRaceResultsPlugin = (entryId: string, resultsFile?: string) =>
  invoke<RaceResultsPluginResponse>('autodetect_race_results_plugin', {
    entryId,
    resultsFile: resultsFile || null,
  });
export const openSponsorNegotiation = (
  eventId = '',
  sponsorId?: string,
  approach: 'cold_call' | 'proposal' = 'cold_call',
  raceTier?: string,
  scope?: 'race' | 'season' | 'career',
  targetId?: string,
  targetName?: string,
) => invoke<SponsorNegotiationStart>('open_sponsor_negotiation', {
  eventId, sponsorId, approach, raceTier,
  scopeOverride: scope,
  targetIdOverride: targetId,
  targetNameOverride: targetName,
});
export interface SponsorNegotiationStart {
  state: SponsorNegotiationState;
  game_state: GameState;
}
export interface SponsorNegotiationState {
  status: string;
  phase?: string;
  sponsor_name: string;
  sponsor_id: string;
  sponsor_tier: string;
  sponsor_brand: string;
  race_tier: string;
  scope: string;
  attraction_score: number;
  manager_level: number;
  scope_penalty?: number;
  player_leverage?: number;
  player_leverage_max?: number;
  sponsor_skepticism?: number;
  sponsor_skepticism_max?: number;
  cold_call: boolean;
  sponsor_budget?: number;
  sponsor_budget_gross?: number;
  manager_commission_percent?: number;
  manager_commission?: number;
  sponsor_commission_reserve?: number;
  proposal: Record<string, number | boolean>;
  proposal_value?: number;
  ideal_proposal: Record<string, number | boolean>;
  sponsor_dialogue: string;
  last_action_log: string;
  objection: string;
  round: number;
  agreement?: Record<string, unknown>;
  final_log?: string;
  target_options?: Array<{ id: string; name: string }>;
  vehicle_options?: Array<{ id: string; name: string; price: number }>;
  selected_target?: string;
  selected_car?: string;
  applies_next_year?: boolean;
  activation_day?: number;
  error?: string;
  [key: string]: unknown;
}
export const sponsorNegotiationAction = (action: Record<string, unknown>) =>
  invoke<{ state: SponsorNegotiationState; game_state: GameState }>('sponsor_negotiation_action', { action });
export const closeSponsorNegotiation = () => invoke<void>('close_sponsor_negotiation');
export interface QuizSessionQuestion {
  id: string;
  category: string;
  difficulty: number;
  question: string;
  options: string[];
  answer: number;
  answer_letter: string;
  explanation: string;
}
export interface QuizSession {
  session_id: string;
  config: {
    question_count: number;
    difficulty: number;
    categories: string[];
    session_seconds: number;
    seed: number | null;
    with_answers: boolean;
    set?: string;
    set_label?: string;
    set_scope?: string;
  };
  question_count: number;
  session_seconds: number;
  max_points: number;
  points: { per_level: Record<number, number>; time_bonus_max: Record<number, number> };
  questions: QuizSessionQuestion[];
}
export const runQuizPlugin = (payload: Record<string, unknown>) =>
  invoke<QuizSession>('run_quiz_plugin', { payload });

/** Generate the standalone corner timing mini-game page (full HTML for an
 *  iframe). ``mode`` is the plugin level: 0..5, "endurance", or "free". */
export const runCornerTimingPage = (mode?: string) =>
  invoke<string>('run_corner_timing_page', { mode: mode ?? null });
/** The corner timing plugin's scenario JSON: { car, game } with the corner
 *  pool the best-times screen lists. */
export const cornerTimingScenario = () =>
  invoke<string>('corner_timing_scenario');
export const submitLicenceExam = (objectId: string, passed: boolean) =>
  invoke<import('../types/game').GameState>('submit_licence_exam', { objectId, passed });
export const loadDescription = (path: string, thumbnails = false) =>
  invoke<string>('load_description', { path, thumbnails });
export const loadDatasetAsset = (path: string) =>
  invoke<string>('load_dataset_asset', { path });
export const loadDatasetText = (path: string) =>
  invoke<string>('load_dataset_text', { path });
export interface DatasetEditorCar {
  id: string;
  name: string;
  price: number;
  weight_kg: number;
  max_power_hp: number;
  trailer_id: string;
  image_path: string;
  maintenance_costs: Record<string, number>;
}
export interface DatasetEditorTrailer {
  id: string;
  name: string;
}
export interface DatasetEditorCatalog {
  cars: DatasetEditorCar[];
  trailers: DatasetEditorTrailer[];
  requirement_options: Array<{ id: string; name: string; object_type: string }>;
  event_options: Array<{ id: string; name: string; event_type: string }>;
  races: DatasetEditorRace[];
  championships: DatasetEditorChampionship[];
  jobs: DatasetEditorJob[];
  ventures: DatasetEditorVenture[];
  sponsors: DatasetEditorSponsor[];
  progression_edges: DatasetEditorProgressionEdge[];
  progression_layout: DatasetEditorProgressionLayout[];
}

export interface DatasetEditorProgressionEdge {
  id: string;
  source_id: string;
  target_id: string;
  edge_type: string;
  minimum_position: number;
  priority: number;
  reason: string;
  required_tags: string;
  blocked_tags: string;
  car_used: string;
}
export interface DatasetEditorProgressionLayout {
  id: string;
  step: number;
  row: number;
}

export interface DatasetEditorSponsor {
  id: string;
  name: string;
  tier: string;
  interested_race_tiers: string;
  preferred_categories: string;
  base_cash: number;
  monthly_payment: number;
  repair_value: number;
  brand: string;
  minimum_xp: number;
  required_license_id: string;
  requires_manager: boolean;
  feeder_win_required: boolean;
  maximum_feeder_level: number;
  feeder_championship_id: string;
  feeder_car_object_id: string;
  feeder_position_car_object_ids: string;
  target_championship_id: string;
  target_car_object_id: string;
  renewal_top_position: number;
  logo_image_path: string;
}

export interface DatasetEditorJob {
  id: string;
  name: string;
  success_rate: number;
  attempt_stamina: number;
  workday_stamina: number;
  payout: number;
  payout_freq_type: string;
  payout_freq: number;
  payout_freq_unit: string;
  tags: string;
  description: string;
  image_path: string;
  logo_image_path: string;
}
export interface DatasetEditorVenture {
  id: string;
  activity_type: string;
  name: string;
  success_rate: number;
  attempt_stamina: number;
  payout: number;
  payout_freq_type: string;
  payout_freq: number;
  payout_freq_unit: string;
  tags: string;
  description: string;
  image_path: string;
  repayment_amount: number;
  repayment_interval: number;
  repayment_interval_unit: string;
  repayment_max_payments: number;
}

export interface DatasetEditorRace {
  id: string;
  event_type: string;
  name: string;
  day_of_year: number;
  entry_fee: number;
  reward_pool: number;
  tags: string;
  required_license_id: string;
  required_object_ids: string;
  quest_id: string;
  position_rewards: string;
  organizer_image_path: string;
  description_html: string;
  image_path: string;
  venue_name: string;
  race_class: string;
  qualifying_sessions: number;
  race_distance_laps: number;
  start_grid: string;
  opponent_count: number;
}

export interface DatasetEditorChampionship {
  id: string;
  name: string;
  join_fee: number;
  required_license_id: string;
  championship_rewards: string;
  organizer_image_path: string;
  level: number;
  description_html: string;
  image_path: string;
  round_count: number;
  rounds: DatasetEditorRound[];
}
export interface DatasetEditorRound {
  round: number;
  event_id: string;
  event_name: string;
  day_of_year: number;
  entry_fee: number;
  reward_pool: number;
  cars: string;
  points_awarded: string;
}
export interface DatasetCarRequest {
  dataset_path: string;
  edit_id?: string;
  name: string;
  price: number;
  weight_kg: number;
  max_power_hp: number;
  trailer_id: string;
  maintenance_costs: Record<string, number>;
  image_base64?: string;
  thumbnail_base64?: string;
}
export const getDatasetEditorCatalog = (datasetPath: string) =>
  invoke<DatasetEditorCatalog>('get_dataset_editor_catalog', { datasetPath });
export const saveDatasetCar = (request: DatasetCarRequest) =>
  invoke<DatasetEditorCar>('save_dataset_car', { request });
export interface DatasetRaceRequest {
  dataset_path: string;
  edit_id?: string;
  name: string;
  day_of_year: number;
  entry_fee: number;
  reward_pool: number;
  tags: string;
  required_license_id: string;
  required_object_ids: string;
  quest_id: string;
  position_rewards: string;
  organizer_image_base64?: string;
  description: string;
  image_base64?: string;
  event_type?: string;
  venue_name?: string;
  race_class?: string;
  qualifying_sessions?: number;
  race_distance_laps?: number;
  start_grid?: string;
  opponent_count?: number;
}
export const saveDatasetRace = (request: DatasetRaceRequest) =>
  invoke<DatasetEditorRace>('save_dataset_race', { request });
export interface DatasetChampionshipRequest {
  dataset_path: string;
  edit_id?: string;
  name: string;
  join_fee: number;
  required_license_id: string;
  championship_rewards: string;
  organizer_image_base64?: string;
  level: number;
  description: string;
  image_base64?: string;
  rounds: DatasetEditorRound[];
}
export const saveDatasetChampionship = (request: DatasetChampionshipRequest) =>
  invoke<DatasetEditorChampionship>('save_dataset_championship', { request });
export interface DatasetJobRequest {
  dataset_path: string;
  edit_id?: string;
  name: string;
  success_rate: number;
  attempt_stamina: number;
  workday_stamina: number;
  payout: number;
  payout_freq_type: string;
  payout_freq: number;
  payout_freq_unit: string;
  tags: string;
  description: string;
  image_base64?: string;
  logo_image_base64?: string;
}
export const saveDatasetJob = (request: DatasetJobRequest) =>
  invoke<DatasetEditorJob>('save_dataset_job', { request });
export interface DatasetVentureRequest {
  dataset_path: string;
  edit_id?: string;
  activity_type: string;
  name: string;
  success_rate: number;
  attempt_stamina: number;
  payout: number;
  payout_freq_type: string;
  payout_freq: number;
  payout_freq_unit: string;
  tags: string;
  description: string;
  repayment_amount: number;
  repayment_interval: number;
  repayment_interval_unit: string;
  repayment_max_payments: number;
  image_base64?: string;
}
export const saveDatasetVenture = (request: DatasetVentureRequest) =>
  invoke<DatasetEditorVenture>('save_dataset_venture', { request });
export interface DatasetSponsorRequest {
  dataset_path: string;
  edit_id?: string;
  name: string;
  tier: string;
  interested_race_tiers: string;
  preferred_categories: string;
  base_cash: number;
  monthly_payment: number;
  repair_value: number;
  brand: string;
  minimum_xp: number;
  required_license_id: string;
  requires_manager: boolean;
  feeder_win_required: boolean;
  maximum_feeder_level: number;
  feeder_championship_id: string;
  feeder_car_object_id: string;
  feeder_position_car_object_ids: string;
  target_championship_id: string;
  target_car_object_id: string;
  renewal_top_position: number;
  logo_image_base64?: string;
}
export const saveDatasetSponsor = (request: DatasetSponsorRequest) =>
  invoke<DatasetEditorSponsor>('save_dataset_sponsor', { request });
export interface DatasetProgressionEdgeRequest extends Omit<DatasetEditorProgressionEdge, 'id'> {
  dataset_path: string;
  edit_id?: string;
}
export const saveDatasetProgressionEdge = (request: DatasetProgressionEdgeRequest) =>
  invoke<DatasetEditorProgressionEdge>('save_dataset_progression_edge', { request });
export const saveDatasetProgressionLayout = (datasetPath: string, layouts: DatasetEditorProgressionLayout[]) =>
  invoke<void>('save_dataset_progression_layout', { request: { dataset_path: datasetPath, layouts } });
export const saveDatasetProgressionEdgesDraft = (datasetPath: string, edges: DatasetEditorProgressionEdge[]) =>
  invoke<void>('save_dataset_progression_edges_draft', { request: { dataset_path: datasetPath, edges } });
export const applyDatasetProgressionDraft = (datasetPath: string) =>
  invoke<void>('apply_dataset_progression_draft', { datasetPath });
export type DatasetEditorEntryKind = 'car' | 'race' | 'championship' | 'job' | 'venture' | 'sponsor' | 'progression_edge';
export const deleteDatasetEntry = (datasetPath: string, kind: DatasetEditorEntryKind, id: string) =>
  invoke<void>('delete_dataset_entry', { request: { dataset_path: datasetPath, kind, id } });
export interface DatasetAddonInfo {
  id: string;
  name: string;
  version: string;
  description: string;
}
export const listDatasetAddons = (datasetPath: string) =>
  invoke<DatasetAddonInfo[]>('list_dataset_addons', { datasetPath });
export const importDatasetAddon = (datasetPath: string, archivePath: string) =>
  invoke<DatasetAddonInfo>('import_dataset_addon', { datasetPath, archivePath });
export interface RequirementPathCheck {
  path: string;
  exists: boolean;
}
export const checkGtr2RequirementPaths = (gtr2InstallationFolder: string, paths: string[]) =>
  invoke<RequirementPathCheck[]>('check_gtr2_requirement_paths', {
    gtr2InstallationFolder,
    paths,
  });
export const dismissAlert = (alertId: string) =>
  invoke<GameState>('dismiss_alert', { alertId });
export const toggleAlarm = (eventId: string) =>
  invoke<GameState>('toggle_alarm', { eventId });
export const setPopupCategories = (categories: string[]) =>
  invoke<GameState>('set_popup_categories', { categories });
export const payCost = (costOccurrenceId: string) =>
  invoke<GameState>('pay_cost', { costOccurrenceId });
export const reloadDataset = (newPath: string) =>
  invoke<GameState>('reload_dataset', { newPath });
export const startEncounter = (encounterId: string, opponentId: string) =>
  invoke<EncounterState>('start_encounter', { encounterId, opponentId });
export const resolveEncounterTurn = (actionId?: string) =>
  invoke<EncounterState | EncounterResult>('resolve_encounter_turn', { actionId });
export const retreatEncounter = () => invoke<EncounterResult>('retreat_encounter');

export async function selectDatasetFolder(defaultPath = './gtr2career'): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    defaultPath,
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export async function openExternalUrl(url: string): Promise<void> {
  await invoke('open_external_url', { url });
}

export async function selectRaceResultsFile(defaultPath = ''): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    defaultPath: defaultPath || undefined,
    filters: [
      { name: 'GTR2 result files', extensions: ['txt'] },
      { name: 'All files', extensions: ['*'] },
    ],
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export async function selectSaveFile(defaultPath = ''): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    defaultPath: defaultPath || undefined,
    filters: [{ name: 'Save games', extensions: ['db', 'sqlite', 'json'] }, { name: 'All files', extensions: ['*'] }],
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export async function chooseSaveExportPath(defaultPath = ''): Promise<string | null> {
  const selected = await saveFile({
    defaultPath: defaultPath || undefined,
    filters: [{ name: 'Save games', extensions: ['db'] }, { name: 'All files', extensions: ['*'] }],
  });
  return selected;
}

export async function selectDatasetAsset(defaultPath = ''): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    defaultPath: defaultPath || undefined,
    filters: [
      { name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'svg'] },
      { name: 'All files', extensions: ['*'] },
    ],
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export async function selectDatasetAddonArchive(defaultPath = ''): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    defaultPath: defaultPath || undefined,
    filters: [
      { name: 'Dataset add-on packs', extensions: ['zip'] },
      { name: 'All files', extensions: ['*'] },
    ],
  });
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}
