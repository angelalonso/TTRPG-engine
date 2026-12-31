import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
import type { ActivityData, ChampionshipCompetitor, EventData, EventEligibility, GameCatalog, GameState, ManagerAdvice, ObjectData, ObjectTransactionEligibility, QuestEntryPlan, QuestJoinEligibility, ServiceType, TimeSpeed, EncounterState, EncounterResult, SponsorData } from './types/game';
import { sponsorFeederAllowed } from './utils/sponsorEligibility';
import { getCharacteristic, getLabel } from './types/game';
import { calendarDate, calendarMode, formatCalendarDay, formatEventDate, formatShortCalendarDay } from './utils/calendar';
import { datasetAssetPath, datasetImagePath, datasetThumbnailPath } from './utils/assets';
import {
  buyObject,
  submitLicenceExam,
  switchInsurance,
  terminateInsurance,
  dismissAlert,
  enterEvent,
  rentEvent,
  getGameState,
  getCommitmentPreview,
  getQuestJoinEligibility,
  getQuestEntryPlan,
  getManagerSponsorOfferMetrics,
  getManagerView,
  getManagerAdvice,
  getEventEligibility,
  getObjectTransactionEligibility,
  getAppConfig,
  saveAppConfig,
  getThemeColors,
  loadDatasetText,
  autodetectRaceResultsPlugin,
  selectRaceResultsFile,
  openSponsorNegotiation,
  closeSponsorNegotiation,
  type SponsorNegotiationState,
  listSponsors,
  joinQuest,
  performEvent,
  quitEvent,
  listSaveSlots,
  exportSaveGame,
  importSaveGame,
  selectSaveFile,
  chooseSaveExportPath,
  loadGameFrom,
  loadSaveGameAtOwnRisk,
  migrateSaveGameFrom,
  deleteSaveSlot,
  saveGameAs,
  updatePlayerProfile,
  serviceObject,
  sellObject,
  setTimeSpeed,
  setPopupCategories,
  toggleAlarm,
  submitEventResult,
  editChampionshipResult,
  resolveEncounterTurn,
  rememberDatasetPath,
  type SaveSlot,
  type ManagerOfferMetrics,
} from './services/tauriApi';
import { loadCachedDatasetAsset, loadCachedDescription } from './services/datasetAssetCache';

const DatasetImage: React.FC<{
  path: string;
  alt?: string;
  style?: React.CSSProperties;
  thumbnail?: boolean;
}> = ({ path, alt = '', style, thumbnail = true }) => {
  const [src, setSrc] = useState('');

  useEffect(() => {
    let cancelled = false;
    setSrc('');
    const configured = path.trim();
    if (!configured) return () => { cancelled = true; };
    loadCachedDatasetAsset(thumbnail ? datasetThumbnailPath(configured) : datasetAssetPath(configured))
      .then((loaded) => {
        if (!cancelled) setSrc(loaded);
      })
      .catch(() => {
        if (!cancelled) setSrc('');
      });
    return () => { cancelled = true; };
  }, [path, thumbnail]);

  return src ? <img src={src} alt={alt} style={style} /> : null;
};

const EventThumbnails: React.FC<{
  descriptionPath: string;
  fallbackPath?: string;
  secondaryPath?: string;
  label: string;
  labelColor: string;
  alt: string;
}> = ({ descriptionPath, fallbackPath, secondaryPath, label, labelColor, alt }) => {
  const [images, setImages] = useState<string[]>([]);

  useEffect(() => {
    let cancelled = false;
    setImages([]);
    if (!descriptionPath.trim()) return () => { cancelled = true; };
    loadCachedDescription(descriptionPath, true)
      .then((description) => {
        if (cancelled) return;
        const document = new DOMParser().parseFromString(description, 'text/html');
        setImages(Array.from(document.querySelectorAll('img[src]'))
          .map((image) => image.getAttribute('src') || '')
          .filter(Boolean)
          .slice(0, 2));
      })
      .catch(() => {
        if (!cancelled) setImages([]);
      });
    return () => { cancelled = true; };
  }, [descriptionPath]);

  return (
    <div style={styles.eventThumbnails}>
      {images[0] ? <img src={images[0]} alt={alt} style={styles.eventThumbnail} /> : fallbackPath ? (
        <DatasetImage path={fallbackPath} alt={alt} style={styles.eventThumbnail} />
      ) : null}
      {secondaryPath ? (
        <DatasetImage path={secondaryPath} alt="" style={styles.eventThumbnail} thumbnail={false} />
      ) : images[1] ? (
        <img src={images[1]} alt="" style={styles.eventThumbnail} />
      ) : null}
      <span style={{ ...styles.eventCategoryLabel, color: labelColor }}>{label}</span>
    </div>
  );
};

import { AlertModal } from './components/AlertModal';
import { ConfigModal } from './components/ConfigModal';
import { ConfirmModal } from './components/ConfirmModal';
import { DetailModal } from './components/DetailModal';
import { FeedbackModal } from './components/FeedbackModal';
import { ResultPromptModal } from './components/ResultPromptModal';
import { RentalModal, type RentalCarOption } from './components/RentalModal';
import { FightModal } from './components/FightModal';
import { EventLogModal } from './components/EventLogModal';
import { SaveSlotsModal } from './components/SaveSlotsModal';
import { StartupScreen } from './components/StartupScreen';
import { DatasetEditor } from './components/DatasetEditor';
import { SponsorNegotiationModal } from './components/SponsorNegotiationModal';
import { QuizExamModal } from './components/QuizExamModal';
import { LicencePracticalModal } from './components/LicencePracticalModal';
import { IntroPlugin } from './components/IntroPlugin';
import { TutorialHint, type TutorialHintData } from './components/TutorialHint';
import { RequirementsModal } from './components/RequirementsModal';
import { ClickableTableCell } from './components/ClickableTableCell';
import { useGameEffects } from './hooks/useGameEffects';
import { ResourceForecast } from './components/ResourceForecast';
import { commitmentMessage } from './utils/planning';

const speeds: TimeSpeed[] = ['Paused', 'OneDayEveryFiveSec', 'OneDayPerSec', 'OneWeekPerSec'];
const defaultSpeedIcons: Record<TimeSpeed, string> = {
  Paused: '/img/button_pause.png',
  OneDayEveryFiveSec: '/img/button_onedayeveryfivesec.png',
  OneDayPerSec: '/img/button_onedaypersec.png',
  OneWeekPerSec: '/img/button_oneweekpersec.png',
  RealTime: '/img/button_onedayeveryfivesec.png',
};
const defaultHeaderIcons: Record<string, string> = {
  settings_icon: '/img/button_settings.png',
  save_icon: '/img/button_save.png',
  load_icon: '/img/button_load.png',
  exit_icon: '/img/button_exit.png',
};

const HINTS_SEEN_STORAGE_PREFIX = 'ttrpg-engine.hints-seen:';
const welcomeHint: TutorialHintData = {
  title: 'Welcome',
  message: 'Welcome, this is your main dashboard, keep an eye on the date and budget above, configure the speed at the top right and just try to progress.\n\nHINT: your cost of living means you need to make money before end of the month! Try to solve that first...',
};
const tabHints: Record<string, TutorialHintData> = {
  dashboard: {
    title: 'Dashboard',
    message: 'This is your main overview. Keep an eye on your date, budget, living costs, skills, equipment, and current income sources here.',
  },
  inventory: {
    title: 'Garage',
    message: 'This is your garage. Inspect the cars and equipment you own, manage maintenance, and check what you need before entering an event.',
  },
  dealer: {
    title: 'Dealer',
    message: 'Browse the available objects here. You can buy useful equipment, sell things you no longer need, and service owned objects when necessary.',
  },
  events: {
    title: 'Events',
    message: 'Events are opportunities to work, compete, and earn money. Check their requirements, costs, rewards, and deadlines before choosing one.',
    showRequirementsButton: true,
  },
  championships: {
    title: 'Championships',
    message: 'Championships group related events into longer competitions. Track your progress and standings here.',
    showRequirementsButton: true,
  },
  activities: {
    title: 'Activities',
    message: 'Activities let you spend time and resources to build skills, recover, or create income. Review their cost and expected return before starting one.',
  },
  companions: {
    title: 'Companions',
    message: 'Companions provide additional support and opportunities. Their available benefits depend on the objects and people you have acquired.',
  },
};
type SortDirection = 'asc' | 'desc';

const shortLicenceName = (name: string) => {
  let short = name.trim();
  let previous = '';
  while (short && short !== previous) {
    previous = short;
    short = short
      .replace(/\s*\([^)]*\)\s*$/g, '')
      .replace(/\s+licen[cs]e$/i, '')
      .trim();
  }
  return short || name.trim();
};

// Licence theory exams: the licences are only granted through the pit lane
// quiz. Each exam uses the prepared question set for that licence, and each
// sitting costs the licence fee whether the exam is passed or not.
const LICENCE_EXAM_REQUIREMENTS: Record<string, { set: string; questionCount: number; passThreshold: number; seconds: number }> = {
  license_national_b: { set: 'license_national_b', questionCount: 10, passThreshold: 8, seconds: 20 },
  license_national_a: { set: 'license_national_a', questionCount: 10, passThreshold: 8, seconds: 20 },
  license_international_c: { set: 'license_international_c', questionCount: 10, passThreshold: 8, seconds: 20 },
  license_international_b: { set: 'license_international_b', questionCount: 10, passThreshold: 9, seconds: 20 },
  license_international_a: { set: 'license_international_a', questionCount: 10, passThreshold: 9, seconds: 20 },
};
// Licences that also need a practical corner-timing drive before they are
// issued, keyed by object id -> corner timing level. The ladder follows the
// licence tiers; the FIA Super Licence has its own requirements and needs
// neither a theory exam nor a practical drive.
const PRACTICAL_EXAM_LEVEL: Record<string, string> = {
  license_national_b: '0',
  license_national_a: '1',
  license_international_c: '2',
  license_international_b: '3',
  license_international_a: '4',
};
export interface QuizExamRequest {
  object: ObjectData;
  set: string;
  questionCount: number;
  passThreshold: number;
  seconds: number;
  /** When set, the theory quiz is only the first stage of the exam: passing
   *  moves on to a practical corner-timing drive at this level. */
  practicalLevel?: string;
}

