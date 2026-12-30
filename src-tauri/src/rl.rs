//! Reinforcement-learning environment primitives built on the headless engine.
//!
//! This module deliberately contains no neural-network or Python dependencies.
//! It provides a deterministic, inspectable contract that an external trainer
//! can consume.

use crate::headless::HeadlessGame;
use crate::{
    characteristic_value, eligible_event_entries, legal_encounter_action_ids, legal_event_ids,
    object_transaction_eligibility, run_status, service_object_for_sim, GameState, RunStatus,
    ServiceType,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const OBSERVATION_SCHEMA_VERSION: u32 = 2;
pub const ACTION_CATALOGUE_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Wait,
    StartActivity {
        event_id: String,
    },
    EnterEvent {
        event_id: String,
        object_id: String,
    },
    BuyObject {
        object_id: String,
    },
    ServiceObject {
        object_id: String,
        service_slot: u8,
    },
    SellObject {
        object_id: String,
    },
    JoinQuest {
        quest_id: String,
    },
    ResolveEncounter {
        action_id: String,
    },
    ResolvePendingEvent {
        event_id: String,
        result: String,
        position: Option<u32>,
    },
}

impl Action {
    pub fn key(&self) -> String {
        match self {
            Self::Wait => "wait".into(),
            Self::StartActivity { event_id } => format!("start_activity:{event_id}"),
            Self::EnterEvent {
                event_id,
                object_id,
            } => format!("enter_event:{event_id}:{object_id}"),
            Self::BuyObject { object_id } => format!("buy_object:{object_id}"),
            Self::ServiceObject {
                object_id,
                service_slot,
            } => format!("service_object:{object_id}:service_{service_slot}"),
            Self::SellObject { object_id } => format!("sell_object:{object_id}"),
            Self::JoinQuest { quest_id } => format!("join_quest:{quest_id}"),
            Self::ResolveEncounter { action_id } => format!("resolve_encounter:{action_id}"),
            Self::ResolvePendingEvent {
                event_id,
                result,
                position,
            } => format!(
                "resolve_pending_event:{event_id}:{result}:{}",
                position.map_or_else(|| "none".into(), |value| value.to_string())
            ),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActionDefinition {
    pub id: u32,
    pub key: String,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Observation {
    pub schema_version: u32,
    pub current_day: u32,
    pub days_per_year: u32,
    pub characteristics: BTreeMap<String, f64>,
    pub inventory_ids: Vec<String>,
    pub quest_ids: Vec<String>,
    pub active_event_ids: Vec<String>,
    pub pending_event_ids: Vec<String>,
    pub event_history_count: usize,
    pub reward_receipt_count: usize,
    pub championship_readiness: Vec<ChampionshipReadiness>,
    pub legal_action_mask: Vec<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChampionshipReadiness {
    pub quest_id: String,
    pub next_event_day: Option<u32>,
    pub budget_at_first_event: Option<f64>,
    pub budget_shortfall: f64,
    pub ready_for_first_event: bool,
    pub can_join: bool,
    pub readiness_reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EpisodeStatus {
    Ongoing,
    GoalReached,
    DeadMoney,
    DeadStamina,
    Dead,
    MaxDays,
    MaxSteps,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EpisodeInfo {
    pub status: EpisodeStatus,
    pub budget: f64,
    pub stamina: f64,
    pub goal_progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StepInfo {
    pub action_key: String,
    pub days_elapsed: u32,
    pub current_day: u32,
    pub status: EpisodeStatus,
    pub budget: f64,
    pub stamina: f64,
    pub goal_progress: f64,
    pub goal_progress_before: f64,
    pub error: Option<String>,
    pub reward_components: BTreeMap<String, f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StepResult {
    pub observation: Observation,
    pub reward: f32,
    pub terminated: bool,
    pub truncated: bool,
    pub info: StepInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct RewardConfig {
    pub goal: f32,
    pub death: f32,
    pub day: f32,
    pub step: f32,
    pub invalid_action: f32,
    pub progress_scale: f32,
    pub low_stamina_threshold: f64,
    pub low_stamina_penalty: f32,
    pub low_budget_threshold: f64,
    pub low_budget_penalty: f32,
    pub low_budget_start_day: u32,
}

impl Default for RewardConfig {
    fn default() -> Self {
        Self {
            goal: 1_000.0,
            death: -1_000.0,
            day: -1.0,
            step: 0.0,
            invalid_action: -10.0,
            progress_scale: 5.0,
            low_stamina_threshold: 10.0,
            low_stamina_penalty: -10.0,
            low_budget_threshold: 950.0,
            low_budget_penalty: -10.0,
            low_budget_start_day: 30,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RlConfig {
    pub goal: GoalSpec,
    pub max_days: u32,
    pub max_steps: u32,
    pub reward: RewardConfig,
}

impl Default for RlConfig {
    fn default() -> Self {
        Self {
            goal: GoalSpec::Characteristic {
                id: "charisma".into(),
                value: 100.0,
            },
            max_days: 7_300,
            max_steps: 14_600,
            reward: RewardConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GoalSpec {
    Characteristic { id: String, value: f64 },
    Championship { id: String },
    Championships { level: u32, count: usize },
    AllChampionships,
    Object { id: String },
    QuestJoined { quest_id: String },
    Manager { min_rank: u32 },
    SponsorContracts { count: usize },
    All { goals: Vec<GoalSpec> },
}

impl GoalSpec {
    pub fn try_parse(value: &str) -> Result<Self, String> {
        let invalid = || {
            format!("Invalid goal '{value}': use charisma>=100, championship:<id>, championships:level=1,count=1, or all-championships")
        };
        if value == "all-championships" {
            return Ok(Self::AllChampionships);
        }
        if let Some(id) = value.strip_prefix("championship:") {
            return if id.trim().is_empty() {
                Err(invalid())
            } else {
                Ok(Self::Championship {
                    id: id.trim().into(),
                })
            };
        }
        if let Some(rest) = value.strip_prefix("all:") {
            let goals = rest
                .split(';')
                .map(str::trim)
                .filter(|goal| !goal.is_empty())
                .map(Self::try_parse)
                .collect::<Result<Vec<_>, _>>()?;
            return if goals.is_empty() {
                Err(invalid())
            } else {
                Ok(Self::All { goals })
            };
        }
        if let Some(id) = value.strip_prefix("object:") {
            let id = id.trim();
            return if id.is_empty() {
                Err(invalid())
            } else {
                Ok(Self::Object { id: id.into() })
            };
        }
        if let Some(id) = value.strip_prefix("joined:") {
            let id = id.trim();
            return if id.is_empty() {
                Err(invalid())
            } else {
                Ok(Self::QuestJoined {
                    quest_id: id.into(),
                })
            };
        }
        if let Some(rank) = value.strip_prefix("manager:rank>=") {
            return rank
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|rank| *rank > 0)
                .map(|min_rank| Self::Manager { min_rank })
                .ok_or_else(invalid);
        }
        if let Some(count) = value.strip_prefix("sponsors:min=") {
            return count
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|count| *count > 0)
                .map(|count| Self::SponsorContracts { count })
                .ok_or_else(invalid);
        }
        if let Some(spec) = value
            .strip_prefix("championships:")
            .or_else(|| value.strip_prefix("trophy:"))
        {
            let mut level = None;
            let mut count = None;
            for part in spec.split(',') {
                let (key, value) = part.split_once('=').ok_or_else(invalid)?;
                match key.trim() {
                    "level" if level.is_none() => {
                        level = Some(value.trim().parse::<u32>().map_err(|_| invalid())?)
                    }
                    "count" if count.is_none() => {
                        count = Some(value.trim().parse::<usize>().map_err(|_| invalid())?)
                    }
                    _ => return Err(invalid()),
                }
            }
            return match (level, count) {
                (Some(level), Some(count)) if level > 0 && count > 0 => {
                    Ok(Self::Championships { level, count })
                }
                _ => Err(invalid()),
            };
        }
        let (id, target) = value.split_once(">=").ok_or_else(invalid)?;
        let target = target.trim().parse::<f64>().map_err(|_| invalid())?;
        if id.trim().is_empty() || !target.is_finite() || target <= 0.0 {
            return Err(invalid());
        }
        Ok(Self::Characteristic {
            id: id.trim().into(),
            value: target,
        })
    }

    pub fn parse(value: &str) -> Self {
        if value == "all-championships" {
            return Self::AllChampionships;
        }
        if let Some(id) = value.strip_prefix("championship:") {
            return Self::Championship {
                id: id.trim().into(),
            };
        }
        if value.starts_with("all:")
            || value.starts_with("object:")
            || value.starts_with("joined:")
            || value.starts_with("manager:rank>=")
            || value.starts_with("sponsors:min=")
        {
            return Self::try_parse(value).unwrap_or_else(|_| Self::Characteristic {
                id: value.trim().into(),
                value: 100.0,
            });
        }
        if let Some(spec) = value
            .strip_prefix("championships:")
            .or_else(|| value.strip_prefix("trophy:"))
        {
            let mut level = 1;
            let mut count = 1;
            for part in spec.split(',') {
                if let Some((key, value)) = part.split_once('=') {
                    match key.trim() {
                        "level" => level = value.trim().parse().unwrap_or(1),
                        "count" => count = value.trim().parse().unwrap_or(1),
                        _ => {}
                    }
                }
            }
            return Self::Championships { level, count };
        }
        let (id, target) = value
            .split_once(">=")
            .map(|(id, target)| (id.trim(), target.trim().parse().unwrap_or(100.0)))
            .unwrap_or((value.trim(), 100.0));
        Self::Characteristic {
            id: id.into(),
            value: target,
        }
    }

    pub fn reached(&self, game: &GameState) -> bool {
        match self {
            Self::Characteristic { id, value } => characteristic_value(game, id) >= *value,
            Self::Championship { id } => game.player.inventory.iter().any(|object| {
                object.object_type == "achievements"
                    && (object.trophy_championship == *id || object.id.contains(id))
            }),
            Self::Championships { level, count } => {
                game.player
                    .inventory
                    .iter()
                    .filter(|object| {
                        object.object_type == "achievements" && object.trophy_level == *level
                    })
                    .count()
                    >= *count
            }
            Self::AllChampionships => {
                let configured: HashSet<&str> = game
                    .catalog
                    .quests
                    .iter()
                    .filter(|quest| quest.quest_type.eq_ignore_ascii_case("championship"))
                    .map(|quest| quest.id.as_str())
                    .collect();
                let completed: HashSet<&str> = game
                    .player
                    .inventory
                    .iter()
                    .filter(|object| {
                        object.object_type == "achievements"
                            && configured.contains(object.trophy_championship.as_str())
                    })
                    .map(|object| object.trophy_championship.as_str())
                    .collect();
                !configured.is_empty() && completed.len() >= configured.len()
            }
            Self::Object { id } => game.player.inventory.iter().any(|object| {
                object.definition_id == *id
                    || object.id == *id
                    || object.id.starts_with(&format!("{id}_"))
            }),
            Self::QuestJoined { quest_id } => game
                .quest_memberships
                .iter()
                .any(|membership| membership.quest_id == *quest_id),
            Self::Manager { min_rank } => crate::manager_level(game) >= *min_rank,
            Self::SponsorContracts { count } => game.sponsor_contracts.len() >= *count,
            Self::All { goals } => goals.iter().all(|goal| goal.reached(game)),
        }
    }

    pub fn description(&self) -> String {
        match self {
            Self::Characteristic { id, value } => format!("{id}>={value}"),
            Self::Championship { id } => format!("championship:{id}"),
            Self::Championships { level, count } => {
                format!("championships:level={level},count={count}")
            }
            Self::AllChampionships => "all-championships".into(),
            Self::Object { id } => format!("object:{id}"),
            Self::QuestJoined { quest_id } => format!("joined:{quest_id}"),
            Self::Manager { min_rank } => format!("manager:rank>={min_rank}"),
            Self::SponsorContracts { count } => format!("sponsors:min={count}"),
            Self::All { goals } => format!(
                "all:{}",
                goals
                    .iter()
                    .map(Self::description)
                    .collect::<Vec<_>>()
                    .join(";")
            ),
        }
    }

    pub fn prioritizes_championships(&self) -> bool {
        match self {
            Self::Championship { .. } | Self::Championships { .. } | Self::AllChampionships => true,
            Self::All { goals } => goals.iter().any(Self::prioritizes_championships),
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RlEnvironment {
    game: HeadlessGame,
    config: RlConfig,
    actions: Vec<ActionDefinition>,
    steps: u32,
    previous_progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RlCheckpoint {
    pub state: GameState,
    pub config: RlConfig,
    pub steps: u32,
    pub previous_progress: f64,
}

impl RlEnvironment {
    pub fn new(dataset_path: impl Into<String>, seed: u64, config: RlConfig) -> Self {
        let game = HeadlessGame::new(dataset_path, seed);
        Self::from_state(game.state().clone(), config)
    }

    pub fn from_state(state: GameState, config: RlConfig) -> Self {
        let game = HeadlessGame::from_state(state);
        let previous_progress = goal_progress(game.state(), &config);
        let actions = build_action_catalogue(game.state());
        Self {
            game,
            config,
            actions,
            steps: 0,
            previous_progress,
        }
    }

    pub fn action_id_for_key(&self, key: &str) -> Option<u32> {
        self.actions
            .iter()
            .find(|action| action.key == key)
            .map(|action| action.id)
    }

    pub fn state(&self) -> &GameState {
        self.game.state()
    }

    pub fn config(&self) -> &RlConfig {
        &self.config
    }

    pub fn actions(&self) -> &[ActionDefinition] {
        &self.actions
    }

    pub fn checkpoint(&self) -> RlCheckpoint {
        RlCheckpoint {
            state: self.game.state().clone(),
            config: self.config.clone(),
            steps: self.steps,
            previous_progress: self.previous_progress,
        }
    }

    pub fn from_checkpoint(checkpoint: RlCheckpoint) -> Self {
        let actions = build_action_catalogue(&checkpoint.state);
        Self {
            game: HeadlessGame::from_state(checkpoint.state),
            config: checkpoint.config,
            actions,
            steps: checkpoint.steps,
            previous_progress: checkpoint.previous_progress,
        }
    }

    pub fn legal_action_mask(&self) -> Vec<bool> {
        if !matches!(self.status(), EpisodeStatus::Ongoing) {
            return vec![false; self.actions.len()];
        }
        legal_action_mask(&self.game, &self.actions)
    }

    pub fn observation(&self) -> Observation {
        observation(self.game.state(), self.legal_action_mask(), true)
    }

    pub fn training_observation(&self) -> Observation {
        observation(self.game.state(), self.legal_action_mask(), false)
    }

    pub fn status(&self) -> EpisodeStatus {
        status(self.game.state(), &self.config, self.steps)
    }

    pub fn episode_info(&self) -> EpisodeInfo {
        EpisodeInfo {
            status: self.status(),
            budget: characteristic_value(self.game.state(), "budget"),
            stamina: characteristic_value(self.game.state(), "stamina"),
            goal_progress: self.previous_progress,
        }
    }

    pub fn step(&mut self, action_id: u32) -> Result<StepResult, String> {
        if self.status() != EpisodeStatus::Ongoing {
            return Err("Episode has ended; reset before selecting another action".into());
        }
        let definition = self
            .actions
            .get(action_id as usize)
            .cloned()
            .ok_or_else(|| format!("RL action id {action_id} is outside the action catalogue"))?;
        let before_progress = self.previous_progress;
        let before_day = self.game.state().current_day;
        let action_key = definition.key.clone();
        let action_result = if self.legal_action_mask()[action_id as usize] {
            apply_action(&mut self.game, &definition.action, true)
        } else {
            Err(format!(
                "Action '{}' is not legal in the current state",
                definition.key
            ))
        };
        self.steps = self.steps.saturating_add(1);
        let after_progress = goal_progress(self.game.state(), &self.config);
        self.previous_progress = after_progress;
        let current_status = status(self.game.state(), &self.config, self.steps);
        let invalid = action_result.as_ref().err().cloned();
        let days_elapsed = self.game.state().current_day.saturating_sub(before_day);
        let mut components = BTreeMap::from([
            (
                "progress".into(),
                (after_progress - before_progress) as f32 * self.config.reward.progress_scale,
            ),
            ("time".into(), days_elapsed as f32 * self.config.reward.day),
            ("step".into(), self.config.reward.step),
        ]);
        if invalid.is_some() {
            components.insert("invalid_action".into(), self.config.reward.invalid_action);
        }
        let current_day = self.game.state().current_day;
        let budget = characteristic_value(self.game.state(), "budget");
        let stamina = characteristic_value(self.game.state(), "stamina");
        if self
            .game
            .state()
            .player
            .characteristics
            .contains_key("stamina")
            && stamina <= self.config.reward.low_stamina_threshold
        {
            components.insert("low_stamina".into(), self.config.reward.low_stamina_penalty);
        }
        if current_day >= self.config.reward.low_budget_start_day
            && self
                .game
                .state()
                .player
                .characteristics
                .contains_key("budget")
            && budget < self.config.reward.low_budget_threshold
        {
            components.insert("low_budget".into(), self.config.reward.low_budget_penalty);
        }
        if matches!(current_status, EpisodeStatus::GoalReached) {
            components.insert("goal".into(), self.config.reward.goal);
        } else if matches!(
            current_status,
            EpisodeStatus::Dead | EpisodeStatus::DeadMoney | EpisodeStatus::DeadStamina
        ) {
            components.insert("death".into(), self.config.reward.death);
        }
        let info = StepInfo {
            action_key,
            days_elapsed,
            status: current_status.clone(),
            current_day,
            budget,
            stamina,
            goal_progress: after_progress,
            goal_progress_before: before_progress,
            error: invalid,
            reward_components: components.clone(),
        };
        let terminated = matches!(
            current_status,
            EpisodeStatus::GoalReached
                | EpisodeStatus::Dead
                | EpisodeStatus::DeadMoney
                | EpisodeStatus::DeadStamina
        );
        let truncated = matches!(
            current_status,
            EpisodeStatus::MaxDays | EpisodeStatus::MaxSteps
        );
        Ok(StepResult {
            observation: self.training_observation(),
            reward: components.values().sum(),
            terminated,
            truncated,
            info,
        })
    }

    pub fn step_repeated(&mut self, action_id: u32, repeat: u32) -> Result<StepResult, String> {
        let repeat = repeat.max(1);
        let initial_day = self.game.state().current_day;
        let initial_progress = self.previous_progress;
        let mut result = self.step(action_id)?;
        let mut reward = result.reward;
        let mut reward_components = result.info.reward_components.clone();
        for _ in 1..repeat {
            if result.terminated || result.truncated {
                break;
            }
            let observation = &result.observation;
            let blocking_active_event = observation.active_event_ids.iter().any(|event_id| {
                let state = self.game.state();
                if let Some(event) = state
                    .catalog
                    .events
                    .iter()
                    .find(|event| event.id == *event_id)
                {
                    return !event.event_type.eq_ignore_ascii_case("job");
                }
                state
                    .catalog
                    .activities
                    .iter()
                    .find(|activity| activity.id == *event_id)
                    .is_none_or(|activity| !activity.activity_type.eq_ignore_ascii_case("job"))
            });
            if blocking_active_event || !observation.pending_event_ids.is_empty() {
                break;
            }
            result = self.step(action_id)?;
            reward += result.reward;
            for (key, value) in &result.info.reward_components {
                *reward_components.entry(key.clone()).or_default() += value;
            }
        }
        result.reward = reward;
        result.info.days_elapsed = result.info.current_day.saturating_sub(initial_day);
        result.info.goal_progress_before = initial_progress;
        result.info.reward_components = reward_components;
        Ok(result)
    }
}

fn build_action_catalogue(game: &GameState) -> Vec<ActionDefinition> {
    let mut actions = vec![Action::Wait];
    actions.extend(
        game.catalog
            .events
            .iter()
            .filter(|event| event.day_of_year == 0)
            .map(|event| Action::StartActivity {
                event_id: event.id.clone(),
            }),
    );
    for event in &game.catalog.events {
        actions.push(Action::EnterEvent {
            event_id: event.id.clone(),
            object_id: String::new(),
        });
        for object in &game.catalog.objects {
            actions.push(Action::EnterEvent {
                event_id: event.id.clone(),
                object_id: object.id.clone(),
            });
        }
    }
    actions.extend(game.catalog.objects.iter().map(|object| Action::BuyObject {
        object_id: object.id.clone(),
    }));
    actions.extend(game.catalog.objects.iter().flat_map(|object| {
        (1..=15).map(move |service_slot| Action::ServiceObject {
            object_id: object.id.clone(),
            service_slot,
        })
    }));
    actions.extend(
        game.catalog
            .objects
            .iter()
            .map(|object| Action::SellObject {
                object_id: object.id.clone(),
            }),
    );
    actions.extend(game.catalog.quests.iter().map(|quest| Action::JoinQuest {
        quest_id: quest.id.clone(),
    }));
    actions.extend(
        game.catalog
            .encounter_actions
            .iter()
            .map(|action| Action::ResolveEncounter {
                action_id: action.action_id.clone(),
            }),
    );
    for event in &game.catalog.events {
        for result in ["success", "failure"] {
            actions.push(Action::ResolvePendingEvent {
                event_id: event.id.clone(),
                result: result.into(),
                position: None,
            });
            for position in 1..=10 {
                actions.push(Action::ResolvePendingEvent {
                    event_id: event.id.clone(),
                    result: result.into(),
                    position: Some(position),
                });
            }
        }
    }
    actions
        .into_iter()
        .enumerate()
        .map(|(id, action)| ActionDefinition {
            id: id as u32,
            key: action.key(),
            action,
        })
        .collect()
}

fn legal_action_mask(game: &HeadlessGame, actions: &[ActionDefinition]) -> Vec<bool> {
    let legal_started_events = legal_event_ids(game.state())
        .into_iter()
        .collect::<HashSet<_>>();
    let legal_entries = eligible_event_entries(game.state());
    let legal_entry_keys = legal_entries
        .iter()
        .map(|(event_id, object_id)| format!("{event_id}\u{1f}{object_id}"))
        .collect::<HashSet<_>>();
    let legal_entry_definitions = legal_entries
        .iter()
        .filter_map(|(event_id, object_id)| {
            if object_id.is_empty() {
                return None;
            }
            game.state()
                .player
                .inventory
                .iter()
                .find(|owned| owned.id == *object_id)
                .and_then(|owned| {
                    game.state()
                        .catalog
                        .objects
                        .iter()
                        .find(|definition| {
                            owned.id == definition.id
                                || owned.id.starts_with(&format!("{}_", definition.id))
                        })
                        .map(|definition| format!("{event_id}\u{1f}{}", definition.id))
                })
        })
        .collect::<HashSet<_>>();
    let transactions = object_transaction_eligibility(game.state());
    let can_buy = transactions
        .iter()
        .filter(|transaction| transaction.can_acquire)
        .map(|transaction| transaction.object_id.as_str())
        .collect::<HashSet<_>>();
    let service_actions = actions
        .iter()
        .filter_map(|definition| {
            let Action::ServiceObject {
                object_id,
                service_slot,
            } = &definition.action
            else {
                return None;
            };
            let owned = game.state().player.inventory.iter().find(|owned| {
                owned.id == *object_id || owned.id.starts_with(&format!("{object_id}_"))
            })?;
            service_needed(owned, *service_slot).then(|| definition.key.clone())
        })
        .collect::<HashSet<_>>();
    let can_sell = transactions
        .iter()
        .filter(|transaction| transaction.can_sell)
        .map(|transaction| transaction.object_id.as_str())
        .collect::<HashSet<_>>();
    let legal_encounters = legal_encounter_action_ids(game.state())
        .into_iter()
        .collect::<HashSet<_>>();
    let pending_events = game
        .state()
        .pending_events
        .iter()
        .map(|event| event.event_id.as_str())
        .collect::<HashSet<_>>();

    actions
        .iter()
        .map(|definition| match &definition.action {
            Action::Wait => true,
            Action::StartActivity { event_id } => legal_started_events.contains(event_id),
            Action::EnterEvent {
                event_id,
                object_id,
            } => {
                let key = format!("{event_id}\u{1f}{object_id}");
                object_id.is_empty() && legal_entry_keys.contains(&key)
                    || !object_id.is_empty() && legal_entry_definitions.contains(&key)
            }
            Action::BuyObject { object_id } => can_buy.contains(object_id.as_str()),
            Action::ServiceObject { .. } => service_actions.contains(&definition.key),
            Action::SellObject { object_id } => can_sell.contains(object_id.as_str()),
            Action::JoinQuest { quest_id: _ } => {
                let mut clone = game.clone();
                apply_action(&mut clone, &definition.action, true).is_ok()
            }
            Action::ResolveEncounter { action_id } => legal_encounters.contains(action_id),
            Action::ResolvePendingEvent { event_id, .. } => {
                pending_events.contains(event_id.as_str())
            }
        })
        .collect()
}

fn service_needed(object: &crate::OwnedObject, slot: u8) -> bool {
    match slot {
        1 => object.service_1_needed,
        2 => object.service_2_needed,
        3 => object.service_3_needed,
        4 => object.service_4_needed,
        5 => object.service_5_needed,
        6 => object.service_6_needed,
        7 => object.service_7_needed,
        8 => object.service_8_needed,
        9 => object.service_9_needed,
        10 => object.service_10_needed,
        11 => object.service_11_needed,
        12 => object.service_12_needed,
        13 => object.service_13_needed,
        14 => object.service_14_needed,
        15 => object.service_15_needed,
        _ => false,
    }
}

fn service_type_for_slot(slot: u8) -> Option<ServiceType> {
    Some(match slot {
        1 => ServiceType::Service1,
        2 => ServiceType::Service2,
        3 => ServiceType::Service3,
        4 => ServiceType::Service4,
        5 => ServiceType::Service5,
        6 => ServiceType::Service6,
        7 => ServiceType::Service7,
        8 => ServiceType::Service8,
        9 => ServiceType::Service9,
        10 => ServiceType::Service10,
        11 => ServiceType::Service11,
        12 => ServiceType::Service12,
        13 => ServiceType::Service13,
        14 => ServiceType::Service14,
        15 => ServiceType::Service15,
        _ => return None,
    })
}

fn apply_action(
    game: &mut HeadlessGame,
    action: &Action,
    deterministic_interactions: bool,
) -> Result<(), String> {
    match action {
        Action::Wait => game.advance_day(),
        Action::StartActivity { event_id } => if deterministic_interactions {
            game.apply_action_with_deterministic_interactions(event_id)
        } else {
            game.apply_action(event_id)
        }
        .map(|_| ()),
        Action::EnterEvent {
            event_id,
            object_id,
        } => {
            if object_id.is_empty() {
                game.enter_event(event_id, "").map(|_| ())
            } else {
                let actual_object_id = game
                    .state()
                    .player
                    .inventory
                    .iter()
                    .find(|object| {
                        object.id == *object_id || object.id.starts_with(&format!("{object_id}_"))
                    })
                    .map(|object| object.id.clone())
                    .ok_or_else(|| format!("No owned object matches '{object_id}'"))?;
                game.enter_event(event_id, &actual_object_id)
            }
        }
        Action::BuyObject { object_id } => game.buy_object(object_id),
        Action::ServiceObject {
            object_id,
            service_slot,
        } => {
            let actual_object_id = game
                .state()
                .player
                .inventory
                .iter()
                .find(|owned| {
                    owned.id == *object_id || owned.id.starts_with(&format!("{object_id}_"))
                })
                .map(|owned| owned.id.clone())
                .ok_or_else(|| format!("No owned object matches '{object_id}'"))?;
            let service_type = service_type_for_slot(*service_slot)
                .ok_or_else(|| format!("Invalid service slot {service_slot}"))?;
            service_object_for_sim(game.state_mut(), &actual_object_id, service_type)
        }
        Action::SellObject { object_id } => {
            let owned = game
                .state()
                .player
                .inventory
                .iter()
                .find(|object| {
                    object.id == *object_id || object.id.starts_with(&format!("{object_id}_"))
                })
                .map(|object| object.id.clone())
                .ok_or_else(|| format!("No owned object matches '{object_id}'"))?;
            game.sell_object(&owned)
        }

        Action::JoinQuest { quest_id } => game.join_quest(quest_id),
        Action::ResolveEncounter { action_id } => if deterministic_interactions {
            game.resolve_encounter_with_deterministic_interactions(Some(action_id))
        } else {
            game.resolve_encounter(Some(action_id))
        }
        .map(|_| ()),
        Action::ResolvePendingEvent {
            event_id,
            result,
            position,
        } => {
            let entry_id = game
                .state()
                .pending_events
                .iter()
                .find(|event| event.event_id == *event_id)
                .map(|event| event.id.clone())
                .ok_or_else(|| format!("No pending event matches '{event_id}'"))?;
            game.submit_event(&entry_id, result, *position).map(|_| ())
        }
    }
}

fn goal_progress(game: &GameState, config: &RlConfig) -> f64 {
    goal_progress_value(game, &config.goal)
}

fn goal_progress_value(game: &GameState, goal: &GoalSpec) -> f64 {
    match goal {
        GoalSpec::Characteristic { id, value } => {
            if *value <= 0.0 {
                return 1.0;
            }
            (characteristic_value(game, id) / value).clamp(0.0, 1.0)
        }
        GoalSpec::Championship { id } => {
            if goal.reached(game) {
                1.0
            } else {
                (game
                    .player
                    .inventory
                    .iter()
                    .filter(|object| {
                        object.object_type == "achievements"
                            && (object.trophy_championship == *id || object.id.contains(id))
                    })
                    .count() as f64)
                    .min(1.0)
            }
        }
        GoalSpec::Championships { level, count } => {
            if *count == 0 {
                return 1.0;
            }
            let completed = game
                .player
                .inventory
                .iter()
                .filter(|object| {
                    object.object_type == "achievements" && object.trophy_level == *level
                })
                .count();
            (completed as f64 / *count as f64).clamp(0.0, 1.0)
        }
        GoalSpec::AllChampionships => {
            let configured: HashSet<&str> = game
                .catalog
                .quests
                .iter()
                .filter(|quest| quest.quest_type.eq_ignore_ascii_case("championship"))
                .map(|quest| quest.id.as_str())
                .collect();
            if configured.is_empty() {
                return 1.0;
            }
            let completed: HashSet<&str> = game
                .player
                .inventory
                .iter()
                .filter(|object| {
                    object.object_type == "achievements"
                        && configured.contains(object.trophy_championship.as_str())
                })
                .map(|object| object.trophy_championship.as_str())
                .collect();
            (completed.len() as f64 / configured.len() as f64).clamp(0.0, 1.0)
        }
        GoalSpec::Object { .. } | GoalSpec::QuestJoined { .. } => {
            if goal.reached(game) {
                1.0
            } else {
                0.0
            }
        }
        GoalSpec::Manager { min_rank } => {
            if *min_rank == 0 {
                1.0
            } else {
                (crate::manager_level(game) as f64 / *min_rank as f64).clamp(0.0, 1.0)
            }
        }
        GoalSpec::SponsorContracts { count } => {
            if *count == 0 {
                1.0
            } else {
                (game.sponsor_contracts.len() as f64 / *count as f64).clamp(0.0, 1.0)
            }
        }
        GoalSpec::All { goals } => {
            if goals.is_empty() {
                1.0
            } else {
                goals
                    .iter()
                    .map(|goal| goal_progress_value(game, goal))
                    .sum::<f64>()
                    / goals.len() as f64
            }
        }
    }
}

fn status(game: &GameState, config: &RlConfig, steps: u32) -> EpisodeStatus {
    if game.player.dead {
        return EpisodeStatus::Dead;
    }
    if config.goal.reached(game) {
        return EpisodeStatus::GoalReached;
    }
    match run_status(
        game,
        match &config.goal {
            GoalSpec::Characteristic { id, .. } => id.as_str(),
            _ => "",
        },
        match &config.goal {
            GoalSpec::Characteristic { value, .. } => *value,
            _ => f64::MAX,
        },
        config.max_days,
    ) {
        RunStatus::DeadMoney => EpisodeStatus::DeadMoney,
        RunStatus::DeadStamina => EpisodeStatus::DeadStamina,
        RunStatus::Dead => EpisodeStatus::Dead,
        RunStatus::MaxDays => EpisodeStatus::MaxDays,
        RunStatus::GoalReached => EpisodeStatus::GoalReached,
        RunStatus::Ongoing if steps >= config.max_steps => EpisodeStatus::MaxSteps,
        RunStatus::Ongoing => EpisodeStatus::Ongoing,
    }
}

fn observation(
    game: &GameState,
    legal_action_mask: Vec<bool>,
    include_championship_readiness: bool,
) -> Observation {
    let mut characteristics = BTreeMap::new();
    for definition in &game.catalog.player_characteristics {
        characteristics.insert(
            definition.id.clone(),
            game.player
                .characteristics
                .get(&definition.id)
                .copied()
                .unwrap_or(definition.value),
        );
    }
    let mut inventory_ids = game
        .player
        .inventory
        .iter()
        .map(|object| object.id.clone())
        .collect::<Vec<_>>();
    inventory_ids.sort();
    let mut quest_ids = game
        .quest_memberships
        .iter()
        .map(|membership| membership.quest_id.clone())
        .collect::<Vec<_>>();
    quest_ids.sort();
    let mut active_event_ids = game
        .player
        .active_events
        .iter()
        .map(|event| event.event_id.clone())
        .collect::<Vec<_>>();
    active_event_ids.sort();
    let mut pending_event_ids = game
        .pending_events
        .iter()
        .map(|event| event.event_id.clone())
        .collect::<Vec<_>>();
    pending_event_ids.sort();
    let mut championship_readiness = if include_championship_readiness {
        game.catalog
            .quests
            .iter()
            .filter_map(|quest| {
                let plan = crate::planning::quest_entry_plan(game, &quest.id).ok()?;
                Some(ChampionshipReadiness {
                    quest_id: quest.id.clone(),
                    next_event_day: plan.events.first().map(|event| event.next_day),
                    budget_at_first_event: plan.first_event_budget,
                    budget_shortfall: plan.first_event_budget_shortfall,
                    ready_for_first_event: plan.first_event_ready,
                    can_join: plan.eligibility.can_join,
                    readiness_reasons: plan.readiness_reasons,
                })
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    championship_readiness.sort_by(|left, right| left.quest_id.cmp(&right.quest_id));
    Observation {
        schema_version: OBSERVATION_SCHEMA_VERSION,
        current_day: game.current_day,
        days_per_year: game.days_per_year,
        characteristics,
        inventory_ids,
        quest_ids,
        active_event_ids,
        pending_event_ids,
        event_history_count: game.event_history.len(),
        reward_receipt_count: game.reward_receipts.len(),
        championship_readiness,
        legal_action_mask,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Action, EpisodeStatus, GoalSpec, RlConfig, RlEnvironment, ACTION_CATALOGUE_VERSION,
    };

    fn dataset_path() -> &'static str {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career")
    }

    #[test]
    fn action_catalogue_has_stable_ids_and_wait() {
        let environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        assert_eq!(ACTION_CATALOGUE_VERSION, 2);
        assert_eq!(environment.actions()[0].id, 0);
        assert_eq!(environment.actions()[0].action, Action::Wait);
        assert_eq!(environment.actions()[0].key, "wait");
        assert!(environment
            .actions()
            .iter()
            .any(|action| action.key == "service_object:ford_fiesta_st150:service_1"));
    }

    #[test]
    fn seeded_observations_are_reproducible() {
        let left = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        let right = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        assert_eq!(left.observation(), right.observation());
        assert_eq!(left.legal_action_mask(), right.legal_action_mask());
    }

    #[test]
    fn observation_exposes_championship_readiness() {
        let environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        assert_eq!(environment.observation().schema_version, 2);
        assert!(!environment.observation().championship_readiness.is_empty());
        assert!(environment
            .observation()
            .championship_readiness
            .iter()
            .all(|entry| entry.next_event_day.is_some()));
    }

    #[test]
    fn wait_is_legal_at_start_and_advances_time() {
        let mut environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        assert!(environment.legal_action_mask()[0]);
        let before = environment.state().current_day;
        let result = environment.step(0).expect("wait should be a valid action");
        assert_eq!(environment.state().current_day, before + 1);
        assert!(!result.terminated);
        assert_eq!(result.info.status, EpisodeStatus::Ongoing);
    }

    #[test]
    fn checkpoint_round_trip_preserves_episode_state() {
        let mut environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        environment.step(0).expect("initial wait should succeed");
        let checkpoint = environment.checkpoint();
        let encoded = serde_json::to_value(&checkpoint).expect("checkpoint should serialize");
        let restored = RlEnvironment::from_checkpoint(
            serde_json::from_value(encoded).expect("checkpoint should deserialize"),
        );
        assert_eq!(restored.observation(), environment.observation());
        assert_eq!(restored.episode_info(), environment.episode_info());
    }

    #[test]
    fn repeated_wait_advances_until_requested_limit() {
        let mut environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        let result = environment
            .step_repeated(0, 5)
            .expect("repeated wait should succeed");
        assert_eq!(environment.state().current_day, 6);
        assert_eq!(result.info.days_elapsed, 5);
    }

    #[test]
    fn repeated_wait_continues_through_active_job() {
        let mut environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        let action_id = environment
            .actions()
            .iter()
            .position(|action| action.key == "start_activity:part_time_job")
            .expect("part-time job action should be catalogued") as u32;
        assert!(environment.legal_action_mask()[action_id as usize]);
        environment
            .step(action_id)
            .expect("starting the part-time job should succeed");
        assert!(environment
            .state()
            .player
            .active_events
            .iter()
            .any(|event| event.event_id == "part_time_job"));

        let before = environment.state().current_day;
        let result = environment
            .step_repeated(0, 3)
            .expect("repeated wait should advance through an active job");
        assert!(environment.state().current_day > before);
        assert!(result.info.days_elapsed > 0);
    }

    #[test]
    fn parses_supported_goal_forms() {
        assert_eq!(
            GoalSpec::parse("charisma>=100"),
            GoalSpec::Characteristic {
                id: "charisma".into(),
                value: 100.0
            }
        );
        assert_eq!(
            GoalSpec::parse("championship:honda_civic_fm_national"),
            GoalSpec::Championship {
                id: "honda_civic_fm_national".into()
            }
        );
        assert_eq!(
            GoalSpec::parse("trophy:level=1,count=2"),
            GoalSpec::Championships { level: 1, count: 2 }
        );
        assert_eq!(
            GoalSpec::parse("all-championships"),
            GoalSpec::AllChampionships
        );
        assert_eq!(
            GoalSpec::parse("object:maserati_invitation"),
            GoalSpec::Object {
                id: "maserati_invitation".into()
            }
        );
        assert_eq!(
            GoalSpec::parse("joined:amateur_championship"),
            GoalSpec::QuestJoined {
                quest_id: "amateur_championship".into()
            }
        );
        assert_eq!(
            GoalSpec::parse("manager:rank>=1"),
            GoalSpec::Manager { min_rank: 1 }
        );
        assert_eq!(
            GoalSpec::parse("sponsors:min=1"),
            GoalSpec::SponsorContracts { count: 1 }
        );
        assert_eq!(
            GoalSpec::parse("all:manager:rank>=1;sponsors:min=1"),
            GoalSpec::All {
                goals: vec![
                    GoalSpec::Manager { min_rank: 1 },
                    GoalSpec::SponsorContracts { count: 1 },
                ]
            }
        );
    }

    #[test]
    fn rejects_malformed_goal_inputs() {
        for goal in [
            "",
            "charisma",
            "charisma>=oops",
            "charisma>=NaN",
            "championship:",
            "championships:level=oops,count=1",
            "championships:level=1,count=0",
            "championships:level=1,typo=1",
            "championships:level=1,level=2,count=1",
            "all-championship",
            "object:",
            "joined:",
            "manager:rank>=0",
            "sponsors:min=0",
            "all:",
        ] {
            assert!(GoalSpec::try_parse(goal).is_err(), "{goal}");
        }
        assert_eq!(
            GoalSpec::try_parse("charisma>=100").unwrap(),
            GoalSpec::parse("charisma>=100")
        );
        assert_eq!(
            GoalSpec::try_parse("championships:level=1,count=2").unwrap(),
            GoalSpec::Championships { level: 1, count: 2 }
        );
    }

    #[test]
    fn custom_rewards_are_explained_and_terminal_state_is_immutable() {
        let mut config = RlConfig {
            max_steps: 1,
            ..RlConfig::default()
        };
        config.reward.day = -2.0;
        config.reward.step = -0.25;
        config.reward.progress_scale = 0.0;
        config.reward.low_budget_penalty = 0.0;
        config.reward.low_stamina_penalty = 0.0;
        let mut environment = RlEnvironment::new(dataset_path(), 42, config);
        let result = environment.step(0).unwrap();
        assert_eq!(result.reward, -2.25);
        assert_eq!(
            result.info.reward_components.values().sum::<f32>(),
            result.reward
        );
        assert!(result.truncated);
        assert!(!result.terminated);
        let before = environment.observation();
        assert!(environment.step(0).is_err());
        assert_eq!(environment.observation(), before);
    }

    #[test]
    fn masked_actions_do_not_mutate_game_state() {
        let mut environment = RlEnvironment::new(dataset_path(), 42, RlConfig::default());
        let illegal = environment
            .legal_action_mask()
            .iter()
            .position(|allowed| !allowed)
            .unwrap();
        let before = environment.observation();
        let result = environment.step(illegal as u32).unwrap();
        assert!(result.info.error.is_some());
        assert_eq!(result.info.reward_components["invalid_action"], -10.0);
        assert_eq!(environment.observation(), before);
    }

    #[test]
    fn reward_overrides_reject_typos_and_keep_unspecified_defaults() {
        let reward: super::RewardConfig = serde_json::from_str(r#"{"step":-0.1}"#).unwrap();
        assert_eq!(reward.goal, 1000.0);
        assert_eq!(reward.step, -0.1);
        assert!(serde_json::from_str::<super::RewardConfig>(r#"{"stepp":-1}"#).is_err());
    }
}