export const App: React.FC = () => {
  const [gameState, setGameState] = useState<GameState | null>(null);
  const [editorDatasetPath, setEditorDatasetPath] = useState<string | null>(null);
  const [tab, setTab] = useState('dashboard');
  const [pendingOpenEventId, setPendingOpenEventId] = useState<string | null>(null);
  const [configOpen, setConfigOpen] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const [windowWidth, setWindowWidth] = useState(1440);
  const [windowHeight, setWindowHeight] = useState(900);
  const [gameDirectory, setGameDirectory] = useState('');
  const [resultsDirectory, setResultsDirectory] = useState('');
  const [message, setMessage] = useState('');
  const [messageIsWarning, setMessageIsWarning] = useState(false);
  const [detailMessage, setDetailMessage] = useState('');
  const [selectedDetail, setSelectedDetail] = useState<{
    title: string;
    descriptionPath: string;
    imagePath?: string;
    preferDescriptionImages?: boolean;
    footer: React.ReactNode;
    body?: React.ReactNode;
    closeLabel?: string;
    hideDescription?: boolean;
    questId?: string;
  } | null>(null);
  const [encounter, setEncounter] = useState<EncounterState | EncounterResult | null>(null);
  const [resultPrompt, setResultPrompt] = useState<{
    id: string;
    eventId?: string;
    raceDay?: number;
    eventName: string;
    damageOptions: Array<{ id: string; name: string }>;
    championship?: boolean;
    previousCompetitors?: ChampionshipCompetitor[];
    championshipDrivers?: string[];
    scoringPositions?: number;
    finishingPositions?: number;
    pluginEnabled?: boolean;
    editingResult?: import('./types/game').ChampionshipResult;
  } | null>(null);
  const [gtr2Instructions, setGtr2Instructions] = useState<{
    event: EventData;
    objectId: string;
    html: string;
    rented?: boolean;
  } | null>(null);
  const [rentalEventId, setRentalEventId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<{
    title: string;
    message: string;
    action?: { label: string; onClick: () => void };
  } | null>(null);
  const [eventFilter, setEventFilter] = useState('');
  const [eventVehicleFilter, setEventVehicleFilter] = useState<string[]>([]);
  const [eventVisibility, setEventVisibility] = useState<'all' | 'alarms'>('all');
  const [eventSort, setEventSort] = useState<'name' | 'days' | 'type' | 'entry' | 'reward'>('days');
  const [eventSortDirection, setEventSortDirection] = useState<SortDirection>('asc');
  const [championshipFilter, setChampionshipFilter] = useState('');
  const [showAllChampionships, setShowAllChampionships] = useState(true);
  const [championshipVehicleFilter, setChampionshipVehicleFilter] = useState<string[]>([]);
  const [championshipSort, setChampionshipSort] = useState<'level' | 'name' | 'races' | 'status' | 'points'>('level');
  const [championshipSortDirection, setChampionshipSortDirection] = useState<SortDirection>('asc');
  const [inventoryTab, setInventoryTab] = useState('');
  const [marketCategory, setMarketCategory] = useState<string | null>(null);
  const [marketFilter, setMarketFilter] = useState('');
  const [marketSort, setMarketSort] = useState<'name' | 'price' | 'owned' | 'availability'>('name');
  const [marketSortDirection, setMarketSortDirection] = useState<SortDirection>('asc');
  const [playerImage, setPlayerImage] = useState('/img/race_driver_grey.jpeg');
  const [profileOpen, setProfileOpen] = useState(false);
  const [profileName, setProfileName] = useState('');
  const [profileImage, setProfileImage] = useState<string | null>(null);
  const [profileError, setProfileError] = useState('');
  const [marketError, setMarketError] = useState('');
  const [eventEligibility, setEventEligibility] = useState<Record<string, EventEligibility[]>>({});
  const [objectEligibility, setObjectEligibility] = useState<Record<string, ObjectTransactionEligibility>>({});
  const [questEligibility, setQuestEligibility] = useState<Record<string, QuestJoinEligibility>>({});
  const [questEligibilityError, setQuestEligibilityError] = useState('');
  const [managerAdvice, setManagerAdvice] = useState<ManagerAdvice | null>(null);
  const [confirmation, setConfirmation] = useState<{
    title: string;
    message: string;
    confirmLabel: string;
    secondaryLabel?: string;
    onSecondary?: () => void;
    onConfirm: () => void;
  } | null>(null);
  const [eventLogOpen, setEventLogOpen] = useState(false);
  const [saveModal, setSaveModal] = useState<'save' | 'load' | null>(null);
  const [sponsorNegotiation, setSponsorNegotiation] = useState<SponsorNegotiationState | null>(null);
  const [quizExam, setQuizExam] = useState<QuizExamRequest | null>(null);
  const [licenceExplain, setLicenceExplain] = useState<{
    object: ObjectData;
    gate: (typeof LICENCE_EXAM_REQUIREMENTS)[string];
    practicalLevel: string;
  } | null>(null);
  const [licencePractical, setLicencePractical] = useState<{
    objectId: string;
    name: string;
    level: string;
  } | null>(null);
  const [introVisible, setIntroVisible] = useState(false);
  const [tutorialHint, setTutorialHint] = useState<TutorialHintData | null>(null);
  const [requirementsOpen, setRequirementsOpen] = useState(false);
  const [showHints, setShowHints] = useState(true);
  const [debugMode, setDebugMode] = useState(false);
  const [saveSlots, setSaveSlots] = useState<SaveSlot[]>([]);
  const [activityTab, setActivityTab] = useState<'work' | 'trade' | 'sponsor'>('work');
  const [sponsorSearch, setSponsorSearch] = useState('');
  const [sponsorAccessFilter, setSponsorAccessFilter] = useState<'all' | 'eligible' | 'inaccessible'>('all');
  const [sponsorScope, setSponsorScope] = useState<'race' | 'season' | 'career'>('race');
  const [sponsorTargetId, setSponsorTargetId] = useState('');
  const [activitySort, setActivitySort] = useState<'name' | 'type' | 'cost' | 'success' | 'pay' | 'frequency' | 'return'>('name');
  const [activitySortDirection, setActivitySortDirection] = useState<SortDirection>('asc');
  const [sponsors, setSponsors] = useState<SponsorData[]>([]);
  const [managerOfferMetrics, setManagerOfferMetrics] = useState<Record<string, ManagerOfferMetrics>>({});
  const catalogObjectById = useMemo(
    () => new Map((gameState?.catalog.objects || []).map((object) => [object.id, object])),
    [gameState?.catalog.objects],
  );
  const frozenObjectById = useMemo(
    () => new Map((gameState?.frozen_definitions?.objects || []).map((object) => [object.id, object])),
    [gameState?.frozen_definitions?.objects],
  );
  const inventoryImagePath = (object: GameState['player']['inventory'][number]) => {
    const definitionId = object.definition_id || object.id;
    const configuredPath = object.image_path
      || catalogObjectById.get(definitionId)?.image_path
      || frozenObjectById.get(definitionId)?.image_path;
    return datasetImagePath(definitionId, configuredPath);
  };
  const eligibilityStateKey = useMemo(() => {
    if (!gameState) return '';
    return JSON.stringify({
      day: gameState.current_day,
      characteristics: gameState.player.characteristics,
      inventory: gameState.player.inventory,
      activeEvents: gameState.player.active_events,
      memberships: gameState.quest_memberships,
      alarms: gameState.alarm_event_ids,
      pending: gameState.pending_events,
    });
  }, [
    gameState?.current_day,
    gameState?.player.characteristics,
    gameState?.player.inventory,
    gameState?.player.active_events,
    gameState?.quest_memberships,
    gameState?.alarm_event_ids,
    gameState?.pending_events,
  ]);
  const previousSpeed = useRef<Exclude<TimeSpeed, 'Paused'>>('OneDayEveryFiveSec');
  const openEventDetailsRef = useRef<((event: EventData, daysLeft: number) => void) | null>(null);
  const championshipColumnsRef = useRef<HTMLDivElement | null>(null);

  const seenHintKey = (datasetPath: string, hintKey: string) =>
    `${HINTS_SEEN_STORAGE_PREFIX}${datasetPath}:${hintKey}`;

  const markHintSeen = (datasetPath: string, hintKey: string) => {
    try {
      localStorage.setItem(seenHintKey(datasetPath, hintKey), 'true');
    } catch {
      // Hints remain available if browser storage is unavailable.
    }
  };

  const resetHintsForNewGame = (datasetPath: string) => {
    try {
      const prefix = `${HINTS_SEEN_STORAGE_PREFIX}${datasetPath}:`;
      for (let index = localStorage.length - 1; index >= 0; index -= 1) {
        const key = localStorage.key(index);
        if (key?.startsWith(prefix)) localStorage.removeItem(key);
      }
    } catch {
      // Hints remain available if browser storage is unavailable.
    }
  };

  const showWelcomeHint = useCallback(() => {
    if (showHints) setTutorialHint(welcomeHint);
  }, [showHints]);

  const continueHint = useCallback(() => {
    setTutorialHint(null);
  }, []);

  const showMessage = useCallback((value: string) => {
    setMessage(value);
    setMessageIsWarning(
      /^(error|failed|cannot|can't|could not|couldn't|no |not enough|insufficient|this .* (?:cannot|can't|is not|is already|has already)|already |required |you (?:cannot|can't|do not|don't|already)|missing |invalid |unable to|not available|unavailable|blocked|expired|rejected|denied|must |requires? |needs? |that attempt did not|the plan fell through|you gave it a try|this opportunity got away|you didn't get|someone better qualified|the position went)/i.test(value.trim()),
    );
  }, []);

  const skipHints = useCallback(async () => {
    try {
      const config = await getAppConfig();
      await saveAppConfig({ ...config, show_hints: false });
      setShowHints(false);
    } catch (error) {
      showMessage(`Unable to disable tutorial hints: ${String(error)}`);
    }
    setTutorialHint(null);
  }, [showMessage]);

  const closeResultPrompt = useCallback(() => {
    setResultPrompt(null);
    void getGameState()
      .then(setGameState)
      .catch((error) => showMessage(`Unable to refresh pending events: ${String(error)}`));
  }, [showMessage]);

  const openConfig = useCallback(() => {
    setConfigOpen(true);
    void getCurrentWindow().innerSize().then(async (size) => {
      const logicalSize = size.toLogical(await getCurrentWindow().scaleFactor());
      setWindowWidth(Math.round(logicalSize.width));
      setWindowHeight(Math.round(logicalSize.height));
    }).catch((error) => {
      showMessage(`Unable to read the current window size: ${String(error)}`);
    });
  }, [showMessage]);

  useGameEffects({
    gameState,
    setGameState,
    setMessage: showMessage,
    setMarketSort,
    setPlayerImage,
  });

  useEffect(() => {
    if (!gameState) return;
    let cancelled = false;
    Promise.all(gameState.catalog.events.map(async (event) => [event.id, await getEventEligibility(event.id)] as const))
      .then((entries) => {
        if (!cancelled) setEventEligibility(Object.fromEntries(entries));
      })
      .catch((error) => {
        if (!cancelled) showMessage(`Unable to load event eligibility: ${String(error)}`);
      });
    return () => {
      cancelled = true;
    };
  }, [eligibilityStateKey, gameState?.catalog.events.length, gameState?.dataset_path, showMessage]);

  useEffect(() => {
    if (!gameState || tab !== 'events' || !pendingOpenEventId) return;
    const event = gameState.catalog.events.find((entry) => entry.id === pendingOpenEventId);
    if (!event) {
      setPendingOpenEventId(null);
      return;
    }
    const currentDay = ((gameState.current_day - 1) % gameState.days_per_year) + 1;
    const daysLeft = (event.day_of_year - currentDay + gameState.days_per_year) % gameState.days_per_year;
    openEventDetailsRef.current?.(event, daysLeft);
    setPendingOpenEventId(null);
  }, [
    gameState?.current_day,
    gameState?.days_per_year,
    gameState?.catalog.events,
    pendingOpenEventId,
    tab,
  ]);

  useEffect(() => {
    const needsSponsors = activityTab === 'sponsor'
      || tab === 'companions'
      || (tab === 'inventory' && inventoryTab === 'drivers_room');
    if (!gameState || !needsSponsors) return;
    let cancelled = false;
    listSponsors()
      .then((entries) => {
        if (!cancelled) setSponsors(entries);
      })
      .catch((error) => {
        if (!cancelled) showMessage(`Unable to load sponsors: ${String(error)}`);
      });
    if (tab === 'companions') {
      getManagerSponsorOfferMetrics()
        .then((entries) => {
          if (!cancelled) setManagerOfferMetrics(Object.fromEntries(entries.map((entry) => [entry.activity_id, entry])));
        })
        .catch(() => {
          if (!cancelled) setManagerOfferMetrics({});
        });
    }
    return () => {
      cancelled = true;
    };
  }, [activityTab, eligibilityStateKey, inventoryTab, showMessage, tab]);

  useEffect(() => {
    if (!gameState || tab !== 'championships') return;
    let cancelled = false;
    setQuestEligibility({});
    setQuestEligibilityError('');
    getQuestJoinEligibility().then((entries) => {
      if (!cancelled) setQuestEligibility(Object.fromEntries(entries.map((entry) => [entry.quest_id, entry])));
    }).catch((error) => {
      if (!cancelled) {
        setQuestEligibilityError(String(error));
        showMessage(`Unable to load enrolment eligibility: ${String(error)}`);
      }
    });
    return () => { cancelled = true; };
  }, [eligibilityStateKey, showMessage, tab]);

  useEffect(() => {
    if (!gameState) {
      setManagerAdvice(null);
      return;
    }
    let cancelled = false;
    getManagerAdvice()
      .then((advice) => {
        if (!cancelled) setManagerAdvice(advice);
      })
      .catch(() => {
        if (!cancelled) setManagerAdvice(null);
      });
    return () => { cancelled = true; };
  }, [eligibilityStateKey]);

  const championshipMembershipKey = (gameState?.quest_memberships || [])
    .map((membership) => `${membership.quest_id}:${membership.joined_day}`)
    .join('|');

  // Scroll the championships strip to the player's latest enrolment on entry.
  React.useLayoutEffect(() => {
    if (tab !== 'championships') return;
    const container = championshipColumnsRef.current;
    if (!container) return;
    const target = container.querySelector<HTMLElement>('[data-championship-focus]');
    if (!target) {
      container.scrollLeft = 0;
      return;
    }
    const containerRect = container.getBoundingClientRect();
    const targetRect = target.getBoundingClientRect();
    container.scrollLeft += targetRect.left - containerRect.left;
  }, [
    tab,
    championshipMembershipKey,
    championshipFilter,
    championshipVehicleFilter,
    showAllChampionships,
    championshipSort,
    championshipSortDirection,
  ]);

  useEffect(() => {
    if (!gameState || (tab !== 'dealer' && tab !== 'inventory')) return;
    let cancelled = false;
    getObjectTransactionEligibility()
      .then((entries) => {
        if (!cancelled) setObjectEligibility(Object.fromEntries(entries.map((entry) => [entry.object_id, entry])));
      })
      .catch((error) => {
        if (!cancelled) showMessage(`Unable to load object eligibility: ${String(error)}`);
      });
    return () => {
      cancelled = true;
    };
  }, [eligibilityStateKey, showMessage, tab]);

  React.useEffect(() => {
    if (gameState && gameState.time_speed !== 'Paused') {
      previousSpeed.current = gameState.time_speed;
    }
  }, [gameState?.time_speed]);

  const handleAlertDismiss = (state: GameState) => {
    setGameState(state);
  };

  React.useEffect(() => {
    if (!gameState) {
      document.title = 'Broke+Fast';
      return;
    }
    const applicationName = getLabel(gameState.catalog, 'application_name', 'Broke+Fast');
    document.title = applicationName
      .replaceAll('%player_name%', gameState.player.name)
      .replaceAll('{player_name}', gameState.player.name);
  }, [gameState?.player.name, gameState?.catalog]);

  React.useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (introVisible) return;
      const target = event.target as HTMLElement | null;
      const isTextEntry = target instanceof HTMLInputElement
        || target instanceof HTMLTextAreaElement
        || target?.isContentEditable;
      if (isTextEntry) return;

      if (event.key === ' ') {
        if (gameState.pending_alerts.length > 0) return;
        event.preventDefault();
        const nextSpeed = gameState.time_speed === 'Paused'
          ? previousSpeed.current
          : 'Paused';
        if (gameState.time_speed !== 'Paused') {
          previousSpeed.current = gameState.time_speed;
        }
        void setTimeSpeed(nextSpeed).then(setGameState);
        return;
      }

      if (event.key !== 'Escape') return;
      if (gameState.pending_alerts.length > 0) return;
      event.preventDefault();
      if (confirmation) {
        setConfirmation(null);
      } else if (configOpen) {
        setConfigOpen(false);
      } else if (sponsorNegotiation) {
        void closeSponsorNegotiation().finally(() => setSponsorNegotiation(null));
      } else if (saveModal) {
        setSaveModal(null);
      } else if (selectedDetail) {
        setSelectedDetail(null);
        setDetailMessage('');
      } else if (resultPrompt) {
        closeResultPrompt();
      } else if (eventLogOpen) {
        setEventLogOpen(false);
      } else if (feedback) {
        setFeedback(null);
      } else if (encounter) {
        setEncounter(null);
      } else {
        setConfirmation({
          title: 'Exit game?',
          message: 'Are you sure you want to exit the game?',
          confirmLabel: 'Exit',
          secondaryLabel: 'Back to main',
          onSecondary: () => {
            setConfirmation(null);
            setGameState(null);
          },
          onConfirm: () => void getCurrentWindow().close(),
        });
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [
    configOpen,
    confirmation,
    encounter,
    eventLogOpen,
    feedback,
    gameState,
    resultPrompt,
    saveModal,
    selectedDetail,
    sponsorNegotiation,
    introVisible,
  ]);

  const applyLoadedState = async (state: GameState, showIntro = false) => {
    const datasetPath = typeof state.dataset_path === 'string' && state.dataset_path.trim()
      ? state.dataset_path
      : 'gtr2career';
    const stateWithDatasetPath = { ...state, dataset_path: datasetPath };
    rememberDatasetPath(datasetPath);
    if (showIntro) {
      resetHintsForNewGame(datasetPath);
      // A new game should always open on its dashboard rather than retaining
      // the tab that was active in a previous session.
      setTab('dashboard');
      setPendingOpenEventId(null);
      setSelectedDetail(null);
    }
    setMessage('');
    setMessageIsWarning(false);
    const config = await getAppConfig();
    const configuredPopupCategories = config.popup_categories || state.popup_categories;
    const stateWithConfig = { ...stateWithDatasetPath, popup_categories: configuredPopupCategories };
    const colors = await getThemeColors();
    for (const [elementId, color] of Object.entries(colors)) {
      document.documentElement.style.setProperty(`--${elementId.replaceAll('_', '-')}`, color);
    }
    setGameState(stateWithConfig);
    setFullscreen(config.fullscreen);
    setWindowWidth(config.window_width);
    setWindowHeight(config.window_height);
    setGameDirectory(config.game_directory || '');
    setResultsDirectory(config.results_directory || '');
    setShowHints(config.show_hints ?? true);
    setDebugMode(config.debug_mode ?? false);
    setIntroVisible(showIntro);
    setTutorialHint(null);
    setEncounter(stateWithConfig.active_encounter || stateWithConfig.last_encounter_result || null);
  };

  if (!gameState) {
    if (editorDatasetPath) {
      return (
        <DatasetEditor
          datasetPath={editorDatasetPath}
          onExitToMain={() => setEditorDatasetPath(null)}
        />
      );
    }
    return <StartupScreen onStarted={applyLoadedState} onEditor={setEditorDatasetPath} />;
  }

  const { catalog, player } = gameState;
  const applicationTitle = getLabel(catalog, 'application_name', 'Broke+Fast')
    .replaceAll('%player_name%', player.name)
    .replaceAll('{player_name}', player.name);
  const objectName = getLabel(catalog, 'object_name', 'Object');
  const objectPlural = getLabel(catalog, 'object_plural', `${objectName}s`);
  const inventoryName = getLabel(catalog, 'inventory_name', 'Inventory');
  const dealerName = getLabel(catalog, 'dealer_name', 'Dealer');
  const marketHiddenObjectIds = new Set(
    getLabel(catalog, 'market_hidden_object_ids', '')
      .split(';')
      .map((id) => id.trim())
      .filter(Boolean),
  );
  const eventName = getLabel(catalog, 'event_name', 'Event');
  const eventPlural = getLabel(catalog, 'event_plural', `${eventName}s`);
  const questName = getLabel(catalog, 'quest_name', 'Quest');
  const questPlural = getLabel(catalog, 'quest_plural', `${questName}s`);
  const currency = getLabel(catalog, 'currency_symbol', '$');
  const currencyCharacteristicId = catalog.resource_roles?.currency || 'budget';
  const recoveryCharacteristicId = catalog.resource_roles?.recovery || 'stamina';
  const ageCharacteristicId = catalog.resource_roles?.age || 'age';
  const overviewName = getLabel(catalog, 'overview_name', 'Overview');
  const ageLabel = getLabel(catalog, 'age_name', 'Age');
  const budgetLabel = getLabel(catalog, 'budget_name', 'Budget');
  const xpLabel = getLabel(catalog, 'xp_name', 'XP');
  const dayLabel = getLabel(catalog, 'day_name', 'Day');
  const incomeSourcesLabel = getLabel(catalog, 'income_sources_name', 'Income sources');
  const eventLogLabel = getLabel(catalog, 'event_log_name', 'Event Log');
  const characterSheetLabel = getLabel(catalog, 'character_sheet_name', 'Character Sheet');
  const highestLicenceLabel = getLabel(catalog, 'highest_license_name', 'Highest licence');
  const equipmentReadinessLabel = getLabel(catalog, 'equipment_readiness_name', 'Equipment readiness');
  const equipmentReadyMessage = getLabel(catalog, 'equipment_ready_message', 'Ready');
  const equipmentNotReadyMessage = getLabel(catalog, 'equipment_not_ready_message', 'Not ready');
  const noneLabel = getLabel(catalog, 'none_name', 'None');
  const objectLabel = getLabel(catalog, 'object_name', 'Object');
  const objectsLabel = getLabel(catalog, 'object_plural', 'Objects');
  const competitorLabel = getLabel(catalog, 'competitor_name', 'Competitor');
  const scoreLabel = getLabel(catalog, 'score_name', 'Score');
  const eventCountLabel = getLabel(catalog, 'event_count_name', eventPlural);
  const objectMatchesId = (object: { id: string }, id: string) =>
    object.id === id || object.id.startsWith(`${id}_`);
  const catalogObjectType = (object: { object_type?: string; type?: string }) =>
    (object.object_type || object.type || '').trim();
  const ownedSatisfiesRequirementId = (requiredId: string) => {
    const required = catalog.objects.find((object) => object.id === requiredId);
    return player.inventory.some((owned) => {
      if (objectMatchesId(owned, requiredId)) return true;
      if (!required?.requirement_group) return false;
      const ownedDefinition = catalog.objects.find(
        (object) => object.id === (owned.definition_id || owned.id),
      );
      if (
        !ownedDefinition
        || ownedDefinition.requirement_group.trim().toLowerCase()
          !== required.requirement_group.trim().toLowerCase()
      ) {
        return false;
      }
      const ownedType = catalogObjectType(ownedDefinition).toLowerCase();
      const requiredType = catalogObjectType(required).toLowerCase();
      if (ownedType === 'trailer' || requiredType === 'trailer') {
        return ownedType === 'trailer' && ownedDefinition.price >= required.price;
      }
      return true;
    });
  };
  const prizePositions = (event: (typeof catalog.events)[number]) => {
    const configured = (event.position_rewards || '')
      .split(';')
      .map((entry) => Number(entry.split(':')[0]?.trim()))
      .filter((position) => Number.isInteger(position) && position > 0);
    return Math.max(1, configured.length > 0 ? Math.max(...configured) : event.reward_pool > 0 ? 3 : 1);
  };
  const inventoryTabs = (() => {
    const configured = new Map<string, { name?: string; types?: string }>();
    Object.entries(catalog.labels.values).forEach(([key, value]) => {
      const match = key.match(/^inventory_tab_(.+)_(name|types)$/);
      if (!match) return;
      const entry = configured.get(match[1]) || {};
      entry[match[2] as 'name' | 'types'] = value;
      configured.set(match[1], entry);
    });
    if (configured.size > 0) {
      return Array.from(configured.entries())
        .filter(([, entry]) => entry.name && entry.types)
        .map(([id, entry]) => ({
          id,
          name: entry.name as string,
          types: (entry.types as string).split(';').map((type) => type.trim()).filter(Boolean),
        }))
        .sort((left, right) => {
          const order = ['service_bay', 'drivers_room', 'achievements'];
          return (order.indexOf(left.id) < 0 ? order.length : order.indexOf(left.id))
            - (order.indexOf(right.id) < 0 ? order.length : order.indexOf(right.id));
        });
    }
    const objectTypes = Array.from(new Set(
      catalog.objects
        .map(catalogObjectType)
        .filter(Boolean),
    ));
    return objectTypes.map((type) => ({
      id: `objects_${type.toLowerCase().replace(/[^a-z0-9]+/g, '_')}`,
      name: getLabel(catalog, `inventory_type_${type}_name`, type),
      types: [type],
    }));
  })();
  const activeInventoryTab = inventoryTabs.find((entry) => entry.id === inventoryTab) || inventoryTabs[0];
  const inventoryObjects = player.inventory.filter((object) =>
    activeInventoryTab.types.includes(catalogObjectType(object)),
  );
  const companionTypes = getLabel(catalog, 'companion_types', 'companion')
    .split(';')
    .map((type) => type.trim().toLowerCase())
    .filter(Boolean);
  const companionObjects = player.inventory.filter((object) =>
    companionTypes.includes(catalogObjectType(object).toLowerCase()),
  );
  const hasCompanion = companionObjects.length > 0;
  const managerObjectId = getLabel(catalog, 'manager_object_id', 'manager').trim();
  const hasManager = companionObjects.some((object) => objectMatchesId(object, managerObjectId));
  const managerRankOf = (object: { definition_id?: string; id: string; level?: number }) => {
    const id = object.definition_id || object.id;
    if (id.startsWith('manager_regional') || id === 'manager') return 1;
    if (id.startsWith('manager_national_uk') || id.startsWith('manager_level_2') || id.startsWith('manager_level_3')) return 2;
    if (id.startsWith('manager_international') || id.startsWith('manager_level_4') || id.startsWith('manager_level_5')) return 3;
    return object.level || 1;
  };
  const managerLevel = companionObjects
    .filter((object) => objectMatchesId(object, managerObjectId))
    .map(managerRankOf)
    .reduce((highest, level) => Math.max(highest, level), 0);
  const companionTabName = getLabel(catalog, 'companion_tab_name', 'Crew');
  const tabIcon = (id: string) => getLabel(catalog, `${id}_tab_icon`, '').trim();
  const readinessGroups = getLabel(catalog, 'dashboard_readiness_object_groups', '')
    .split(';')
    .map((group) => group.split('|').map((id) => id.trim()).filter(Boolean))
    .filter((group) => group.length > 0);
  const readinessGroupObjects = (group: string[]) => catalog.objects.filter((object) =>
    group.some((id) =>
      objectMatchesId(object, id)
      || object.requirement_group?.trim() === id,
    ),
  );
  const readinessGroupRequirementGroup = (group: string[]) => {
    const requirementGroups = readinessGroupObjects(group)
      .map((object) => object.requirement_group?.trim())
      .filter((requirementGroup): requirementGroup is string => Boolean(requirementGroup));
    return requirementGroups.length > 0 && requirementGroups.every((requirementGroup) => requirementGroup === requirementGroups[0])
      ? requirementGroups[0]
      : undefined;
  };
  const readinessGroupSatisfied = (group: string[]) => {
    const requirementGroup = readinessGroupRequirementGroup(group);
    return player.inventory.some((owned) =>
      group.some((id) => objectMatchesId(owned, id))
      || Boolean(requirementGroup && catalog.objects
        .find((definition) => objectMatchesId(owned, definition.id))
        ?.requirement_group?.trim() === requirementGroup),
    );
  };
  const missingReadinessGroups = readinessGroups.filter((group) =>
    !readinessGroupSatisfied(group),
  );
  const equipmentReady = readinessGroups.length > 0 && missingReadinessGroups.length === 0;
  const missingReadinessNames = missingReadinessGroups.map((group) =>
    readinessGroupRequirementGroup(group) === 'insurance'
      ? 'insurance'
      : group
        .map((id) => catalog.objects.find((object) => objectMatchesId(object, id))?.name || id)
        .join(' / '),
  );
  // Invitation-only content (private manufacturer tests): events and
  // championships that require an invitation the player does not hold stay
  // invisible until it is granted.
  const invitationObjectIds = new Set(
    catalog.objects
      .filter((object) => catalogObjectType(object).toLowerCase() === 'invitation')
      .map((object) => object.id),
  );
  const eventRequiresUnheldInvitation = (event: EventData) =>
    event.required_object_ids
      .split(';')
      .map((id) => id.trim())
      .some((id) => invitationObjectIds.has(id)
        && !player.inventory.some((owned) => objectMatchesId(owned, id)));
  const questRequiresUnheldInvitation = (questId: string) =>
    catalog.events.some((event) => event.quest_id === questId && eventRequiresUnheldInvitation(event));
  // Private manufacturer tests are never sponsorable properties, regardless
  // of whether the player currently holds the invitation.
  const eventIsPrivateTest = (event: EventData) =>
    event.required_object_ids
      .split(';')
      .map((id) => id.trim())
      .some((id) => invitationObjectIds.has(id));
  const questIsPrivateTest = (questId: string) =>
    catalog.events.some((event) => event.quest_id === questId && eventIsPrivateTest(event));
  // The race-gear item that will need replacement soonest, described by its
  // gear type (boots, suit, gloves, helmet) rather than its brand name. The
  // candidates are exactly the owned items that satisfy each readiness group,
  // following the same requirement-group chain as the readiness check itself.
  const objectsSatisfyingReadinessGroup = (group: string[]) => {
    const requirementGroup = readinessGroupRequirementGroup(group);
    return player.inventory.filter((owned) =>
      group.some((id) => objectMatchesId(owned, id))
      || Boolean(requirementGroup && catalog.objects
        .find((definition) => objectMatchesId(owned, definition.id))
        ?.requirement_group?.trim() === requirementGroup),
    );
  };
  const gearTypeLabel = (object: (typeof player.inventory)[number]) => {
    const definition = catalog.objects.find((candidate) => objectMatchesId(object, candidate.id));
    const knownTypes: Record<string, string> = {
      helmet: 'helmet',
      gloves: 'gloves',
      boots: 'boots',
      shoes: 'boots',
      race_boots: 'boots',
      suit: 'suit',
      track_suit: 'suit',
      tracksuit: 'suit',
      race_suit: 'suit',
    };
    const group = definition?.requirement_group?.trim().toLowerCase()
      || readinessGroups
        .find((candidates) => candidates.some((id) => objectMatchesId(object, id)))
        ?.[0]?.toLowerCase();
    if (group && knownTypes[group]) return knownTypes[group];
    const words = (definition?.name || object.name || '').trim().split(/\s+/);
    return (words[words.length - 1] || 'gear').toLowerCase();
  };
  const nextGearReplacement = (() => {
    const GEAR_REPLACEMENT_WINDOW_DAYS = 100;
    const candidates = readinessGroups.flatMap((group) =>
      objectsSatisfyingReadinessGroup(group))
      .filter((object) => object.lifetime_days > 0 && object.expires_day > gameState.current_day)
      .filter((object) => catalogObjectType(object).toLowerCase() !== 'insurance');
    const next = candidates.sort((left, right) => left.expires_day - right.expires_day)[0];
    if (!next) return null;
    const days = next.expires_day - gameState.current_day;
    if (days > GEAR_REPLACEMENT_WINDOW_DAYS) return null;
    const type = gearTypeLabel(next);
    const pluralType = type.endsWith('s') ? type : `${type}s`;
    return `Go shopping for ${pluralType} before ${days} day${days === 1 ? '' : 's'}`;
  })();
  const ownedVehicles = Array.from(
    new Map(
      player.inventory
        .filter((object) => catalogObjectType(object).toLowerCase() === 'vehicle')
        .map((vehicle) => [vehicle.definition_id, vehicle]),
    ).values(),
  );
  const sponsorContractMatchesEvent = (event: (typeof catalog.events)[number]) =>
    (gameState.sponsor_contracts || []).some((contract) => {
      if (['season', 'championship', 'quest'].includes(contract.scope.toLowerCase())) {
        if (!event.quest_id) return false;
        if (contract.target_id === event.quest_id) return true;
        const quest = catalog.quests.find((entry) => entry.id === event.quest_id);
        return Boolean(quest && contract.target_name === quest.name);
      }
      if (contract.scope.toLowerCase() === 'year') return false;
      return contract.target_id === event.id;
    });
  const eventRequirementsPending = (event: (typeof catalog.events)[number]) => {
    const options = eventEligibility[event.id];
    if (!sponsorContractMatchesEvent(event) || !options || options.some((option) => option.available)) return false;
    return options.some((option) => !['scheduled', 'duplicate_entry', 'insufficient_resource'].includes(option.reason_code));
  };
  const selectedVehicleMatches = (event: (typeof catalog.events)[number], selected: string[]) => {
    if (selected.length === 0) return true;
    const required = event.required_object_ids.split(';').map((id) => id.trim()).filter(Boolean);
    if (required.length === 0) return true;
    return selected.some((selectedId) => required.some((requiredId) =>
      selectedId === requiredId
      || selectedId.startsWith(`${requiredId}_`)
      || requiredId.startsWith(`${selectedId}_`),
    ));
  };
  const rentalCarsFor = (event: (typeof catalog.events)[number]): RentalCarOption[] =>
    (eventEligibility[event.id] || [])
      .filter((option) => option.rented)
      .map((option) => {
        const car = catalog.objects.find((object) => object.id === option.definition_id);
        return {
          id: option.selection_id,
          name: car?.name || option.definition_id,
          rentalCost: option.rental_cost,
          available: option.available,
          reason: option.reason,
          reasonCode: option.reason_code,
          failedFacts: option.failed_facts,
        };
      });
  const damageOptions = Array.from(new Map(
    catalog.cost_rules
      .filter((rule) => typeof rule.damage_type === 'string' && rule.damage_type.trim())
      .map((rule) => [rule.damage_type, catalog.costs.find((cost) => cost.id === rule.cost_id)?.name || rule.damage_type]),
  )).map(([id, name]) => ({ id, name }));
  const ownedLicences = player.inventory
    .filter((object) => object.license_level > 0)
    .sort((left, right) => right.license_level - left.license_level);
  const highestOwnedLicenseLevel = ownedLicences[0]?.license_level || 0;
  // Licence visibility: `requireOwned` restricts the list to championships
  // enterable with the licences the player actually holds; without it, every
  // configured championship is listed.
  const licenceWithinReach = (requiredLicenseId: string | undefined, requireOwned: boolean) => {
    if (!requireOwned || !requiredLicenseId?.trim()) return true;
    const requiredLicense = catalogObjectById.get(requiredLicenseId.trim());
    if (!requiredLicense || requiredLicense.license_level <= 0) return true;
    return highestOwnedLicenseLevel >= requiredLicense.license_level;
  };
  const licenseVisible = (requiredLicenseId: string | undefined) =>
    licenceWithinReach(requiredLicenseId, false);
  const championshipLicenceLabel = (() => {
    if (!showAllChampionships) return 'Filter by licence available';
    // Tick on: the list only shows what the current licences allow, and the
    // label states the highest licence held (or that none is needed yet).
    return ownedLicences[0]
      ? `${shortLicenceName(ownedLicences[0].name)} needed`
      : 'no licence needed';
  })();
  const budget = getCharacteristic(player, currencyCharacteristicId);
  const livingCostBase = catalog.costs.find((cost) => cost.id === 'living_cost')?.amount || 0;
  const ownedCarValue = player.inventory
    .filter((object) => catalogObjectType(object).toLowerCase() === 'vehicle')
    .reduce((total, object) => total + Math.max(0, object.price), 0);
  const insurancePolicyDetails = (definitionId: string) => {
    const policy = {
      insurance_third_party: { base: 250, rate: 0.015, cap: 2000 },
      insurance_basic: { base: 500, rate: 0.03, cap: 7500 },
      insurance_full: { base: 750, rate: 0.05, cap: 30000 },
    }[definitionId as 'insurance_third_party' | 'insurance_basic' | 'insurance_full'];
    if (!policy) return null;
    const annual = Math.min(policy.cap, policy.base + ownedCarValue * policy.rate);
    return { ...policy, annual, monthly: Math.ceil(annual / 12) };
  };
  const livingCosts = Math.ceil(livingCostBase + ownedCarValue * 0.01);
  const activeInsurance = player.inventory.find((object) => catalogObjectType(object).toLowerCase() === 'insurance');
  const insuranceMonthly = activeInsurance
    ? insurancePolicyDetails(activeInsurance.definition_id)?.monthly || 0
    : 0;
  const monthlyLoanPayments = player.active_events.reduce((total, active) => {
    const event = catalog.events.find((entry) => entry.id === active.event_id);
    if (!event || event.type.toLowerCase() !== 'finance') return total;
    return total + catalog.obligations
      .filter((obligation) => obligation.event_id === active.event_id
        && obligation.resource === currencyCharacteristicId
        && obligation.interval_unit.toLowerCase() === 'day'
        && obligation.interval === 30)
      .reduce((sum, obligation) => sum + obligation.amount, 0);
  }, 0);
  const managerMonthlyRetainer = hasManager
    ? (catalog.costs.find((cost) => cost.id === 'manager_monthly_fee')?.amount || 0)
      * Math.max(1, managerLevel)
    : 0;
  const monthlyLivingCostParts = [
    livingCosts,
    ...(insuranceMonthly > 0 ? [insuranceMonthly] : []),
    ...(managerMonthlyRetainer > 0 ? [managerMonthlyRetainer] : []),
    ...(monthlyLoanPayments > 0 ? [monthlyLoanPayments] : []),
  ];
  const totalMonthlyLivingCosts = monthlyLivingCostParts.reduce((sum, amount) => sum + amount, 0);
  // Income sources normalized to a monthly amount: recurring payouts use the
  // game's own intervals (30-day months), yearly incomes count as 1/12.
  const monthlyIncomeParts = player.active_events
    .map((active) => catalog.events.find((entry) => entry.id === active.event_id))
    .filter((event): event is EventData => Boolean(event)
      && event.payout_freq_type.trim().toLowerCase() === 'recurring'
      && event.payout > 0)
    .map((event) => {
      const unit = event.payout_freq_unit.trim().toLowerCase();
      const freq = Math.max(1, Math.floor(event.payout_freq || 1));
      const intervalDays = unit.startsWith('day') ? freq
        : unit.startsWith('week') ? freq * 7
        : unit.startsWith('month') ? freq * 30
        : unit.startsWith('year') ? freq * 365
        : freq;
      const monthly = unit.startsWith('year')
        ? event.payout / 12
        : intervalDays > 0
          ? (event.payout * 30) / intervalDays
          : event.payout;
      return { name: event.name, monthly: Math.round(monthly) };
    });
  const totalMonthlyIncome = monthlyIncomeParts.reduce((sum, part) => sum + part.monthly, 0);
  const incomeSourcesValue = monthlyIncomeParts.length > 0
    ? `${currency}${totalMonthlyIncome.toLocaleString()} (${monthlyIncomeParts.map((part) => `${currency}${part.monthly.toLocaleString()}`).join(' + ')})`
    : `${currency}0`;
  const incomeSourcesTooltip = monthlyIncomeParts
    .map((part) => `${part.name}: ${currency}${part.monthly.toLocaleString()}/month`)
    .join('\n');
  const costReference = (object: (typeof player.inventory)[number], index: number) =>
    (object[`cost_${index}`] as string || '').trim();
  const costFor = (object: (typeof player.inventory)[number], index: number) =>
    catalog.costs.find((cost) => cost.id === costReference(object, index));
  const definedCosts = (object: (typeof player.inventory)[number]) =>
    Array.from({ length: 15 }, (_, index) => index + 1)
      .map((index) => ({
        index,
        id: costReference(object, index),
        cost: costFor(object, index),
      }))
      .filter(({ id }) => id);
  const serviceCostLabel = (object: (typeof player.inventory)[number], name: string) => {
    const objectName = object.name.trim();
    let label = name.trim();
    if (objectName && label.toLowerCase().startsWith(objectName.toLowerCase())) {
      label = label.slice(objectName.length).replace(/^[\s\-–—:]+/, '');
    }
    const genericLabels = [
      'Race Tire Set',
      'Racing Oil Change',
      'Engine Rebuild',
      'Gearbox Rebuild',
      'Brake Service',
      'Cosmetic Repair',
      'Bolt-On Repair',
      'Factory Rebuild',
    ];
    const normalized = label.toLowerCase();
    const genericLabel = genericLabels.find((candidate) => normalized.endsWith(candidate.toLowerCase()));
    if (genericLabel) label = genericLabel;
    return label.replace(/\b[a-z]/g, (character) => character.toUpperCase());
  };
  const needsService = (object: (typeof player.inventory)[number], index: number) =>
    object[`service_${index}_needed` as keyof typeof object] as boolean;
  const statBar = (id: string, value: number) => {
    const definition = catalog.player_characteristics.find((entry) => entry.id === id);
    if (!definition || !Number.isFinite(definition.max_value)) return null;
    const minimum = Number.isFinite(definition.min_value) ? definition.min_value : 0;
    const percentage = Math.max(0, Math.min(100,
      ((value - minimum) / Math.max(1, definition.max_value - minimum)) * 100,
    ));
    return (
      <span style={styles.statBar}>
        <span style={{ ...styles.statBarFill, width: `${percentage}%`, background: percentage > 60 ? 'var(--progress-high)' : percentage > 30 ? 'var(--progress-medium)' : 'var(--progress-low)' }} />
      </span>
    );
  };
  const formatGameDay = (day: number) => {
    return formatCalendarDay(day, gameState.days_per_year, catalog.labels.values);
  };
  const formatHeaderDay = (day: number) => {
    return formatShortCalendarDay(day, gameState.days_per_year, catalog.labels.values);
  };
  const playerAgeAt = (day: number) => {
    const daysAgo = Math.max(0, gameState.current_day - day);
    const ageDays = Math.max(0, gameState.player.age_days - daysAgo);
    return Math.floor(ageDays / Math.max(1, gameState.days_per_year));
  };
  const gtr2InstructionsHtml = (html: string, event: EventData, carName = '') => {
    const quest = event.quest_id
      ? catalog.quests.find((entry) => entry.id === event.quest_id)
      : undefined;
    const configuredNumber = (key: string, fallback: number) => {
      const value = Number(getLabel(catalog, key, String(fallback)));
      return Number.isFinite(value) ? value : fallback;
    };
    const circuit = event.venue_name?.trim() || event.name;
    const raceClass = (event.race_class?.trim()
      || quest?.name
      || getLabel(catalog, 'gtr2_default_class', 'Open'))
      .replace(/\s+Championship$/i, '');
    const qualifyingSessions = event.qualifying_sessions && event.qualifying_sessions > 0
      ? event.qualifying_sessions
      : configuredNumber('gtr2_default_qualifying_sessions', 1);
    const qualifying = qualifyingSessions <= 1
      ? 'Choose just one qualifying session'
      : `Choose ${qualifyingSessions} qualifying sessions`;
    const laps = event.race_distance_laps && event.race_distance_laps > 0
      ? event.race_distance_laps
      : configuredNumber('gtr2_default_race_laps', 10);
    const distance = laps > 0 ? `${laps} Laps` : 'the event distance';
    const raceTime = event.start_time?.trim()
      || getLabel(catalog, 'gtr2_default_race_time', '15:00');
    const startGrid = event.start_grid?.trim()
      || getLabel(catalog, 'gtr2_default_start_grid', 'Rolling');
    const configuredOpponents = event.opponent_count && event.opponent_count > 0
      ? event.opponent_count
      : configuredNumber('gtr2_default_opponents', 19);
    const opponents = configuredOpponents > 0
      ? String(configuredOpponents)
      : 'full grid';
    const values: Record<string, string> = {
      track: circuit,
      class: raceClass,
      car: carName || 'your car',
      qualifying,
      distance,
      race_time: raceTime,
      start_grid: startGrid,
      opponents,
    };
    return html.replace(
      /\{(track|class|car|qualifying|distance|race_time|start_grid|opponents)\}/g,
      (_match, key: string) => values[key] ?? '',
    );
  };
  const gtr2DefaultInstructions = (event: EventData, fallbackCar = '') => {
    const template = getLabel(
      catalog,
      'gtr2_default_instructions',
      '<p>GTR2 instructions for most fidelity:</p>\n<p>Enter \'Race Weekend\'</p>\n<ul>\n  <li>Circuit: {track}</li>\n  <li>Class: {class}</li>\n  <li>Car: {car}</li>\n  <li>Qualifying: {qualifying}</li>\n  <li>Distance: {distance}</li>\n  <li>Race Start Time: {race_time}</li>\n  <li>Start Grid: {start_grid}</li>\n  <li>Opponents: {opponents}</li>\n</ul>\n<p>... and adapt the rest to your skills.</p>',
    );
    return gtr2InstructionsHtml(template, event, fallbackCar);
  };
  const sortHeader = (
    label: string,
    column: string,
    activeColumn: string,
    direction: SortDirection,
    onSort: (column: string) => void,
  ) => (
    <button
      type="button"
      style={styles.sortHeader}
      aria-label={`Sort by ${label}`}
      onClick={() => onSort(column)}
    >
      <span>{label}</span>
      <span aria-hidden="true" style={styles.sortTriangle}>
        {activeColumn === column ? direction === 'asc' ? '▲' : '▼' : '△'}
      </span>
    </button>
  );

  const questLevel = (questId: string) =>
    catalog.quests.find((quest) => quest.id === questId)?.level || 0;
  const questFirstPrize = (questId: string) => {
    const rewards = catalog.quests.find((quest) => quest.id === questId)?.championship_rewards || '';
    const entry = rewards
      .split(';')
      .map((reward) => reward.trim())
      .find((reward) => reward.startsWith('1:'));
    return entry ? Number(entry.slice(2).trim()) || 0 : 0;
  };
  const questPaddockCred = (questId: string) =>
    catalog.events
      .filter((event) => event.quest_id === questId)
      .reduce((total, event) => total + (event.charisma_reward || 0), 0);
  const upcomingEvents = catalog.events
    .filter((event) => event.day_of_year > 0 && !event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'activity'))
    .map((event) => {
      const currentDayOfYear = ((gameState.current_day - 1) % gameState.days_per_year) + 1;
      const daysUntil = event.day_of_year >= currentDayOfYear
        ? event.day_of_year - currentDayOfYear
        : gameState.days_per_year - currentDayOfYear + event.day_of_year;
      const eligibility = eventEligibility[event.id] || [];
      return {
        event,
        daysUntil,
        ready: eligibility.some((option) => option.available || option.ready_apart_from_schedule),
        scored: !event.quest_id || roundAwardsPoints(catalog, event.id, event.quest_id),
      };
    })
    .sort((left, right) => left.daysUntil - right.daysUntil);
  const latestHistoryEvent = (predicate: (event: EventData) => boolean) =>
    [...gameState.event_history]
      .sort((left, right) => right.entered_day - left.entered_day)
      .map((history) => catalog.events.find((event) => event.id === history.event_id))
      .find((event): event is EventData => Boolean(event) && predicate(event!));
  const latestChampionshipEvent = latestHistoryEvent((event) => Boolean(event.quest_id));
  const latestOneOffEvent = latestHistoryEvent((event) =>
    !event.quest_id && event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race'));
  const enrolledQuestIds = new Set(
    gameState.quest_memberships.map((membership) => membership.quest_id),
  );
  const nextEnrolledRace = enrolledQuestIds.size > 0
    ? upcomingEvents.find((entry) =>
      Boolean(entry.event.quest_id)
      && enrolledQuestIds.has(entry.event.quest_id)
      && entry.scored)
    : undefined;
  const fallbackEvents = enrolledQuestIds.size === 0
    ? upcomingEvents.filter((entry) => {
      if (entry.event.quest_id || entry.daysUntil > 30) return false;
      if (!latestOneOffEvent) return true;
      return entry.event.reward_pool > latestOneOffEvent.reward_pool
        || (entry.event.charisma_reward || 0) > (latestOneOffEvent.charisma_reward || 0);
    })
    : [];
  const bestNearbyEvent = fallbackEvents
    .sort((left, right) =>
      left.daysUntil - right.daysUntil
      || right.event.reward_pool - left.event.reward_pool
      || questLevel(right.event.quest_id) - questLevel(left.event.quest_id)
      || (right.event.charisma_reward || 0) - (left.event.charisma_reward || 0))[0];
  const nextUpcomingEvent = enrolledQuestIds.size > 0 ? nextEnrolledRace : bestNearbyEvent;
  const latestResult = gameState.event_history.length > 0
    ? [...gameState.event_history].sort((left, right) => right.entered_day - left.entered_day)[0]
    : null;
  const latestResultEvent = latestResult
    ? catalog.events.find((event) => event.id === latestResult.event_id)
    : null;
  const latestResultSuccessful = latestResult
    ? ['success', 'successful', 'win', 'won', '1', 'yes', 'true'].includes(latestResult.outcome.toLowerCase())
    : false;

  const run = async (operation: () => Promise<unknown>, success: string) => {
    try {
      const result = await operation();
      let hasResultMessage = false;
      if (result && typeof result === 'object' && 'message' in result) {
        showMessage(String(result.message));
        if ('success' in result && result.success === false) {
          setMessageIsWarning(true);
        }
        hasResultMessage = true;
        setGameState(await getGameState());
      } else if (result && typeof result === 'object' && 'player' in result) {
        setGameState(result as GameState);
      }
      if (!hasResultMessage) showMessage(success);
    } catch (error) {
      showMessage(String(error));
    }
  };

  const openSaveModal = async (mode: 'save' | 'load') => {
    try {
      setSaveSlots(await listSaveSlots(gameState?.dataset_path || './gtr2career'));
      setSaveModal(mode);
    } catch (error) {
      showMessage(String(error));
    }
  };

  const requestActivityStart = async (action: EventData) => {
    const execute = async () => {
      setConfirmation(null);
      setSelectedDetail(null);
      await run(async () => {
        const result = await performEvent(action.id);
        const nextState = await getGameState();
        setGameState(nextState);
        if (action.encounter_id) setEncounter(nextState.active_encounter || nextState.last_encounter_result || null);
        return result;
      }, getLabel(catalog, 'action_completed_message', 'Action completed.'));
    };
    try {
      const preview = await getCommitmentPreview(action.id);
      if (!preview.requires_confirmation) {
        await execute();
        return;
      }
      const paused = await setTimeSpeed('Paused');
      setGameState(paused);
      const currentPreview = await getCommitmentPreview(action.id);
      setConfirmation({
        title: getLabel(catalog, 'commitment_title', 'Accept this commitment?'),
        message: commitmentMessage(paused, currentPreview),
        confirmLabel: getLabel(catalog, 'commitment_confirm', 'Accept and continue'),
        onConfirm: () => { void execute(); },
      });
    } catch (error) {
      showMessage(String(error));
    }
  };

  const renderDashboard = () => {
    const currentMembership = [...gameState.quest_memberships]
      .sort((left, right) => right.joined_day - left.joined_day)[0];
    const membershipQuest = currentMembership
      ? catalog.quests.find((quest) => quest.id === currentMembership.quest_id)
      : undefined;
    // a championship whose scoring rounds have all been run is finished: the
    // player is between seasons until they enrol somewhere new, so the
    // progression goals lead instead of the old "complete X" objective
    const membershipSeasonDone = Boolean(membershipQuest
      && catalog.events
        .filter((event) => event.quest_id === membershipQuest.id)
        .filter((event) => roundAwardsPoints(catalog, event.id, membershipQuest.id))
        .every((event) => gameState.event_history.some((history) => history.event_id === event.id)));
    const seasonActive = Boolean(membershipQuest && !membershipSeasonDone);
    const latestAchievement = [...(gameState.achievement_history || [])]
      .sort((left, right) => right.achieved_day - left.achieved_day)[0];
    const goalBaselineQuest = membershipQuest
      || (latestAchievement
        ? catalog.quests.find((quest) => quest.id === latestAchievement.championship_id)
        : latestChampionshipEvent
          ? catalog.quests.find((quest) => quest.id === latestChampionshipEvent.quest_id)
          : undefined);
    const baselineLevel = goalBaselineQuest?.progression_step ?? goalBaselineQuest?.level ?? 0;
    const baselineFirstPrize = goalBaselineQuest ? questFirstPrize(goalBaselineQuest.id) : 0;
    const baselinePaddockCred = goalBaselineQuest ? questPaddockCred(goalBaselineQuest.id) : 0;
    const progressionEdges = catalog.progression_edges || [];
    const sourceEventIds = new Set(
      catalog.events
        .filter((event) => event.quest_id === goalBaselineQuest?.id)
        .map((event) => event.id),
    );
    const usedCarDefinitionId = (objectId: string) => {
      const owned = gameState.player.inventory.find((object) => object.id === objectId);
      return owned?.definition_id || objectId.replace(/_\d+$/, '');
    };
    const usedCars = new Set(
      gameState.event_history
        .filter((history) => sourceEventIds.has(history.event_id) && history.object_id)
        .map((history) => usedCarDefinitionId(history.object_id)),
    );
    const edgeTargets = new Map<string, (typeof progressionEdges)[number]>();
    progressionEdges
      .filter((edge) => edge.source_id === goalBaselineQuest?.id)
      .filter((edge) => !edge.car_used || usedCars.has(edge.car_used))
      .forEach((edge) => {
        const existing = edgeTargets.get(edge.target_id);
        if (!existing || edge.priority > existing.priority) {
          edgeTargets.set(edge.target_id, edge);
        }
      });
    const hasOutgoingPath = (questId: string) =>
      progressionEdges.some((edge) => edge.source_id === questId);
    const deadEndBaseline = Boolean(
      currentMembership
      && goalBaselineQuest
      && progressionEdges.length > 0
      && !hasOutgoingPath(goalBaselineQuest.id),
    );
    const nextGoalOptions = catalog.quests
      .filter((quest) => quest.type === 'championship' && quest.id !== goalBaselineQuest?.id)
      .map((quest) => {
        const level = quest.progression_step ?? quest.level ?? 1;
        const firstPrize = questFirstPrize(quest.id);
        const paddockCred = questPaddockCred(quest.id);
        return { quest, level, firstPrize, paddockCred, edge: edgeTargets.get(quest.id) };
      })
      .filter((goal) => deadEndBaseline
        ? goal.edge || hasOutgoingPath(goal.quest.id)
        : (goal.edge
          || !goalBaselineQuest
          || goal.level <= baselineLevel + 1
          || goal.firstPrize > baselineFirstPrize
          || goal.paddockCred > baselinePaddockCred))
      .sort((left, right) =>
        Number(Boolean(right.edge)) - Number(Boolean(left.edge))
        || (right.edge?.priority || 0) - (left.edge?.priority || 0)
        || right.level - left.level
        || right.firstPrize - left.firstPrize
        || right.paddockCred - left.paddockCred)
      .slice(0, seasonActive ? 2 : 3);
    const nextGoals = nextGoalOptions
      .map(({ quest, level, firstPrize, paddockCred, edge }) => {
        const joined = gameState.quest_memberships.some((membership) => membership.quest_id === quest.id);
        const events = catalog.events.filter((event) => event.quest_id === quest.id);
        const completed = gameState.event_history.filter((history) => events.some((event) => event.id === history.event_id)).length;
        const eligibility = questEligibility[quest.id];
        const economics = eligibility?.economics;
        const economicsNote = economics && economics.season_cost > 0
          ? economics.economic_ready
            ? ` · Season cost ${currency}${Math.round(economics.season_cost).toLocaleString()} affordable`
            : ` · Season cost ${currency}${Math.round(economics.season_cost).toLocaleString()} out of reach`
          : '';
        const metrics = `Level ${level} · 1st reward ${currency}${firstPrize.toLocaleString()} · ${paddockCred.toLocaleString()} paddock cred${economicsNote}`;
        const lateralNote = deadEndBaseline ? 'Lateral move · ' : '';
        const edgeRequirement = edge
          ? `${edge.minimum_position === 1 ? 'Requires a win' : edge.minimum_position > 0 ? `Requires top-${edge.minimum_position}` : ''}${edge.reason ? `${edge.minimum_position > 0 ? ' · ' : ''}${edge.reason}` : ''}`
          : '';
        if (joined) {
          return {
            id: `progress:${quest.id}`,
            title: quest.name,
            detail: `Level ${level} · In progress · ${completed}/${events.length} ${getLabel(catalog, 'event_count_name', eventPlural).toLowerCase()} completed`,
          };
        }
        if (eligibility?.can_join) {
          return {
            id: `join:${quest.id}`,
            title: `Enter ${quest.name}`,
             detail: `${lateralNote}${edgeRequirement ? `${edgeRequirement} · ` : ''}${metrics}`,
          };
        }
        return {
          id: `prepare:${quest.id}`,
          title: `Prepare for ${quest.name}`,
           detail: `${lateralNote}${edgeRequirement ? `${edgeRequirement} · ` : ''}${metrics}`,
        };
      });
    const careerGoals = seasonActive && goalBaselineQuest
      ? [{
          id: `current:${goalBaselineQuest.id}`,
          title: `Complete ${goalBaselineQuest.name}`,
          detail: 'Current championship objective · finish or win this season before moving on',
        }, ...nextGoals]
      : nextGoals;
    // celebration: the most recent achievement is a win of the championship
    // whose season just ended -> celebrate it and point at the next challenge
    const achievementsByDay = [...(gameState.achievement_history || [])]
      .sort((left, right) => right.achieved_day - left.achieved_day);
    let winStreak = 0;
    for (const entry of achievementsByDay) {
      if (!entry.win) break;
      winStreak += 1;
    }
    const latestWin = achievementsByDay.find((entry) => entry.win);
    const celebrating = Boolean(
      latestWin
      && goalBaselineQuest
      && latestWin.championship_id === goalBaselineQuest.id
      && (membershipSeasonDone || !membershipQuest)
      && gameState.current_day - latestWin.achieved_day <= 60,
    );
    // next challenge: the highest-priority promotion target the player can
    // actually join, falling back to the top edge target when none qualify
    const nextChallenge = celebrating
      ? (nextGoalOptions.find((goal) => goal.edge && questEligibility[goal.quest.id]?.can_join)
        ?? nextGoalOptions.find((goal) => goal.edge))?.quest
      : undefined;
    const nextChallengeOpener = nextChallenge
      ? catalog.events
        .filter((event) => event.quest_id === nextChallenge.id)
        .sort((left, right) => left.day_of_year - right.day_of_year)[0]
      : undefined;
    const pulseClickable = celebrating || Boolean(nextUpcomingEvent);
    const pulseOpen = () => {
      if (celebrating) {
        setTab('championships');
        return;
      }
      if (!nextUpcomingEvent) return;
      setPendingOpenEventId(nextUpcomingEvent.event.id);
      setTab('events');
    };

    return (
    <div className="dashboard-grid" style={styles.dashboardGrid}>
      <section
        className="dashboard-career-pulse"
        style={{ ...styles.careerPulse, ...(pulseClickable ? styles.careerPulseClickable : {}) }}
        role={pulseClickable ? 'button' : undefined}
        tabIndex={pulseClickable ? 0 : undefined}
        aria-label={celebrating
          ? 'Review championships'
          : nextUpcomingEvent ? `Open ${nextUpcomingEvent.event.name}` : undefined}
        onClick={() => pulseOpen()}
        onKeyDown={(event) => {
          if (!pulseClickable) return;
          if (event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            pulseOpen();
          }
        }}
      >
        <div style={styles.pulseHeader}>
          <div>
            <span style={styles.eyebrow}>Career pulse</span>
            <h2 style={pulseClickable ? styles.pulseEventTitle : styles.pulseTitle}>
              {celebrating
                ? 'Championship won — the next challenge awaits'
                : nextUpcomingEvent
                  ? `${nextUpcomingEvent.event.name} is ${nextUpcomingEvent.daysUntil === 0 ? 'today' : `in ${nextUpcomingEvent.daysUntil} day${nextUpcomingEvent.daysUntil === 1 ? '' : 's'}`}`
                  : 'Your next move is yours to choose'}
            </h2>
          </div>
        </div>
        <div style={styles.pulseGrid}>
          <div style={styles.pulseFeature}>
            {celebrating
              ? (nextChallenge?.image_path && (
                <DatasetImage
                  path={nextChallenge.image_path}
                  alt=""
                  style={styles.pulseImage}
                />
              ))
              : (nextUpcomingEvent?.event.image_path && (
                <DatasetImage
                  path={nextUpcomingEvent.event.image_path}
                  alt=""
                  style={styles.pulseImage}
                />
              ))}
            <div>
              <p style={styles.pulseCopy}>
                {celebrating
                  ? (nextChallenge
                    ? `You just won the ${latestWin?.championship_name || goalBaselineQuest?.name}. Next up: ${nextChallenge.name}.`
                    : `You just won the ${latestWin?.championship_name || goalBaselineQuest?.name}. Browse the championships and pick where the story goes next.`)
                  : nextUpcomingEvent
                    ? `${nextUpcomingEvent.event.tags.split(';').map((tag) => tag.trim()).filter(Boolean).join(' · ')} · Entry ${currency}${nextUpcomingEvent.event.entry_fee.toLocaleString()}`
                    : 'Browse events, build your reputation, and decide what kind of career this becomes.'}
              </p>
              {celebrating && nextChallengeOpener ? (
                <p style={styles.pulseReward}>
                  {`Season opener: ${formatCalendarDay(nextChallengeOpener.day_of_year, gameState.days_per_year, catalog.labels.values)}`
                    + ` — ${nextChallengeOpener.venue_name?.trim() || nextChallengeOpener.name}`
                    + `${nextChallengeOpener.tags.split(';').map((tag) => tag.trim()).includes('test_day') ? ' (test day)' : ''}`}
                </p>
              ) : nextUpcomingEvent && (
                <p style={styles.pulseReward}>
                  {nextUpcomingEvent.event.reward_pool > 0
                    ? `${getLabel(catalog, 'reward_name', 'Reward')} up to ${currency}${nextUpcomingEvent.event.reward_pool.toLocaleString()}`
                    : `${getLabel(catalog, 'secondary_reward_name', 'Progress')} opportunity`}
                </p>
              )}
            </div>
          </div>
          <div style={styles.pulseStatus}>
            <span
              style={celebrating || !nextUpcomingEvent
                ? styles.focusBadge
                : (nextUpcomingEvent.ready ? styles.readyBadge : styles.pulsePreparation)}
            >
              {celebrating
                ? 'New season ahead'
                : nextUpcomingEvent ? (nextUpcomingEvent.ready ? 'Ready to go' : 'Preparation needed') : 'Open career'}
            </span>
          </div>
        </div>
      </section>
      <section className="dashboard-momentum" style={styles.momentumCard}>
        <div>
          <span style={styles.eyebrow}>Momentum</span>
          <h2 style={styles.momentumTitle}>
            {celebrating
              ? `You won the ${latestWin?.championship_name || goalBaselineQuest?.name}!`
              : latestResult
                ? latestResultSuccessful
                  ? `You just delivered at ${latestResultEvent?.name || 'your last event'}`
                  : `A setback at ${latestResultEvent?.name || 'your last event'} is part of the story`
                : 'Your career starts with the first result'}
          </h2>
          <p style={styles.pulseCopy}>
            {celebrating
              ? `That's ${winStreak} championship win${winStreak === 1 ? '' : 's'} in a row`
                + (latestResult
                  ? ` · ${latestResult.reward_awarded > 0 ? `+${currency}${latestResult.reward_awarded.toLocaleString()} earned` : 'no reward this time'}`
                  : '')
                + '.'
              : latestResult
                ? `${latestResult.reward_awarded > 0 ? `+${currency}${latestResult.reward_awarded.toLocaleString()} earned` : 'No reward this time'}${latestResult.charisma_reward_awarded > 0 ? ` · +${latestResult.charisma_reward_awarded} ${getLabel(catalog, 'secondary_reward_name', 'progress')}` : ''}.`
                : 'Pick an opportunity, take a risk, and give the season something to remember.'}
          </p>
        </div>
        <div style={styles.momentumStats}>
          <span style={styles.eyebrow}>Results</span>
          <strong>{gameState.event_history.length}</strong>
        </div>
        <ResourceForecast
          state={gameState}
          compact
          hint={managerAdvice?.show ? { title: managerAdvice.title, message: managerAdvice.message } : null}
        />
      </section>
      <section className="dashboard-career-goals" style={{ ...styles.dashboardCard, ...styles.careerGoals }}>
        <div style={styles.sectionHeader}>
          <div>
            <span style={styles.eyebrow}>Career goals</span>
            <h2 style={styles.sectionTitle}>Choose what to pursue next</h2>
            {deadEndBaseline && goalBaselineQuest && (
              <p style={styles.muted}>
                {goalBaselineQuest.name} has no next step on the progression map — move sideways to a championship that leads upward.
              </p>
            )}
          </div>
          <button type="button" onClick={() => setTab('championships')}>View all</button>
        </div>
        {careerGoals.length > 0 ? (
          <div style={styles.goalList}>
            {careerGoals.map((goal) => (
              <button
                key={goal.id}
                type="button"
                style={styles.goalItem}
                onClick={() => setTab('championships')}
              >
                <strong style={styles.goalTitle}>{goal.title}</strong>
                <span style={styles.goalDetail}>{goal.detail}</span>
              </button>
            ))}
          </div>
        ) : (
          <p style={styles.muted}>No dataset-defined goals are available yet.</p>
        )}
      </section>
      <section className="dashboard-profile" style={styles.dashboardCard}>
        <div style={styles.portraitPanel}>
          <h2>{overviewName}</h2>
          {playerImage ? (
            <img
              src={playerImage}
              alt={getLabel(catalog, 'player_image_alt', 'Player')}
              style={styles.dashboardImage}
              onError={() => setPlayerImage('/img/race_driver_grey.jpeg')}
            />
          ) : (
            <div style={styles.dashboardImage} aria-label={getLabel(catalog, 'player_image_alt', 'Player')} />
          )}
          <button
            style={styles.logButton}
            onClick={() => {
              setProfileName(gameState.player.name);
              setProfileImage(gameState.player.portrait_data_url || null);
              setProfileError('');
              setProfileOpen(true);
            }}
          >
            Edit player profile
          </button>
          <button style={styles.logButton} onClick={() => setEventLogOpen(true)}>{getLabel(catalog, 'view_event_log_label', `View ${eventLogLabel}`)}</button>
        </div>
        <div style={styles.characterSheet}>
          <h2>{characterSheetLabel}</h2>
          <table style={styles.characterTable}>
            <tbody>
              <tr><th style={styles.characterLabel}>{ageLabel}</th><td style={styles.characterValue}>{Math.floor(player.age_days / gameState.days_per_year)} years</td></tr>
              <tr><th style={styles.characterLabel}>{xpLabel}</th><td style={styles.characterValue}>{Math.floor(getCharacteristic(player, 'xp'))}</td></tr>
              <tr>
                <th style={styles.characterLabel}>Paddock Cred</th>
                <td style={styles.characterValue}>
                  {getCharacteristic(player, 'charisma')} {statBar('charisma', getCharacteristic(player, 'charisma'))}
                </td>
              </tr>
              <tr><th style={styles.characterLabel}>{highestLicenceLabel}</th><td style={styles.characterValue}>{ownedLicences[0]?.name || noneLabel}</td></tr>
              {readinessGroups.length > 0 && (
                <tr>
                  <th style={styles.characterLabel}>{equipmentReadinessLabel}</th>
                  <td style={{ ...styles.characterValue, color: equipmentReady ? 'var(--success-text)' : 'var(--error-text)' }}>
                    {equipmentReady
                      ? `${equipmentReadyMessage}${nextGearReplacement ? `. ${nextGearReplacement}` : ''}`
                      : `${equipmentNotReadyMessage}: ${missingReadinessNames.join(', ')}`}
                  </td>
                </tr>
              )}
              <tr>
                <th style={styles.characterLabel}>{incomeSourcesLabel}</th>
                <td style={styles.characterValue} title={incomeSourcesTooltip}>
                  {incomeSourcesValue}
                </td>
              </tr>
              <tr>
                <th style={styles.characterLabel}>Living costs / month</th>
                <td style={styles.characterValue}>
                  {currency}{totalMonthlyLivingCosts.toLocaleString()}
                  {monthlyLivingCostParts.length > 1 && (
                    <>
                      {' ('}
                      {monthlyLivingCostParts.map((amount, index) => (
                        <React.Fragment key={`${amount}-${index}`}>
                          {index > 0 ? ' + ' : ''}{currency}{amount.toLocaleString()}
                        </React.Fragment>
                      ))}
                      {')'}
                    </>
                  )}
                </td>
              </tr>
              <tr><th style={styles.characterLabel}>{budgetLabel}</th><td style={styles.characterValue}>{currency}{budget.toLocaleString()}</td></tr>
              {catalog.player_characteristics
                .filter((characteristic) => ![
                  currencyCharacteristicId,
                  ageCharacteristicId,
                  recoveryCharacteristicId,
                  'xp',
                  'charisma',
                  'picture_file',
                ].includes(characteristic.id))
                .map((characteristic) => (
                  <tr key={characteristic.id}>
                    <th style={styles.characterLabel}>{characteristic.name}</th>
                    <td style={styles.characterValue}>{getCharacteristic(player, characteristic.id)} {statBar(characteristic.id, getCharacteristic(player, characteristic.id))}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
    );
  };

  const renderCompanions = () => {
    const managerOfferIds = new Set(gameState.manager_sponsor_offer_ids || []);
    const managerOfferOrder = new Map(
      (gameState.manager_sponsor_offer_ids || []).map((id, index) => [id, index]),
    );
    const sponsorActions = catalog.activities
      .filter((activity) => !activity.scheduled)
      .filter((activity) => managerOfferIds.has(activity.id))
      .map((activity) => catalog.events.find((event) => event.id === activity.id))
      .filter((event): event is (typeof catalog.events)[number] => Boolean(event))
      .filter((event) => event.type.toLowerCase() === 'sponsor')
      .sort((left, right) => (managerOfferOrder.get(left.id) ?? 0) - (managerOfferOrder.get(right.id) ?? 0));
    const openCompanionHtml = (companion: (typeof companionObjects)[number]) => {
      setSelectedDetail({
        title: companion.name,
        descriptionPath: companion.description_html,
        imagePath: companion.image_path,
        footer: null,
      });
    };
    const openCompanionDetails = (companion: (typeof companionObjects)[number]) => {
      const managerPluginConfigured = objectMatchesId(companion, managerObjectId)
        && Boolean(getLabel(catalog, 'manager_view_plugin_id', '').trim());
      if (!managerPluginConfigured) {
        openCompanionHtml(companion);
        return;
      }
      void getManagerView(companion.id)
        .then((view) => {
          setSelectedDetail({
            title: companion.name,
            descriptionPath: '',
            hideDescription: true,
            footer: null,
            body: (
              <iframe
                title={`${companion.name} progression`}
                srcDoc={view.html}
                sandbox="allow-scripts"
                style={{ width: '100%', height: '100%', border: 0, background: 'var(--surface-background)' }}
              />
            ),
          });
        })
        .catch((error) => {
          showMessage(`Unable to load manager progression: ${String(error)}`);
          openCompanionHtml(companion);
        });
    };
    return (
      <div style={styles.grid}>
        <section style={{ ...styles.card, ...styles.stickyControls, gridColumn: '1 / -1' }}>
          <h2>{companionTabName}</h2>
        </section>
        {companionObjects.map((companion) => (
          <section key={companion.id} style={styles.card}>
            <DatasetImage
              path={inventoryImagePath(companion)}
              alt={companion.name}
              style={styles.companionImage}
              thumbnail={false}
            />
            <h3>{companion.name}</h3>
            <button
              style={styles.linkButton}
              onClick={() => openCompanionDetails(companion)}
            >
              {hasManager && objectMatchesId(companion, managerObjectId)
                ? 'Review career options'
                : 'View details'}
            </button>
          </section>
        ))}
        {hasManager && (
          <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
            {(gameState.manager_promises || []).length > 0 && (
              <div style={{ ...styles.card, marginBottom: '1rem' }}>
                <h2>Manager route promises</h2>
                {(gameState.manager_promises || []).map((promise) => {
                  const target = catalog.quests.find((quest) => quest.id === promise.target_id);
                  const source = catalog.quests.find((quest) => quest.id === promise.source_id);
                  return (
                    <p key={promise.id}>
                      <strong>{source?.name || promise.source_id} → {target?.name || promise.target_id}</strong>
                      {' · '}{promise.requires_win || promise.minimum_position === 1 ? 'Win required' : promise.minimum_position > 0 ? `Top ${promise.minimum_position} required` : 'Result review'}
                      {' · Expires '}{formatHeaderDay(promise.expires_day)}
                    </p>
                  );
                })}
              </div>
            )}
            <h2>{getLabel(catalog, 'manager_offers_name', 'Sponsor offers')}</h2>
            <p style={styles.muted}>
              {getLabel(catalog, 'manager_offer_message', 'Your manager has arranged these offers.')}
            </p>
            {sponsorActions.length === 0
              ? <p>{getLabel(catalog, 'no_manager_offers_message', 'No sponsor offers are currently available.')}</p>
              : sponsorActions.map((action) => {
                const offerSponsor = sponsors.find((sponsor) =>
                  Boolean(sponsor.target_championship_id)
                  && Boolean(action.sponsor_quest_id)
                  && sponsor.target_championship_id === action.sponsor_quest_id);
                return (
                  <div key={action.id} style={styles.row}>
                    <span style={styles.managerOfferIdentity}>
                      {offerSponsor?.logo_image_path ? (
                        <DatasetImage
                          path={offerSponsor.logo_image_path}
                          alt={`${offerSponsor.name} logo`}
                          style={styles.managerOfferLogo}
                          thumbnail={false}
                        />
                      ) : (
                        <span style={styles.managerOfferLogoFallback} aria-hidden="true">
                          {(offerSponsor?.name || action.name).slice(0, 2).toUpperCase()}
                        </span>
                      )}
                      <span>
                        {offerSponsor
                          ? `${action.name.replace(/\s+Sponsor$/i, '')} with ${offerSponsor.name}`
                          : action.name}
                      </span>
                      {(() => {
                        const metrics = managerOfferMetrics[action.id];
                        if (!metrics || metrics.season_cost <= 0) return null;
                        const offerValue = metrics.sponsor_budget > 0
                          ? metrics.sponsor_budget
                          : metrics.support_value;
                        const coveragePercent = Math.round((offerValue / metrics.season_cost) * 100);
                        return (
                          <span style={styles.managerOfferValue}>
                            {currency}{Math.round(offerValue).toLocaleString()}
                            {' · covers '}{coveragePercent}% of the {currency}{Math.round(metrics.season_cost).toLocaleString()} season
                          </span>
                        );
                      })()}
                    </span>
                    <button onClick={() => {
                      void startSponsorNegotiation(action, undefined, 'proposal');
                    }}>
                      Review offer
                    </button>
                  </div>
                );
              })}
          </section>
        )}
      </div>
    );
  };

  const renderInventoryObjectCard = (
    object: (typeof player.inventory)[number],
    compactTitle = false,
  ) => (
    <section
      key={object.id}
      style={{
        ...styles.card,
        opacity: object.unavailable_until_day > gameState.current_day ? 0.6 : 1,
      }}
    >
          {(() => {
            const transaction = objectEligibility[object.definition_id || object.id];
            const isChampionshipTrophy = Boolean(object.trophy_championship);
            const sellBlockedReason = transaction && !transaction.can_sell
              ? transaction.sell_reason
              : '';
            return (
              <>
          {activeInventoryTab.id === 'drivers_room'
            && (
              <DatasetImage
                path={datasetThumbnailPath(inventoryImagePath(object))}
                style={styles.inventoryObjectImage}
              />
            )}
          {activeInventoryTab.id === 'service_bay' ? (
            <button
              type="button"
              style={styles.serviceBayImageButton}
              title={object.name}
              aria-label={object.name}
              onClick={() => setSelectedDetail({
                title: object.name,
                descriptionPath: object.description_html,
                imagePath: inventoryImagePath(object),
                footer: null,
              })}
            >
              <DatasetImage
                path={datasetThumbnailPath(inventoryImagePath(object))}
                alt={object.name}
                style={styles.serviceBayImage}
              />
            </button>
          ) : isChampionshipTrophy ? (
            <span style={compactTitle ? styles.inventoryTitleCompact : styles.inventoryTitle}>{object.name}</span>
          ) : (
            <button
              style={styles.linkButton}
              onClick={() => setSelectedDetail({
                title: object.name,
                descriptionPath: object.description_html,
                imagePath: inventoryImagePath(object),
                footer: null,
              })}
            >
              <span style={compactTitle ? styles.inventoryTitleCompact : styles.inventoryTitle}>{object.name}</span>
            </button>
          )}
          {object.unavailable_until_day > gameState.current_day && (
            <p style={styles.unavailableNotice}>
              Temporarily unavailable for {object.unavailable_until_day - gameState.current_day} more day(s)
              {definedCosts(object).some(({ index }) => needsService(object, index))
                ? ' while repairs are completed.'
                : '.'}
            </p>
          )}
          {object.lifetime_days > 0 && object.expires_day > gameState.current_day && (
            <p style={styles.muted}>
              Replace in {object.expires_day - gameState.current_day} day(s)
            </p>
          )}
          {object.loaned && (
            <p style={styles.unavailableNotice}>
              {getLabel(catalog, 'loaned_object_message', `Loaned ${objectLabel.toLowerCase()}. To be returned next ${formatHeaderDay(object.expires_day)}.`)
                .replace('{object_label}', objectLabel.toLowerCase())
                .replace('{object_type}', catalogObjectType(object))
                .replace('{day}', formatHeaderDay(object.expires_day))}
            </p>
          )}
          {definedCosts(object).map(({ index, id, cost }) => {
            const required = needsService(object, index);
            const affordable = Boolean(cost) && budget >= (cost?.amount ?? 0);
            return (
              <div key={index} style={styles.row}>
                <span>
                  {cost
                    ? serviceCostLabel(object, cost.name)
                    : `${id} (missing cost definition)`}
                </span>
                <button
                  disabled={!required || !cost || !affordable}
                  title={required
                    ? (cost
                      ? (affordable
                        ? `Service now for ${currency}${cost.amount.toLocaleString()}`
                        : `Service costs ${currency}${cost.amount.toLocaleString()} — not enough budget`)
                      : 'Missing cost definition')
                    : getLabel(catalog, 'ready_status_name', 'Ready')}
                  style={required
                    ? styles.serviceRequiredButton
                    : styles.serviceReadyButton}
                  onClick={() => run(
                    () => serviceObject(object.id, `Service${index}` as ServiceType),
                    `${cost?.name || `Cost ${index}`} completed.`,
                  )}
                >
                  {required
                    ? (cost ? `${currency}${cost.amount.toLocaleString()}` : getLabel(catalog, 'service_action_name', 'Service'))
                    : getLabel(catalog, 'ready_status_name', 'Ready')}
                </button>
              </div>
            );
          })}
          {isChampionshipTrophy ? null : sellBlockedReason ? (
            <p style={styles.muted}>{sellBlockedReason}</p>
          ) : (
            <button onClick={() => setConfirmation({
              title: getLabel(catalog, 'sell_object_title', `Sell ${objectLabel.toLowerCase()}?`),
              message: (() => {
                const definitionId = object.definition_id || object.id;
                const dependents = object.object_type === 'trailer'
                  ? gameState.player.inventory
                    .filter((owned) => {
                      if (owned.id === object.id) return false;
                      const definition = catalog.objects.find((candidate) =>
                        candidate.id === (owned.definition_id || owned.id));
                      return definition?.requires_object_ids
                        ?.split(';')
                        .map((id) => id.trim())
                        .includes(definitionId);
                    })
                    .map((owned) => owned.name)
                  : [];
                const warning = dependents.length > 0
                  ? `\n\nWarning: ${dependents.join(', ')} still requires this trailer. Selling it will make events requiring that vehicle unavailable until you buy a replacement trailer.`
                  : '';
                return `Sell ${object.name}? This action cannot be undone.${warning}`;
              })(),
              confirmLabel: getLabel(catalog, 'sell_action_name', 'Sell'),
              onConfirm: () => {
                setConfirmation(null);
                void run(() => sellObject(object.id), 'Object sold.');
              },
            })}>{getLabel(catalog, 'sell_action_name', 'Sell')} ({currency}{(
              Math.ceil(object.price
              * Math.max(
                object.resale_min_percent,
                object.resale_initial_percent
                  * Math.pow(object.resale_annual_percent, Math.floor((gameState.current_day - object.purchase_day) / gameState.days_per_year)),
              ))
            ).toLocaleString()})</button>
          )}
          {catalogObjectType(object).toLowerCase() === 'insurance' && (
            <button
              onClick={() => setConfirmation({
                title: 'Terminate insurance policy?',
                message: `Terminate ${object.name}? You will no longer have this insurance coverage.`,
                confirmLabel: 'Terminate',
                onConfirm: () => {
                  setConfirmation(null);
                  void run(() => terminateInsurance(object.id), 'Insurance policy terminated.');
                },
              })}
            >
              Terminate policy
            </button>
          )}
              </>
            );
          })()}
    </section>
  );

  const renderInventory = () => (
    <div style={styles.grid}>
      <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
        <div style={styles.subnav}>
          {inventoryTabs.map((entry) => (
            <button
              key={entry.id}
              onClick={() => setInventoryTab(entry.id)}
              style={entry.id === activeInventoryTab.id ? styles.selectedPill : styles.pillButton}
            >
              {tabIcon(`inventory_${entry.id}`) ? (
                <img src={tabIcon(`inventory_${entry.id}`)} alt="" style={styles.tabIcon} />
              ) : entry.name}
            </button>
          ))}
        </div>
      </section>
      {activeInventoryTab.id === 'drivers_room' && (() => {
        const activeInsurance = player.inventory.find((object) => catalogObjectType(object).toLowerCase() === 'insurance');
        const details = activeInsurance ? insurancePolicyDetails(activeInsurance.definition_id) : null;
        const licences = player.inventory.filter((object) => catalogObjectType(object).toLowerCase() === 'license');
        const trailers = player.inventory.filter((object) => catalogObjectType(object).toLowerCase() === 'trailer');
        const equipmentGroups = [
          { id: 'helmet', labelKey: 'driver_room_helmets_name', fallback: 'Helmets' },
          { id: 'gloves', labelKey: 'driver_room_gloves_name', fallback: 'Gloves' },
          { id: 'tracksuit', labelKey: 'driver_room_suits_name', fallback: 'Suits' },
          { id: 'race_boots', labelKey: 'driver_room_boots_name', fallback: 'Boots' },
        ];
        const equipmentFor = (group: string) => player.inventory.filter((object) => {
          if (catalogObjectType(object).toLowerCase() !== 'equipment') return false;
          const definition = catalog.objects.find(
            (candidate) => candidate.id === (object.definition_id || object.id),
          );
          return (definition?.requirement_group || '').trim().toLowerCase() === group;
        });
        return (
          <>
            <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
              <h2>{getLabel(catalog, 'driver_room_sponsors_name', 'Sponsors')}</h2>
              {(gameState.sponsor_contracts || []).length === 0 ? (
                <p style={styles.muted}>No active sponsor agreements.</p>
              ) : (
                <div style={styles.grid}>
                    {(gameState.sponsor_contracts || []).map((contract) => (
                      <div key={contract.id} style={styles.card}>
                        <h3>{contract.sponsor_name}</h3>
                        {sponsors.find((sponsor) => sponsor.id === contract.sponsor_id)?.logo_image_path && (
                          <DatasetImage
                            path={sponsors.find((sponsor) => sponsor.id === contract.sponsor_id)?.logo_image_path || ''}
                            alt={`${contract.sponsor_name} logo`}
                            style={styles.sponsorLogo}
                            thumbnail={false}
                          />
                        )}
                        <p style={styles.muted}>
                        {contract.sponsor_tier} · {contract.scope.toLowerCase() === 'season'
                          ? 'season programme'
                          : contract.scope.toLowerCase() === 'year'
                            ? 'season (legacy)'
                            : contract.scope}
                        {contract.target_name ? ` · ${contract.target_name}` : ''}
                      </p>
                      <p>
                        Active through {formatHeaderDay(contract.expires_day)}
                      </p>
                      <p>
                        Initial: {currency}{contract.initial_money.toLocaleString()} ·
                        Monthly: {currency}{contract.monthly_payment.toLocaleString()}
                      </p>
                      <p>
                        {contract.entry_fees ? 'Entry fees covered' : 'Entry fees not covered'} ·
                        {' '}{contract.maintenance
                          ? `Repairs covered up to ${currency}${contract.repair_coverage.toLocaleString()}`
                          : 'Repairs not covered'}
                      </p>
                      <p>
                        {contract.car ? 'Car included' : 'No car'} ·
                        {' '}{contract.gear ? 'Gear included' : 'No gear'} ·
                        {' '}Bonus: {currency}{contract.result_bonus.toLocaleString()} ·
                        {' '}DNF penalty: {currency}{contract.dnf_penalty.toLocaleString()}
                      </p>
                    </div>
                  ))}
                </div>
              )}
            </section>
            <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
              <h2>{getLabel(catalog, 'driver_room_insurance_name', 'Insurance')}</h2>
              {!activeInsurance || !details ? (
                <p style={styles.muted}>No active insurance policy.</p>
              ) : (
                <div style={styles.card}>
                  <DatasetImage
                    path={datasetThumbnailPath(inventoryImagePath(activeInsurance))}
                    style={styles.inventoryObjectImage}
                  />
                  <button
                    style={styles.linkButton}
                    onClick={() => setSelectedDetail({
                      title: activeInsurance.name,
                      descriptionPath: activeInsurance.description_html,
                      imagePath: inventoryImagePath(activeInsurance),
                      footer: null,
                    })}
                  >
                    <span style={styles.inventoryTitle}>{activeInsurance.name}</span>
                  </button>
                  <div style={styles.grid}>
                    <p>Base premium: {currency}{details.base.toLocaleString()}/year</p>
                    <p>Owned cars: {currency}{ownedCarValue.toLocaleString()} × {(details.rate * 100).toLocaleString()}% = {currency}{(ownedCarValue * details.rate).toLocaleString()}</p>
                    <p>Annual premium: {currency}{details.annual.toLocaleString()} (cap {currency}{details.cap.toLocaleString()})</p>
                    <p>Monthly premium: {currency}{details.monthly.toLocaleString(undefined, { maximumFractionDigits: 2 })}</p>
                  </div>
                  <button
                    onClick={() => setConfirmation({
                      title: 'Terminate insurance policy?',
                      message: `Terminate ${activeInsurance.name}? You will no longer have this insurance coverage.`,
                      confirmLabel: 'Terminate',
                      onConfirm: () => {
                        setConfirmation(null);
                        void run(() => terminateInsurance(activeInsurance.id), 'Insurance policy terminated.');
                      },
                    })}
                  >
                    Terminate policy
                  </button>
                </div>
              )}
            </section>
            {licences.length > 0 && (
              <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
                <h2>{getLabel(catalog, 'driver_room_licences_name', 'Licences')}</h2>
                <div style={styles.grid}>
                  {licences.map((object) => renderInventoryObjectCard(object, true))}
                </div>
              </section>
            )}
            {trailers.length > 0 && (
              <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
                <h2>{getLabel(catalog, 'driver_room_trailers_name', 'Trailers')}</h2>
                <div style={styles.grid}>
                  {trailers.map((object) => renderInventoryObjectCard(object, true))}
                </div>
              </section>
            )}
            {equipmentGroups.map((group) => {
              const objects = equipmentFor(group.id);
              if (objects.length === 0) return null;
              return (
                <section key={group.id} style={{ ...styles.card, gridColumn: '1 / -1' }}>
                  <h2>{getLabel(catalog, group.labelKey, group.fallback)}</h2>
                  <div style={styles.grid}>
                    {objects.map((object) => renderInventoryObjectCard(object, true))}
                  </div>
                </section>
              );
            })}
          </>
        );
      })()}
      {activeInventoryTab.types.some((type) => type.toLowerCase() === 'achievements') && (() => {
        const levels = new Set<number>([0]);
        player.inventory
          .filter((object) => catalogObjectType(object).toLowerCase() === 'achievements')
          .forEach((object) => levels.add(object.trophy_level || 0));
        const stats = new Map<number, { races: number; wins: number; podiums: number; poles: number }>();
        gameState.event_history.forEach((history) => {
          const event = catalog.events.find((entry) => entry.id === history.event_id);
          if (!event || !event.tags.split(';').some((tag) => ['race', 'track_day', 'trackday'].includes(tag.trim().toLowerCase()))) return;
          const level = event.quest_id
            ? catalog.quests.find((quest) => quest.id === event.quest_id)?.level || 0
            : 0;
          levels.add(level);
          const current = stats.get(level) || { races: 0, wins: 0, podiums: 0, poles: 0 };
          current.races += 1;
          const position = history.player_position || 0;
          const successful = history.outcome.toLowerCase() === 'success'
            || history.outcome.toLowerCase() === 'successful';
          if (position === 1 || (position === 0 && successful)) current.wins += 1;
          if ((position >= 1 && position <= 3) || (position === 0 && successful)) current.podiums += 1;
          if (history.pole_position) current.poles += 1;
          stats.set(level, current);
        });
        return (
          <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
            <h2>Trophy results by level</h2>
            <table style={styles.dataTable}>
              <thead>
                <tr>
                  <th style={styles.dataTableHeader}>Level</th>
                  <th style={{ ...styles.dataTableHeader, ...styles.numericHeader }}>Races</th>
                  <th style={{ ...styles.dataTableHeader, ...styles.numericHeader }}>Wins</th>
                  <th style={{ ...styles.dataTableHeader, ...styles.numericHeader }}>Podiums</th>
                  <th style={{ ...styles.dataTableHeader, ...styles.numericHeader }}>Poles</th>
                </tr>
              </thead>
              <tbody>
                {Array.from(levels).sort((left, right) => left - right).map((level) => {
                  const row = stats.get(level) || { races: 0, wins: 0, podiums: 0, poles: 0 };
                  return (
                    <tr key={level}>
                      <td style={styles.dataTableCell}>{level === 0 ? '0 (track days)' : level}</td>
                      <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{row.races}</td>
                      <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{row.wins}</td>
                      <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{row.podiums}</td>
                      <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{row.poles}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            {(gameState.achievement_history || []).length > 0 && (
              <>
                <h2>Championship achievements</h2>
                <table style={styles.dataTable}>
                  <thead>
                    <tr>
                      <th style={styles.dataTableHeader}>Championship</th>
                      <th style={styles.dataTableHeader}>Level</th>
                      <th style={styles.dataTableHeader}>Position</th>
                      <th style={styles.dataTableHeader}>Achieved at age</th>
                    </tr>
                  </thead>
                  <tbody>
                    {[...(gameState.achievement_history || [])]
                      .sort((left, right) => right.achieved_day - left.achieved_day)
                      .map((record) => (
                        <tr key={record.id}>
                          <td style={styles.dataTableCell}>{record.championship_name}</td>
                          <td style={styles.dataTableCell}>{record.level}</td>
                          <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>
                            {record.position === 1 ? 'Champion' : `${record.position} place`}
                          </td>
                          <td style={styles.dataTableCell}>
                            {playerAgeAt(record.achieved_day)} {playerAgeAt(record.achieved_day) === 1 ? 'year' : 'years'} old
                          </td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </>
            )}
          </section>
        );
      })()}
      {inventoryObjects.length === 0
        && activeInventoryTab.id !== 'drivers_room'
        && !activeInventoryTab.types.some((type) => type.toLowerCase() === 'achievements') && (
        <p>{getLabel(catalog, 'empty_inventory_message', `No ${objectsLabel.toLowerCase()} in ${activeInventoryTab.name.toLowerCase()}.`)}</p>
      )}
      {activeInventoryTab.id !== 'drivers_room' && inventoryObjects.map((object) => renderInventoryObjectCard(object))}
    </div>
  );

  const renderDealer = () => {
    const availableMarketTypes = Array.from(new Set(
      catalog.objects
        .filter((object) => !marketHiddenObjectIds.has(object.id))
        .map(catalogObjectType)
        .filter((type) => type && type.toLowerCase() !== 'achievements'),
    ));
    const configuredMarketOrder = getLabel(catalog, 'market_category_order', '')
      .split(';')
      .map((type) => type.trim())
      .filter(Boolean);
    const marketTypes = [
      ...configuredMarketOrder.filter((type) => availableMarketTypes.includes(type)),
      ...availableMarketTypes.filter((type) => !configuredMarketOrder.includes(type)),
    ];
    const selectedType = marketTypes.includes(marketCategory || '') ? marketCategory || '' : marketTypes[0] || '';
    const formatCarAcquisitionMessage = (message: string) => {
      if (selectedType.toLowerCase() !== 'vehicle') return message;
      if (/you don't have enough money/i.test(message)) return 'Not enough Money';
      const prerequisite = message.match(/^Cannot acquire '[^']+'! You need:\s*(.+)$/);
      return prerequisite ? `Please get first: ${prerequisite[1]}` : message;
    };
    const marketObjects = catalog.objects
      .filter((object) => !marketHiddenObjectIds.has(object.id))
      .filter((object) => catalogObjectType(object).toLowerCase() !== 'achievements')
      .filter((object) => catalogObjectType(object) === selectedType)
      .filter((object) => selectedType.toLowerCase() === 'license'
        || object.license_level <= highestOwnedLicenseLevel + 1)
      .filter((object) => object.name.toLowerCase().includes(marketFilter.toLowerCase()))
      .sort((left, right) => {
        const companionMarket = selectedType.toLowerCase() === 'companion';
        const sponsorTierForManager = (object: typeof left) =>
          (object.level || 1) <= 1 ? 'regional' : (object.level || 1) === 2 ? 'national' : 'world';
        const leftPrice = left.license_fee > 0 ? left.license_fee : left.price;
        const rightPrice = right.license_fee > 0 ? right.license_fee : right.price;
        const leftOwned = player.inventory.filter((owned) => objectMatchesId(owned, left.id)).length;
        const rightOwned = player.inventory.filter((owned) => objectMatchesId(owned, right.id)).length;
        const leftAvailability = companionMarket
          ? sponsorTierForManager(left)
          : left.requires_object_ids || left.license_previous_id ? 'Requires' : budget < leftPrice ? 'Insufficient funds' : 'Available';
        const rightAvailability = companionMarket
          ? sponsorTierForManager(right)
          : right.requires_object_ids || right.license_previous_id ? 'Requires' : budget < rightPrice ? 'Insufficient funds' : 'Available';
        const comparison = marketSort === 'name'
          ? left.name.localeCompare(right.name)
          : marketSort === 'price'
            ? leftPrice - rightPrice
            : marketSort === 'owned'
              ? leftOwned - rightOwned
              : leftAvailability.localeCompare(rightAvailability);
        return marketSortDirection === 'asc' ? comparison : -comparison;
      });
    const managerMarketMonthlyFee = (object: (typeof catalog.objects)[number]) => {
      const base = catalog.costs.find((cost) => cost.id === 'manager_monthly_fee')?.amount || 0;
      return base * Math.max(1, managerRankOf(object));
    };
    const managerMarketAnnualFee = (object: (typeof catalog.objects)[number]) =>
      managerMarketMonthlyFee(object) * 12;
    const isManagerMarketObject = (object: (typeof catalog.objects)[number]) =>
      catalogObjectType(object).toLowerCase() === 'companion' && managerRankOf(object) > 0;
    const managerHireConfirmation = (
      object: (typeof catalog.objects)[number],
      onConfirm: () => void,
    ) => {
      const price = object.license_fee > 0 ? object.license_fee : object.price;
      const annual = managerMarketAnnualFee(object);
      const monthly = managerMarketMonthlyFee(object);
      const retainer = getLabel(catalog, 'manager_annual_retainer_name', 'Annual retainer').toLowerCase();
      setConfirmation({
        title: getLabel(catalog, 'manager_hire_confirm_title', 'Hire this manager?'),
        message: `Hire ${object.name} for a ${currency}${price.toLocaleString()} signing fee? The ${retainer} is ${currency}${annual.toLocaleString()} per year, charged monthly at ${currency}${monthly.toLocaleString()}.`,
        confirmLabel: getLabel(catalog, 'manager_hire_action_name', 'Hire'),
        onConfirm: () => {
          setConfirmation(null);
          onConfirm();
        },
      });
    };
    const marketAcquisitionConfirmation = (
      object: (typeof catalog.objects)[number],
      price: number,
      switching: boolean,
      onConfirm: () => void,
    ) => {
      const type = catalogObjectType(object).toLowerCase();
      const policy = type === 'insurance' ? insurancePolicyDetails(object.id) : null;
      const verb = switching
        ? 'Switch to'
        : type === 'companion' ? 'Sign'
        : type === 'insurance' ? 'Acquire'
        : type === 'license' ? 'Try'
        : 'Buy';
      const lines: string[] = [];
      if (policy) {
        // Insurances are quoted by their real yearly cost, which depends on
        // the cars the policy will have to cover; the base price is not the
        // headline number.
        lines.push(`${verb} ${object.name}?`);
        lines.push(
          `Estimated cost: ${currency}${policy.annual.toLocaleString()} per year `
          + `(${currency}${policy.monthly.toLocaleString()} per month), going up to `
          + `${currency}${policy.cap.toLocaleString()} depending on your cars.`,
        );
        lines.push('');
      } else {
        lines.push(`${verb} ${object.name} for ${currency}${price.toLocaleString()}?`);
      }
      lines.push(`Budget after purchase: ${currency}${Math.max(0, budget - price).toLocaleString()}.`);
      setConfirmation({
        title: `${verb} ${object.name}?`,
        message: lines.join('\n'),
        confirmLabel: switching ? 'Switch' : verb,
        onConfirm: () => {
          setConfirmation(null);
          onConfirm();
        },
      });
    };
    const openMarketObjectDetails = (
      object: (typeof catalog.objects)[number],
      footer: React.ReactNode,
    ) => {
      const fallback = () => setSelectedDetail({
        title: object.name,
        descriptionPath: object.description_html,
        imagePath: datasetImagePath(object.id, object.image_path),
        footer,
      });
      const managerPluginConfigured = catalogObjectType(object).toLowerCase() === 'companion'
        && objectMatchesId(object, managerObjectId)
        && Boolean(getLabel(catalog, 'manager_view_plugin_id', '').trim());
      if (!managerPluginConfigured) {
        fallback();
        return;
      }
      void getManagerView(object.id)
        .then((view) => {
          setSelectedDetail({
            title: object.name,
            descriptionPath: '',
            hideDescription: true,
            footer,
            body: (
              <iframe
                title={`${object.name} progression`}
                srcDoc={view.html}
                sandbox="allow-scripts"
                style={{ width: '100%', height: '100%', border: 0, background: 'var(--surface-background)' }}
              />
            ),
          });
        })
        .catch((error) => {
          showMessage(`Unable to load manager progression: ${String(error)}`);
          fallback();
        });
    };
    return (
    <div style={styles.market}>
      <div style={styles.stickyControls}>
        <div style={styles.marketToolbar}>
          <div style={styles.marketSubnav}>
          {marketTypes.map((type) => (
            <button
              key={type}
              style={{
                ...(type === selectedType ? styles.selectedPill : styles.pillButton),
                ...styles.marketPill,
              }}
              onClick={() => {
                setMarketCategory(type);
                setMarketError('');
              }}
            >
              {getLabel(catalog, `market_category_${type}`, `${type.charAt(0).toUpperCase()}${type.slice(1)}`)}
            </button>
          ))}
          </div>
          <div style={styles.marketControls}>
            <input
              value={marketFilter}
              onChange={(event) => setMarketFilter(event.target.value)}
              placeholder={`Filter ${getLabel(catalog, `market_category_${selectedType}`, selectedType)}`}
              aria-label="Filter market items"
              style={styles.marketFilterInput}
            />
          </div>
        </div>
      </div>
      {marketError && <div style={styles.errorBanner}>{marketError}</div>}
      <table className="market-table" style={{ ...styles.dataTable, gridColumn: '1 / -1' }}>
        <thead>
          <tr>
            <th style={styles.dataTableHeader}>{sortHeader('Item', 'name', marketSort, marketSortDirection, (column) => {
              const next = column as 'name' | 'price' | 'owned' | 'availability';
              setMarketSortDirection(marketSort === next ? marketSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setMarketSort(next);
            })}</th>
            <th style={styles.dataTableHeader}>{sortHeader('Price', 'price', marketSort, marketSortDirection, (column) => {
              const next = column as 'name' | 'price' | 'owned' | 'availability';
              setMarketSortDirection(marketSort === next ? marketSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setMarketSort(next);
            })}</th>
            <th style={styles.dataTableHeader}>{sortHeader(selectedType.toLowerCase() === 'companion' ? 'Signed' : 'Owned', 'owned', marketSort, marketSortDirection, (column) => {
              const next = column as 'name' | 'price' | 'owned' | 'availability';
              setMarketSortDirection(marketSort === next ? marketSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setMarketSort(next);
            })}</th>
            <th style={styles.dataTableHeader}>{sortHeader(selectedType.toLowerCase() === 'companion' ? 'Highest sponsor tier' : 'Availability', 'availability', marketSort, marketSortDirection, (column) => {
              const next = column as 'name' | 'price' | 'owned' | 'availability';
              setMarketSortDirection(marketSort === next ? marketSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setMarketSort(next);
            })}</th>
            <th style={styles.dataTableHeader}>Action</th>
          </tr>
        </thead>
        <tbody>
        {marketObjects.length === 0 && <tr><td colSpan={5} style={{ ...styles.dataTableCell, ...styles.muted }}>No matching items in this category.</td></tr>}
        {marketObjects.map((object) => (
          <tr key={object.id} className="data-table-row">
            {(() => {
              const price = catalogObjectType(object) === 'license' && object.license_fee > 0 ? object.license_fee : object.price;
              const backendEligibility = objectEligibility[object.id];
              const missing = [
                object.license_previous_id && !player.inventory.some((owned) => objectMatchesId(owned, object.license_previous_id))
                  ? object.license_previous_id : '',
                ...object.requires_object_ids
                  .split(';')
                  .filter((id) => id && !ownedSatisfiesRequirementId(id)),
              ].filter(Boolean);
              const unavailable = backendEligibility
                ? !backendEligibility.can_acquire
                : missing.length > 0 || budget < price || (object.lifetime_days === 0 && player.inventory.some((owned) => objectMatchesId(owned, object.id)));
              const alreadyOwned = player.inventory.some((owned) => objectMatchesId(owned, object.id));
              const examGate = !alreadyOwned ? LICENCE_EXAM_REQUIREMENTS[object.id] : undefined;
              const availabilityReason = backendEligibility
                ? (backendEligibility.can_acquire
                  ? 'Available'
                  : formatCarAcquisitionMessage(backendEligibility.acquire_reason || 'Unavailable'))
                : formatCarAcquisitionMessage(
                  missing.length > 0
                    ? `Requires: ${missing.join(', ')}`
                    : budget < price ? 'Insufficient funds' : 'Available',
                );
              const displayAvailability = examGate
                ? `${availabilityReason} · theory exam before issuing`
                : availabilityReason;
               const isInsurance = catalogObjectType(object).toLowerCase() === 'insurance';
               const isCompanion = catalogObjectType(object).toLowerCase() === 'companion';
               const isLicense = catalogObjectType(object).toLowerCase() === 'license';
               const isManager = isManagerMarketObject(object);
              const activeInsurance = player.inventory.find((owned) => catalogObjectType(owned).toLowerCase() === 'insurance');
              const activeInsuranceDefinition = activeInsurance
                ? catalog.objects.find((entry) => entry.id === activeInsurance.definition_id)
                : undefined;
              const canSwitchInsurance = isInsurance
                && Boolean(activeInsurance)
                && activeInsurance?.definition_id !== object.id;
              const buyButton = (
                <button
                  type="button"
                  disabled={unavailable && !canSwitchInsurance}
                  onClick={(clickEvent) => {
                    clickEvent.stopPropagation();
                    setDetailMessage('');
                    const purchase = async () => {
                      try {
                        if (canSwitchInsurance) {
                          setGameState(await switchInsurance(object.id));
                          setFeedback({ title: 'Insurance changed', message: `You are now covered by ${object.name}.` });
                        } else {
                          setGameState(await buyObject(object.id));
                          if (!isManager) {
                            setFeedback({ title: 'Purchase complete', message: `You have purchased ${object.name}.` });
                          }
                        }
                        setSelectedDetail(null);
                      } catch (error) {
                        setDetailMessage(formatCarAcquisitionMessage(String(error)));
                      }
                    };
                    if (examGate) {
                      setSelectedDetail(null);
                      launchLicenceExam(object, examGate);
                    } else if (isManager) {
                      managerHireConfirmation(object, () => { void purchase(); });
                    } else {
                      marketAcquisitionConfirmation(object, price, canSwitchInsurance, () => { void purchase(); });
                    }
                  }}
                >
                   {isManager ? getLabel(catalog, 'manager_hire_action_name', 'Hire') : isLicense ? 'Try' : isCompanion ? 'Sign' : 'Buy'}
                </button>
              );
              const detailFooter = (
                <>
                  <span>{displayAvailability}</span>
                  {buyButton}
                </>
              );
              return (
                <>
                  <ClickableTableCell
                    style={styles.dataTableCell}
                    onClick={() => openMarketObjectDetails(object, detailFooter)}
                  >
                    <button
                      style={styles.marketItemButton}
                      onClick={(clickEvent) => {
                        clickEvent.stopPropagation();
                        openMarketObjectDetails(object, detailFooter);
                      }}
                    >
                      <DatasetImage
                        path={datasetThumbnailPath(datasetImagePath(object.id, object.image_path))}
                        style={styles.marketThumbnail}
                      />
                      <span className={unavailable ? 'market-item-name market-unavailable-name' : 'market-item-name'} style={unavailable ? styles.marketUnavailableName : styles.linkButton}>{object.name}</span>
                    </button>
                  </ClickableTableCell>
                  <td style={{ ...styles.dataTableCell, ...styles.numericCell, ...(unavailable && budget < price ? styles.marketUnavailablePrice : {}) }}>
                    {isInsurance
                      ? `up to ${currency}${insurancePolicyDetails(object.id)?.cap.toLocaleString() || price.toLocaleString()}/year`
                      : isManager
                        ? `${currency}${price.toLocaleString()} + ${currency}${managerMarketAnnualFee(object).toLocaleString()}/year`
                        : `${currency}${price.toLocaleString()}`}
                  </td>
                  <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>
                    {player.inventory.filter((owned) => objectMatchesId(owned, object.id)).length}
                  </td>
                   <td style={styles.dataTableCell}>
                     {catalogObjectType(object).toLowerCase() === 'companion'
                       ? (object.level || 1) <= 1 ? 'regional' : (object.level || 1) === 2 ? 'national' : 'world'
                       : displayAvailability}
                   </td>
                  <td style={styles.dataTableCell}>
                    <button
                      type="button"
                      disabled={unavailable && !canSwitchInsurance}
                      onClick={() => {
                        setMarketError('');
                        const purchase = async () => {
                          try {
                            if (canSwitchInsurance) {
                              setGameState(await switchInsurance(object.id));
                              setFeedback({ title: 'Insurance changed', message: `You are now covered by ${object.name}.` });
                            } else {
                              setGameState(await buyObject(object.id));
                              if (!isManager) {
                                setFeedback({ title: 'Purchase complete', message: `You have purchased ${object.name}.` });
                              }
                            }
                          } catch (error) {
                            setMarketError(String(error));
                          }
                        };
                        if (examGate) {
                          setSelectedDetail(null);
                          launchLicenceExam(object, examGate);
                        } else if (isManager) {
                          managerHireConfirmation(object, () => { void purchase(); });
                        } else {
                          marketAcquisitionConfirmation(object, price, canSwitchInsurance, () => { void purchase(); });
                        }
                      }}
                    >
                       {isManager ? getLabel(catalog, 'manager_hire_action_name', 'Hire') : isLicense ? 'Try' : isCompanion ? 'Sign' : 'Buy'}
                    </button>
                    {canSwitchInsurance && activeInsuranceDefinition && price < activeInsuranceDefinition.price
                      && gameState.current_day % gameState.days_per_year !== 0 && (
                        <span style={styles.muted}>Downgrade available at year end</span>
                      )}
                  </td>
                </>
              );
            })()}
          </tr>
        ))}
        </tbody>
      </table>
      </div>
    );
  };

  const renderEvents = () => {
    const currentDay = ((gameState.current_day - 1) % gameState.days_per_year) + 1;
    const currentCalendarMode = calendarMode(catalog.labels.values);
    const eligibleObjectsFor = (event: (typeof catalog.events)[number]) => player.inventory.filter((object) => {
      const backendOption = eventEligibility[event.id]?.find((option) => (
        !option.rented
        && (option.selection_id === object.id
          || objectMatchesId(object, option.selection_id)
          || objectMatchesId(object, option.definition_id))
      ));
      if (backendOption) return backendOption.available;
      if (eventEligibility[event.id]) return false;
      const eventAllowsAnyVehicle = event.tags.split(';').some((tag) => {
        const normalizedTag = tag.trim().toLowerCase();
        return normalizedTag === 'track_day' || normalizedTag === 'trackday';
      }) || event.name.toLowerCase().includes('open race');
      const motorsportEvent = event.tags.split(';').some((tag) => {
        const normalizedTag = tag.trim().toLowerCase();
        return normalizedTag === 'race' || normalizedTag === 'track_day' || normalizedTag === 'trackday';
      });
      if (motorsportEvent && catalogObjectType(object) !== 'vehicle') return false;
      if (object.unavailable_until_day > gameState.current_day) return false;
      const hasBlockingService = Array.from({ length: 15 }, (_, index) => index + 1).some((index) => {
        const needed = object[`service_${index}_needed` as keyof typeof object] as boolean;
        const costId = (object[`cost_${index}` as keyof typeof object] as string || '').toLowerCase();
        const cost = catalog.costs.find((candidate) => candidate.id.toLowerCase() === costId);
        return needed && !cost?.cosmetic;
      });
      if (hasBlockingService) return false;
      if (event.required_license_id && !player.inventory.some((owned) => objectMatchesId(owned, event.required_license_id))) return false;
      const requiredObjects = event.required_object_ids.split(';').map((id) => id.trim()).filter(Boolean);
      return eventAllowsAnyVehicle || requiredObjects.length === 0 || requiredObjects.some((id) => objectMatchesId(object, id));
    });
    const eventKind = (event: (typeof catalog.events)[number]) => {
      if (event.type.trim()) {
        return event.type.replaceAll('_', ' ').replace(/\b\w/g, (letter) => letter.toUpperCase());
      }
      const tags = event.tags.split(';').map((tag) => tag.trim().toLowerCase());
      if (tags.includes('social')) return getLabel(catalog, 'social_event_type_name', 'Social event');
      if (tags.includes('track_day')) return getLabel(catalog, 'track_event_type_name', 'Track day');
      if (tags.includes('race')) return eventName;
      return eventName;
    };
    const eventTableCategory = (event: (typeof catalog.events)[number]) => {
      const tags = new Set(event.tags.split(';').map((tag) => tag.trim().toLowerCase()).filter(Boolean));
      if (event.quest_id.trim()) {
        return {
          label: getLabel(catalog, 'championship_race_label', 'Champ. Race'),
          color: 'var(--championship-race-text)',
        };
      }
      if (tags.has('test_day') || tags.has('testday')) {
        return {
          label: getLabel(catalog, 'test_event_label', 'Tests'),
          color: 'var(--test-event-text)',
        };
      }
      if (tags.has('track_day') || tags.has('trackday')) {
        return {
          label: getLabel(catalog, 'trackday_event_label', 'Trackday'),
          color: 'var(--trackday-event-text)',
        };
      }
      if (tags.has('social') || tags.has('car_meet') || tags.has('carmeet')) {
        return {
          label: getLabel(catalog, 'meet_event_label', 'Meet'),
          color: 'var(--meet-event-text)',
        };
      }
      return {
        label: getLabel(catalog, 'race_event_label', 'Race'),
        color: 'var(--race-event-text)',
      };
    };
    const isMember = (questId: string) => (gameState.quest_memberships || [])
      .some((membership) => membership.quest_id === questId);
    const visibleEvents = catalog.events
      .map((event) => ({
        event,
        daysLeft: (event.day_of_year - currentDay + gameState.days_per_year) % gameState.days_per_year,
      }))
      .filter(({ event }) => event.day_of_year > 0 && event.type.toLowerCase() !== 'work')
      .filter(({ event }) => licenseVisible(event.required_license_id))
      .filter(({ event }) => !event.quest_id || isMember(event.quest_id))
      .filter(({ event }) => event.name.toLowerCase().includes(eventFilter.toLowerCase()))
      .filter(({ event }) => selectedVehicleMatches(event, eventVehicleFilter))
      .filter(({ event }) => eventVisibility === 'all' || gameState.alarm_event_ids.includes(event.id))
      .sort((left, right) => {
        const comparison = eventSort === 'name'
          ? left.event.name.localeCompare(right.event.name)
          : eventSort === 'days'
            ? left.daysLeft - right.daysLeft
            : eventSort === 'type'
              ? eventKind(left.event).localeCompare(eventKind(right.event))
              : eventSort === 'entry'
                ? left.event.entry_fee - right.event.entry_fee
                : left.event.reward_pool - right.event.reward_pool;
        return eventSortDirection === 'asc' ? comparison : -comparison;
      });
    const questForEvent = (event: (typeof catalog.events)[number]) =>
      event.quest_id ? catalog.quests.find((quest) => quest.id === event.quest_id) : undefined;
    const eventRequirementMessages = (event: (typeof catalog.events)[number]) => {
      const options = eventEligibility[event.id] || [];
      const unavailable = options.filter((option) => !option.available && option.reason && !option.rented);
      const hasRentalOption = options.some((option) => option.rented);
      const hasAvailableRental = options.some((option) => option.rented && option.available);
      const hasAvailableEntry = options.some((option) => option.available);
      const eventWideReasons = new Set(
        unavailable
          .filter((option) => !option.selection_id)
          .map((option) => option.reason),
      );
      const cleanReason = (reason: string) => reason
        .replace(/^Cannot enter '[^']*':\s*/, '')
        .replace(/^Event:\s*/, '')
        .trim();
      const vehicleRequirement = (reason: string) =>
        /an eligible (?:object|vehicle|car) is required/i.test(reason)
        || /a (?:vehicle|car) owned by the player is required/i.test(reason);
      const messages = options
        .filter((option) => !option.available && option.reason && !option.rented)
        .map((option) => {
          if (option.reason.includes('Only open races and track days offer car rental')) return '';
          if (
            !option.selection_id
            && hasAvailableEntry
            && vehicleRequirement(option.reason)
          ) return '';
          if (
            !option.selection_id
            && hasRentalOption
            && /a (?:vehicle|car) owned by the player is required/i.test(option.reason)
          ) return '';
          if (option.selection_id && eventWideReasons.has(option.reason)) return '';
          const selected = option.selection_id
            ? player.inventory.find((object) => object.id === option.selection_id)
              || catalog.objects.find((object) => object.id === option.definition_id)
            : undefined;
          if (vehicleRequirement(option.reason)) {
            if (selected && selected.object_type.toLowerCase() !== 'vehicle') return '';
            return cleanReason(option.reason);
          }
          return `${selected?.name || 'Event'}: ${cleanReason(option.reason)}`;
        });
      options
        .filter((option) => option.rented && !option.available
          && option.reason.includes('Insufficient funds for event entry and car rental'))
        .filter(() => !hasAvailableRental)
        .forEach((option) => messages.push(cleanReason(option.reason)));
      return Array.from(new Set(messages.filter(Boolean)));
    };
    const previousChampionshipCompetitors = (questId: string) => {
      const previousResults = (gameState.championship_results || [])
        .filter((result) => catalog.events.find((event) => event.id === result.event_id)?.quest_id === questId)
        .sort((left, right) => right.race_day - left.race_day);
      const byName = new Map<string, ChampionshipCompetitor>();
      previousResults.forEach((result) => result.competitors.forEach((competitor) => {
        if (competitor.name.trim() && !byName.has(competitor.name.trim())) {
          byName.set(competitor.name.trim(), competitor);
        }
      }));
      return Array.from(byName.values()).sort((left, right) => left.position - right.position);
    };
    const championshipDrivers = (questId: string) => {
      const quest = catalog.quests.find((entry) => entry.id === questId);
      const configured = (quest?.driver_names || '').split(';').map((name) => name.trim()).filter(Boolean);
      return Array.from(new Set([
        ...configured,
        ...previousChampionshipCompetitors(questId).map((competitor) => competitor.name),
      ]));
    };
    const enterSelectedEvent = async (event: EventData, objectId: string) => {
      const nextState = await enterEvent(objectId, event.id);
      setGameState(nextState);
      setSelectedDetail(null);
      const pending = nextState.pending_events
        .filter((entry) => entry.event_id === event.id && entry.object_id === objectId)
        .at(-1);
      if (!pending) return;
      const social = event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'social');
      if (social) {
        await submitEventResult(pending.id, 'success', 'none');
        setGameState(await getGameState());
        setFeedback({ title: 'Event entered', message: `${event.name} completed. No result was required.` });
        return;
      }
      setResultPrompt({
        id: pending.id,
        eventName: event.name,
        damageOptions,
        championship: Boolean(event.quest_id),
        previousCompetitors: event.quest_id ? previousChampionshipCompetitors(event.quest_id) : [],
        championshipDrivers: event.quest_id ? championshipDrivers(event.quest_id) : [],
        scoringPositions: event.quest_id ? prizePositions(event) : 1,
        finishingPositions: event.quest_id ? Math.max(prizePositions(event), championshipDrivers(event.quest_id).length) : 1,
        pluginEnabled: event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race'),
      });
    };
    const openEventDetails = (event: (typeof catalog.events)[number], daysLeft: number) => {
      setDetailMessage('');
      const pendingForEvent = gameState.pending_events
        .filter((pending) => pending.event_id === event.id && pending.entered_day === gameState.current_day)
        .at(-1);
      setSelectedDetail({
        title: event.name,
        descriptionPath: event.description_html,
        imagePath: datasetImagePath(event.id, event.image_path),
        preferDescriptionImages: true,
        footer: (
          <>
            <span>
              {currentCalendarMode === 'monthdays_weekdays'
                ? formatEventDate(event.day_of_year, gameState.days_per_year, catalog.labels.values)
                : `${dayLabel}: ${event.day_of_year} | ${daysLeft === 0 ? 'Today' : `${daysLeft} days left`}`}
              {event.start_time ? ` ${event.start_time}` : ''}
              {' '}| {getLabel(catalog, 'resolution_name', 'Resolution')}: {event.resolution_method}
              {' '}| {getLabel(catalog, 'entry_fee_name', 'Entry')}: {currency}{event.entry_fee}
              {' '}| {getLabel(catalog, 'reward_name', 'Reward')}: {currency}{event.reward_pool}
            </span>
            {event.quest_id && !isMember(event.quest_id) && (
              <span style={styles.muted}>Join {questForEvent(event)?.name || 'the quest'} to enter this event.</span>
            )}
            {eventRequirementMessages(event).length > 0 && (
              <div style={styles.requirementWarning}>
                <strong>Requirements not met</strong>
                {eventRequirementMessages(event).map((reason) => (
                  <span key={reason}>{reason}</span>
                ))}
              </div>
            )}
            {(!event.quest_id || isMember(event.quest_id))
              && !event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'social')
              && eligibleObjectsFor(event).map((object) => (
              <button
                key={object.id}
                disabled={
                  currentDay !== event.day_of_year
                  || gameState.pending_events.some((pending) =>
                    pending.event_id === event.id && pending.entered_day === gameState.current_day)
                }
                onClick={async () => {
                  try {
                    const isRace = event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race');
                    if (isRace) {
                      try {
                        const html = await loadDatasetText(`html/${event.id}_gtr2.html`);
                        setGtr2Instructions({
                          event,
                          objectId: object.id,
                          html: gtr2InstructionsHtml(html, event, object.name),
                        });
                        return;
                      } catch {
                        setGtr2Instructions({
                          event,
                          objectId: object.id,
                          html: gtr2DefaultInstructions(event, object.name),
                        });
                        return;
                      }
                    }
                    await enterSelectedEvent(event, object.id);
                  } catch (error) {
                    setDetailMessage(String(error));
                  }
                }}
              >
                {getLabel(catalog, 'enter_with_object_label', 'Enter with')} {object.name}
              </button>
            ))}
            {(!event.quest_id || isMember(event.quest_id))
             && event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'social') && (
             <button
               type="button"
               disabled={
                 currentDay !== event.day_of_year
                 || gameState.pending_events.some((pending) =>
                   pending.event_id === event.id && pending.entered_day === gameState.current_day)
               }
               onClick={async () => {
                 try {
                   await enterSelectedEvent(event, '');
                 } catch (error) {
                   setDetailMessage(String(error));
                 }
               }}
             >
               Enter event
             </button>
            )}
            {gameState.pending_events.some((pending) =>
              pending.event_id === event.id && pending.entered_day === gameState.current_day) && (
              <>
                <span style={styles.muted}>
                  Result pending. Enter the result to continue.
                </span>
                {pendingForEvent && (
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedDetail(null);
                      setResultPrompt({
                        id: pendingForEvent.id,
                        eventName: event.name,
                        damageOptions,
                        championship: Boolean(event.quest_id),
                        previousCompetitors: event.quest_id ? previousChampionshipCompetitors(event.quest_id) : [],
                        championshipDrivers: event.quest_id ? championshipDrivers(event.quest_id) : [],
                        scoringPositions: event.quest_id ? prizePositions(event) : 1,
                        finishingPositions: event.quest_id
                          ? Math.max(prizePositions(event), championshipDrivers(event.quest_id).length)
                          : 1,
                        pluginEnabled: event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race'),
                      });
                    }}
                  >
                    Enter result
                  </button>
                )}
              </>
            )}
            {eventEligibility[event.id]?.some((option) => option.rented && option.available) && (
              <button type="button" disabled={currentDay !== event.day_of_year} onClick={() => setRentalEventId(event.id)}>
                Rent a car
              </button>
            )}
          </>
        ),
      });
    };
    openEventDetailsRef.current = openEventDetails;
    return (
      <div style={styles.grid}>
        <section style={{ ...styles.card, ...styles.stickyControls, ...styles.raceFilterArea, gridColumn: '1 / -1' }}>
          <div style={styles.filtersRow}>
          <label>
            Filter events:{' '}
            <input style={styles.filterInput} value={eventFilter} onChange={(event) => setEventFilter(event.target.value)} />
          </label>
          <label style={{ marginLeft: '1rem' }}>
            Show:{' '}
            <select
              style={styles.filterInput}
              value={eventVisibility}
              onChange={(event) => setEventVisibility(event.target.value as 'all' | 'alarms')}
            >
              <option value="all">All events</option>
              <option value="alarms">Alarm list only</option>
            </select>
          </label>
          <label>
            Filter by vehicle:{' '}
            <select
              value={eventVehicleFilter[0] || ''}
              onChange={(change) => {
                setEventVehicleFilter(change.target.value ? [change.target.value] : []);
              }}
              style={{ ...styles.filterInput, minWidth: '14rem' }}
            >
              <option value="">No vehicle filter</option>
              {ownedVehicles.map((vehicle) => <option key={vehicle.definition_id} value={vehicle.definition_id}>{vehicle.name}</option>)}
            </select>
          </label>
          </div>
        </section>
        {gameState.pending_events.length > 0 && (
          <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
            <h2>{getLabel(catalog, 'pending_name', 'Pending')} {eventPlural}</h2>
            {gameState.pending_events.map((pending) => {
              const event = catalog.events.find((entry) => entry.id === pending.event_id);
              const object = player.inventory.find((entry) => entry.id === pending.object_id)
                || catalog.objects.find((entry) => entry.id === pending.object_id);
              if (!event) return null;
              return (
                <div key={pending.id} style={styles.pendingEvent}>
                  <div>
                    <strong>{event.name}</strong>
                    <span style={styles.muted}>
                      {' '}with {object?.name || pending.object_id}{pending.rented ? ' (rented)' : ''}
                    </span>
                  </div>
                  <div style={styles.resultControls}>
                    <button
                      onClick={() => setResultPrompt({
                        id: pending.id,
                        eventName: event.name,
                        damageOptions,
                        championship: Boolean(event.quest_id),
                        previousCompetitors: event.quest_id ? previousChampionshipCompetitors(event.quest_id) : [],
                        championshipDrivers: event.quest_id ? championshipDrivers(event.quest_id) : [],
                        scoringPositions: event.quest_id ? prizePositions(event) : 1,
                        finishingPositions: event.quest_id
                          ? Math.max(
                            prizePositions(event),
                            championshipDrivers(event.quest_id).length,
                          )
                          : 1,
                        pluginEnabled: event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race'),
                      })}
                    >
                      Enter result
                    </button>
                  </div>
                </div>
              );
            })}
          </section>
        )}
        <table style={{ ...styles.dataTable, gridColumn: '1 / -1' }}>
          <thead>
            <tr>
              <th style={styles.dataTableHeader}></th>
              <th style={styles.dataTableHeader}>{sortHeader('Race', 'name', eventSort, eventSortDirection, (column) => {
                const next = column as 'name' | 'days' | 'type' | 'entry' | 'reward';
                setEventSortDirection(eventSort === next ? eventSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
                setEventSort(next);
              })}</th>
              <th style={styles.dataTableHeader}>{sortHeader(currentCalendarMode === 'monthdays_weekdays' ? 'Date' : 'Days left', 'days', eventSort, eventSortDirection, (column) => {
                const next = column as 'name' | 'days' | 'type' | 'entry' | 'reward';
                setEventSortDirection(eventSort === next ? eventSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
                setEventSort(next);
              })}</th>
              <th style={styles.dataTableHeader}>{sortHeader('Entry', 'entry', eventSort, eventSortDirection, (column) => {
                const next = column as 'name' | 'days' | 'type' | 'entry' | 'reward';
                setEventSortDirection(eventSort === next ? eventSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
                setEventSort(next);
              })}</th>
              <th style={styles.dataTableHeader}>{sortHeader('Reward', 'reward', eventSort, eventSortDirection, (column) => {
                const next = column as 'name' | 'days' | 'type' | 'entry' | 'reward';
                setEventSortDirection(eventSort === next ? eventSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
                setEventSort(next);
              })}</th>
              <th style={styles.dataTableHeader}>Action</th>
            </tr>
          </thead>
          <tbody>
            {visibleEvents.map(({ event, daysLeft }) => {
              const category = eventTableCategory(event);
              const championship = event.quest_id
                ? catalog.quests.find((quest) => quest.id === event.quest_id)
                : undefined;
              return (
              <tr
                key={event.id}
                className="data-table-row"
                style={{
                  background: gameState.alarm_event_ids.includes(event.id)
                    ? '#214b63'
                    : event.quest_id
                      ? (isMember(event.quest_id) ? 'var(--warning-background)' : 'var(--surface-border)')
                      : undefined,
                }}
              >
                <ClickableTableCell
                  style={styles.dataTableCell}
                  onClick={() => openEventDetails(event, daysLeft)}
                >
                  <EventThumbnails
                    descriptionPath={event.description_html}
                    fallbackPath={datasetImagePath(event.id, event.image_path)}
                    secondaryPath={championship ? datasetImagePath(championship.id, championship.image_path) : undefined}
                    label={category.label}
                    labelColor={category.color}
                    alt={event.name}
                  />
                </ClickableTableCell>
                <ClickableTableCell
                  style={styles.dataTableCell}
                  onClick={() => openEventDetails(event, daysLeft)}
                >
                  <button
                    style={styles.linkButton}
                    onClick={(clickEvent) => {
                      clickEvent.stopPropagation();
                      openEventDetails(event, daysLeft);
                    }}
                  >
                    {event.name}
                  </button>
                  {eventRequirementsPending(event) && <span style={styles.muted}> (Pending requirements)</span>}
                </ClickableTableCell>
                <td style={styles.dataTableCell}>
                  {currentCalendarMode === 'monthdays_weekdays'
                    ? formatEventDate(event.day_of_year, gameState.days_per_year, catalog.labels.values)
                    : (daysLeft === 0 ? 'Today' : daysLeft)}
                </td>
                <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{currency}{event.entry_fee.toLocaleString()}</td>
                <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{currency}{event.reward_pool.toLocaleString()}</td>
                <td style={styles.dataTableCell}>
                  <button type="button" onClick={() => void toggleAlarm(event.id).then(setGameState).catch((error) => showMessage(String(error)))}>
                    {gameState.alarm_event_ids.includes(event.id) ? '✓' : 'Add alarm'}
                  </button>
                </td>
              </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    );
  };

  const activityColumns = (tabName: string) => {
    const fallback = tabName === 'work' ? ['name', 'pay', 'frequency'] : ['name', 'cost', 'success', 'return'];
    const configured = getLabel(catalog, `activity_${tabName === 'work' ? 'jobs' : 'ventures'}_columns`, fallback.join(';'))
      .split(/[;,]/).map((column) => column.trim().toLowerCase()).filter(Boolean);
    return configured.length ? configured : fallback;
  };
  const activityColumnLabel = (column: string) => getLabel(
    catalog,
    `activity_${column}_name`,
    column[0].toUpperCase() + column.slice(1),
  );
  const activityFrequency = (activity: ActivityData) => {
    if (activity.payout_freq_type.toLowerCase() === 'once' || activity.payout_freq <= 0) {
      return getLabel(catalog, 'activity_once_name', 'once');
    }
    const unit = activity.payout_freq_unit || 'period';
    const singular = activity.payout_freq === 1 ? unit.replace(/s$/, '') : unit;
    return `${getLabel(catalog, 'activity_every_name', 'every')} ${activity.payout_freq === 1 ? '' : `${activity.payout_freq} `}${singular}`.trim();
  };
  const activityCell = (column: string, activity: ActivityData, action: EventData, activityType: string) => {
    if (column === 'name') return action.name;
    if (column === 'type') return activityType;
    if (column === 'pay' || column === 'return') return `${currency}${activity.payout.toLocaleString()}`;
    if (column === 'frequency') return activityFrequency(activity);
    if (column === 'cost') return `${currency}${activity.base_cost.toLocaleString()}`;
    if (column === 'success') return `${(activity.success_rate * 100).toFixed(0)}%`;
    return '';
  };
  const activityReturns = (action: EventData) => {
    const returns: string[] = [];
    if (action.payout !== 0) returns.push(`${currency}${action.payout.toLocaleString()}`);
    if (action.charisma_reward !== 0) {
      returns.push(`${action.charisma_reward > 0 ? '+' : ''}${action.charisma_reward} ${getLabel(catalog, 'charisma_name', 'charisma')}`);
    }
    const xpReward = catalog.effect_bindings
      .filter((binding) =>
        binding.trigger_type.toLowerCase() === 'event_completed'
        && binding.trigger_ref === action.id
        && (!binding.reported_result.trim() || binding.reported_result.toLowerCase() === 'success'),
      )
      .map((binding) => catalog.effects.find((effect) => effect.id === binding.effect_id))
      .filter((effect): effect is NonNullable<typeof effect> =>
        Boolean(effect)
        && effect.operation.toLowerCase() === 'add_characteristic'
        && effect.target.toLowerCase() === 'xp',
      )
      .reduce((total, effect) => {
        const amount = Number(effect.value);
        return Number.isFinite(amount) ? total + amount : total;
      }, 0);
    if (xpReward !== 0) returns.push(`${xpReward > 0 ? '+' : ''}${xpReward} ${xpLabel}`);
    return returns.join(' | ') || getLabel(catalog, 'none_name', 'None');
  };
  const startSponsorNegotiation = async (
    event?: EventData,
    sponsorId?: string,
    approach: 'cold_call' | 'proposal' = 'cold_call',
    raceTier?: string,
    scope?: 'race' | 'season' | 'career',
    targetId?: string,
    targetName?: string,
  ) => {
    console.info('[sponsor] opening negotiation', {
      sponsorId,
      eventId: event?.id || '',
      approach,
      raceTier,
      scope,
      targetId,
      targetName,
    });
    try {
      const started = await openSponsorNegotiation(event?.id ?? '', sponsorId, approach, raceTier, scope, targetId, targetName);
      setGameState(started.game_state);
      setSponsorNegotiation(started.state);
      setSelectedDetail(null);
    } catch (error) {
      console.error('[sponsor] negotiation failed', error);
      showMessage(String(error));
    }
  };
  const launchLicenceExam = (
    object: (typeof catalog.objects)[number],
    gate: (typeof LICENCE_EXAM_REQUIREMENTS)[string],
  ) => {
    const practicalLevel = PRACTICAL_EXAM_LEVEL[object.id];
    if (practicalLevel !== undefined) {
      // two-stage exam: explain the theory + practical coming up first
      setLicenceExplain({ object, gate, practicalLevel });
    } else {
      setQuizExam({
        object,
        set: gate.set,
        questionCount: gate.questionCount,
        passThreshold: gate.passThreshold,
        seconds: gate.seconds,
      });
    }
  };
  const submitQuizAttempt = async (result: { correct: number; total: number; passed: boolean }) => {
    const current = quizExam;
    if (!current) return;
    const practicalLevel = current.practicalLevel;
    if (practicalLevel === undefined) {
      try {
        // The exam fee is charged on this call whether the exam was passed or
        // not; the licence is only issued when the exam was passed.
        setGameState(await submitLicenceExam(current.object.id, result.passed));
        setQuizExam(null);
        setSelectedDetail(null);
      } catch (error) {
        // Let the exam modal surface the failure; nothing was charged or granted.
        throw error;
      }
      return;
    }
    // two-stage licence exam (quiz + practical corner-timing drive)
    if (result.passed) {
      // theory passed: move to the practical exam (the fee is charged on the
      // final submission so one sitting only pays once)
      setQuizExam(null);
      setLicencePractical({
        objectId: current.object.id,
        name: current.object.name,
        level: practicalLevel,
      });
      return;
    }
    // theory failed: the sitting is over and the fee is still charged
    setGameState(await submitLicenceExam(current.object.id, false));
    setSelectedDetail(null);
  };
  const activityBelongsToTab = (eventType: string, tab: typeof activityTab) => {
    const normalizedType = eventType.toLowerCase();
    return tab === 'trade'
      ? normalizedType === 'trade' || normalizedType === 'finance'
      : normalizedType === tab;
  };

  // Same season-cost estimation shown on each championship card.
  const seasonCostFor = (questId: string) => {
    const economics = questEligibility[questId]?.economics;
    return economics && economics.season_cost > 0
      ? economics.season_cost
      : Number.POSITIVE_INFINITY;
  };
  // Licence level of the quest's required licence; no licence sorts first.
  const licenceLevelFor = (requiredLicenseId: string) =>
    requiredLicenseId
      ? catalog.objects.find((object) => object.id === requiredLicenseId)?.license_level || 0
      : 0;

  const renderActivities = () => {
    const raceSponsorTargets = catalog.events
      // Single-race scope covers one-off races only: championship rounds have
      // their own season-programme scope.
      .filter((event) => event.type.toLowerCase() === 'race'
        && !event.quest_id
        && !eventIsPrivateTest(event))
      // Monthly series repeat their name every month; disambiguate repeats
      // with the race's month so the list stays readable.
      .map((event) => {
        const sameName = catalog.events.filter((other) => other.name === event.name);
        if (sameName.length <= 1) return event;
        const month = calendarDate(event.day_of_year, gameState.days_per_year,
          calendarMode(catalog.labels.values)).monthName;
        return month ? { ...event, name: `${event.name} - ${month}` } : event;
      })
      .sort((left, right) => left.name.localeCompare(right.name));
    const championshipSponsorTargets = catalog.quests
      .filter((quest) => quest.type.toLowerCase() === 'championship' && !questIsPrivateTest(quest.id))
      .sort((left, right) => {
        // Same ordering as the championships tab: level ascending, then
        // required licence, then estimated season cost (the value shown on
        // each card).
        const comparison = (left.level ?? Number.POSITIVE_INFINITY)
          - (right.level ?? Number.POSITIVE_INFINITY)
          || licenceLevelFor(left.required_license_id) - licenceLevelFor(right.required_license_id);
        return comparison || seasonCostFor(left.id) - seasonCostFor(right.id);
      });
    const sponsorTargets = sponsorScope === 'race' ? raceSponsorTargets : championshipSponsorTargets;
    const selectedTargetId = sponsorScope === 'race' || sponsorScope === 'season'
      ? ((sponsorTargetId && sponsorTargets.some((target) => target.id === sponsorTargetId))
        ? sponsorTargetId
        : sponsorTargets[0]?.id || '')
      : '';
    const selectedTargetEvent = sponsorScope === 'race'
      ? raceSponsorTargets.find((event) => event.id === selectedTargetId)
      : undefined;
    const selectedTargetQuestId = sponsorScope === 'season'
      ? selectedTargetId
      : selectedTargetEvent?.quest_id || '';
    const selectedTargetQuest = championshipSponsorTargets.find((quest) => quest.id === selectedTargetQuestId);
    const targetTier = sponsorScope === 'race' || sponsorScope === 'season'
      ? sponsorScope === 'race' && !selectedTargetEvent?.quest_id
        ? 'local'
        : ({
            0: 'local',
            1: 'local',
            2: 'regional',
            3: 'national',
            4: 'continental',
            5: 'world',
          } as Record<number, string>)[selectedTargetQuest?.level || 0] || 'world'
      : 'local';
    const managerMaxSponsorTier = hasManager
      ? managerLevel <= 1 ? 1 : managerLevel === 2 ? 2 : 4
      : 0;
    const targetName = sponsorScope === 'race'
      ? selectedTargetEvent?.name || ''
      : sponsorScope === 'season' ? selectedTargetQuest?.name || '' : '';
    const sponsorSearchValue = sponsorSearch.trim().toLowerCase();
    const sponsorAccess = (sponsor: SponsorData) => {
      const requiredLicense = sponsor.required_license_id
        ? catalog.objects.find((object) => object.id === sponsor.required_license_id)
        : undefined;
      const sponsorTierLevel = ({ local: 0, regional: 1, national: 2, continental: 3, world: 4 } as Record<string, number>)[sponsor.tier] ?? 0;
      const managerCanReachTier = sponsorTierLevel === 0
        || managerMaxSponsorTier >= sponsorTierLevel
        || (sponsor.feeder_win_required && managerLevel >= 2);
      return getCharacteristic(player, 'xp') >= sponsor.minimum_xp
        && (!requiredLicense || highestOwnedLicenseLevel >= requiredLicense.license_level)
        && (!sponsor.requires_manager || hasManager)
        && managerCanReachTier
        && (!sponsor.feeder_win_required || sponsorFeederAllowed(sponsor, gameState, catalog));
    };
    const visibleSponsors = sponsors.filter((sponsor) => {
      const matchesSearch = !sponsorSearchValue
        || `${sponsor.name} ${sponsor.brand}`.toLowerCase().includes(sponsorSearchValue);
      const matchesTarget = (sponsorScope === 'race' || sponsorScope === 'season')
        ? sponsor.interested_race_tiers.includes(targetTier)
        : sponsorScope !== 'career' || sponsor.feeder_win_required;
      const eligible = sponsorAccess(sponsor);
      const matchesAccess = sponsorAccessFilter === 'all'
        || (sponsorAccessFilter === 'eligible' ? eligible : !eligible);
      return matchesSearch && matchesTarget && matchesAccess;
    });
    return (
      <div style={styles.grid}>
      <section style={{ ...styles.card, ...styles.stickyControls, gridColumn: '1 / -1' }}>
        <div style={styles.subnav}>
          {(['work', 'trade', 'sponsor'] as const).map((type) => (
            <button key={type} style={activityTab === type ? styles.selectedPill : styles.pillButton} onClick={() => setActivityTab(type)}>
              {getLabel(catalog, `activity_type_${type}_name`, type)}
            </button>
          ))}
        </div>
      </section>
      {activityTab === 'sponsor' && (
        <section style={{ ...styles.card, ...styles.stickyControls, ...styles.raceFilterArea, gridColumn: '1 / -1' }}>
           <h2>Available sponsors</h2>
            <div style={styles.filtersRow}>
              <label>
                Scope:{' '}
                <select
                  style={styles.filterInput}
                  value={sponsorScope}
                  onChange={(event) => {
                    setSponsorScope(event.target.value as typeof sponsorScope);
                    setSponsorTargetId('');
                  }}
                >
                  <option value="race">Single race</option>
                  <option value="season">Season programme</option>
                  <option value="career">Career / factory programme</option>
                </select>
              </label>
              {(sponsorScope === 'race' || sponsorScope === 'season') && (
                <label>
                  Target:{' '}
                  <select
                    style={styles.filterInput}
                    value={selectedTargetId}
                    onChange={(event) => setSponsorTargetId(event.target.value)}
                  >
                    {sponsorTargets.map((target) => <option key={target.id} value={target.id}>{target.name}</option>)}
                  </select>
                </label>
              )}
              <label>
                Search businesses:{' '}
                <input
                  style={{ ...styles.filterInput, minWidth: '14rem' }}
                  value={sponsorSearch}
                  onChange={(event) => setSponsorSearch(event.target.value)}
                  placeholder="Name or brand"
                />
              </label>
              <label>
                Access:{' '}
                <select
                  style={styles.filterInput}
                  value={sponsorAccessFilter}
                  onChange={(event) => setSponsorAccessFilter(event.target.value as typeof sponsorAccessFilter)}
                >
                  <option value="all">All businesses</option>
                  <option value="eligible">Eligible only</option>
                  <option value="inaccessible">Inaccessible only</option>
                </select>
              </label>
            </div>
           <div style={{ ...styles.grid, marginTop: '1.25rem' }}>
             {visibleSponsors.map((sponsor) => (
                <article key={sponsor.id} style={styles.sponsorCard}>
                  <h3>{sponsor.name}</h3>
                  {sponsor.logo_image_path && (
                    <DatasetImage
                      path={sponsor.logo_image_path}
                      alt={`${sponsor.name} logo`}
                      style={styles.sponsorLogo}
                      thumbnail={false}
                    />
                  )}
                  <p style={styles.muted}>
                   {sponsor.tier} sponsor · {sponsor.feeder_win_required ? 'Driver programme' : sponsor.brand}
                 </p>
                 {(() => {
                   const requiredLicense = sponsor.required_license_id
                     ? catalog.objects.find((object) => object.id === sponsor.required_license_id)
                     : undefined;
                   const missingXp = getCharacteristic(player, 'xp') < sponsor.minimum_xp;
                    const missingLicense = Boolean(requiredLicense && highestOwnedLicenseLevel < requiredLicense.license_level);
                    const sponsorTierLevel = ({ local: 0, regional: 1, national: 2, continental: 3, world: 4 } as Record<string, number>)[sponsor.tier] ?? 0;
                    const missingManager = Boolean(sponsor.requires_manager && !hasManager);
                    const missingManagerTier = sponsorTierLevel > 0 && managerMaxSponsorTier < sponsorTierLevel && !sponsor.feeder_win_required;
                    const missingFeederWin = Boolean(sponsor.feeder_win_required && !sponsorFeederAllowed(sponsor, gameState, catalog));
                    const missingRequirements = [
                      missingXp ? `Requires ${sponsor.minimum_xp} XP` : '',
                      missingLicense && requiredLicense ? `Requires ${requiredLicense.name}` : '',
                      missingManager ? 'Requires an active manager' : '',
                      missingManagerTier ? `Requires manager access to the ${sponsor.tier} tier` : '',
                      missingFeederWin ? 'Requires a qualifying feeder result' : '',
                    ].filter(Boolean);
                    const unavailable = missingRequirements.length > 0;
                    return (
                      <>
                        {unavailable && <p style={styles.warningText}>{missingRequirements.join(' · ')}</p>}
                        <button
                          style={styles.sponsorNegotiationButton}
                          disabled={unavailable}
                          onClick={() => {
                            const eventId = sponsorScope === 'race' ? selectedTargetId : '';
                            const targetId = sponsorScope === 'season' ? selectedTargetId : '';
                            const selectedRaceTier = sponsorScope === 'race' || sponsorScope === 'season'
                              ? targetTier
                              : sponsor.interested_race_tiers[0] || 'local';
                            void startSponsorNegotiation(
                              undefined,
                              sponsor.id,
                              'cold_call',
                              selectedRaceTier,
                              sponsorScope,
                              targetId || eventId,
                              targetName,
                            );
                          }}
                       >
                         {unavailable ? 'Unavailable' : `Negotiate with ${sponsor.name}`}
                       </button>
                     </>
                   );
                 })()}
               </article>
             ))}
            {visibleSponsors.length === 0 && <p>No sponsors are currently configured.</p>}
          </div>
        </section>
      )}
      {player.active_events.map((active) => {
        const action = catalog.events.find((entry) => entry.id === active.event_id);
        if (!action) return null;
        if (!activityBelongsToTab(action.type, activityTab)) return null;
        const activityType = getLabel(
          catalog,
          `activity_type_${action.type.toLowerCase()}_name`,
          action.type,
        );
        const sponsorObject = action.sponsor_object_id
          ? catalog.objects.find((object) => object.id === action.sponsor_object_id)
          : undefined;
        const isLoan = action.id === 'act_bank_loan' || action.id === 'act_personal_loan';
        const loanObligation = isLoan
          ? catalog.obligations.find((entry) => entry.event_id === action.id)
          : undefined;
        const loanState = loanObligation ? active.obligation_states?.[loanObligation.id] : undefined;
        const loanPayments = loanState?.payments || 0;
        const loanPayoff = loanObligation
          ? Math.max(0, loanObligation.max_payments - loanPayments) * loanObligation.amount
          : 0;
        return (
          <section key={`active-${active.event_id}`} style={{ ...styles.card, gridColumn: '1 / -1' }}>
            <strong>{incomeSourcesLabel}: {action.name}</strong>
            <span style={styles.activityType}>{activityType}</span>
            {action.type.toLowerCase() === 'sponsor' && (
              <p style={styles.muted}>
                {sponsorObject?.name || action.sponsor_object_id} loaned until the end of the year.
                {' '}Payments: {action.sponsor_payouts || 'configured by sponsor'}.
              </p>
            )}
            <button className="danger-ghost" onClick={() => setConfirmation({
              title: isLoan ? 'Pay off loan?' : action.type.toLowerCase() === 'work' ? 'Quit job?' : 'Stop action?',
              message: isLoan
                ? `Pay the full remaining balance of ${currency}${loanPayoff.toLocaleString()} to stop ${action.name}.`
                : `Stop ${action.name}? You will no longer receive its future payments.`,
              confirmLabel: isLoan ? 'Pay loan in full' : action.type.toLowerCase() === 'work' ? 'Quit job' : 'Stop action',
              onConfirm: async () => {
                setConfirmation(null);
                try {
                  await quitEvent(action.id).then(setGameState);
                  const messages = isLoan
                    ? [`You paid off ${action.name} in full.`]
                    : action.type.toLowerCase() === 'work'
                    ? [
                      `You quit ${action.name}. The next paycheque will not arrive.`,
                      `You handed in your notice for ${action.name}. Time to look for something new.`,
                      `You left ${action.name}. Your income source has been removed.`,
                    ]
                    : [`You stopped ${action.name}.`];
                  setFeedback({ title: action.type.toLowerCase() === 'work' ? 'Job quit' : 'Action stopped', message: messages[Math.floor(Math.random() * messages.length)] });
                } catch (error) {
                  showMessage(String(error));
                }
              },
            })}>{action.type.toLowerCase() === 'work' ? 'Quit job' : 'Stop action'}</button>
          </section>
        );
      })}
      {activityTab !== 'sponsor' && (
      <table style={{ ...styles.dataTable, gridColumn: '1 / -1' }}>
        <thead>
          <tr>
            <th style={styles.dataTableHeader}>{sortHeader('Name', 'name', activitySort, activitySortDirection, (column) => {
              const next = column as 'name' | 'type' | 'cost' | 'success';
              setActivitySortDirection(activitySort === next ? activitySortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setActivitySort(next);
            })}</th>
            <th style={styles.dataTableHeader}>{sortHeader('Type', 'type', activitySort, activitySortDirection, (column) => {
              const next = column as 'name' | 'type' | 'cost' | 'success';
              setActivitySortDirection(activitySort === next ? activitySortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setActivitySort(next);
            })}</th>
            <th style={styles.dataTableHeader}>{sortHeader(activityColumnLabel(activityTab === 'work' ? 'pay' : 'cost'), activityTab === 'work' ? 'pay' : 'cost', activitySort, activitySortDirection, (column) => {
              const next = column as 'name' | 'type' | 'cost' | 'success';
              setActivitySortDirection(activitySort === next ? activitySortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setActivitySort(next);
            })}</th>
            <th style={styles.dataTableHeader}>{activityTab === 'work'
              ? sortHeader(activityColumnLabel('frequency'), 'frequency', activitySort, activitySortDirection, (column) => {
                const next = column as 'name' | 'type' | 'pay' | 'frequency';
                setActivitySortDirection(activitySort === next ? activitySortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
                setActivitySort(next);
              })
              : sortHeader(activityColumnLabel('success'), 'success', activitySort, activitySortDirection, (column) => {
              const next = column as 'name' | 'type' | 'cost' | 'success';
              setActivitySortDirection(activitySort === next ? activitySortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setActivitySort(next);
            })}</th>
            {activityTab === 'trade' && <th style={styles.dataTableHeader}>{sortHeader(activityColumnLabel('return'), 'return', activitySort, activitySortDirection, (column) => {
              const next = column as 'name' | 'type' | 'cost' | 'success' | 'return';
              setActivitySortDirection(activitySort === next ? activitySortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
              setActivitySort(next);
            })}</th>}
            <th style={styles.dataTableHeader}>Action</th>
          </tr>
        </thead>
        <tbody>
      {catalog.activities.filter((activity) => !activity.scheduled)
        .sort((left, right) => {
          const leftAction = catalog.events.find((entry) => entry.id === left.id);
          const rightAction = catalog.events.find((entry) => entry.id === right.id);
          if (!leftAction || !rightAction) return 0;
          const comparison = activitySort === 'name'
            ? leftAction.name.localeCompare(rightAction.name)
            : activitySort === 'type'
              ? left.activity_type.localeCompare(right.activity_type)
              : activitySort === 'cost'
                ? leftAction.base_cost - rightAction.base_cost
                : leftAction.success_rate - rightAction.success_rate;
          return activitySortDirection === 'asc' ? comparison : -comparison;
        })
        .map((activity) => {
        const action = catalog.events.find((entry) => entry.id === activity.id);
        if (!action) return null;
        if (!activityBelongsToTab(action.type, activityTab)) return null;
        const activityType = getLabel(
          catalog,
          `activity_type_${activity.activity_type.toLowerCase()}_name`,
          activity.activity_type,
        );
        const obligation = catalog.obligations.find((entry) => entry.event_id === action.id);
        const staminaCost = obligation?.amount ?? action.stamina_cost;
        return (
        <tr
          key={activity.id}
          className="data-table-row"
          onClick={() => setSelectedDetail({
            title: action.name,
            descriptionPath: action.description_html,
            imagePath: datasetImagePath(action.id, action.image_path),
            closeLabel: action.type.toLowerCase() === 'sponsor' ? 'Cancel' : undefined,
            footer: (
              <>
                <span>Type: {activity.activity_type} | Resolution: {activity.resolution_method}</span>
                <span> | Cost: {currency}{activity.base_cost} | Success: {(activity.success_rate * 100).toFixed(0)}%</span>
                <span> | Stamina: {Math.round(staminaCost)}{obligation ? ' per due day' : ''}</span>
                <button
                  disabled={!obligation && getCharacteristic(player, recoveryCharacteristicId) < staminaCost}
                  onClick={() => {
                    setSelectedDetail(null);
                    if (action.type.toLowerCase() === 'sponsor') {
                      void startSponsorNegotiation(action, undefined, 'proposal');
                      return;
                    }
                    void requestActivityStart(action);

                  }}
                >
                  {action.type.toLowerCase() === 'sponsor' ? 'Try luck with Sponsor' : `Start ${action.name}`}
                </button>
              </>
            ),
          })}
        >
          <td style={styles.dataTableCell}>
            <button
              style={styles.marketItemButton}
              onClick={() => setSelectedDetail({
                title: action.name,
                descriptionPath: action.description_html,
                imagePath: datasetImagePath(action.id, action.image_path),
                footer: <span>{activityType} | Cost: {currency}{activity.base_cost} | Success: {(activity.success_rate * 100).toFixed(0)}%</span>,
              })}
            >
              <DatasetImage
                path={datasetThumbnailPath(datasetImagePath(action.id, action.image_path))}
                alt={action.name}
                style={styles.marketThumbnail}
              />
              <span className="market-item-name" style={styles.linkButton}>{action.name}</span>
            </button>
          </td>
          <td style={styles.dataTableCell}>{activityType}</td>
          <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>
            {activityTab === 'work'
              ? `${currency}${activity.payout.toLocaleString()}`
              : `${currency}${activity.base_cost.toLocaleString()}`}
          </td>
          <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>
            {activityTab === 'work'
              ? activityFrequency(activity)
              : `${(activity.success_rate * 100).toFixed(0)}%`}
          </td>
          {activityTab === 'trade' && (
            <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>
              {activityReturns(action)}
            </td>
          )}
          <td style={styles.dataTableCell}>
            <button onClick={(event) => {
              event.stopPropagation();
              setSelectedDetail({
                title: action.name,
                descriptionPath: action.description_html,
                imagePath: datasetImagePath(action.id, action.image_path),
                closeLabel: action.type.toLowerCase() === 'sponsor' ? 'Cancel' : undefined,
                footer: (
                  <>
                    <span>Type: {activity.activity_type} | Cost: {currency}{activity.base_cost} | Success: {(activity.success_rate * 100).toFixed(0)}%</span>
                    <button
                      disabled={!obligation && getCharacteristic(player, recoveryCharacteristicId) < staminaCost}
                      onClick={() => {
                        setSelectedDetail(null);
                        if (action.type.toLowerCase() === 'sponsor') {
                          void startSponsorNegotiation(action);
                          return;
                        }
                        void requestActivityStart(action);
                      }}
                    >
                      {action.type.toLowerCase() === 'sponsor' ? 'Try luck with Sponsor' : `Start ${action.name}`}
                    </button>
                  </>
                ),
              });
            }}>Details</button>
          </td>
        </tr>
        );
      })}
        </tbody>
      </table>
      )}
      </div>
    );
  };

  const questJoinReason = (questId: string) => questEligibility[questId]?.can_join ? ''
    : questEligibility[questId]?.reason || questEligibilityError
      || getLabel(catalog, 'planning_loading', 'Checking requirements...');

  const renderQuestJoinButton = (questId: string) => {
    const quest = catalog.quests.find((entry) => entry.id === questId);
    if (!quest || gameState.quest_memberships.some((entry) => entry.quest_id === questId)) return null;
    const reason = questJoinReason(questId);
    return (
      <button
        disabled={Boolean(reason)}
        style={reason ? styles.disabledJoinButton : undefined}
        onClick={() => {
          void joinQuest(questId).then((state) => {
            setGameState(state);
            setSelectedDetail(null);
          }).catch((error) => showMessage(String(error)));
        }}
      >
        {getLabel(catalog, 'join_action_name', 'Join')} for {currency}{quest.join_fee.toLocaleString()}
        {reason ? ` - ${reason}` : ''}
      </button>
    );
  };

  const renderChampionships = () => {
    const championships = catalog.quests
      // Tick on: only championships the current licences allow. Tick off:
      // every configured championship, licence or not.
      .filter((quest) => licenceWithinReach(quest.required_license_id, showAllChampionships))
      // Private manufacturer tests stay invisible until the invitation is held.
      .filter((quest) => !questRequiresUnheldInvitation(quest.id))
      .filter((quest) => quest.name.toLowerCase().includes(championshipFilter.toLowerCase()))
      .filter((quest) => catalog.events
        .filter((event) => event.quest_id === quest.id)
        .some((event) => selectedVehicleMatches(event, championshipVehicleFilter)))
      .sort((left, right) => {
        let comparison = 0;
        if (championshipSort === 'level') {
          comparison = (left.level ?? Number.POSITIVE_INFINITY) - (right.level ?? Number.POSITIVE_INFINITY)
            || licenceLevelFor(left.required_license_id) - licenceLevelFor(right.required_license_id)
            || seasonCostFor(left.id) - seasonCostFor(right.id);
        } else if (championshipSort === 'races') {
          comparison = catalog.events.filter((event) => event.quest_id === left.id).length
            - catalog.events.filter((event) => event.quest_id === right.id).length;
        } else if (championshipSort === 'status') {
          const leftJoined = gameState.quest_memberships.some((membership) => membership.quest_id === left.id);
          const rightJoined = gameState.quest_memberships.some((membership) => membership.quest_id === right.id);
          comparison = Number(rightJoined) - Number(leftJoined) || left.name.localeCompare(right.name);
        } else if (championshipSort === 'points') {
          const questPoints = (questId: string) => {
            const run = gameState.quest_runs
              .filter((entry) => entry.quest_id === questId)
              .sort((a, b) => b.sequence - a.sequence)[0];
            if (run) return run.points;
            return new Set(
              gameState.event_history
                .filter((history) => catalog.events.some((event) => event.id === history.event_id && event.quest_id === questId))
                .map((history) => history.event_id),
            ).size;
          };
          comparison = questPoints(left.id) - questPoints(right.id);
        } else {
          comparison = left.name.localeCompare(right.name);
        }
        return championshipSortDirection === 'asc' ? comparison : -comparison;
      });
    const rewards = (value: string | undefined) => {
      const entries = (value || '').split(';').map((entry) => {
        const [position, amount] = entry.split(':').map((part) => part.trim());
        return { position: Number(position), amount: Number(amount) };
      }).filter((entry) => Number.isInteger(entry.position) && entry.position > 0 && Number.isFinite(entry.amount));
      return entries.sort((a, b) => a.position - b.position);
    };
    const focusQuestId = (() => {
      let focus: { quest_id: string; joined_day: number } | undefined;
      for (const membership of gameState.quest_memberships) {
        if (!championships.some((quest) => quest.id === membership.quest_id)) continue;
        // Prefer the most recent enrolment; ties fall back to the last membership added.
        if (!focus || membership.joined_day >= focus.joined_day) focus = membership;
      }
      return focus?.quest_id;
    })();
    return (
      <div style={styles.grid}>
        <section style={{ ...styles.card, ...styles.stickyControls, ...styles.raceFilterArea, gridColumn: '1 / -1' }}>
          <div style={styles.filtersRow}>
          <label>
            {getLabel(catalog, 'filter_name', 'Filter')}:{' '}
            <input
              style={{ ...styles.filterInput, minWidth: '16rem' }}
              value={championshipFilter}
              onChange={(event) => setChampionshipFilter(event.target.value)}
              placeholder={`${getLabel(catalog, 'search_name', 'Search by')} name`}
            />
          </label>
          <label>
            Filter by owned cars:{' '}
            <select
              value={championshipVehicleFilter[0] || ''}
              onChange={(change) => {
                setChampionshipVehicleFilter(change.target.value ? [change.target.value] : []);
              }}
              style={{ ...styles.filterInput, minWidth: '14rem' }}
            >
              <option value="">No vehicle filter</option>
              {ownedVehicles.map((vehicle) => <option key={vehicle.definition_id} value={vehicle.definition_id}>{vehicle.name}</option>)}
            </select>
          </label>
          <label style={{ marginLeft: '1.25rem', display: 'flex', alignItems: 'center', gap: '0.45rem' }}>
            <input
              type="checkbox"
              checked={showAllChampionships}
              onChange={(event) => setShowAllChampionships(event.target.checked)}
            />
            <span style={{ fontWeight: 600 }}>{championshipLicenceLabel}</span>
          </label>
          </div>
          <div style={styles.championshipSortRow}>
            <span style={styles.muted}>Sort by</span>
            {(['level', 'name', 'races', 'status', 'points'] as const).map((column) => (
              <React.Fragment key={column}>
                {sortHeader(
                  column === 'level' ? 'Level' : column === 'name' ? questName : column === 'races' ? `Number of ${eventPlural.toLowerCase()}` : column === 'points' ? getLabel(catalog, 'progress_name', 'Progress') : 'Status',
                  column,
                  championshipSort,
                  championshipSortDirection,
                  (nextColumn) => {
                    const next = nextColumn as 'level' | 'name' | 'races' | 'status' | 'points';
                    setChampionshipSortDirection(championshipSort === next ? championshipSortDirection === 'asc' ? 'desc' : 'asc' : 'asc');
                    setChampionshipSort(next);
                  },
                )}
              </React.Fragment>
            ))}
          </div>
        </section>
        <div style={styles.championshipColumns} ref={championshipColumnsRef}>
           {championships.map((quest) => {
           const achievementStars = (gameState.achievement_history || [])
             .filter((record) => record.championship_id === quest.id && record.position >= 1 && record.position <= 3)
             .flatMap((record) => Array.from({ length: Math.max(1, record.count || 1) }, () => record.position));
          const races = catalog.events.filter((event) => event.quest_id === quest.id);
          const questRun = gameState.quest_runs
            .filter((run) => run.quest_id === quest.id)
            .sort((a, b) => b.sequence - a.sequence)[0];
          const progressByEvent = questRun?.events || {};
          const progressEvents = questRun
            ? Object.keys(progressByEvent).map((eventId) =>
              catalog.events.find((event) => event.id === eventId) || {
                id: eventId,
                name: eventId,
                quest_event_required: progressByEvent[eventId].required,
                position_rewards: '',
              } as typeof catalog.events[number],
            )
            : races;
          const completedEventIds = new Set(
            questRun
              ? Object.values(progressByEvent)
                .filter((progress) => progress.status === 'Recorded')
                .map((progress) => progress.event_id)
              : gameState.event_history
                .filter((history) => races.some((race) => race.id === history.event_id))
                .map((history) => history.event_id),
          );
          const pendingEventIds = new Set(
            gameState.pending_events
              .filter((pending) => races.some((race) => race.id === pending.event_id))
              .map((pending) => pending.event_id),
          );
          const requiredRaces = races.filter((race) => race.quest_event_required !== false);
          const completedRequired = questRun
            ? Object.values(progressByEvent).filter((progress) => progress.required && progress.status === 'Recorded').length
            : requiredRaces.filter((race) => completedEventIds.has(race.id)).length;
          const progressText = questRun
            ? `${completedRequired}/${Object.values(progressByEvent).filter((progress) => progress.required).length} ${getLabel(catalog, 'event_count_name', eventPlural).toLowerCase()} · ${questRun.points} ${getLabel(catalog, 'points_name', 'points')}`
            : `${completedRequired}/${requiredRaces.length} ${getLabel(catalog, 'event_count_name', eventPlural).toLowerCase()}`;
          const questReceipts = questRun
            ? gameState.reward_receipts.filter((receipt) => receipt.source_run_id === questRun.run_id)
            : [];
          const recordedResults = (gameState.championship_results || [])
            .filter((result) => races.some((race) => race.id === result.event_id));
          const editDrivers = Array.from(new Set([
            ...(quest.driver_names || '').split(';').map((name) => name.trim()).filter(Boolean),
            ...recordedResults.flatMap((result) => result.competitors.map((competitor) => competitor.name)),
          ]));
          const championshipStandings = (() => {
            const points = new Map<string, number>();
            const configuredPoints = new Map(
              (quest.position_points || '')
                .split(';')
                .map((entry) => entry.split(':').map((part) => part.trim()))
                .filter(([position, value]) => Number(position) > 0 && Number.isFinite(Number(value)))
                .map(([position, value]) => [Number(position), Number(value)] as const),
            );
            const addPoints = (name: string, event: (typeof races)[number], position: number, pole = false) => {
              if (!name.trim() || position <= 0) return;
              const positionPoints = configuredPoints.get(position)
                ?? (position <= 10 ? 11 - position : 0);
              const polePoints = pole ? (quest.pole_points || 0) : 0;
              if (positionPoints <= 0 && polePoints <= 0) return;
              points.set(name, (points.get(name) || 0) + positionPoints + polePoints);
            };
            recordedResults.forEach((result) => {
              const event = races.find((candidate) => candidate.id === result.event_id);
              if (!event || !roundAwardsPoints(catalog, event.id, quest.id)) return;
              const playerName = player.name?.trim() || 'You';
              if (result.player_position > 0) {
                addPoints(playerName, event, result.player_position, result.pole_position);
              } else if (!points.has(playerName)) {
                // Missed rounds and DNFs are classified zero-point non-finishes.
                points.set(playerName, 0);
              }
              result.competitors.forEach((competitor) => addPoints(competitor.name, event, competitor.position));
            });
            return Array.from(points.entries())
              .map(([name, total]) => ({ name, points: total }))
              .sort((left, right) => right.points - left.points || left.name.localeCompare(right.name));
          })();
          const eligibility = questEligibility[quest.id];
          const missingRequirements = eligibility?.can_join ? [] : [
            questJoinReason(quest.id),
          ];
          const joined = gameState.quest_memberships.some((membership) => membership.quest_id === quest.id);
          const requiredLicenseName = quest.required_license_id
            ? shortLicenceName(catalogObjectById.get(quest.required_license_id)?.name || quest.required_license_id)
            : 'None';
          const sponsorRequirementsPending = !joined && races.some((race) => eventRequirementsPending(race));
          const pendingRequirements = !joined && sponsorRequirementsPending;
          const missingText = missingRequirements.join(' | ');
          const showProgress = () => {
            if (!joined) return;
            const positionHeader = getLabel(catalog, 'position_name', 'Position');
            const driverHeader = getLabel(catalog, 'driver_name', 'Driver');
            const pointsHeader = getLabel(catalog, 'points_name', 'Points');
            setSelectedDetail({
              title: `${quest.name} ${getLabel(catalog, 'progress_name', 'progress').toLowerCase()}`,
              descriptionPath: '',
              hideDescription: true,
              footer: null,
              body: (
                <div style={styles.progressPanel}>
                  <div style={styles.progressSummary}>
                    <strong>{progressText}</strong>
                    {questRun && (
                      <span>{getLabel(catalog, 'quest_status_name', 'Quest status')}: {questRun.status}</span>
                    )}
                  </div>
                  <div style={styles.progressScroll}>
                    <section style={styles.progressSection}>
                      <h3 style={styles.progressSectionTitle}>Current standings</h3>
                      <div style={styles.progressTableWrapper}>
                        <table style={styles.progressTable}>
                          <colgroup>
                            <col style={{ width: '6rem' }} />
                            <col />
                            <col style={{ width: '7rem' }} />
                          </colgroup>
                          <thead>
                            <tr>
                              <th style={styles.progressTableHeader}>{positionHeader}</th>
                              <th style={styles.progressTableHeader}>{driverHeader}</th>
                              <th style={{ ...styles.progressTableHeader, ...styles.progressNumericHeader }}>{pointsHeader}</th>
                            </tr>
                          </thead>
                          <tbody>
                            {championshipStandings.length > 0 ? championshipStandings.map((standing, index) => (
                              <tr
                                key={standing.name}
                                style={standing.name === (player.name || 'You') ? styles.progressPlayerRow : undefined}
                              >
                                <td style={styles.progressTableCell}>{index + 1}</td>
                                <td style={styles.progressTableCell}>{standing.name}</td>
                                <td style={{ ...styles.progressTableCell, ...styles.progressNumericCell }}>{standing.points}</td>
                              </tr>
                            )) : (
                              <tr>
                                <td colSpan={3} style={styles.progressEmpty}>No results recorded yet.</td>
                              </tr>
                            )}
                          </tbody>
                        </table>
                      </div>
                    </section>
                    <section style={styles.progressSection}>
                      <h3 style={styles.progressSectionTitle}>Races</h3>
                      <div style={styles.progressTableWrapper}>
                        <table style={styles.progressTable}>
                          <colgroup>
                            <col />
                            <col style={{ width: '28%' }} />
                            <col style={{ width: '12rem' }} />
                          </colgroup>
                          <thead>
                            <tr>
                              <th style={styles.progressTableHeader}>Race</th>
                              <th style={styles.progressTableHeader}>Status</th>
                              <th style={{ ...styles.progressTableHeader, ...styles.progressActionHeader }}>Action</th>
                            </tr>
                          </thead>
                          <tbody>
                            {progressEvents.map((race) => {
                              const progress = progressByEvent[race.id];
                              const recordedResult = [...recordedResults]
                                .filter((result) => result.event_id === race.id)
                                .sort((left, right) => right.race_day - left.race_day)[0];
                              const pendingResult = [...gameState.pending_events]
                                .filter((pending) => pending.event_id === race.id)
                                .at(-1);
                              const history = progress ? undefined : [...gameState.event_history].reverse().find((entry) => entry.event_id === race.id);
                              const status = recordedResult
                                ? recordedResult.player_position > 0
                                  ? `${getLabel(catalog, 'position_name', 'Position')} ${recordedResult.player_position}`
                                  : `${getLabel(catalog, 'completed_name', 'Completed')}: DNF`
                                : progress
                                ? `${progress.status}${progress.points ? ` (${progress.points} ${getLabel(catalog, 'points_name', 'points')})` : ''}`
                                : history
                                  ? `${getLabel(catalog, 'completed_name', 'Completed')}: ${history.result || getLabel(catalog, 'recorded_name', 'Recorded')}`
                                  : pendingEventIds.has(race.id)
                                    ? getLabel(catalog, 'pending_name', 'Pending result')
                                    : getLabel(catalog, 'not_started_name', 'Not started');
                              return (
                                <tr key={race.id}>
                                  <td style={styles.progressTableCell}>
                                    {race.name}{race.quest_event_required === false ? ` (${getLabel(catalog, 'optional_name', 'optional')})` : ''}
                                  </td>
                                  <td style={styles.progressTableCell}>{status}</td>
                                  <td style={{ ...styles.progressTableCell, ...styles.progressActionCell }}>
                                    {!recordedResult && pendingResult && (
                                      <button
                                        type="button"
                                        onClick={(event) => {
                                          event.stopPropagation();
                                          setSelectedDetail(null);
                                          setResultPrompt({
                                            id: pendingResult.id,
                                            eventName: race.name,
                                            damageOptions,
                                            championship: true,
                                            previousCompetitors: recordedResults.flatMap((result) => result.competitors),
                                            championshipDrivers: editDrivers,
                                            scoringPositions: prizePositions(race),
                                            finishingPositions: Math.max(prizePositions(race), editDrivers.length),
                                            pluginEnabled: race.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race'),
                                          });
                                        }}
                                      >
                                        Enter result
                                      </button>
                                    )}
                                    {recordedResult && (
                                      <button
                                        type="button"
                                        onClick={(event) => {
                                          event.stopPropagation();
                                          setSelectedDetail(null);
                                          setResultPrompt({
                                            id: `edit:${race.id}:${recordedResult.race_day}`,
                                            eventId: race.id,
                                            raceDay: recordedResult.race_day,
                                            eventName: race.name,
                                            damageOptions,
                                            championship: true,
                                            previousCompetitors: recordedResult.competitors,
                                            championshipDrivers: editDrivers,
                                            scoringPositions: prizePositions(race),
                                            finishingPositions: Math.max(prizePositions(race), editDrivers.length),
                                            editingResult: recordedResult,
                                            pluginEnabled: false,
                                          });
                                        }}
                                      >
                                        Edit result
                                      </button>
                                    )}
                                  </td>
                                </tr>
                              );
                            })}
                          </tbody>
                        </table>
                      </div>
                    </section>
                    {questReceipts.length > 0 && (
                      <section style={styles.progressSection}>
                        <h3 style={styles.progressSectionTitle}>{getLabel(catalog, 'reward_receipts_name', 'Reward receipts')}</h3>
                        <div style={styles.progressTableWrapper}>
                          <table style={styles.progressTable}>
                            <colgroup>
                              <col />
                              <col style={{ width: '8rem' }} />
                              <col style={{ width: '8rem' }} />
                            </colgroup>
                            <thead>
                              <tr>
                                <th style={styles.progressTableHeader}>Reward</th>
                                <th style={styles.progressTableHeader}>{positionHeader}</th>
                                <th style={styles.progressTableHeader}>Level / tier</th>
                              </tr>
                            </thead>
                            <tbody>
                              {questReceipts.map((receipt) => (
                                <tr key={receipt.receipt_id}>
                                  <td style={styles.progressTableCell}>{receipt.reward_id}</td>
                                  <td style={styles.progressTableCell}>{receipt.standing ?? '—'}</td>
                                  <td style={styles.progressTableCell}>{receipt.level_or_tier || '—'}</td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      </section>
                    )}
                  </div>
                </div>
              ),
            });
          };
          return (
            <article
              key={quest.id}
              className="championship-column"
              data-championship-focus={quest.id === focusQuestId ? 'true' : undefined}
              style={{
                ...styles.championshipColumn,
                ...(pendingRequirements ? { background: 'var(--pending-background)' } : {}),
                ...(joined ? { borderColor: 'var(--warning-text)' } : {}),
              }}
              onClick={() => setSelectedDetail({
                title: quest.name,
                questId: quest.id,
                descriptionPath: '',
                hideDescription: true,
                imagePath: quest.image_path,
                body: (
                  <>
                    <ChampionshipSummary questId={quest.id} catalog={catalog} daysPerYear={gameState.days_per_year} />
                    <QuestPlanChecklist questId={quest.id} currency={currency} />
                  </>
                ),
                footer: (
                  <>
                    <span>{progressText}</span>
                  {championshipStandings.length > 0 && (
                    <div style={styles.standingsTableWrapper}>
                      <strong>Current standings</strong>
                      <table style={styles.standings}>
                        <thead>
                          <tr>
                            <th style={styles.dataTableHeader}>Pos.</th>
                            <th style={styles.dataTableHeader}>{competitorLabel}</th>
                            <th style={styles.dataTableHeader}>{scoreLabel}</th>
                          </tr>
                        </thead>
                        <tbody>
                          {championshipStandings.map((standing, index) => (
                            <tr key={standing.name}>
                              <td style={styles.dataTableCell}>{index + 1}</td>
                              <td style={styles.dataTableCell}>{standing.name}</td>
                              <td style={{ ...styles.dataTableCell, ...styles.numericCell }}>{standing.points}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                  </>
                ),
              })}
            >
              <div style={styles.championshipLogoFrame}>
                <DatasetImage
                  path={datasetImagePath(quest.id, quest.image_path)}
                  alt={quest.name}
                  style={styles.championshipLogo}
                  thumbnail={false}
                />
              </div>
              <div style={styles.championshipOrganizerFrame}>
                {achievementStars.length > 0 && (
                  <div style={styles.championshipAchievementStars} aria-label={`${achievementStars.length} championship achievement star${achievementStars.length === 1 ? '' : 's'}`}>
                    {achievementStars.map((position, index) => (
                      <span
                        key={`${quest.id}-star-${index}`}
                        title={`${position === 1 ? 'Gold' : position === 2 ? 'Silver' : 'Bronze'} championship finish`}
                        style={position === 1 ? styles.goldAchievementStar : position === 2 ? styles.silverAchievementStar : styles.bronzeAchievementStar}
                      >★</span>
                    ))}
                  </div>
                )}
                {quest.organizer_image_path ? (
                  <DatasetImage
                    path={quest.organizer_image_path}
                    alt={`${quest.name} organiser`}
                    style={styles.championshipOrganizerLogo}
                    thumbnail={false}
                  />
                ) : (
                  <span style={styles.muted}>—</span>
                )}
              </div>
              <button
                type="button"
                style={styles.championshipColumnName}
                onClick={(event) => {
                  event.stopPropagation();
                  setSelectedDetail({
                    title: quest.name,
                    questId: quest.id,
                    descriptionPath: '',
                    hideDescription: true,
                    imagePath: quest.image_path,
                    body: (
                      <>
                        <ChampionshipSummary questId={quest.id} catalog={catalog} daysPerYear={gameState.days_per_year} />
                        <QuestPlanChecklist questId={quest.id} currency={currency} />
                      </>
                    ),
                    footer: <span>{progressText}</span>,
                  });
                }}
              >
                {quest.name}
              </button>
              <div style={styles.championshipMetaRow}>
                <span style={styles.muted}>Level</span>
                <span>{quest.level ?? '—'}</span>
              </div>
              <div style={styles.championshipMetaRow}>
                <span style={styles.muted}>Required licence</span>
                <span style={styles.championshipMetaValue}>{requiredLicenseName}</span>
              </div>
              <div style={styles.championshipMetaRow}>
                <span style={styles.muted}>Status</span>
                <button
                  type="button"
                  disabled={!joined}
                  style={{
                    ...styles.championshipColumnStatus,
                    color: sponsorRequirementsPending
                      ? 'var(--warning-text)'
                      : joined ? 'var(--success-text)' : 'var(--danger-text)',
                    cursor: joined ? 'pointer' : 'default',
                  }}
                  onClick={(event) => {
                    event.stopPropagation();
                    showProgress();
                  }}
                >
                  {sponsorRequirementsPending ? 'Pending requirements' : joined ? 'Joined' : 'Not enrolled'}
                </button>
              </div>
              <div style={styles.championshipMetaRow}>
                <span style={styles.muted}>{getLabel(catalog, 'progress_name', 'Progress')}</span>
                <span style={styles.championshipMetaValue}>{progressText}</span>
              </div>
              {(() => {
                const economics = eligibility?.economics;
                if (!economics || economics.season_cost <= 0) return null;
                const seasonCost = `${currency}${Math.round(economics.season_cost).toLocaleString()}`;
                return economics.economic_ready ? (
                  <div style={styles.championshipMetaRow}>
                    <span style={styles.muted}>Season cost</span>
                    <span style={{ ...styles.championshipMetaValue, color: 'var(--success-text)' }}>
                      {seasonCost} affordable
                    </span>
                  </div>
                ) : (
                  <div
                    style={styles.championshipMetaRow}
                    title={economics.economic_reasons.join('\n')}
                  >
                    <span style={styles.muted}>Season cost</span>
                    <span style={{ ...styles.championshipMetaValue, color: 'var(--danger-text)' }}>
                      Out of reach: {economics.economic_reasons.join('; ')}
                    </span>
                  </div>
                );
              })()}
              <div style={styles.championshipColumnActions}>
                {!joined && (
                  <button
                    type="button"
                    disabled={missingRequirements.length > 0}
                    title={missingText}
                    style={{
                      ...styles.championshipJoinButton,
                      ...(missingRequirements.length > 0
                        ? { color: 'var(--muted-text)', cursor: 'not-allowed' }
                        : {}),
                    }}
                    onClick={(event) => {
                      event.stopPropagation();
                      void joinQuest(quest.id).then(setGameState).catch((error) => showMessage(String(error)));
                    }}
                  >
                    {getLabel(catalog, 'join_action_name', 'Join')}
                  </button>
                )}
                {joined && (
                  <button
                    type="button"
                    style={styles.championshipJoinButton}
                    onClick={(event) => { event.stopPropagation(); showProgress(); }}
                  >
                    {getLabel(catalog, 'progress_name', 'Progress')}
                  </button>
                )}
              </div>
            </article>
          );
        })}
        </div>
        {championships.length === 0 && (
          <section style={{ ...styles.card, gridColumn: '1 / -1' }}>
            {championshipFilter
              ? `${getLabel(catalog, 'no_matching_name', 'No matching')} ${questPlural.toLowerCase()}.`
              : `No ${questPlural.toLowerCase()} configured.`}
          </section>
        )}
      </div>
    );
  };

  return (
    <div className="game-screen" style={styles.app}>
      <style>{`
        .data-table-row:hover > td {
          background: color-mix(in srgb, var(--surface-background) 88%, white) !important;
        }
        .championship-column:hover {
          border-color: var(--control-border) !important;
        }
        .dashboard-career-pulse[role='button']:focus-visible {
          outline: 2px solid var(--link-text);
          outline-offset: 2px;
        }
        .data-table-row button:hover .market-item-name {
          color: var(--market-item-name-hover) !important;
        }
        .data-table-row button:hover .market-unavailable-name {
          color: var(--market-item-name-unavailable-hover) !important;
        }
      `}</style>
      <header style={styles.header}>
        <div style={styles.headerMain}>
          <h1>{applicationTitle}</h1>
          <div style={styles.headerStatus}>
            <span style={styles.headerDateBudget}>
              <span style={styles.headerDay}>{formatHeaderDay(gameState.current_day)}</span>
              <span style={{ ...styles.headerMoney, ...(budget < 0 ? styles.headerMoneyNegative : {}) }}>
                {currency}{budget.toLocaleString()}
              </span>
            </span>
            <span style={styles.headerCredXp}>
              <span style={styles.headerCred}>Cred: {Math.floor(getCharacteristic(player, 'charisma'))}</span>
              <span style={styles.headerXp}>{Math.floor(getCharacteristic(player, 'xp'))} {xpLabel}</span>
            </span>
            {(() => {
              const stamina = getCharacteristic(player, recoveryCharacteristicId);
              const definition = catalog.player_characteristics.find((entry) => entry.id === recoveryCharacteristicId);
              const minimum = definition && Number.isFinite(definition.min_value) ? definition.min_value : 0;
              const maximum = definition && Number.isFinite(definition.max_value) ? definition.max_value : 100;
              const percentage = Math.max(0, Math.min(100, ((stamina - minimum) / Math.max(1, maximum - minimum)) * 100));
              return (
                <span style={styles.headerStamina} title="Current stamina">
                  <span>Stamina: {Math.round(stamina)}</span>
                  <span style={styles.headerStaminaTrack}>
                    <span style={{
                      ...styles.headerStaminaFill,
                      width: `${percentage}%`,
                      background: percentage > 60 ? 'var(--progress-high)' : percentage > 30 ? 'var(--progress-medium)' : 'var(--progress-low)',
                    }} />
                  </span>
                </span>
              );
            })()}
          </div>
        </div>
        <div style={styles.headerActions}>
          {speeds.map((speed) => (
            <button
              key={speed}
              title={speed}
              aria-label={speed}
              style={{
                ...styles.speedButton,
                outline: gameState.time_speed === speed ? '2px solid var(--primary-accent)' : 'none',
                outlineOffset: gameState.time_speed === speed ? 1 : 0,
                boxShadow: gameState.time_speed === speed ? '0 0 0 2px color-mix(in srgb, var(--primary-accent) 25%, transparent)' : 'none',
              }}
              onClick={() => setTimeSpeed(speed).then(setGameState)}
            >
              <img
              src={defaultSpeedIcons[speed]}
              alt={speed}
              style={styles.headerIcon}
              />
            </button>
          ))}
          <button
            title="Save"
            aria-label="Save"
            style={styles.headerButton}
            onClick={() => void openSaveModal('save')}
          >
            <img src={defaultHeaderIcons.save_icon} alt="" style={styles.headerIcon} />
          </button>
          <button
            title="Load"
            aria-label="Load"
            style={styles.headerButton}
            onClick={() => void openSaveModal('load')}
          >
            <img src={defaultHeaderIcons.load_icon} alt="" style={styles.headerIcon} />
          </button>
          <button
            title="Settings"
            aria-label="Settings"
            style={styles.headerButton}
            onClick={openConfig}
          >
            <img src={defaultHeaderIcons.settings_icon} alt="" style={styles.headerIcon} />
          </button>
          <button
            title="Exit"
            aria-label="Exit"
            style={styles.exitButton}
            onClick={() => setConfirmation({
              title: 'Exit game?',
              message: 'Are you sure you want to exit the game?',
              confirmLabel: 'Exit',
              secondaryLabel: 'Back to main',
              onSecondary: () => {
                setConfirmation(null);
                setGameState(null);
              },
              onConfirm: () => void getCurrentWindow().close(),
            })}
          >
            <img src={defaultHeaderIcons.exit_icon} alt="" style={styles.headerIcon} />
          </button>
        </div>
      </header>
      {message && (
        <div
          style={messageIsWarning ? styles.warningBanner : styles.banner}
          onClick={() => showMessage('')}
           role="alert"
        >
          {message}
        </div>
      )}
      <nav style={styles.nav}>
        {([
          ['dashboard', 'Dashboard'],
          ['inventory', inventoryName],
          ['dealer', dealerName],
          ['events', eventPlural],
          ['championships', questPlural],
          ['activities', getLabel(catalog, 'activity_name', 'Activities') ],
          ...(hasCompanion ? [['companions', companionTabName] as const] : []),
        ] as const).map(([key, title]) => (
          <button
            key={key}
            style={key === tab
              ? { ...styles.navTab, ...styles.selectedTab, ...(key === 'dashboard' ? styles.dashboardTab : {}) }
              : { ...styles.navTab, ...(key === 'dashboard' ? styles.dashboardTab : {}) }}
            onClick={() => {
              if (key === 'inventory') setInventoryTab(inventoryTabs[0]?.id || '');
              setTab(key);
              if (showHints) {
                const hintKey = seenHintKey(gameState.dataset_path, key);
                try {
                  if (localStorage.getItem(hintKey) !== 'true' && tabHints[key]) {
                    markHintSeen(gameState.dataset_path, key);
                    setTutorialHint(tabHints[key]);
                  }
                } catch {
                  if (tabHints[key]) setTutorialHint(tabHints[key]);
                }
              }
            }}
          >
            {tabIcon(key) ? <img src={tabIcon(key)} alt="" style={styles.tabIcon} /> : title}
          </button>
        ))}
      </nav>
      <main style={styles.main}>
        {tab === 'dashboard' && renderDashboard()}
        {tab === 'inventory' && renderInventory()}
        {tab === 'dealer' && renderDealer()}
        {tab === 'events' && renderEvents()}
        {tab === 'championships' && renderChampionships()}
        {tab === 'activities' && renderActivities()}
        {tab === 'companions' && hasCompanion && renderCompanions()}
      </main>
      {eventLogOpen && (
        <EventLogModal
          entries={gameState.event_log || []}
          formatDay={formatGameDay}
          onClose={() => setEventLogOpen(false)}
        />
      )}
      {profileOpen && (
        <div style={styles.modalOverlay} onClick={() => setProfileOpen(false)}>
          <section style={styles.modal} onClick={(event) => event.stopPropagation()}>
            <h2>Edit player profile</h2>
            <label style={styles.toolbarLabel}>
              Player name
              <input
                value={profileName}
                maxLength={80}
                onChange={(event) => setProfileName(event.target.value)}
              />
            </label>
            <label style={styles.toolbarLabel}>
              Player image
              <input
                type="file"
                accept="image/*"
                onChange={(event) => {
                  const file = event.target.files?.[0];
                  if (!file) return;
                  if (file.size > 2 * 1024 * 1024) {
                    setProfileError('Choose an image no larger than 2 MB.');
                    return;
                  }
                  const reader = new FileReader();
                  reader.onload = () => setProfileImage(String(reader.result));
                  reader.onerror = () => setProfileError('The selected image could not be read.');
                  reader.readAsDataURL(file);
                }}
              />
            </label>
            <p style={styles.muted}>Leave the image unchanged to keep the current portrait. Clearing it restores the grey default.</p>
            {profileImage && <img src={profileImage} alt="Player preview" style={styles.dashboardImage} />}
            {profileError && <p role="alert" style={styles.error}>{profileError}</p>}
            <div style={styles.actions}>
              <button type="button" onClick={() => setProfileImage(null)}>Use grey default</button>
              <button
                type="button"
                onClick={() => void (async () => {
                  try {
                    const updated = await updatePlayerProfile(profileName, profileImage);
                    setGameState(updated);
                    setProfileOpen(false);
                  } catch (error) {
                    setProfileError(String(error));
                  }
                })()}
              >
                Save profile
              </button>
              <button className="danger-ghost" type="button" onClick={() => setProfileOpen(false)}>Cancel</button>
            </div>
          </section>
        </div>
      )}
      <AlertModal
        alerts={gameState.pending_alerts}
        onDismiss={handleAlertDismiss}
        onConfigure={openConfig}
      />
      {gameState.player.dead && (
        <div style={styles.gameOverOverlay} role="dialog" aria-modal="true">
          <div style={styles.gameOverPanel}>
            <h1>Game Over</h1>
            <p>The debt collectors have claimed what was left of your racing career.</p>
            <p>Your budget stayed below zero for a full week.</p>
            <button
              type="button"
              style={styles.gameOverButton}
              onClick={() => {
                setGameState(null);
                setEditorDatasetPath(null);
                setIntroVisible(false);
                setConfirmation(null);
                setMessage('');
                setMessageIsWarning(false);
              }}
            >
              Return to Start Game
            </button>
          </div>
        </div>
      )}
      <ConfigModal
        isOpen={configOpen}
        currentPath={gameState.dataset_path}
        gameDirectory={gameDirectory}
        resultsDirectory={resultsDirectory}
        onClose={() => setConfigOpen(false)}
        popupCategories={gameState.popup_categories}
        onPopupCategoriesChange={async (categories) => setGameState(await setPopupCategories(categories))}
        showHints={showHints}
        onShowHintsChange={setShowHints}
        debugMode={debugMode}
        onDebugModeChange={setDebugMode}
        fullscreen={fullscreen}
        onFullscreenChange={async (nextFullscreen) => {
          await getCurrentWindow().setFullscreen(nextFullscreen);
          setFullscreen(nextFullscreen);
        }}
        windowWidth={windowWidth}
        windowHeight={windowHeight}
        onWindowSizeChange={async (width, height) => {
          await getCurrentWindow().setSize(new LogicalSize(width, height));
          setWindowWidth(width);
          setWindowHeight(height);
        }}
        onGameDirectoryChange={setGameDirectory}
        onResultsDirectoryChange={setResultsDirectory}
      />
      {saveModal && (
        <SaveSlotsModal
          mode={saveModal}
          slots={saveSlots}
          onClose={() => setSaveModal(null)}
          onSave={async (slot) => {
            const path = await saveGameAs(slot);
            setSaveSlots(await listSaveSlots(gameState.dataset_path));
            setSaveModal(null);
            setFeedback({ title: 'Game saved', message: `Game saved to ${path}.` });
          }}
          onLoad={async (slot) => {
            const loaded = await loadGameFrom(gameState.dataset_path, slot);
            await applyLoadedState(loaded);
            setSaveModal(null);
            setFeedback({ title: 'Game loaded', message: `Save slot '${slot}' has been loaded.` });
          }}
          onMigrate={async (slot) => {
            const loaded = await migrateSaveGameFrom(gameState.dataset_path, slot);
            await applyLoadedState(loaded);
            setSaveModal(null);
            setFeedback({ title: 'Save migrated', message: `Save slot '${slot}' was migrated and loaded.` });
          }}
          onLoadAtOwnRisk={async (slot) => {
            const loaded = await loadSaveGameAtOwnRisk(gameState.dataset_path, slot);
            await applyLoadedState(loaded);
            setSaveModal(null);
            setFeedback({
              title: 'Save loaded at your own risk',
              message: `Save slot '${slot}' was loaded without matching the dataset revision. Future results may differ.`,
            });
          }}
          onDelete={async (slot) => {
            await deleteSaveSlot(gameState.dataset_path, slot);
            setSaveSlots(await listSaveSlots(gameState.dataset_path));
          }}
          onExport={async (slot) => {
            const destination = await chooseSaveExportPath(`${slot}.db`);
            if (!destination) return;
            const path = await exportSaveGame(gameState.dataset_path, slot, destination);
            setFeedback({ title: 'Save exported', message: `Save exported to ${path}.` });
          }}
          onImport={async () => {
            const source = await selectSaveFile();
            if (!source) return;
            const defaultName = source.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') || 'imported-save';
            const importedName = window.prompt('Name for the imported save slot:', defaultName)?.trim();
            if (!importedName) return;
            if (saveSlots.some((save) => save.name === importedName) &&
                !window.confirm(`Save slot '${importedName}' already exists. Replace it?`)) return;
            const path = await importSaveGame(gameState.dataset_path, source, importedName);
            setSaveSlots(await listSaveSlots(gameState.dataset_path));
            setFeedback({ title: 'Save imported', message: `Save imported to ${path}.` });
          }}
        />
      )}
      {selectedDetail && (
        <DetailModal
          title={selectedDetail.title}
          descriptionPath={selectedDetail.descriptionPath}
          imagePath={selectedDetail.imagePath}
          preferDescriptionImages={selectedDetail.preferDescriptionImages}
          hideDescription={selectedDetail.hideDescription}
          questId={selectedDetail.questId}
          gameState={selectedDetail.questId ? gameState : undefined}
          body={selectedDetail.body}
          message={detailMessage}
          onClose={() => {
            setSelectedDetail(null);
            setDetailMessage('');
          }}
        >
          {selectedDetail.footer}
          {selectedDetail.questId && renderQuestJoinButton(selectedDetail.questId)}
          <button
            className={selectedDetail.closeLabel === 'Cancel' ? 'danger-ghost' : undefined}
            onClick={() => {
              setSelectedDetail(null);
              setDetailMessage('');
            }}
          >{selectedDetail.closeLabel || 'Close'}</button>
        </DetailModal>
      )}
      {rentalEventId && (() => {
        const event = catalog.events.find((entry) => entry.id === rentalEventId);
        if (!event) return null;
        return (
          <RentalModal
            eventName={event.name}
            currency={currency}
            cars={rentalCarsFor(event)}
            onClose={() => setRentalEventId(null)}
            onRent={async (objectId) => {
              if (event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race')) {
                const carName = catalog.objects.find((entry) => entry.id === objectId)?.name || objectId;
                let html = '';
                try {
                  html = gtr2InstructionsHtml(
                    await loadDatasetText(`html/${event.id}_gtr2.html`),
                    event,
                    carName,
                  );
                } catch {
                  html = gtr2DefaultInstructions(event, carName);
                }
                setRentalEventId(null);
                setGtr2Instructions({ event, objectId, html, rented: true });
                return;
              }
              const nextState = await rentEvent(objectId, event.id);
              setGameState(nextState);
              setRentalEventId(null);
              setSelectedDetail(null);
              const matchingPending = nextState.pending_events
                .filter((entry) => entry.event_id === event.id && entry.object_id === objectId);
              const pending = matchingPending[matchingPending.length - 1];
              if (pending) {
                setResultPrompt({
                  id: pending.id,
                  eventName: event.name,
                  damageOptions,
                  championship: Boolean(event.quest_id),
                  pluginEnabled: event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'race'),
                });
              }
            }}
          />
        );
      })()}
      {gtr2Instructions && (
        <div style={styles.overlay} onClick={() => setGtr2Instructions(null)}>
          <section
            style={styles.gtr2InstructionsModal}
            role="dialog"
            aria-modal="true"
            aria-labelledby="gtr2-instructions-title"
            onClick={(event) => event.stopPropagation()}
          >
            <div style={styles.pluginHeader}>
              <span>Race plugin</span>
              <strong>Before you continue</strong>
            </div>
            <h2 id="gtr2-instructions-title">GTR2 instructions: {gtr2Instructions.event.name}</h2>
            <div dangerouslySetInnerHTML={{ __html: gtr2Instructions.html }} />
            <button type="button" onClick={() => {
              const { event, objectId, rented } = gtr2Instructions;
              setGtr2Instructions(null);
              void (rented
                ? rentEvent(objectId, event.id).then(async (nextState) => {
                  setGameState(nextState);
                  const pending = nextState.pending_events
                    .filter((entry) => entry.event_id === event.id && entry.object_id === objectId)
                    .at(-1);
                  if (pending) setResultPrompt({
                    id: pending.id,
                    eventName: event.name,
                    damageOptions,
                    championship: Boolean(event.quest_id),
                    pluginEnabled: true,
                  });
                })
                : enterEvent(objectId, event.id).then(async (nextState) => {
                  setGameState(nextState);
                  const pending = nextState.pending_events
                    .filter((entry) => entry.event_id === event.id && entry.object_id === objectId)
                    .at(-1);
                  if (!pending) return;
                  if (event.tags.split(';').some((tag) => tag.trim().toLowerCase() === 'social')) {
                    await submitEventResult(pending.id, 'success', 'none');
                    setGameState(await getGameState());
                    setFeedback({ title: 'Event entered', message: `${event.name} completed. No result was required.` });
                    return;
                  }
                  setResultPrompt({
                    id: pending.id,
                    eventName: event.name,
                    damageOptions,
                    championship: Boolean(event.quest_id),
                    pluginEnabled: true,
                  });
                })
              ).catch((error: unknown) => setDetailMessage(String(error)));
            }}>Continue</button>
          </section>
        </div>
      )}
      {resultPrompt && (
        <ResultPromptModal
          eventName={resultPrompt.eventName}
          damageOptions={resultPrompt.damageOptions}
          championship={resultPrompt.championship}
          previousCompetitors={resultPrompt.previousCompetitors}
          championshipDrivers={resultPrompt.championshipDrivers}
          scoringPositions={resultPrompt.scoringPositions}
          pluginEnabled={resultPrompt.pluginEnabled}
          editingResult={resultPrompt.editingResult}
          competitorLabel={competitorLabel}
          competitorPluralLabel={getLabel(catalog, 'competitor_plural', 'Competitors')}
          onClose={closeResultPrompt}
          onOpenPlugin={async () => autodetectRaceResultsPlugin(resultPrompt.id)}
          onAutodetectPlugin={async (resultsFile) =>
            autodetectRaceResultsPlugin(resultPrompt.id, resultsFile)
          }
          onChooseResultFile={async () => selectRaceResultsFile(resultsDirectory)}
          onSubmitPlugin={async (pluginResponse) => {
            const eventResult = await submitEventResult(
              resultPrompt.id,
              pluginResponse.result,
              pluginResponse.damage_type,
              pluginResponse.player_position || undefined,
              pluginResponse.competitors,
              pluginResponse,
              pluginResponse.pole_position,
            );
            setResultPrompt(null);
            setGameState(await getGameState());
            setFeedback({
              title: pluginResponse.player_position === 1
                ? 'Victory!'
                : pluginResponse.player_position > 0 && pluginResponse.player_position <= 3
                  ? 'Podium finish!'
                  : 'Race result recorded',
              message: [
                `Finishing position: ${pluginResponse.player_position > 0 ? pluginResponse.player_position : 'Not classified'}`,
                `Pole position: ${pluginResponse.pole_position ? 'Yes' : 'No'}`,
                `Rewards: ${eventResult.reward_awarded.toLocaleString()} budget; ${eventResult.charisma_reward_awarded.toLocaleString()} paddock cred`,
                eventResult.message,
              ].join('\n'),
            });
          }}
          onSubmit={async (result, damageType) => {
            const eventResult = await submitEventResult(resultPrompt.id, result, damageType, undefined, [], undefined, false);
            setResultPrompt(null);
            setGameState(await getGameState());
            setFeedback({
              title: 'Event finished',
              message: eventResult.message,
            });
          }}
          onEditChampionship={async (playerPosition, competitors, polePosition) => {
            if (!resultPrompt.eventId || resultPrompt.raceDay === undefined) {
              throw new Error('The race result identity is unavailable');
            }
            const nextState = await editChampionshipResult(
              resultPrompt.eventId,
              resultPrompt.raceDay,
              playerPosition,
              competitors,
              polePosition,
            );
            setResultPrompt(null);
            setGameState(nextState);
            setFeedback({ title: `${questName} result updated`, message: 'The recorded race result was updated.' });
          }}
          onSubmitChampionship={async (
            result: string,
            damageType: string,
            playerPosition: number,
            competitors: ChampionshipCompetitor[],
            polePosition: boolean,
          ) => {
            const recordedEntry = gameState.pending_events.find((entry) => entry.id === resultPrompt.id);
            const eventResult = await submitEventResult(
              resultPrompt.id,
              result,
              damageType,
              playerPosition,
              competitors,
              undefined,
              polePosition,
            );
            setResultPrompt(null);
            setGameState(await getGameState());
            setFeedback({
              title: playerPosition === 1
                ? `${questName} victory!`
                : playerPosition > 0 && playerPosition <= 3
                  ? `${questName} podium!`
                  : `${questName} result recorded`,
              message: `Your finishing position: ${
                playerPosition > 0 ? playerPosition : 'Not classified'
              }.\n\n${eventResult.message}`,
              action: recordedEntry ? {
                label: 'Edit result',
                onClick: () => {
                  setFeedback(null);
                  setResultPrompt({
                    id: `edit:${resultPrompt.id}`,
                    eventId: catalog.events.find((event) => event.id === recordedEntry.event_id)?.id,
                    raceDay: recordedEntry.entered_day,
                    eventName: resultPrompt.eventName,
                    damageOptions,
                    championship: true,
                    previousCompetitors: competitors,
                    championshipDrivers: [],
                    scoringPositions: resultPrompt.scoringPositions,
                    finishingPositions: resultPrompt.finishingPositions,
                    editingResult: {
                      event_id: recordedEntry.event_id,
                      race_day: recordedEntry.entered_day,
                      player_position: playerPosition,
                      competitors,
                    },
                    pluginEnabled: false,
                  });
                },
              } : undefined,
            });
          }}
        />
      )}
      {feedback && (
        <FeedbackModal
          title={feedback.title}
          message={feedback.message}
          action={feedback.action}
          onClose={() => setFeedback(null)}
        />
      )}
      {introVisible && (
        <IntroPlugin
          onClose={() => {
            setIntroVisible(false);
            showWelcomeHint();
          }}
          datasetPath={gameState?.dataset_path || ''}
        />
      )}
      {tutorialHint && (
        <TutorialHint
          hint={tutorialHint}
          onContinue={continueHint}
          onSkipHints={skipHints}
          onOpenRequirements={tutorialHint.showRequirementsButton
            ? () => setRequirementsOpen(true)
            : undefined}
        />
      )}
      {requirementsOpen && (
        <RequirementsModal onClose={() => setRequirementsOpen(false)} />
      )}
      {sponsorNegotiation && (
        <SponsorNegotiationModal
          initialState={sponsorNegotiation}
          playerName={player.name}
          daysPerYear={gameState.days_per_year}
          currentDay={gameState.current_day}
          calendarLabels={catalog.labels.values}
          sponsorLogoPath={sponsors.find((sponsor) => sponsor.id === sponsorNegotiation.sponsor_id)?.logo_image_path}
          onGameState={setGameState}
          onClose={() => setSponsorNegotiation(null)}
        />
      )}
      {quizExam && (
        <QuizExamModal
          licenceName={quizExam.object.name}
          objectId={quizExam.object.id}
          set={quizExam.set}
          questionCount={quizExam.questionCount}
          passThreshold={quizExam.passThreshold}
          secondsPerQuestion={quizExam.seconds}
          hasPractical={quizExam.practicalLevel !== undefined}
          feeLabel={`${currency}${quizExam.object.license_fee > 0 ? quizExam.object.license_fee : quizExam.object.price}`}
          onAttemptComplete={submitQuizAttempt}
          onClose={() => setQuizExam(null)}
        />
      )}
      {licenceExplain && (
        <ConfirmModal
          title={`Two-part exam for ${licenceExplain.object.name}`}
          message={
            `Part 1 - theory: ${licenceExplain.gate.questionCount} questions, `
            + `at least ${licenceExplain.gate.passThreshold} correct, `
            + `${licenceExplain.gate.seconds} seconds each.\n\n`
            + `Part 2 - practical: a corner-timing drive - reach the finish `
            + `line to pass.\n\n`
            + `The sitting costs ${currency}${licenceExplain.object.license_fee > 0 ? licenceExplain.object.license_fee : licenceExplain.object.price} `
            + `whether the exam is passed or not.`
          }
          confirmLabel="Start theory exam"
          onConfirm={() => {
            const gate = licenceExplain.gate;
            setLicenceExplain(null);
            setQuizExam({
              object: licenceExplain.object,
              set: gate.set,
              questionCount: gate.questionCount,
              passThreshold: gate.passThreshold,
              seconds: gate.seconds,
              practicalLevel: licenceExplain.practicalLevel,
            });
          }}
          onCancel={() => setLicenceExplain(null)}
        />
      )}
      {licencePractical && (
        <LicencePracticalModal
          licenceName={licencePractical.name}
          level={licencePractical.level}
          onFinish={async (passed) => {
            // the final submission: the sitting fee is charged here and the
            // licence is only issued when the practical was passed
            setLicencePractical(null);
            setGameState(await submitLicenceExam(licencePractical.objectId, passed));
            setSelectedDetail(null);
          }}
          onClose={() => setLicencePractical(null)}
        />
      )}
      {confirmation && (
        <ConfirmModal
          title={confirmation.title}
          message={confirmation.message}
          confirmLabel={confirmation.confirmLabel}
          secondaryLabel={confirmation.secondaryLabel}
          onSecondary={confirmation.onSecondary}
          onConfirm={confirmation.onConfirm}
          onCancel={() => setConfirmation(null)}
        />
      )}
      {encounter && (
        <FightModal
          encounter={encounter}
          catalog={catalog}
          inventory={player.inventory}
          onAction={async (actionId) => {
            try {
              const nextEncounter = await resolveEncounterTurn(actionId);
              const nextState = await getGameState();
              setGameState(nextState);
              setEncounter(nextEncounter);
            } catch (error) {
              showMessage(String(error));
            }
          }}
          onClose={() => setEncounter(null)}
        />
      )}
    </div>
  );
};

const QuestPlanChecklist: React.FC<{ questId: string; currency: string }> = ({ questId, currency }) => {
  const [plan, setPlan] = useState<QuestEntryPlan | null>(null);
  const [error, setError] = useState('');

  useEffect(() => {
    let cancelled = false;
    setPlan(null);
    setError('');
    getQuestEntryPlan(questId)
      .then((loaded) => { if (!cancelled) setPlan(loaded); })
      .catch((reason) => { if (!cancelled) setError(String(reason)); });
    return () => { cancelled = true; };
  }, [questId]);

  if (error) return <p style={styles.muted}>Season plan unavailable: {error}</p>;
  if (!plan) return <p style={styles.muted}>Calculating season plan...</p>;
  const firstEvent = plan.events[0];
  const economics = plan.eligibility?.economics;
  return (
    <div style={styles.questPlan}>
      <h3 style={styles.questPlanTitle}>Season plan checklist</h3>
      <p style={plan.first_event_ready ? styles.questPlanReady : styles.questPlanBlocked}>
        {plan.first_event_ready
          ? 'Ready to enter the next event'
          : 'Not ready for the next event yet'}
      </p>
      {plan.readiness_reasons.length > 0 && (
        <ul style={styles.questPlanList}>
          {plan.readiness_reasons.map((reason, index) => (
            <li key={index} style={styles.questPlanItem}>{reason}</li>
          ))}
        </ul>
      )}
      {economics && economics.season_cost > 0 && (
        <p style={styles.questPlanItem}>
          Season cost {currency}{Math.round(economics.season_cost).toLocaleString()}
          {' '}· budget {currency}{Math.round(economics.budget).toLocaleString()}
          {' '}· sponsorship {currency}{Math.round(economics.sponsor_support).toLocaleString()}
          {economics.accident_cost > 0 && ` · accident costs ${currency}${Math.round(economics.accident_cost).toLocaleString()}`}
          {economics.waste_cost > 0 && ` · off-path spending ${currency}${Math.round(economics.waste_cost).toLocaleString()}`}
        </p>
      )}
      {firstEvent && (
        <>
          <p style={styles.questPlanItem}>
            Next event: <strong>{firstEvent.name}</strong> (day {firstEvent.next_day})
            {firstEvent.preparations.length > 0 && ' · preparations:'}
          </p>
          {firstEvent.preparations.map((preparation, index) => (
            <div key={index} style={styles.questPlanItem}>
              <strong>{preparation.selection_name}</strong>
              {preparation.purchases.map((purchase) => (
                <div key={purchase.object_id}>
                  {purchase.name} — {currency}{Math.round(purchase.cost).toLocaleString()}
                </div>
              ))}
              {preparation.blockers.length > 0 && (
                <div style={styles.questPlanBlocked}>{preparation.blockers.join(' · ')}</div>
              )}
            </div>
          ))}
        </>
      )}
      {plan.first_event_budget_shortfall > 0 && (
        <p style={styles.questPlanBlocked}>
          Budget shortfall for the first event: {currency}{Math.round(plan.first_event_budget_shortfall).toLocaleString()}
        </p>
      )}
    </div>
  );
};

// engine mirror: a championship round scores points unless points_awarded opts out
const roundAwardsPoints = (
  catalog: GameCatalog,
  eventId: string,
  questId?: string,
) => {
  const round = catalog.championship_rounds?.find((entry) =>
    entry.event_id === eventId && (!questId || entry.championship_id === questId));
  if (!round) return true;
  return !['', 'no', 'false', '0', 'n'].includes(round.points_awarded.trim().toLowerCase());
};

const ordinalSuffix = (value: number): string => {
  const remainder100 = value % 100;
  if (remainder100 >= 11 && remainder100 <= 13) return `${value}th`;
  switch (value % 10) {
    case 1: return `${value}st`;
    case 2: return `${value}nd`;
    case 3: return `${value}rd`;
    default: return `${value}th`;
  }
};

// simple championship brief shown instead of the long description page:
// licence requirement, points per race, and the day-by-track schedule
const ChampionshipSummary: React.FC<{
  questId: string;
  catalog: GameCatalog;
  daysPerYear: number;
}> = ({ questId, catalog, daysPerYear }) => {
  const quest = catalog.quests.find((entry) => entry.id === questId);
  if (!quest) return null;
  const events = catalog.events
    .filter((event) => event.quest_id === questId)
    .sort((left, right) => left.day_of_year - right.day_of_year);
  const scoring = events.filter((event) => roundAwardsPoints(catalog, event.id, questId));
  const maximumPoints = quest.success_points > 0 ? quest.success_points : Math.max(1, scoring.length);
  const scoringPlaces = scoring.reduce((highest, event) => {
    const places = event.position_rewards.split(';')
      .map((entry) => Number(entry.split(':')[0]?.trim()))
      .filter((value) => Number.isInteger(value) && value > 0);
    return Math.max(highest, places.length > 0 ? Math.max(...places) : 1);
  }, 1);
  const pointsLine = Array.from({ length: scoringPlaces }, (_, index) => index + 1)
    .map((position) => `${ordinalSuffix(position)}: ${Math.max(1, maximumPoints - position + 1)}`)
    .join(' · ');
  const licence = catalog.objects.find((object) => object.id === quest.required_license_id);
  return (
    <div style={styles.championshipBrief}>
      <h3 style={styles.championshipBriefTitle}>Championship brief</h3>
      <p style={styles.championshipBriefRow}>
        <strong>Licence:</strong> {licence?.name?.trim() || 'none required'}
      </p>
      <p style={styles.championshipBriefRow}>
        <strong>Points per race:</strong> {pointsLine}
        {quest.pole_points && quest.pole_points > 0 ? ` · pole: ${quest.pole_points}` : ''}
        <span style={styles.championshipBriefNote}> · test days and preludes do not score</span>
      </p>
      <p style={styles.championshipBriefRow}><strong>Schedule:</strong></p>
      <ul style={styles.championshipBriefSchedule}>
        {events.map((event) => (
          <li key={event.id}>
            {`${formatCalendarDay(event.day_of_year, daysPerYear, catalog.labels.values)}`
              + ` — ${event.venue_name?.trim() || event.name}`
              + `${event.tags.split(';').map((tag) => tag.trim()).includes('test_day') ? ' (test day)' : ''}`}
          </li>
        ))}
      </ul>
    </div>
  );
};

const styles: Record<string, React.CSSProperties> = {
  championshipBrief: { display: 'grid', gap: '0.35rem', padding: '0.9rem 1rem', border: '1px solid var(--surface-border)', borderRadius: 10, background: 'var(--surface-background)' },
  championshipBriefTitle: { margin: 0, fontSize: '1rem', textTransform: 'uppercase', letterSpacing: '0.06em' },
  championshipBriefRow: { margin: 0 },
  championshipBriefNote: { color: 'var(--subtle-text)' },
  championshipBriefSchedule: { margin: 0, paddingLeft: '1.2rem' },
  questPlan: { display: 'grid', gap: '0.5rem', padding: '0.9rem 1rem', border: '1px solid var(--surface-border)', borderRadius: 10, background: 'var(--surface-background)' },
  questPlanTitle: { margin: 0 },
  questPlanReady: { margin: 0, color: 'var(--success-text)', fontWeight: 700 },
  questPlanBlocked: { margin: 0, color: 'var(--warning-text)' },
  questPlanList: { margin: 0, paddingLeft: '1.2rem' },
  questPlanItem: { margin: 0 },
  managerOfferIdentity: { display: 'flex', alignItems: 'center', gap: '0.75rem', minWidth: 0 },
  managerOfferValue: { display: 'block', color: 'var(--muted-text)', fontSize: '0.85rem' },
  companionImage: {
    width: '100%',
    maxHeight: 160,
    objectFit: 'contain',
    objectPosition: 'center',
    borderRadius: 8,
    background: 'var(--app-background)',
    marginBottom: '0.5rem',
  },
  serviceReadyButton: {
    minWidth: '5.5rem',
    background: 'var(--success-text)',
    borderColor: 'var(--success-text)',
    color: 'var(--app-background)',
    cursor: 'default',
  },
  serviceRequiredButton: {
    minWidth: '5.5rem',
    background: 'var(--danger-text)',
    borderColor: 'var(--danger-text)',
    color: 'var(--app-background)',
    fontWeight: 700,
  },  managerOfferLogo: {
    flex: '0 0 auto',
    width: '180px',
    height: '51px',
    aspectRatio: '512 / 144',
    objectFit: 'contain',
    objectPosition: 'center',
    padding: '2px',
    background: 'var(--app-background)',
    border: '1px solid var(--surface-border)',
    borderRadius: 4,
  },
  managerOfferLogoFallback: {
    flex: '0 0 auto',
    display: 'grid',
    placeItems: 'center',
    width: '180px',
    height: '51px',
    aspectRatio: '512 / 144',
    color: 'var(--muted-text)',
    fontSize: '1.2rem',
    fontWeight: 700,
    background: 'var(--app-background)',
    border: '1px solid var(--surface-border)',
    borderRadius: 4,
  },
  gameOverOverlay: { position: 'fixed', inset: 0, zIndex: 1000, display: 'grid', placeItems: 'center', background: 'rgba(0, 0, 0, 0.82)', padding: '2rem' },
  gameOverPanel: { maxWidth: '32rem', width: 'min(32rem, 92vw)', padding: '2rem', textAlign: 'center', background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '14px', boxShadow: '0 18px 45px var(--modal-overlay)' },
  overlay: { position: 'fixed', inset: 0, zIndex: 2100, display: 'grid', placeItems: 'center', padding: '1rem', background: 'var(--modal-overlay)', backdropFilter: 'blur(4px)' },
  modalOverlay: { position: 'fixed', inset: 0, zIndex: 2100, display: 'grid', placeItems: 'center', padding: '1rem', background: 'var(--modal-overlay)' },
  modal: { width: 'min(520px, 94vw)', display: 'grid', gap: '1rem', padding: '1.5rem', background: 'var(--surface-background)', border: '1px solid var(--control-border)', borderRadius: '10px', boxShadow: '0 24px 60px var(--modal-overlay-dark)' },
  gtr2InstructionsModal: { width: 'min(760px, 94vw)', maxHeight: '90vh', overflowY: 'auto', padding: '1.5rem', background: 'var(--surface-background)', border: '1px solid var(--control-border)', borderRadius: '10px', color: 'var(--primary-text)', boxShadow: '0 24px 60px var(--modal-overlay-dark)' },
  gameOverButton: { marginTop: '1rem', padding: '0.7rem 1.1rem', border: 'none', borderRadius: '6px', background: 'var(--primary-accent)', color: 'var(--white-text)', fontWeight: 700, cursor: 'pointer' },
  app: { height: '100vh', boxSizing: 'border-box', display: 'flex', flexDirection: 'column', overflow: 'hidden', padding: '1.5rem', background: 'var(--app-background)', color: 'var(--primary-text)', fontFamily: 'sans-serif' },
  loading: { minHeight: '100vh', display: 'grid', placeItems: 'center', background: 'var(--app-background)', color: 'var(--primary-text)' },
  startup: { minHeight: '100vh', display: 'grid', placeItems: 'center', padding: '1.5rem', boxSizing: 'border-box', background: 'var(--app-background)', color: 'var(--primary-text)' },
  startupCard: { width: 'min(680px, 94vw)', padding: '2rem', background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '14px', boxShadow: '0 18px 45px var(--modal-overlay)' },
  startupChoices: { display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: '1rem', marginTop: '1.5rem' },
  startupChoice: { display: 'flex', flexDirection: 'column', gap: '0.6rem', minHeight: 140, padding: '1.25rem', textAlign: 'left', border: '1px solid var(--control-border)', borderRadius: '10px', background: 'var(--control-background)', color: 'var(--primary-text)', cursor: 'pointer' },
  startupSlots: { display: 'grid', gap: '0.5rem', marginTop: '1.5rem', paddingTop: '1rem', borderTop: '1px solid var(--surface-border)' },
  saveSlotButton: { padding: '0.8rem 1rem', textAlign: 'left', cursor: 'pointer' },
  speedButton: {
    width: 40,
    height: 36,
    padding: 0,
    marginLeft: 4,
    border: 'none',
    borderRadius: 4,
    background: 'transparent',
    color: 'var(--dark-text)',
    cursor: 'pointer',
  },
  headerActions: { display: 'flex', alignItems: 'center', gap: 4 },
  headerButton: {
    width: 40,
    height: 36,
    padding: 0,
    marginLeft: 4,
    border: 'none',
    borderRadius: 4,
    background: 'transparent',
    color: 'var(--dark-text)',
    cursor: 'pointer',
  },
  exitButton: {
    width: 40,
    height: 36,
    padding: 0,
    marginLeft: 8,
    border: 'none',
    borderRadius: 4,
    background: 'transparent',
    color: '#fff',
    cursor: 'pointer',
    fontSize: '1.15rem',
    fontWeight: 800,
    lineHeight: 1,
  },
  headerIcon: { width: '100%', height: '100%', display: 'block', objectFit: 'cover', borderRadius: 4 },
  dashboardTab: {
    fontSize: '1.15rem',
    fontWeight: 800,
    padding: '0.75rem 1rem',
  },
  header: { flexShrink: 0, display: 'flex', justifyContent: 'space-between', gap: '1rem', borderBottom: '1px solid var(--surface-border)', paddingBottom: '1rem' },
  headerMain: { minWidth: 'max-content', flex: 1 },
  headerStatus: { display: 'flex', alignItems: 'center', gap: '1rem', flexWrap: 'nowrap' },
  headerDateBudget: { display: 'inline-flex', alignItems: 'center', gap: 0 },
  headerCredXp: { display: 'inline-flex', alignItems: 'center', gap: 0 },
  headerDay: {
    flex: '0 0 9rem',
    width: '9rem',
    height: '2.25rem',
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    boxSizing: 'border-box',
    padding: '0 0.65rem',
    whiteSpace: 'nowrap',
     background: '#FFFFFF',
    color: '#000000',
    border: '1px solid #E8DFC2',
    fontWeight: 400,
    borderRadius: '999px 0 0 999px',
  },
  headerMoney: {
    flex: '0 0 10rem',
    width: '10rem',
    height: '2.25rem',
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    boxSizing: 'border-box',
    padding: '0 0.65rem',
    whiteSpace: 'nowrap',
    background: '#DCEFD3',
    color: '#1F5C3A',
    border: '1px solid #E8DFC2',
    borderLeft: 0,
    fontWeight: 400,
    borderRadius: '0 999px 999px 0',
  },
  headerMoneyNegative: { color: '#8B1E2D' },
  headerCred: {
    flex: '0 0 7rem', width: '7rem', height: '2.25rem', display: 'inline-flex',
    alignItems: 'center', justifyContent: 'center', boxSizing: 'border-box',
    padding: '0 0.55rem', whiteSpace: 'nowrap', background: 'var(--interaction-hover-background)',
    color: '#8e1d36', border: '1px solid #8e1d36', borderRight: 0,
    borderRadius: '999px 0 0 999px', fontWeight: 400,
  },
  headerXp: {
    flex: '0 0 7rem', width: '7rem', height: '2.25rem', display: 'inline-flex',
    alignItems: 'center', justifyContent: 'center', boxSizing: 'border-box',
    padding: '0 0.55rem', whiteSpace: 'nowrap', background: 'var(--blue-light)',
    color: '#1D3A50', border: '1px solid #2B7FFF',
    borderRadius: '0 999px 999px 0', fontWeight: 400,
  },
  headerStamina: { display: 'inline-flex', alignItems: 'center', gap: '0.45rem', flex: '0 0 14rem', whiteSpace: 'nowrap' },
  headerStaminaTrack: { display: 'inline-block', width: 110, height: 10, background: 'var(--progress-background)', border: '1px solid var(--surface-border)', borderRadius: 999, overflow: 'hidden', verticalAlign: 'middle' },
  headerStaminaFill: { display: 'block', height: '100%', borderRadius: 999 },
  nav: { flexShrink: 0, display: 'flex', gap: '0.5rem', margin: '1rem 0' },
  navTab: { border: '1px solid var(--control-border)', borderRadius: '6px', background: 'var(--surface-background)', color: 'var(--secondary-text)', padding: '0.65rem 0.9rem', cursor: 'pointer' },
  subnav: { display: 'flex', gap: '0.4rem', flexWrap: 'wrap', alignItems: 'center' },
  marketSubnav: { display: 'flex', gap: '0.4rem', flexWrap: 'nowrap', alignItems: 'center', flex: 1, minWidth: 0, overflowX: 'auto' },
  stickyControls: { position: 'sticky', top: 0, zIndex: 10, background: 'var(--surface-background)', paddingTop: '0.5rem', paddingBottom: '0.5rem' },
  raceFilterArea: { paddingTop: '0.85rem', paddingBottom: '0.85rem' },
  filtersRow: { display: 'flex', gap: '1rem', flexWrap: 'wrap', alignItems: 'center' },
  selectedTab: { background: 'var(--primary-accent)', color: 'var(--link-text)' },
  selectedPill: {
    border: '1px solid var(--primary-accent-border)',
    borderRadius: '999px',
    background: 'var(--primary-accent)',
    color: 'var(--white-text)',
    padding: '0.4rem 0.85rem',
    cursor: 'pointer',
    boxShadow: '0 0 0 2px var(--primary-accent-border)',
  },
  grid: { display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: '1rem' },
  card: { background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '8px', padding: '1rem' },
  sponsorCard: { background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '8px', padding: '1rem', textAlign: 'left' },
  sponsorLogo: { display: 'block', width: '100%', maxHeight: 88, objectFit: 'contain', objectPosition: 'left center', margin: '0.5rem 0 0.75rem' },
  sponsorNegotiationButton: { width: '100%', textAlign: 'left' },
  clickableCard: { cursor: 'pointer' },
  market: { display: 'grid', gap: '1rem' },
  marketGrid: { display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: '0.75rem' },
  marketCard: { padding: '0.65rem 0.8rem' },
  marketAvailable: { display: 'flex', alignItems: 'center', gap: '0.75rem' },
  marketDetails: { display: 'grid', gap: '0.15rem', minWidth: 0 },
  marketTitleRow: { display: 'flex', alignItems: 'baseline', gap: '1.5rem', minWidth: 0 },
  marketPrice: { flexShrink: 0 },
  marketAvailablePrice: { fontSize: '1.15rem', fontWeight: 600 },
  marketUnavailablePrice: { color: 'color-mix(in srgb, var(--danger-text) 75%, white)' },
  marketPurchaseRow: { display: 'flex', alignItems: 'center', gap: '0.75rem' },
  activityType: {
    alignSelf: 'flex-start',
    display: 'inline-block',
    marginTop: '0.35rem',
    padding: '0.15rem 0.45rem',
    borderRadius: 999,
    background: 'var(--info-background)',
    color: 'var(--info-text)',
    fontSize: '0.75rem',
    fontWeight: 600,
  },
  marketToolbar: { display: 'flex', alignItems: 'center', gap: '1rem', width: '100%', minHeight: '3rem', flexWrap: 'nowrap' },
  marketControls: { display: 'flex', gap: '0.75rem', flexWrap: 'wrap', marginLeft: 'auto', flexShrink: 0 },
  marketPill: { paddingTop: '0.7rem', paddingBottom: '0.7rem' },
  marketFilterInput: { height: '3rem', boxSizing: 'border-box' },
  filterInput: {
    // One shared height for inputs and selects so the filter row lines up;
    // the reduced vertical padding keeps select text clear of the border.
    height: '2.1rem',
    boxSizing: 'border-box',
    padding: '0.15rem 0.7rem 0.3rem',
  },
  dataTable: { width: '100%', borderCollapse: 'collapse', background: 'var(--surface-background)' },
  dataTableHeader: { padding: '0.65rem 0.75rem', textAlign: 'left', borderBottom: '2px solid var(--surface-border)', whiteSpace: 'nowrap' },
  numericHeader: { textAlign: 'left' },
  dataTableCell: { padding: '0.7rem 0.75rem', textAlign: 'left', verticalAlign: 'middle', borderBottom: '1px solid var(--surface-border)' },
  eventThumbnails: { display: 'flex', gap: '0.35rem', alignItems: 'center', minWidth: '9rem' },
  eventThumbnail: { width: 64, height: 48, objectFit: 'cover', borderRadius: 4, background: 'var(--app-background)' },
  eventCategoryLabel: { whiteSpace: 'nowrap' },
  numericCell: { textAlign: 'left', whiteSpace: 'nowrap' },
  sortHeader: { display: 'inline-flex', alignItems: 'center', gap: '0.35rem', padding: 0, border: 0, background: 'transparent', color: 'inherit', font: 'inherit', fontWeight: 700, cursor: 'pointer' },
  sortTriangle: { fontSize: '0.65rem', lineHeight: 1, color: 'var(--link-text)' },
  row: { display: 'flex', justifyContent: 'space-between', gap: '1rem', alignItems: 'center', padding: '0.5rem 0', borderBottom: '1px solid var(--surface-border)' },
  nameCard: { background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '8px', padding: '1.25rem', color: 'var(--primary-text)', fontSize: '1.1rem', fontWeight: 700, textAlign: 'left', cursor: 'pointer' },
  marketItemButton: { display: 'flex', width: '100%', alignItems: 'center', gap: '1rem', background: 'transparent', border: 0, color: 'var(--primary-text)', textAlign: 'left', cursor: 'pointer', padding: 0 },
  marketThumbnail: { flex: '0 0 96px', width: 96, height: 64, objectFit: 'contain', borderRadius: 6, background: 'var(--app-background)' },
  marketUnavailableName: { color: 'color-mix(in srgb, var(--danger-text) 75%, white)', fontWeight: 700 },
  marketUnavailableTitle: { color: 'color-mix(in srgb, var(--danger-text) 75%, white)' },
  marketOwned: { display: 'block', color: 'var(--muted-text)' },
  standingsList: { display: 'flex', flexDirection: 'column', alignItems: 'stretch', width: '100%', gap: '0.4rem' },
  standingRow: { display: 'block' },
  requirementWarning: { display: 'flex', flexDirection: 'column', gap: '0.2rem', margin: '0.5rem 0', padding: '0.6rem', border: '1px solid var(--warning-text)', borderRadius: '6px', color: 'var(--warning-text)' },
  championshipMissing: { marginTop: '0.4rem', marginLeft: '2rem', marginRight: '3rem', color: 'var(--danger-text)', fontSize: '0.85rem', fontWeight: 600, background: 'transparent', border: 0, padding: 0 },
  championshipStatus: { marginTop: '0.4rem', marginLeft: '2rem', marginRight: '3rem', color: 'var(--success-text)', fontSize: '0.85rem', fontWeight: 600, background: 'transparent', border: 0, padding: 0, cursor: 'pointer' },
  championshipColumns: { display: 'flex', gap: '1rem', gridColumn: '1 / -1', overflowX: 'auto', overscrollBehaviorX: 'contain', paddingBottom: '0.5rem' },
  championshipColumn: { flex: '0 0 calc((100% - 4rem) / 4.7)', minWidth: 230, display: 'flex', flexDirection: 'column', gap: '0.5rem', padding: '1rem', border: '1px solid var(--surface-border)', borderRadius: '8px', background: 'var(--surface-background)', color: 'var(--primary-text)', cursor: 'pointer' },
  championshipLogoFrame: { position: 'relative', width: '100%', aspectRatio: '4 / 3', borderRadius: '6px', background: 'var(--app-background)', overflow: 'hidden' },
  championshipLogo: { display: 'block', width: '100%', height: '100%', objectFit: 'cover', objectPosition: 'center' },
  championshipOrganizerFrame: { display: 'flex', alignItems: 'center', justifyContent: 'center', height: 40, padding: '0.25rem 0', borderBottom: '1px solid var(--surface-border)' },
  championshipOrganizerLogo: { maxWidth: '100%', maxHeight: 36, objectFit: 'contain' },
  championshipAchievementStars: { display: 'flex', alignItems: 'center', gap: '0.08rem', marginRight: '0.35rem', fontSize: '1.25rem', lineHeight: 1 },
  goldAchievementStar: { color: '#D9A441', textShadow: '0 0 3px rgb(255 245 157 / 70%)' },
  silverAchievementStar: { color: '#B8C0CC', textShadow: '0 0 3px rgb(255 255 255 / 55%)' },
  bronzeAchievementStar: { color: '#B87333', textShadow: '0 0 3px rgb(255 210 160 / 45%)' },
  championshipColumnName: { padding: 0, border: 0, background: 'transparent', color: 'var(--primary-text)', fontSize: '1rem', fontWeight: 700, lineHeight: 1.25, textAlign: 'left', cursor: 'pointer', minHeight: '2.5rem' },
  championshipMetaRow: { display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '0.5rem', fontSize: '0.85rem' },
  championshipColumnStatus: { padding: 0, border: 0, background: 'transparent', font: 'inherit', fontSize: '0.85rem', fontWeight: 700, textAlign: 'right' },
  championshipMetaValue: { textAlign: 'right', overflowWrap: 'anywhere', minWidth: 0 },
  progressPanel: { display: 'flex', flexDirection: 'column', gap: '0.75rem', flex: 1, minHeight: 0 },
  progressSummary: { display: 'flex', flexWrap: 'wrap', alignItems: 'baseline', justifyContent: 'space-between', gap: '0.75rem', flexShrink: 0 },
  progressScroll: { flex: 1, minHeight: 0, overflowY: 'auto', paddingRight: '0.25rem' },
  progressSection: { marginBottom: '1rem' },
  progressSectionTitle: { margin: '0 0 0.35rem', fontSize: '0.95rem' },
  progressTableWrapper: { border: '1px solid var(--surface-border)', borderRadius: '6px' },
  progressTable: { width: '100%', borderCollapse: 'separate', borderSpacing: 0, tableLayout: 'fixed' },
  progressTableHeader: { position: 'sticky', top: 0, zIndex: 1, padding: '0.5rem 0.65rem', textAlign: 'left', borderBottom: '2px solid var(--surface-border)', background: 'var(--surface-background)', whiteSpace: 'nowrap' },
  progressNumericHeader: { textAlign: 'right' },
  progressActionHeader: { textAlign: 'right' },
  progressTableCell: { padding: '0.45rem 0.65rem', textAlign: 'left', borderBottom: '1px solid var(--surface-border)', verticalAlign: 'middle', overflowWrap: 'anywhere' },
  progressNumericCell: { textAlign: 'right', whiteSpace: 'nowrap' },
  progressActionCell: { textAlign: 'right', whiteSpace: 'nowrap' },
  progressPlayerRow: { fontWeight: 700, background: 'color-mix(in srgb, var(--surface-background) 90%, var(--primary-accent))' },
  progressEmpty: { padding: '0.65rem', color: 'var(--muted-text)', textAlign: 'center' },
  championshipColumnActions: { marginTop: 'auto', paddingTop: '0.5rem' },
  championshipJoinButton: { width: '100%', padding: '0.65rem 0.9rem', border: '1px solid var(--primary-accent-border)', borderRadius: '999px', background: 'var(--primary-accent)', color: 'var(--white-text)', fontWeight: 700, cursor: 'pointer' },
  championshipSortRow: { display: 'flex', alignItems: 'center', gap: '0.75rem', flexWrap: 'wrap', marginTop: '0.65rem', paddingTop: '0.65rem', borderTop: '1px solid var(--surface-border)' },
  championshipSummary: { display: 'flex', alignItems: 'center', justifyContent: 'flex-start', gap: '1rem' },
  disabledJoinButton: {
    color: 'color-mix(in srgb, var(--danger-text) 65%, white)',
    cursor: 'not-allowed',
    opacity: 1,
  },
  eventDays: { display: 'block', marginTop: '0.35rem', color: 'var(--subtle-text)', fontSize: '0.85rem', fontWeight: 400 },
  unavailableNotice: { color: 'var(--warning-text)', fontWeight: 700 },
  linkButton: { background: 'none', border: 0, color: 'var(--link-text)', fontSize: '1rem', cursor: 'pointer', padding: 0 },
  pillButton: { border: '1px solid var(--control-border)', borderRadius: '999px', background: 'var(--surface-background)', color: 'var(--secondary-text)', padding: '0.4rem 0.85rem', cursor: 'pointer' },
  main: { flex: 1, minHeight: 0, overflowY: 'auto', overflowX: 'hidden', paddingRight: '0.25rem' },
  dashboardGrid: { display: 'grid', gridTemplateColumns: 'minmax(0, 1fr)', gap: '1rem' },
  careerPulse: { padding: '0.9rem 1rem', color: 'var(--white-text)', border: '1px solid var(--primary-accent-border)', borderRadius: '14px', background: '#000', boxShadow: '0 12px 30px var(--modal-overlay)' },
  careerPulseClickable: { cursor: 'pointer' },
  pulseHeader: { display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: '1rem', flexWrap: 'wrap' },
  eyebrow: { display: 'block', marginBottom: '0.35rem', color: 'color-mix(in srgb, var(--white-text) 72%, transparent)', fontSize: '0.75rem', fontWeight: 800, letterSpacing: '0.12em', textTransform: 'uppercase' },
  pulseTitle: { margin: 0, fontSize: '1.15rem' },
  pulseEventTitle: { margin: 0, fontSize: '1.15rem', color: 'var(--danger-text)' },
  readyBadge: { padding: '0.35rem 0.65rem', color: 'var(--success-text)', fontWeight: 800, whiteSpace: 'nowrap' },
  pulsePreparation: { padding: '0.35rem 0.65rem', color: 'color-mix(in srgb, var(--danger-text) 75%, white)', fontWeight: 800, whiteSpace: 'nowrap' },
  focusBadge: { padding: '0.35rem 0.65rem', borderRadius: '999px', background: 'color-mix(in srgb, var(--warning-background) 85%, transparent)', color: 'var(--white-text)', fontWeight: 800, whiteSpace: 'nowrap' },
  pulseGrid: { display: 'grid', gridTemplateColumns: 'minmax(0, 1fr) auto', gap: '1rem', alignItems: 'center', marginTop: '0.65rem' },
  pulseFeature: { display: 'flex', alignItems: 'center', gap: '0.85rem', minWidth: 0 },
  pulseImage: { width: 120, height: 90, flex: '0 0 120px', objectFit: 'contain', borderRadius: 8, background: 'var(--app-background)' },
  pulseCopy: { margin: 0, color: 'color-mix(in srgb, var(--white-text) 88%, transparent)', lineHeight: 1.35 },
  pulseReward: { margin: '0.3rem 0 0', color: 'color-mix(in srgb, var(--white-text) 72%, transparent)', fontSize: '0.85rem' },
  pulseStatus: { display: 'flex', alignItems: 'center', justifyContent: 'flex-end' },
  momentumCard: { display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: '1rem', padding: '1.1rem 1.35rem', border: '1px solid var(--surface-border)', borderRadius: '12px', background: 'var(--surface-background)' },
  momentumTitle: { margin: 0, fontSize: '1.15rem' },
  momentumStats: { display: 'flex', flexDirection: 'column', alignItems: 'center', color: 'var(--muted-text)', whiteSpace: 'nowrap' },
  sectionHeader: { display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: '1rem', gridColumn: '1 / -1' },
  sectionTitle: { margin: 0, fontSize: '1.15rem' },
  goalList: { display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: '0.5rem', gridColumn: '1 / -1' },
  goalItem: { display: 'flex', flexDirection: 'column', alignItems: 'flex-start', gap: '0.15rem', padding: '0.45rem 0.6rem', border: '1px solid var(--surface-border)', borderRadius: '8px', background: 'var(--app-background)', color: 'var(--primary-text)', cursor: 'pointer', textAlign: 'left' },
  goalTitle: { fontSize: '0.9rem' },
  goalDetail: { fontSize: '0.76rem', lineHeight: 1.25 },
  careerGoals: { padding: '0.9rem 1rem', gap: '0.75rem', alignContent: 'start' },
  dashboardCard: { display: 'grid', gridTemplateColumns: 'minmax(150px, 0.35fr) minmax(0, 1fr)', gap: '1.5rem', background: 'var(--surface-background)', border: '1px solid var(--surface-border)', borderRadius: '12px', padding: '1.25rem', boxShadow: '0 8px 24px var(--modal-overlay)' },
  portraitPanel: { display: 'flex', flexDirection: 'column', minWidth: 0 },
  characterSheet: { minWidth: 0 },
  dashboardImage: { width: '100%', aspectRatio: '3 / 4', maxHeight: 360, objectFit: 'contain', objectPosition: 'center', borderRadius: '10px', marginBottom: '0.75rem', background: 'var(--app-background)' },
  logButton: { width: '100%', marginTop: 'auto', padding: '0.7rem 0.8rem', border: '1px solid var(--primary-accent-border)', borderRadius: '7px', background: 'var(--primary-accent)', color: 'var(--white-text)', cursor: 'pointer', fontWeight: 700 },
  characterTable: { width: '100%', borderCollapse: 'collapse' },
  characterLabel: { width: '42%', padding: '0.7rem 0.75rem 0.7rem 0', textAlign: 'left', verticalAlign: 'top', borderBottom: '1px solid var(--surface-border)' },
  characterValue: { padding: '0.7rem 0', textAlign: 'left', verticalAlign: 'top', borderBottom: '1px solid var(--surface-border)', overflowWrap: 'anywhere' },
  statLabel: { fontWeight: 700 },
  statBar: { display: 'inline-block', verticalAlign: 'middle', width: 120, height: 8, marginLeft: 8, background: 'var(--progress-background)', borderRadius: 999, overflow: 'hidden' },
  statBarFill: { display: 'block', height: '100%', borderRadius: 999 },
  inventoryTitle: { fontSize: '1.5rem', fontWeight: 700 },
  inventoryTitleCompact: { fontSize: '1rem', fontWeight: 700 },
  inventoryObjectImage: { display: 'block', width: 180, height: 120, objectFit: 'contain', borderRadius: 8, background: 'var(--app-background)', marginBottom: '0.75rem' },
  serviceBayImageButton: { display: 'block', width: '100%', maxWidth: 320, padding: 0, border: 0, borderRadius: 8, background: 'none', cursor: 'pointer', textAlign: 'left' },
  serviceBayImage: { display: 'block', width: '100%', height: 180, objectFit: 'contain', borderRadius: 8, background: 'var(--app-background)' },
  pendingEvent: { display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '1rem', flexWrap: 'wrap', padding: '0.75rem 0', borderBottom: '1px solid var(--surface-border)' },
  resultControls: { display: 'flex', gap: '0.5rem', flexWrap: 'wrap' },
  actions: { display: 'flex', gap: '0.5rem', flexWrap: 'wrap', justifyContent: 'flex-end' },
  muted: { color: 'var(--muted-text)' },
  error: { color: 'var(--error-light-text)' },
  successMessage: { color: 'var(--success-text)' },
  errorBanner: { background: 'var(--error-background)', border: '1px solid var(--error-border)', borderRadius: '8px', padding: '0.75rem', color: 'var(--error-light-text)' },
  banner: { background: 'var(--info-background)', padding: '0.75rem', margin: '1rem 0', cursor: 'pointer' },
  warningBanner: { background: 'var(--warning-background)', border: '1px solid var(--warning-text)', borderRadius: '8px', padding: '0.75rem', margin: '1rem 0', color: 'var(--warning-text)', cursor: 'pointer' },
  warningText: { color: 'var(--warning-text)' },
  standingsTableWrapper: { width: '100%', maxHeight: '18rem', overflowY: 'auto' },
  standings: { width: '100%', borderCollapse: 'collapse' },
};

export default App;
