pub mod engine;
pub mod headless;
pub mod planning;
pub mod replay;
pub mod rl;
pub mod rng;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use engine::encounter::{EncounterResult, EncounterState};
use engine::loader::{
    validate_dataset_directory, EffectData, EventData, GameCatalog, ObjectData, ObligationData,
    QuestData, TransferPolicy,
};
use engine::plugin::{PluginExecutionLimits, PluginOperation};
use engine::quest_runs::{
    CompletionRule, EnrollmentPolicy, QuestDefinition, QuestRun, QuestRunStatus, RepeatPolicy,
    RewardReceipt,
};
use image::{imageops::FilterType, ImageFormat};
use rand::RngExt;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, State};

pub(crate) fn default_true() -> bool {
    true
}

fn indent_html_lines(lines: Vec<String>, indent: usize) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let padding = " ".repeat(indent);
    let closing_padding = " ".repeat(indent.saturating_sub(2));
    format!(
        "\n{}{}\n{}",
        padding,
        lines.join(&format!("\n{padding}")),
        closing_padding
    )
}

fn championship_rewards_html(value: &str) -> String {
    let entries: Vec<(u32, String)> = value
        .split(';')
        .filter_map(|entry| {
            let (position, amount) = entry.split_once(':')?;
            let position = position.trim().parse::<u32>().ok()?;
            if position == 0 || amount.trim().is_empty() {
                return None;
            }
            Some((position, amount.trim().to_owned()))
        })
        .collect();
    indent_html_lines(
        entries
            .into_iter()
            .map(|(position, amount)| {
                format!(
                    "<li><span class=\"catalog-label\">{} PLACE</span><span class=\"catalog-value\">£{}</span></li>",
                    ordinal(position),
                    escape_dataset_html(&amount),
                )
            })
            .collect(),
        18,
    )
}

fn ordinal(value: u32) -> String {
    let suffix = match value % 100 {
        11..=13 => "th",
        _ => match value % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    };
    format!("{value}{suffix}")
}

fn default_object_level() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub dataset_path: String,
    pub fullscreen: bool,
    pub window_width: u32,
    pub window_height: u32,
    #[serde(default)]
    pub game_directory: String,
    #[serde(default)]
    pub results_directory: String,
    #[serde(default)]
    pub driver_names: Vec<String>,
    #[serde(default = "default_popup_categories")]
    pub popup_categories: Vec<String>,
    #[serde(default = "default_true")]
    pub show_hints: bool,
    #[serde(default)]
    pub debug_mode: bool,
}

fn default_popup_categories() -> Vec<String> {
    vec![
        "Income".into(),
        "Costs applied".into(),
        "Event incoming".into(),
        "My Alarms".into(),
    ]
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dataset_path: "gtr2career".to_string(),
            fullscreen: false,
            window_width: 1440,
            window_height: 900,
            game_directory: r"C:\Program Files (x86)\Steam\steamapps\common\GTR 2 - FIA GT Racing Game".to_string(),
            results_directory: r"C:\Program Files (x86)\Steam\steamapps\common\GTR 2 - FIA GT Racing Game\UserData\Log\Results".to_string(),
            driver_names: Vec::new(),
            popup_categories: default_popup_categories(),
            show_hints: true,
            debug_mode: false,
        }
    }
}

fn app_config_path() -> PathBuf {
    PathBuf::from("cfg.yml")
}

fn read_app_config_file() -> AppConfig {
    let mut config = AppConfig::default();
    let Ok(contents) = std::fs::read_to_string(app_config_path()) else {
        return config;
    };
    for line in contents.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches(|character| character == '"' || character == '\'')
            .trim();
        match key.trim() {
            "dataset_path" if !value.is_empty() => config.dataset_path = value.to_string(),
            "fullscreen" => config.fullscreen = value.eq_ignore_ascii_case("true"),
            "window_width" => {
                config.window_width = value.parse().unwrap_or(config.window_width).max(800)
            }
            "window_height" => {
                config.window_height = value.parse().unwrap_or(config.window_height).max(600)
            }
            "game_directory" if !value.is_empty() => {
                config.game_directory = value.replace("\\\\", "\\")
            }
            "results_directory" if !value.is_empty() => {
                config.results_directory = value.replace("\\\\", "\\")
            }
            "driver_names" => {
                config.driver_names = value
                    .trim_matches(|character| character == '[' || character == ']')
                    .split(',')
                    .map(|name| name.trim().trim_matches('"').trim_matches('\'').to_string())
                    .filter(|name| !name.is_empty())
                    .collect();
            }
            "popup_categories" => {
                config.popup_categories = value
                    .trim_matches(|character| character == '[' || character == ']')
                    .split(',')
                    .map(|category| {
                        category
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .to_string()
                    })
                    .filter(|category| !category.is_empty())
                    .collect();
            }
            "show_hints" => config.show_hints = value.eq_ignore_ascii_case("true"),
            "debug_mode" => config.debug_mode = value.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    config
}

fn write_app_config_file(config: &AppConfig) -> Result<(), String> {
    let dataset_path = config
        .dataset_path
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let game_directory = config
        .game_directory
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let results_directory = config
        .results_directory
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let contents = format!(
        "dataset_path: \"{}\"\nfullscreen: {}\nwindow_width: {}\nwindow_height: {}\ngame_directory: \"{}\"\nresults_directory: \"{}\"\ndriver_names: [{}]\npopup_categories: [{}]\nshow_hints: {}\ndebug_mode: {}\n",
        dataset_path,
        config.fullscreen,
        config.window_width,
        config.window_height,
        game_directory,
        results_directory,
        config.driver_names.iter().map(|name| format!("\"{}\"", name.replace('"', "\\\""))).collect::<Vec<_>>().join(", "),
        config.popup_categories.iter().map(|category| format!("\"{}\"", category.replace('"', "\\\""))).collect::<Vec<_>>().join(", "),
        config.show_hints,
        config.debug_mode,
    );
    std::fs::write(app_config_path(), contents)
        .map_err(|error| format!("Cannot save cfg.yml: {error}"))
}

fn plugin_python_command() -> String {
    if let Ok(python) = std::env::var("TTRPG_PYTHON") {
        if !python.trim().is_empty() {
            return python;
        }
    }

    #[cfg(windows)]
    {
        if let Ok(executable) = std::env::current_exe() {
            if let Some(application_dir) = executable.parent() {
                for candidate in [
                    application_dir.join("python").join("python.exe"),
                    application_dir.join("python.exe"),
                ] {
                    if candidate.is_file() {
                        return candidate.to_string_lossy().into_owned();
                    }
                }
            }
        }
        return "python.exe".to_string();
    }

    #[cfg(not(windows))]
    {
        "python3".to_string()
    }
}

#[tauri::command]
fn get_app_config() -> AppConfig {
    read_app_config_file()
}

#[tauri::command]
fn save_app_config(config: AppConfig) -> Result<AppConfig, String> {
    let mut config = config;
    if config.game_directory.trim().is_empty() {
        config.game_directory = read_app_config_file().game_directory;
    }
    if config.results_directory.trim().is_empty() {
        config.results_directory = read_app_config_file().results_directory;
    }
    write_app_config_file(&config)?;
    Ok(config)
}

fn configured_game_results_directory() -> String {
    let config = read_app_config_file();
    if !config.results_directory.trim().is_empty() {
        return config.results_directory;
    }
    PathBuf::from(config.game_directory)
        .join("UserData")
        .join("Log")
        .join("Results")
        .to_string_lossy()
        .into_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TimeSpeed {
    Paused,
    OneDayEveryFiveSec,
    OneDayPerSec,
    OneWeekPerSec,
    RealTime,
}

#[tauri::command]
fn toggle_alarm(event_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    if game.alarm_event_ids.iter().any(|id| id == &event_id) {
        game.alarm_event_ids.retain(|id| id != &event_id);
    } else {
        game.alarm_event_ids.push(event_id);
    }
    Ok(game.clone())
}

#[tauri::command]
fn set_popup_categories(
    categories: Vec<String>,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let mut config = read_app_config_file();
    config.popup_categories = categories.clone();
    write_app_config_file(&config)?;
    game.popup_categories = categories;
    Ok(game.clone())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ServiceType {
    Service1,
    Service2,
    Service3,
    Service4,
    Service5,
    Service6,
    Service7,
    Service8,
    Service9,
    Service10,
    Service11,
    Service12,
    Service13,
    Service14,
    Service15,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OwnedObject {
    pub id: String,
    #[serde(default)]
    pub definition_id: String,
    #[serde(default)]
    pub instance_id: String,
    pub object_type: String,
    pub name: String,
    pub price: f64,
    #[serde(default)]
    pub purchase_price: f64,
    #[serde(default = "default_object_level")]
    pub level: u32,
    #[serde(default)]
    pub policy_version: u32,
    #[serde(default = "crate::default_true")]
    pub buyable: bool,
    #[serde(default = "crate::default_true")]
    pub sellable: bool,
    #[serde(default)]
    pub reward_only: bool,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub max_owned: u32,
    #[serde(default)]
    pub use_policy: String,
    #[serde(default)]
    pub consume_policy: String,
    pub cost_1: String,
    pub cost_2: String,
    pub cost_3: String,
    pub cost_4: String,
    pub cost_5: String,
    pub cost_6: String,
    pub cost_7: String,
    pub cost_8: String,
    pub cost_9: String,
    pub cost_10: String,
    pub cost_11: String,
    pub cost_12: String,
    pub cost_13: String,
    pub cost_14: String,
    pub cost_15: String,
    pub service_1_needed: bool,
    pub service_2_needed: bool,
    pub service_3_needed: bool,
    pub service_4_needed: bool,
    #[serde(default)]
    pub service_5_needed: bool,
    #[serde(default)]
    pub service_6_needed: bool,
    #[serde(default)]
    pub service_7_needed: bool,
    #[serde(default)]
    pub service_8_needed: bool,
    #[serde(default)]
    pub service_9_needed: bool,
    #[serde(default)]
    pub service_10_needed: bool,
    #[serde(default)]
    pub service_11_needed: bool,
    #[serde(default)]
    pub service_12_needed: bool,
    #[serde(default)]
    pub service_13_needed: bool,
    #[serde(default)]
    pub service_14_needed: bool,
    #[serde(default)]
    pub service_15_needed: bool,
    pub service_1_interval_days: u32,
    pub service_2_interval_days: u32,
    pub service_3_interval_days: u32,
    pub service_4_interval_days: u32,
    pub service_5_interval_days: u32,
    pub service_6_interval_days: u32,
    pub service_7_interval_days: u32,
    pub service_8_interval_days: u32,
    pub service_9_interval_days: u32,
    pub service_10_interval_days: u32,
    pub service_11_interval_days: u32,
    pub service_12_interval_days: u32,
    pub service_13_interval_days: u32,
    pub service_14_interval_days: u32,
    pub service_15_interval_days: u32,
    pub resale_initial_percent: f64,
    pub resale_annual_percent: f64,
    pub resale_min_percent: f64,
    pub purchase_day: u32,
    pub description_html: String,
    #[serde(default)]
    pub license_level: u32,
    #[serde(default)]
    pub license_previous_id: String,
    #[serde(default)]
    pub requires_object_ids: String,
    #[serde(default)]
    pub license_fee: f64,
    #[serde(default)]
    pub lifetime_days: u32,
    #[serde(default)]
    pub expires_day: u32,
    #[serde(default)]
    pub loaned: bool,
    #[serde(default)]
    pub unavailable_until_day: u32,
    #[serde(default)]
    pub trophy_championship: String,
    #[serde(default)]
    pub trophy_position: u32,
    #[serde(default)]
    pub trophy_level: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FrozenDefinitions {
    #[serde(default)]
    pub objects: Vec<ObjectData>,
    #[serde(default)]
    pub events: Vec<EventData>,
    #[serde(default)]
    pub quests: Vec<QuestData>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ObligationState {
    #[serde(default)]
    pub payments: u32,
    #[serde(default)]
    pub faults: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActiveEvent {
    #[serde(alias = "action_id")]
    pub event_id: String,
    pub start_day: u32,
    // Kept only so saves written before per-obligation state was introduced
    // remain readable. New saves persist obligation_states instead.
    #[serde(default, skip_serializing)]
    pub obligation_payments: u32,
    #[serde(default, skip_serializing)]
    pub obligation_faults: u32,
    #[serde(default)]
    pub obligation_states: HashMap<String, ObligationState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChampionshipCompetitor {
    pub name: String,
    pub position: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChampionshipResult {
    pub event_id: String,
    pub race_day: u32,
    pub player_position: u32,
    pub competitors: Vec<ChampionshipCompetitor>,
    #[serde(default)]
    pub pole_position: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChampionshipStanding {
    pub name: String,
    pub points: u32,
}

fn championship_points(quest: &QuestData, position: u32, pole: bool) -> u32 {
    let position_points = quest
        .position_points
        .split(';')
        .filter_map(|entry| {
            let (position_id, points) = entry.split_once(':')?;
            Some((
                position_id.trim().parse::<u32>().ok()?,
                points.trim().parse::<f64>().ok()?,
            ))
        })
        .find(|(position_id, _)| *position_id == position)
        .map(|(_, points)| points.max(0.0).round() as u32)
        .unwrap_or_else(|| {
            if position > 0 && position <= 10 {
                (11 - position) as u32
            } else {
                0
            }
        });
    position_points
        + if pole {
            quest.pole_points.max(0.0).round() as u32
        } else {
            0
        }
}

fn championship_round_awards_points(game: &GameState, quest_id: &str, event_id: &str) -> bool {
    game.catalog
        .championship_rounds
        .iter()
        .find(|round| round.championship_id == quest_id && round.event_id == event_id)
        .map(|round| {
            !matches!(
                normalized(&round.points_awarded).as_str(),
                "" | "no" | "false" | "0" | "n"
            )
        })
        .unwrap_or(true)
}

fn calculate_championship_standings_from_results(
    game: &GameState,
    quest_id: &str,
    results: &[ChampionshipResult],
) -> Vec<ChampionshipStanding> {
    let Some(quest) = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == quest_id)
    else {
        return Vec::new();
    };
    let mut points = HashMap::<String, u32>::new();
    let add = |points: &mut HashMap<String, u32>, name: &str, position: u32, pole: bool| {
        let name = name.trim();
        if name.is_empty() || position == 0 {
            return;
        }
        *points.entry(name.to_string()).or_default() += championship_points(quest, position, pole);
    };
    for result in results {
        let Some(event) = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == result.event_id)
        else {
            continue;
        };
        if event.quest_id != quest_id
            || !championship_round_awards_points(game, quest_id, &event.id)
        {
            continue;
        }
        let player_name = if game.player.name.trim().is_empty() {
            "You"
        } else {
            game.player.name.trim()
        };
        if result.player_position == 0 {
            // A missed round or DNF is a classified zero-point non-finish,
            // not an omitted result.
            points.entry(player_name.to_string()).or_default();
        } else {
            add(
                &mut points,
                player_name,
                result.player_position,
                result.pole_position,
            );
        }
        for competitor in &result.competitors {
            add(&mut points, &competitor.name, competitor.position, false);
        }
    }
    let mut standings = points
        .into_iter()
        .map(|(name, points)| ChampionshipStanding { name, points })
        .collect::<Vec<_>>();
    standings.sort_by(|left, right| {
        right
            .points
            .cmp(&left.points)
            .then_with(|| left.name.cmp(&right.name))
    });
    standings
}

fn calculate_championship_standings(
    game: &GameState,
    quest_id: &str,
    current_event_id: &str,
    current_player_position: Option<u32>,
    current_competitors: &[ChampionshipCompetitor],
    current_pole: bool,
) -> Vec<ChampionshipStanding> {
    let mut results = game.championship_results.clone();
    if championship_round_awards_points(game, quest_id, current_event_id) {
        results.push(ChampionshipResult {
            event_id: current_event_id.to_string(),
            race_day: game.current_day,
            player_position: current_player_position.unwrap_or(0),
            competitors: current_competitors.to_vec(),
            pole_position: current_pole,
        });
    }
    calculate_championship_standings_from_results(game, quest_id, &results)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventLogEntry {
    pub id: String,
    pub day: u32,
    pub event: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAlert {
    pub id: String,
    pub title: String,
    pub message: String,
}

fn queue_progression_alert(game: &mut GameState, id: &str, title: &str, message: String) {
    if game.pending_alerts.iter().any(|alert| alert.id == id) {
        return;
    }
    game.pending_alerts.push(GameAlert {
        id: id.into(),
        title: title.into(),
        message,
    });
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub portrait_data_url: Option<String>,
    pub age_days: u32,
    pub characteristics: std::collections::HashMap<String, f64>,
    pub inventory: Vec<OwnedObject>,
    #[serde(alias = "active_actions")]
    pub active_events: Vec<ActiveEvent>,
    #[serde(default)]
    #[serde(alias = "last_action_day")]
    pub last_event_day: Option<u32>,
    #[serde(default)]
    pub sickness_start_day: Option<u32>,
    #[serde(default)]
    pub sickness_salary_blocked_until_day: Option<u32>,
    #[serde(default)]
    pub exhaustion_until_day: u32,
    #[serde(default)]
    pub budget_negative_since_day: Option<u32>,
    #[serde(default)]
    pub budget_negative_grace_days: Option<u32>,
    #[serde(default)]
    pub dead: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    #[serde(default = "default_save_version")]
    pub save_version: u32,
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_engine_version")]
    pub engine_version: String,
    #[serde(default)]
    pub dataset_revision: String,
    #[serde(default)]
    pub dataset_revision_number: u32,
    #[serde(default)]
    pub dataset_id: String,
    #[serde(default)]
    pub dataset_addons: Vec<String>,
    #[serde(default)]
    pub frozen_definitions: FrozenDefinitions,
    pub player: Player,
    pub catalog: GameCatalog,
    #[serde(default)]
    pub dataset_path: String,
    pub time_speed: TimeSpeed,
    pub current_day: u32,
    pub days_per_year: u32,
    pub pending_alerts: Vec<GameAlert>,
    pub cost_ledger: Vec<CostOccurrence>,
    #[serde(default)]
    pub pending_events: Vec<PendingEvent>,
    #[serde(default)]
    pub event_history: Vec<EventHistory>,
    #[serde(default)]
    pub achievement_history: Vec<AchievementRecord>,
    #[serde(default, alias = "championship_memberships")]
    pub quest_memberships: Vec<QuestMembership>,
    #[serde(default)]
    pub quest_runs: Vec<QuestRun>,
    #[serde(default)]
    pub reward_receipts: Vec<RewardReceipt>,
    #[serde(default)]
    pub championship_results: Vec<ChampionshipResult>,
    #[serde(default)]
    pub event_log: Vec<EventLogEntry>,
    #[serde(default)]
    pub last_race_day: Option<u32>,
    #[serde(default)]
    pub active_encounter: Option<EncounterState>,
    #[serde(default)]
    pub last_encounter_result: Option<EncounterResult>,
    #[serde(default)]
    #[serde(alias = "pending_sponsor_action_id")]
    pub pending_sponsor_event_id: Option<String>,
    #[serde(default)]
    pub sponsor_contracts: Vec<SponsorContract>,
    #[serde(default)]
    pub manager_sponsor_offer_ids: Vec<String>,
    #[serde(default)]
    pub manager_sponsor_offer_cooldown_until_day: u32,
    #[serde(default)]
    pub manager_sponsor_offer_expires_day: u32,
    #[serde(default)]
    pub manager_promises: Vec<ManagerPromise>,
    #[serde(default)]
    pub rng_state: u64,
    #[serde(default)]
    pub alarm_event_ids: Vec<String>,
    #[serde(default)]
    pub popup_categories: Vec<String>,
    #[serde(default = "default_next_object_instance_id")]
    pub next_object_instance_id: u64,
}

impl GameState {
    pub fn has_reward_receipt(&self, source_run_id: &str, reward_id: &str) -> bool {
        self.reward_receipts
            .iter()
            .any(|receipt| receipt.has_identity(source_run_id, reward_id))
    }

    pub fn record_reward_receipt(&mut self, receipt: RewardReceipt) -> Result<(), String> {
        if self.has_reward_receipt(&receipt.source_run_id, &receipt.reward_id)
            || self
                .reward_receipts
                .iter()
                .any(|existing| existing.receipt_id == receipt.receipt_id)
        {
            return Err(format!(
                "Reward receipt '{}' has already been recorded",
                receipt.receipt_id
            ));
        }
        self.reward_receipts.push(receipt);
        Ok(())
    }
}

fn quest_run_definition(game: &GameState, quest_id: &str) -> Result<QuestDefinition, String> {
    let quest = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == quest_id)
        .ok_or_else(|| format!("Quest '{quest_id}' is not configured"))?;
    let split_ids = |value: &str| {
        value
            .split(';')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()
    };
    let enrollment_policy = match quest.enrollment_policy.trim().to_ascii_lowercase().as_str() {
        "automatic" => EnrollmentPolicy::Automatic,
        "scheduled" => EnrollmentPolicy::Scheduled,
        _ => EnrollmentPolicy::Manual,
    };
    let repeat_policy = match quest.repeat_policy.trim().to_ascii_lowercase().as_str() {
        "repeatable" => RepeatPolicy::Repeatable,
        "periodic" => RepeatPolicy::Periodic,
        _ => RepeatPolicy::Once,
    };
    let required_event_ids: Vec<String> = split_ids(&quest.required_event_ids);
    let completion = match quest.completion_mode.trim().to_ascii_lowercase().as_str() {
        "points" => CompletionRule::Points {
            target: quest.success_points,
        },
        "noncompetitive" | "non_competitive" => CompletionRule::NonCompetitive {
            required_successes: required_event_ids.len().max(1),
        },
        _ => CompletionRule::AllRequired,
    };
    Ok(QuestDefinition {
        quest_id: quest.id.clone(),
        enrollment_policy,
        repeat_policy,
        completion,
        required_event_ids,
        optional_event_ids: split_ids(&quest.optional_event_ids),
    })
}

/// Finalize a generic persistent quest run and issue its reward at most once.
///
/// This is deliberately separate from the legacy racing finalization path.
/// The configured quest definition supplies the completion rule; the run and
/// receipt remain the durable source of truth across retries and reloads.
pub fn finalize_quest_run_for_sim(
    game: &mut GameState,
    run_id: &str,
    reward_id: &str,
) -> Result<Option<RewardReceipt>, String> {
    if run_id.trim().is_empty() || reward_id.trim().is_empty() {
        return Err("Quest run and reward IDs cannot be empty".into());
    }
    let run_index = game
        .quest_runs
        .iter()
        .position(|run| run.run_id == run_id)
        .ok_or_else(|| format!("Quest run '{run_id}' was not found"))?;
    if game.quest_runs[run_index].status == QuestRunStatus::Finalized {
        return game
            .reward_receipts
            .iter()
            .find(|receipt| receipt.has_identity(run_id, reward_id))
            .cloned()
            .map(Some)
            .ok_or_else(|| {
                format!("Quest run '{run_id}' is finalized without reward '{reward_id}'")
            });
    }

    let quest_id = game.quest_runs[run_index].quest_id.clone();
    let quest_level = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == quest_id)
        .map(|quest| quest.level)
        .ok_or_else(|| format!("Quest '{quest_id}' is not configured"))?;
    let definition = quest_run_definition(game, &quest_id)?;
    let mut staged = game.clone();
    let completion_status = {
        let run = staged
            .quest_runs
            .get_mut(run_index)
            .expect("quest run index was obtained from the original state");
        run.finalize(&definition.completion)
            .map_err(|error| error.to_string())?;
        run.status.clone()
    };

    let receipt = if completion_status == QuestRunStatus::Completed {
        if let Some(receipt) = staged
            .reward_receipts
            .iter()
            .find(|receipt| receipt.has_identity(run_id, reward_id))
            .cloned()
        {
            Some(receipt)
        } else {
            let receipt = RewardReceipt::new(
                run_id,
                reward_id,
                None,
                Some(quest_level.to_string()),
                std::collections::BTreeMap::from([
                    ("quest_id".into(), definition.quest_id.clone()),
                    ("source".into(), "quest-run-finalization".into()),
                ]),
                staged.current_day,
            );
            staged.record_reward_receipt(receipt.clone())?;
            Some(receipt)
        }
    } else {
        None
    };

    staged.quest_runs[run_index]
        .mark_finalized()
        .map_err(|error| error.to_string())?;
    *game = staged;
    Ok(receipt)
}

fn default_next_object_instance_id() -> u64 {
    1
}

fn default_save_version() -> u32 {
    engine::save::CURRENT_SAVE_VERSION
}

fn default_schema_version() -> u32 {
    engine::save::CURRENT_SCHEMA_VERSION
}

fn default_engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum RunStatus {
    Ongoing,
    GoalReached,
    DeadMoney,
    DeadStamina,
    Dead,
    MaxDays,
}

pub fn roll(game: &mut GameState) -> f64 {
    rng::next_f64(&mut game.rng_state)
}

pub fn run_status(
    game: &GameState,
    goal_characteristic: &str,
    goal_value: f64,
    max_days: u32,
) -> RunStatus {
    if game.player.dead {
        return RunStatus::Dead;
    }
    if game
        .player
        .characteristics
        .get(goal_characteristic)
        .copied()
        .unwrap_or(0.0)
        >= goal_value
    {
        return RunStatus::GoalReached;
    }
    if game.catalog.terminal_conditions.currency_below_zero
        && game
            .catalog
            .resource_roles
            .currency
            .as_ref()
            .and_then(|id| game.player.characteristics.get(id))
            .is_some_and(|value| *value < 0.0)
    {
        return RunStatus::DeadMoney;
    }
    if game.catalog.terminal_conditions.recovery_at_or_below_zero
        && game
            .catalog
            .resource_roles
            .recovery
            .as_ref()
            .and_then(|id| game.player.characteristics.get(id))
            .is_some_and(|value| *value <= 0.0)
    {
        return RunStatus::DeadStamina;
    }
    if game.current_day.saturating_sub(1) >= max_days {
        return RunStatus::MaxDays;
    }
    RunStatus::Ongoing
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestMembership {
    #[serde(alias = "championship_id")]
    pub quest_id: String,
    pub joined_day: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingEvent {
    pub id: String,
    pub event_id: String,
    pub object_id: String,
    pub entered_day: u32,
    #[serde(default)]
    pub duration_days: u32,
    #[serde(default)]
    pub rented: bool,
    #[serde(default)]
    pub rental_expires_day: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventHistory {
    pub id: String,
    pub event_id: String,
    pub object_id: String,
    pub entered_day: u32,
    pub result: String,
    pub outcome: String,
    pub reward_awarded: f64,
    #[serde(default)]
    pub charisma_reward_awarded: f64,
    #[serde(default)]
    pub damage_type: String,
    #[serde(default)]
    pub player_position: u32,
    #[serde(default)]
    pub pole_position: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AchievementRecord {
    pub id: String,
    pub championship_id: String,
    pub championship_name: String,
    pub level: u32,
    pub position: u32,
    pub achieved_day: u32,
    pub win: bool,
    #[serde(default = "default_achievement_count")]
    pub count: u32,
}

fn default_achievement_count() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostOccurrence {
    pub id: String,
    pub cost_id: String,
    pub rule_id: String,
    pub amount: f64,
    pub created_day: u32,
    pub due_day: u32,
    pub status: String,
    pub source_type: String,
    pub source_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventStartResult {
    pub event_name: String,
    pub success: bool,
    pub payout_received: f64,
    pub cost_paid: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEligibility {
    pub event_id: String,
    pub selection_id: String,
    pub definition_id: String,
    pub available: bool,
    pub rented: bool,
    #[serde(default)]
    pub ready_apart_from_schedule: bool,
    pub reason: String,
    #[serde(default)]
    pub reason_code: String,
    #[serde(default)]
    pub failed_facts: Vec<String>,
    pub entry_fee: f64,
    pub stamina_cost: f64,
    pub rental_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectTransactionEligibility {
    pub object_id: String,
    pub owned_count: u32,
    pub can_acquire: bool,
    pub acquire_reason: String,
    pub can_sell: bool,
    pub sell_reason: String,
    pub buyable: bool,
    pub sellable: bool,
    pub reward_only: bool,
    pub max_owned: u32,
    pub transfer_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventResult {
    pub event_name: String,
    pub outcome: String,
    pub entry_fee_paid: f64,
    pub reward_awarded: f64,
    pub charisma_reward_awarded: f64,
    pub sponsor_payment: f64,
    #[serde(default)]
    pub sponsor_bonus: f64,
    pub message: String,
    pub damage_type: String,
    #[serde(default)]
    pub championship_standings: Vec<ChampionshipStanding>,
}

pub struct AppState(pub Mutex<GameState>, pub Mutex<replay::Recorder>);

fn record_transition(
    state: &AppState,
    action_key: impl Into<String>,
    before: &GameState,
    after: &GameState,
    replayable: bool,
    error: Option<String>,
) {
    if let Ok(mut recorder) = state.1.lock() {
        recorder.record(action_key, before, after, replayable, error);
    }
}

pub(crate) struct SponsorNegotiationProcessState(
    pub(crate) Mutex<Option<SponsorNegotiationProcess>>,
);

pub(crate) struct SponsorNegotiationProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    event_id: String,
    target_id: String,
    target_name: String,
    car_object_id: String,
    stamina_cost: f64,
}

#[derive(Debug, Clone, Serialize)]
struct SponsorNegotiationStart {
    state: serde_json::Value,
    game_state: GameState,
}

#[derive(Debug, Clone, Serialize)]
struct SponsorNegotiationActionResult {
    state: serde_json::Value,
    game_state: GameState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaceResultsPluginResponse {
    result: String,
    player_position: u32,
    competitors: Vec<ChampionshipCompetitor>,
    #[serde(default)]
    damage_type: String,
    #[serde(default)]
    pole_position: bool,
    #[serde(default)]
    standings: Vec<ChampionshipStanding>,
    #[serde(default)]
    driver_name: String,
    #[serde(default)]
    detected_file: String,
    #[serde(default)]
    track_id: String,
    #[serde(default)]
    aidb: String,
    #[serde(default)]
    racers: Vec<serde_json::Value>,
    #[serde(default)]
    import_error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SponsorContract {
    pub id: String,
    pub sponsor_id: String,
    pub sponsor_name: String,
    pub sponsor_tier: String,
    pub scope: String,
    #[serde(default)]
    pub race_tier: String,
    #[serde(default)]
    pub target_id: String,
    #[serde(default)]
    pub target_name: String,
    pub signed_day: u32,
    #[serde(default)]
    pub starts_day: u32,
    pub expires_day: u32,
    pub initial_money: f64,
    pub monthly_payment: f64,
    pub entry_fees: bool,
    pub maintenance: bool,
    pub repair_coverage: f64,
    pub car: bool,
    #[serde(default)]
    pub car_object_id: String,
    pub gear: bool,
    pub result_bonus: f64,
    pub dnf_penalty: f64,
    #[serde(default)]
    pub last_payment_day: u32,
    #[serde(default)]
    pub evaluation_races: u32,
    #[serde(default)]
    pub renewal_top_position: u32,
    #[serde(default)]
    pub last_review_day: u32,
    #[serde(default)]
    pub progression_edge_id: String,
    #[serde(default)]
    pub manager_promise_id: String,
    #[serde(default)]
    pub evaluation_races_completed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerPromise {
    pub id: String,
    pub edge_id: String,
    pub source_id: String,
    pub target_id: String,
    pub sponsor_event_id: String,
    pub offered_day: u32,
    pub expires_day: u32,
    pub status: String,
    pub minimum_position: u32,
    pub requires_win: bool,
    pub fallback_route_id: String,
}

fn run_race_results_plugin(
    game: &GameState,
    event: &EventData,
    result: &str,
    player_position: Option<u32>,
    competitors: &[ChampionshipCompetitor],
    interactive: bool,
    autodetect: bool,
) -> Result<RaceResultsPluginResponse, String> {
    run_race_results_plugin_with_file(
        game,
        event,
        result,
        player_position,
        competitors,
        interactive,
        autodetect,
        None,
    )
}

fn run_race_results_plugin_with_file(
    game: &GameState,
    event: &EventData,
    result: &str,
    player_position: Option<u32>,
    competitors: &[ChampionshipCompetitor],
    interactive: bool,
    autodetect: bool,
    results_file: Option<&str>,
) -> Result<RaceResultsPluginResponse, String> {
    if !event.plugin_id.trim().is_empty() {
        let manifest = game
            .catalog
            .plugin_manifest(&event.plugin_id)?
            .ok_or_else(|| format!("Declared plugin '{}' was not found", event.plugin_id))?;
        let request_payload = serde_json::json!({
            "result": result,
            "interactive": interactive,
            "autodetect": autodetect,
            "dataset_path": game.dataset_path,
            "event": event,
            "description": std::fs::read_to_string(
                Path::new(&game.dataset_path).join(&event.description_html)
            ).unwrap_or_else(|_| event.description_html.clone()),
            "max_reward_position": event.position_rewards
                .split(';')
                .filter_map(|value| value.trim().parse::<u32>().ok())
                .max()
                .unwrap_or(0),
            "player_position": player_position,
            "player_name": game.player.name,
            "driver_names": read_app_config_file().driver_names,
            "competitors": competitors,
            "results_directory": configured_game_results_directory(),
            "results_file": results_file,
        });
        let response = manifest
            .execute_operation(
                Path::new(&game.dataset_path),
                PluginOperation::ProvideResult,
                request_payload,
                PluginExecutionLimits::default(),
            )
            .map_err(|error| error.to_string())?;
        let result = response
            .results
            .first()
            .ok_or_else(|| "Declared plugin returned no result".to_string())?;
        return serde_json::from_value(result.value.clone())
            .map_err(|error| format!("Declared plugin returned an invalid race result: {error}"));
    }
    let configured_path = std::env::var("TTRPG_RACE_RESULTS_PLUGIN")
        .unwrap_or_else(|_| "gtr2career/plugins/race_results.py".into());
    let configured_path = PathBuf::from(configured_path);
    let plugin_path = if configured_path.exists() {
        configured_path
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../gtr2career/plugins/race_results.py")
    };
    if !plugin_path.is_file() {
        return Err(format!(
            "Race-results plugin was not found at '{}'. Set TTRPG_RACE_RESULTS_PLUGIN to its path.",
            plugin_path.display()
        ));
    }

    let request = serde_json::json!({
        "result": result,
        "interactive": interactive,
        "autodetect": autodetect,
        "dataset_path": game.dataset_path,
        "event": event,
        "description": std::fs::read_to_string(
            Path::new(&game.dataset_path).join(&event.description_html)
        ).unwrap_or_else(|_| event.description_html.clone()),
        "max_reward_position": event.position_rewards
            .split(';')
            .filter_map(|entry| entry.split(':').next()?.trim().parse::<u32>().ok())
            .max()
            .unwrap_or(if event.reward_pool > 0.0 { 3 } else { 1 }),
        "damage_options": game.catalog.cost_rules.iter()
            .filter(|rule| !rule.damage_type.trim().is_empty())
            .map(|rule| {
                serde_json::json!({
                    "id": rule.damage_type,
                    "name": game.catalog.costs.iter()
                        .find(|cost| cost.id == rule.cost_id)
                        .map(|cost| cost.name.clone())
                        .unwrap_or_else(|| rule.damage_type.clone()),
                })
            })
            .collect::<Vec<_>>(),
        "player_position": player_position.unwrap_or(0),
        "player_name": game.player.name,
        "driver_names": read_app_config_file().driver_names,
        "competitors": competitors,
        "previous_results": game.championship_results,
        "events": game.catalog.events,
        "championship_rounds": game.catalog.championship_rounds,
        "results_directory": configured_game_results_directory(),
        "results_file": results_file,
    });
    let python = plugin_python_command();
    let mut child = Command::new(&python)
        .arg(&plugin_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start race-results plugin with '{python}': {error}"))?;
    let mut plugin_stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Race-results plugin stdin was unavailable".to_string())?;
    if let Err(error) = plugin_stdin.write_all(request.to_string().as_bytes()) {
        drop(plugin_stdin);
        let output = child
            .wait_with_output()
            .map_err(|wait_error| {
                format!(
                    "Could not send data to race-results plugin: {error}; plugin could not be read after exiting: {wait_error}"
                )
            })?;
        let plugin_log = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if plugin_log.is_empty() {
            format!("Could not send data to race-results plugin: {error}")
        } else {
            format!(
                "Could not send data to race-results plugin: {error}; plugin error: {plugin_log}"
            )
        });
    }
    drop(plugin_stdin);
    let output = child
        .wait_with_output()
        .map_err(|error| format!("Race-results plugin failed to finish: {error}"))?;
    let plugin_log = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !plugin_log.is_empty() {
        eprintln!("[race-results-plugin] {plugin_log}");
    }
    if !output.status.success() {
        let response_error = serde_json::from_slice::<serde_json::Value>(&output.stdout)
            .ok()
            .and_then(|response| {
                response
                    .get("error")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            });
        let details = response_error.or_else(|| (!plugin_log.is_empty()).then_some(plugin_log));
        return Err(match details {
            Some(details) => format!("Race-results plugin failed: {details}"),
            None => format!("Race-results plugin exited with {}", output.status),
        });
    }
    let response: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Race-results plugin returned invalid JSON: {error}"))?;
    if let Some(error) = response.get("error").and_then(serde_json::Value::as_str) {
        return Err(format!("Race-results plugin rejected the result: {error}"));
    }
    serde_json::from_value(response)
        .map_err(|error| format!("Race-results plugin returned an invalid response: {error}"))
}

const DEFAULT_THEME_COLORS: &[(&str, &str)] = &[
    ("app_background", "#0F172A"),
    ("surface_background", "#1E293B"),
    ("surface_border", "#334155"),
    ("control_border", "#475569"),
    ("control_background", "#334155"),
    ("primary_accent", "#2563EB"),
    ("primary_accent_border", "#93C5FD"),
    ("primary_text", "#F8FAFC"),
    ("secondary_text", "#E2E8F0"),
    ("muted_text", "#94A3B8"),
    ("subtle_text", "#CBD5E1"),
    ("link_text", "#BFDBFE"),
    ("dark_text", "#0F172A"),
    ("white_text", "#FFFFFF"),
    ("success_text", "#86EFAC"),
    ("success_background", "#166534"),
    ("warning_text", "#FBBF24"),
    ("warning_background", "#854D0E"),
    ("pending_background", "#3F474D"),
    ("error_text", "#FCA5A5"),
    ("error_background", "#7F1D1D"),
    ("error_border", "#EF4444"),
    ("error_light_text", "#FEE2E2"),
    ("info_background", "#1E3A8A"),
    ("info_border", "#3B82F6"),
    ("info_text", "#BFDBFE"),
    ("progress_background", "#334155"),
    ("progress_high", "#22C55E"),
    ("progress_medium", "#EAB308"),
    ("progress_low", "#EF4444"),
    ("modal_overlay", "#020617"),
    ("modal_overlay_dark", "#000000"),
    ("light_surface", "#F8FAFC"),
    ("light_frame", "#FFFFFF"),
    ("danger_action", "#EF4444"),
    ("attention_text", "#F59E0B"),
    ("danger_text", "#B91C1C"),
    ("speed_normal_text", "#BBF7D0"),
    ("speed_fast_text", "#FEF08A"),
    ("speed_fastest_text", "#FED7AA"),
];

#[derive(Debug, Deserialize)]
struct ThemeColorRow {
    element_id: String,
    hex_color: String,
}

fn default_theme_colors() -> HashMap<String, String> {
    DEFAULT_THEME_COLORS
        .iter()
        .map(|(id, color)| ((*id).to_string(), (*color).to_string()))
        .collect()
}

fn read_theme_colors(dataset_path: &str) -> HashMap<String, String> {
    let path = Path::new(dataset_path).join("colors.csv");
    let mut colors = default_theme_colors();
    let Ok(mut reader) = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
    else {
        return colors;
    };
    for row in reader.deserialize::<ThemeColorRow>().flatten() {
        if row.hex_color.len() == 7
            && row.hex_color.starts_with('#')
            && row.hex_color[1..]
                .chars()
                .all(|value| value.is_ascii_hexdigit())
        {
            colors.insert(row.element_id, row.hex_color.to_ascii_uppercase());
        }
    }
    colors
}

#[derive(Debug, Clone, Default)]
struct TriggerContext {
    trigger_type: String,
    trigger_ref: String,
    source_type: String,
    source_id: String,
    outcome: Option<String>,
    tags: Vec<String>,
    object_type: Option<String>,
    damage_type: Option<String>,
}

fn calculate_interval_days(freq: u32, unit: &str) -> u32 {
    let multiplier = match unit.trim().to_lowercase().as_str() {
        "day" | "days" => 1,
        "month" | "months" => 30,
        "week" | "weeks" => 7,
        "year" | "years" => 365,
        _ => 1,
    };
    freq * multiplier
}

fn event_duration_days(event: &EventData) -> u32 {
    match event.duration_unit.trim().to_lowercase().as_str() {
        "day" | "days" => event.duration_value,
        "week" | "weeks" => event.duration_value.saturating_mul(7),
        "hour" | "hours" | "minute" | "minutes" => 0,
        _ => 0,
    }
}

fn sponsor_payout(action: &EventData, position: u32) -> f64 {
    let entries = action
        .sponsor_payouts
        .split(';')
        .filter_map(|entry| {
            let (key, value) = entry.split_once(':')?;
            Some((
                key.trim().to_ascii_lowercase(),
                value.trim().parse::<f64>().ok()?,
            ))
        })
        .collect::<Vec<_>>();
    entries
        .iter()
        .find(|(key, _)| key == &position.to_string())
        .map(|(_, amount)| *amount)
        .or_else(|| {
            entries
                .iter()
                .find(|(key, _)| key == "default")
                .map(|(_, amount)| *amount)
        })
        .unwrap_or(0.0)
}

fn configured_position_reward(position_rewards: &str, position: u32) -> Option<f64> {
    if position == 0 {
        return None;
    }
    position_rewards.split(';').find_map(|entry| {
        let (configured_position, amount) = entry.split_once(':')?;
        (configured_position.trim().parse::<u32>().ok()? == position)
            .then(|| amount.trim().parse::<f64>().ok())
            .flatten()
    })
}

fn event_reward(event: &EventData, position: u32) -> f64 {
    if event.position_rewards.trim().is_empty() {
        event.reward_pool
    } else {
        configured_position_reward(&event.position_rewards, position).unwrap_or(0.0)
    }
}

fn championship_reward(quest: &QuestData, position: u32) -> f64 {
    configured_position_reward(&quest.championship_rewards, position).unwrap_or(0.0)
}

fn is_final_championship_race(game: &GameState, event: &EventData) -> bool {
    !event.quest_id.trim().is_empty()
        && (event.tags.split(';').any(|tag| normalized(tag) == "finale")
            || !game.catalog.events.iter().any(|candidate| {
                candidate.quest_id == event.quest_id && candidate.day_of_year > event.day_of_year
            }))
}

fn player_championship_position(
    game: &GameState,
    standings: &[ChampionshipStanding],
) -> Option<u32> {
    standings
        .iter()
        .position(|standing| {
            standing.name.eq_ignore_ascii_case("you")
                || (!game.player.name.trim().is_empty()
                    && standing.name.eq_ignore_ascii_case(game.player.name.trim()))
        })
        .map(|position| position as u32 + 1)
}

fn championship_standings_for_season(
    game: &GameState,
    quest_id: &str,
    race_day: u32,
) -> Vec<ChampionshipStanding> {
    let days_per_year = game.days_per_year.max(1);
    let season = race_day.saturating_sub(1) / days_per_year;
    let results = game
        .championship_results
        .iter()
        .filter(|result| {
            result.race_day.saturating_sub(1) / days_per_year == season
                && game
                    .catalog
                    .events
                    .iter()
                    .any(|event| event.id == result.event_id && event.quest_id == quest_id)
        })
        .cloned()
        .collect::<Vec<_>>();
    calculate_championship_standings_from_results(game, quest_id, &results)
}

fn player_has_classified_championship_result(
    game: &GameState,
    quest_id: &str,
    race_day: u32,
) -> bool {
    let days_per_year = game.days_per_year.max(1);
    let season = race_day.saturating_sub(1) / days_per_year;
    game.championship_results.iter().any(|result| {
        result.player_position > 0
            && result.race_day.saturating_sub(1) / days_per_year == season
            && game.catalog.events.iter().any(|event| {
                event.id == result.event_id
                    && event.quest_id == quest_id
                    && championship_round_awards_points(game, quest_id, &event.id)
            })
    })
}

fn complete_championship_season(
    game: &mut GameState,
    quest: &QuestData,
    race_day: u32,
    standings: &[ChampionshipStanding],
    final_position: Option<u32>,
) {
    // the season is over: drop the alarms enrolment added. Events recur next
    // year under the same ids, so leaving them set would keep the calendar
    // marking (and alerting about) races of a championship the player has not
    // joined again.
    let quest_event_ids: Vec<String> = game
        .catalog
        .events
        .iter()
        .filter(|event| event.quest_id == quest.id)
        .map(|event| event.id.clone())
        .collect();
    game.alarm_event_ids
        .retain(|id| !quest_event_ids.iter().any(|event_id| event_id == id));
    let standings_text = standings
        .iter()
        .enumerate()
        .map(|(index, standing)| format!("{}. {} ({})", index + 1, standing.name, standing.points))
        .collect::<Vec<_>>()
        .join(", ");
    game.pending_alerts.push(GameAlert {
        id: format!("championship_complete_{}_{}", quest.id, race_day),
        title: "Championship complete".into(),
        message: if standings_text.is_empty() {
            format!("{} has ended.", quest.id)
        } else {
            format!(
                "{} has ended. Final standings: {}.",
                quest.id, standings_text
            )
        },
    });
    if let Some(final_position) = final_position {
        review_sponsor_contracts(game, &quest.id, final_position);
    }
    grant_championship_completion_objects(game, quest, final_position, true);
    grant_test_invitations(game, quest, final_position);
    if let Some(position) = final_position.filter(|position| *position <= 3) {
        award_championship_achievement(game, quest, position, race_day, true);
    }
}

fn achievement_record_id(championship_id: &str, position: u32) -> String {
    format!("championship_{}_{}", championship_id, position)
}

fn award_championship_achievement(
    game: &mut GameState,
    quest: &QuestData,
    position: u32,
    achieved_day: u32,
    announce: bool,
) -> bool {
    if position == 0 || position > 3 {
        return false;
    }
    let mut changed = false;
    if let Some(base_trophy) = game
        .catalog
        .objects
        .iter()
        .find(|object| object.object_type == "achievements")
        .cloned()
    {
        let trophy_id = format!("trophy_{}_{}_level_{}", quest.id, position, quest.level);
        if !game
            .player
            .inventory
            .iter()
            .any(|object| object.id == trophy_id || object.definition_id == trophy_id)
        {
            let mut trophy = base_trophy;
            trophy.id = trophy_id;
            trophy.name = format!(
                "{} - {} place Trophy (Level {})",
                quest.name, position, quest.level
            );
            trophy.trophy_championship = quest.name.clone();
            trophy.trophy_position = position;
            trophy.trophy_level = quest.level;
            let owned = build_owned_object(&trophy, game, false, 0);
            game.player.inventory.push(owned);
            changed = true;
            if announce && position == 1 {
                queue_progression_alert(
                    game,
                    &format!("achievement_championship_win_{}", quest.id),
                    "Championship won",
                    format!(
                        "You won {}. Check the championship calendar for the next higher-level series you can now prepare to enter.",
                        quest.name
                    ),
                );
            }
        }
    }
    let achievement_id = achievement_record_id(&quest.id, position);
    if let Some(record) = game
        .achievement_history
        .iter_mut()
        .find(|record| record.id == achievement_id)
    {
        if announce {
            record.count = record.count.max(1).saturating_add(1);
            record.achieved_day = achieved_day;
            changed = true;
        }
    } else {
        game.achievement_history.push(AchievementRecord {
            id: achievement_id,
            championship_id: quest.id.clone(),
            championship_name: quest.name.clone(),
            level: quest.level,
            position,
            achieved_day,
            win: position == 1,
            count: 1,
        });
        changed = true;
    }
    changed
}

fn backfill_achievement_history(game: &mut GameState) -> bool {
    let mut changed = false;
    let mut seen_history_ids = HashSet::<String>::new();
    game.achievement_history.retain_mut(|record| {
        let canonical_id = achievement_record_id(&record.championship_id, record.position);
        if record.id != canonical_id {
            record.id = canonical_id;
            changed = true;
        }
        record.count = record.count.max(1);
        if seen_history_ids.insert(record.id.clone()) {
            true
        } else {
            changed = true;
            false
        }
    });
    let inventory_len = game.player.inventory.len();
    let mut seen_achievement_definitions = HashSet::<String>::new();
    game.player.inventory.retain(|object| {
        if !object.object_type.eq_ignore_ascii_case("achievements") {
            return true;
        }
        let definition = if !object.definition_id.trim().is_empty() {
            object.definition_id.clone()
        } else {
            object.id.clone()
        };
        seen_achievement_definitions.insert(definition)
    });
    changed |= game.player.inventory.len() != inventory_len;
    let records = game
        .player
        .inventory
        .iter()
        .filter(|object| {
            object.object_type == "achievements"
                && !object.trophy_championship.trim().is_empty()
                && object.trophy_position > 0
        })
        .map(|object| {
            let quest = game.catalog.quests.iter().find(|quest| {
                quest
                    .name
                    .eq_ignore_ascii_case(object.trophy_championship.trim())
            });
            let championship_id = quest
                .map(|quest| quest.id.clone())
                .unwrap_or_else(|| normalized(&object.trophy_championship).replace(' ', "_"));
            AchievementRecord {
                id: achievement_record_id(&championship_id, object.trophy_position),
                championship_id,
                championship_name: object.trophy_championship.clone(),
                level: object.trophy_level,
                position: object.trophy_position,
                achieved_day: object.purchase_day,
                win: object.trophy_position == 1,
                count: 1,
            }
        })
        .collect::<Vec<_>>();
    for record in records {
        if !game
            .achievement_history
            .iter()
            .any(|existing| existing.id == record.id)
        {
            game.achievement_history.push(record);
            changed = true;
        }
    }

    let championships = game
        .catalog
        .quests
        .iter()
        .filter(|quest| {
            quest.quest_type.eq_ignore_ascii_case("championship") && !quest.id.trim().is_empty()
        })
        .cloned()
        .collect::<Vec<_>>();
    let days_per_year = game.days_per_year.max(1);
    for quest in championships {
        let final_event_id = game
            .catalog
            .events
            .iter()
            .filter(|event| {
                event.quest_id == quest.id
                    && championship_round_awards_points(game, &quest.id, &event.id)
            })
            .max_by_key(|event| event.day_of_year)
            .map(|event| event.id.clone());
        let Some(final_event_id) = final_event_id else {
            continue;
        };
        let mut seasons = BTreeMap::<u32, Vec<ChampionshipResult>>::new();
        for result in &game.championship_results {
            let Some(event) = game
                .catalog
                .events
                .iter()
                .find(|event| event.id == result.event_id)
            else {
                continue;
            };
            if event.quest_id != quest.id {
                continue;
            }
            let season = result.race_day.saturating_sub(1) / days_per_year;
            seasons.entry(season).or_default().push(result.clone());
        }
        for results in seasons.values() {
            let Some(final_result) = results
                .iter()
                .find(|result| result.event_id == final_event_id)
            else {
                continue;
            };
            let standings = calculate_championship_standings_from_results(game, &quest.id, results);
            let Some(position) = standings.iter().position(|standing| {
                standing.name.eq_ignore_ascii_case("you")
                    || (!game.player.name.trim().is_empty()
                        && standing.name.eq_ignore_ascii_case(game.player.name.trim()))
            }) else {
                continue;
            };
            if award_championship_achievement(
                game,
                &quest,
                position as u32 + 1,
                final_result.race_day,
                false,
            ) {
                changed = true;
            }
        }
    }
    changed
}

fn label(catalog: &GameCatalog, key: &str, fallback: &str) -> String {
    catalog.labels.get(key, fallback)
}

fn format_calendar_day(catalog: &GameCatalog, day_of_year: u32) -> String {
    if label(catalog, "calendar_mode", "monthdays_weekdays") != "monthdays_weekdays" {
        return format!("Day {}", day_of_year);
    }
    const MONTH_LENGTHS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    const MONTH_ABBREVIATIONS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut remaining = day_of_year.max(1);
    let mut month = 0usize;
    while month < MONTH_LENGTHS.len() && remaining > MONTH_LENGTHS[month] {
        remaining -= MONTH_LENGTHS[month];
        month += 1;
    }
    let month = month.min(MONTH_LENGTHS.len() - 1);
    format!("{:02}.{}.", remaining, MONTH_ABBREVIATIONS[month])
}

fn config_u32(catalog: &GameCatalog, key: &str, fallback: u32) -> u32 {
    catalog
        .labels
        .values
        .get(key)
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(fallback)
}

fn dataset_identity(dataset_path: &str, catalog: &GameCatalog) -> String {
    let configured = catalog.labels.get("dataset_id", "").trim().to_string();
    if !configured.is_empty() {
        return configured;
    }
    Path::new(dataset_path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("dataset")
        .to_string()
}

fn manager_rank(definition_id: &str) -> u32 {
    match definition_id {
        "manager_regional" | "manager" => 1,
        "manager_national_uk" | "manager_level_2" | "manager_level_3" => 2,
        "manager_international" | "manager_level_4" | "manager_level_5" => 3,
        _ => 0,
    }
}

fn manager_level(game: &GameState) -> u32 {
    game.player
        .inventory
        .iter()
        .filter(|object| object.object_type.eq_ignore_ascii_case("companion"))
        .map(|object| manager_rank(&object.definition_id).max(manager_rank(&object.id)))
        .max()
        .unwrap_or(0)
}

#[derive(Clone, Debug)]
struct ManagerTypeRule {
    id: String,
    name: String,
    min_level: u32,
    max_level: u32,
    sponsor_tier: String,
    reach_above: u32,
    penalty_per_level: f64,
    factory_access: bool,
}

impl ManagerTypeRule {
    fn scope_max_level(&self) -> u32 {
        self.max_level.saturating_add(self.reach_above)
    }

    fn scope_penalty(&self, championship_level: u32) -> Option<f64> {
        if championship_level <= self.max_level {
            return Some(0.0);
        }
        if championship_level > self.scope_max_level() {
            return None;
        }
        Some((championship_level - self.max_level) as f64 * self.penalty_per_level.max(0.0))
    }
}

fn manager_type_for(game: &GameState, definition_id: &str) -> Option<ManagerTypeRule> {
    let path = PathBuf::from(&game.dataset_path).join("manager_types.csv");
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
        .ok()?;
    let headers = reader.headers().ok()?.clone();
    reader.records().filter_map(Result::ok).find_map(|record| {
        let value = |key: &str| {
            headers
                .iter()
                .position(|header| header == key)
                .and_then(|index| record.get(index))
                .unwrap_or("")
                .trim()
        };
        (value("manager_object_id").eq_ignore_ascii_case(definition_id)
            || value("id").eq_ignore_ascii_case(definition_id))
        .then(|| ManagerTypeRule {
            id: value("id").to_string(),
            name: value("name").to_string(),
            min_level: value("min_level").parse().unwrap_or(1),
            max_level: value("max_level").parse().unwrap_or(1),
            sponsor_tier: value("sponsor_tier").to_string(),
            reach_above: value("reach_above").parse().unwrap_or(0),
            penalty_per_level: value("penalty_per_level").parse().unwrap_or(0.0),
            factory_access: parse_bool(value("factory_access")),
        })
    })
}

fn active_manager_type(game: &GameState) -> Option<ManagerTypeRule> {
    game.player
        .inventory
        .iter()
        .filter(|object| object.object_type.eq_ignore_ascii_case("companion"))
        .filter_map(|object| manager_type_for(game, &object.definition_id))
        .max_by_key(|rule| (rule.max_level, rule.id.clone()))
}

fn manager_scope_penalty_for_target(game: &GameState, scope: &str, target_id: &str) -> Option<f64> {
    let rule = active_manager_type(game)?;
    let level =
        if scope.eq_ignore_ascii_case("championship") || scope.eq_ignore_ascii_case("season") {
            game.catalog
                .quests
                .iter()
                .find(|quest| quest.id == target_id)
                .map(|quest| quest.progression_step.unwrap_or(quest.level))
                .unwrap_or(0)
        } else if scope.eq_ignore_ascii_case("race") {
            game.catalog
                .events
                .iter()
                .find(|event| event.id == target_id)
                .and_then(|event| {
                    game.catalog
                        .quests
                        .iter()
                        .find(|quest| quest.id == event.quest_id)
                        .map(|quest| quest.progression_step.unwrap_or(quest.level))
                })
                .unwrap_or(0)
        } else {
            0
        };
    rule.scope_penalty(level)
}

#[derive(Debug, Default, Serialize)]
struct ManagerAdvice {
    show: bool,
    title: String,
    message: String,
    target_id: String,
    target_name: String,
    target_level: u32,
    best_coverage: f64,
    reason: String,
}

fn manager_type_rules(game: &GameState) -> Vec<ManagerTypeRule> {
    let path = PathBuf::from(&game.dataset_path).join("manager_types.csv");
    let Ok(mut reader) = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
    else {
        return Vec::new();
    };
    let Ok(headers) = reader.headers().cloned() else {
        return Vec::new();
    };
    reader
        .records()
        .filter_map(Result::ok)
        .map(|record| {
            let value = |key: &str| {
                headers
                    .iter()
                    .position(|header| header == key)
                    .and_then(|index| record.get(index))
                    .unwrap_or("")
                    .trim()
            };
            ManagerTypeRule {
                id: value("id").to_string(),
                name: value("name").to_string(),
                min_level: value("min_level").parse().unwrap_or(1),
                max_level: value("max_level").parse().unwrap_or(1),
                sponsor_tier: value("sponsor_tier").to_string(),
                reach_above: value("reach_above").parse().unwrap_or(0),
                penalty_per_level: value("penalty_per_level").parse().unwrap_or(0.0),
                factory_access: parse_bool(value("factory_access")),
            }
        })
        .collect()
}

fn event_requires_manager(game: &GameState, event: &EventData) -> bool {
    event
        .required_object_ids
        .split(';')
        .map(str::trim)
        .filter(|object_id| !object_id.is_empty())
        .any(|object_id| {
            manager_rank(object_id) > 0
                || game.catalog.object(object_id).is_some_and(|object| {
                    object.object_type.eq_ignore_ascii_case("companion")
                        && manager_rank(&object.id) > 0
                })
        })
}

fn manager_advice(game: &GameState) -> ManagerAdvice {
    let Some(source_id) = latest_route_id(game) else {
        return ManagerAdvice::default();
    };
    let mut edges = game
        .catalog
        .progression_edges
        .iter()
        .filter(|edge| edge.source_id == source_id)
        .collect::<Vec<_>>();
    edges.sort_by(|left, right| {
        right
            .priority
            .cmp(&left.priority)
            .then(left.target_id.cmp(&right.target_id))
    });
    let Some(edge) = edges.first() else {
        return ManagerAdvice::default();
    };
    let target_id = edge.target_id.clone();
    let target_name = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == target_id)
        .map(|quest| quest.name.clone())
        .unwrap_or_else(|| target_id.clone());
    let target_level = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == target_id)
        .map(|quest| quest.progression_step.unwrap_or(quest.level))
        .unwrap_or(0);
    let mut best_coverage = 0.0_f64;
    for event in game.catalog.events.iter().filter(|event| {
        event.event_type.eq_ignore_ascii_case("sponsor")
            && event.sponsor_quest_id.trim() == target_id.as_str()
    }) {
        if !event_requires_manager(game, event) {
            continue;
        }
        let car_override = Some(event.sponsor_object_id.trim()).filter(|value| !value.is_empty());
        let season_cost = championship_season_cost(game, &target_id, car_override);
        if season_cost <= 0.0 {
            continue;
        }
        let coverage = sponsor_event_support_value(game, event) / season_cost;
        best_coverage = best_coverage.max(coverage);
    }
    let threshold = config_f64(&game.catalog, "manager_advice_min_coverage", 0.6).clamp(0.0, 1.0);
    if best_coverage < threshold || target_level == 0 {
        return ManagerAdvice {
            target_id,
            target_name,
            target_level,
            best_coverage,
            ..ManagerAdvice::default()
        };
    }
    let current_manager = active_manager_type(game);
    let current_reaches = current_manager
        .as_ref()
        .and_then(|rule| rule.scope_penalty(target_level))
        .is_some();
    let better_exists = manager_type_rules(game).iter().any(|rule| {
        rule.scope_penalty(target_level).is_some()
            && current_manager
                .as_ref()
                .is_none_or(|current| rule.scope_max_level() > current.scope_max_level())
    });
    let (show, reason, title_key, title_default, message_key, message_default) = if current_manager
        .is_none()
        && better_exists
    {
        (
                true,
                "missing_manager",
                "manager_advice_missing_title",
                "You should get a Manager asap",
                "manager_advice_missing_message",
                "Championships like {target} rely on manager-arranged sponsorship covering most of its estimated season costs.",
            )
    } else if current_manager.is_some() && !current_reaches && better_exists {
        (
                true,
                "better_manager",
                "manager_advice_better_title",
                "You should get a better Manager asap",
                "manager_advice_better_message",
                "Championships like {target} rely on manager-arranged sponsorship covering most of its estimated season costs. A better manager could unlock more.",
            )
    } else {
        (false, "", "", "", "", "")
    };
    if !show {
        return ManagerAdvice {
            target_id,
            target_name,
            target_level,
            best_coverage,
            ..ManagerAdvice::default()
        };
    }
    let title = label(&game.catalog, title_key, title_default);
    let message = label(&game.catalog, message_key, message_default)
        .replace("{target}", &target_name)
        .replace("{coverage}", &format!("{:.0}", best_coverage * 100.0));
    ManagerAdvice {
        show,
        title,
        message,
        target_id,
        target_name,
        target_level,
        best_coverage,
        reason: reason.into(),
    }
}

fn manager_monthly_fee_for_rank(game: &GameState, rank: u32) -> f64 {
    let base = game
        .catalog
        .costs
        .iter()
        .find(|cost| cost.id == "manager_monthly_fee")
        .map(|cost| cost.amount.max(0.0))
        .unwrap_or(0.0);
    round_calculated_value(game, base * rank.max(1) as f64)
}

fn manager_monthly_fee_amount(game: &GameState) -> f64 {
    manager_monthly_fee_for_rank(game, manager_level(game))
}

fn manager_annual_fee_for_rank(game: &GameState, rank: u32) -> f64 {
    round_up_to_five(manager_monthly_fee_for_rank(game, rank.max(1)) * 12.0)
}

fn latest_route_id(game: &GameState) -> Option<&str> {
    game.quest_memberships
        .iter()
        .filter(|membership| {
            // Private tests (and other non-championship quests) are not career
            // routes: they must not redefine the manager's current route.
            game.catalog
                .quests
                .iter()
                .find(|quest| quest.id == membership.quest_id)
                .map(|quest| quest.quest_type.eq_ignore_ascii_case("championship"))
                .unwrap_or(true)
        })
        .max_by_key(|membership| membership.joined_day)
        .map(|membership| membership.quest_id.as_str())
        .or_else(|| {
            game.achievement_history
                .iter()
                .max_by_key(|record| record.achieved_day)
                .map(|record| record.championship_id.as_str())
        })
}

fn catalog_object<'a>(game: &'a GameState, object_id: &str) -> Option<&'a ObjectData> {
    game.catalog
        .objects
        .iter()
        .find(|object| object.id == object_id.trim())
}

fn catalog_cost_amount(game: &GameState, cost_id: &str) -> f64 {
    let cost_id = cost_id.trim();
    if cost_id.is_empty() {
        return 0.0;
    }
    game.catalog
        .costs
        .iter()
        .find(|cost| cost.id == cost_id)
        .map(|cost| cost.amount)
        .unwrap_or(0.0)
}

fn sponsor_net_asset_cost(game: &GameState, object_id: &str) -> f64 {
    let Some(object) = catalog_object(game, object_id) else {
        return 0.0;
    };
    let resale_initial = object.resale_initial_percent.clamp(0.0, 1.0);
    round_up_to_five(object.price.max(0.0) * (1.0 - resale_initial))
}

fn championship_trailer_id(game: &GameState, car_id: &str) -> String {
    let Some(car) = catalog_object(game, car_id) else {
        return String::new();
    };
    car.requires_object_ids
        .split(';')
        .map(str::trim)
        .find(|object_id| {
            !object_id.is_empty()
                && catalog_object(game, object_id)
                    .is_some_and(|object| object.object_type.eq_ignore_ascii_case("trailer"))
        })
        .unwrap_or("")
        .to_string()
}

fn championship_car_id(
    game: &GameState,
    championship_id: &str,
    car_id_override: Option<&str>,
) -> String {
    if let Some(car_id) = car_id_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return car_id.to_string();
    }
    let mut best: Option<(f64, &str)> = None;
    for event in game
        .catalog
        .events
        .iter()
        .filter(|event| event.quest_id == championship_id)
    {
        for object_id in event
            .required_object_ids
            .split(';')
            .map(str::trim)
            .filter(|object_id| !object_id.is_empty())
        {
            let Some(object) = catalog_object(game, object_id) else {
                continue;
            };
            if !object.object_type.eq_ignore_ascii_case("vehicle") {
                continue;
            }
            let candidate = (object.price, object.id.as_str());
            if best.is_none_or(|current| {
                candidate
                    .0
                    .total_cmp(&current.0)
                    .then_with(|| candidate.1.cmp(current.1))
                    .is_lt()
            }) {
                best = Some(candidate);
            }
        }
    }
    best.map(|(_, object_id)| object_id.to_string())
        .unwrap_or_default()
}

fn championship_maintenance_cost(game: &GameState, car_id: &str) -> f64 {
    let Some(car) = catalog_object(game, car_id) else {
        return 0.0;
    };
    let slots = [
        &car.cost_1,
        &car.cost_2,
        &car.cost_3,
        &car.cost_4,
        &car.cost_5,
        &car.cost_6,
        &car.cost_7,
        &car.cost_8,
        &car.cost_9,
        &car.cost_10,
        &car.cost_11,
        &car.cost_12,
        &car.cost_13,
        &car.cost_14,
        &car.cost_15,
    ];
    let costs: Vec<f64> = slots
        .iter()
        .map(|cost_id| cost_id.trim())
        .filter(|cost_id| !cost_id.is_empty())
        .map(|cost_id| catalog_cost_amount(game, cost_id))
        .collect();
    if costs.is_empty() {
        return 0.0;
    }
    let tire_cost = catalog_cost_amount(game, car.cost_1.trim());
    let oil_cost = catalog_cost_amount(game, car.cost_2.trim());
    let brake_cost = catalog_cost_amount(game, car.cost_6.trim());
    if tire_cost != 0.0 || oil_cost != 0.0 || brake_cost != 0.0 {
        let tire_sets = config_f64(&game.catalog, "season_maintenance_tire_sets", 2.0).max(1.0);
        return round_up_to_five(tire_cost * tire_sets + oil_cost + brake_cost);
    }
    round_up_to_five(costs.iter().sum::<f64>() * 0.25)
}

pub(crate) fn championship_season_cost(
    game: &GameState,
    championship_id: &str,
    car_id_override: Option<&str>,
) -> f64 {
    let Some(quest) = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == championship_id)
    else {
        return 0.0;
    };
    let selected_car = championship_car_id(game, championship_id, car_id_override);
    let trailer = if selected_car.is_empty() {
        String::new()
    } else {
        championship_trailer_id(game, &selected_car)
    };
    let join_fee = round_up_to_five(quest.join_fee);
    let entry_fees = round_up_to_five(
        game.catalog
            .events
            .iter()
            .filter(|event| event.quest_id == championship_id)
            .map(|event| event.entry_fee)
            .sum::<f64>(),
    );
    let car_cost = if selected_car.is_empty() {
        0.0
    } else {
        sponsor_net_asset_cost(game, &selected_car)
    };
    let trailer_cost = if trailer.is_empty() {
        0.0
    } else {
        sponsor_net_asset_cost(game, &trailer)
    };
    let gear_cost = round_up_to_five(
        label(&game.catalog, "sponsor_gear_package", "")
            .split(';')
            .map(str::trim)
            .filter(|object_id| !object_id.is_empty())
            .map(|object_id| sponsor_net_asset_cost(game, object_id))
            .sum::<f64>(),
    );
    let maintenance = if selected_car.is_empty() {
        0.0
    } else {
        championship_maintenance_cost(game, &selected_car)
    };
    let living = round_up_to_five(config_f64(&game.catalog, "season_living_cost", 0.0));
    round_up_to_five(
        join_fee + entry_fees + car_cost + trailer_cost + gear_cost + maintenance + living,
    )
}

fn sponsor_event_max_payout(event: &EventData) -> f64 {
    event
        .sponsor_payouts
        .split(';')
        .filter_map(|entry| entry.split_once(':'))
        .filter_map(|(_, value)| value.trim().parse::<f64>().ok())
        .fold(0.0, f64::max)
}

pub(crate) fn sponsor_event_support_value(game: &GameState, event: &EventData) -> f64 {
    let car_id = event.sponsor_object_id.trim();
    let mut object_ids: Vec<String> = Vec::new();
    if !car_id.is_empty() {
        object_ids.push(car_id.to_string());
        let trailer = championship_trailer_id(game, car_id);
        if !trailer.is_empty() {
            object_ids.push(trailer);
        }
    }
    object_ids.extend(
        event
            .sponsor_equipment_ids
            .split(';')
            .map(str::trim)
            .filter(|object_id| !object_id.is_empty())
            .map(str::to_string),
    );
    object_ids.sort();
    object_ids.dedup();
    let assets = object_ids
        .iter()
        .map(|object_id| sponsor_net_asset_cost(game, object_id))
        .sum::<f64>();
    round_up_to_five(sponsor_event_max_payout(event) + assets)
}

#[derive(Clone, Debug)]
struct ManagerOfferMetrics {
    route_rank: u8,
    next_step: bool,
    next_step_edge_id: String,
    next_step_edge_type: String,
    next_step_reason: String,
    next_step_priority: i32,
    next_step_minimum_position: u32,
    target_level: u32,
    season_cost: f64,
    support_value: f64,
    coverage: f64,
    manager_penalty: f64,
    effective_coverage: f64,
}

fn manager_offer_metrics(game: &GameState, event: &EventData) -> ManagerOfferMetrics {
    let target_id = event.sponsor_quest_id.trim();
    let source_id = latest_route_id(game).map(str::to_string);
    let quest_step = |quest_id: &str| {
        game.catalog
            .quests
            .iter()
            .find(|quest| quest.id == quest_id)
            .map(|quest| quest.progression_step.unwrap_or(quest.level))
            .unwrap_or(0)
    };
    let target_level = quest_step(target_id);
    let best_edge = source_id.as_deref().and_then(|source| {
        game.catalog
            .progression_edges
            .iter()
            .filter(|edge| edge.source_id == source && edge.target_id == target_id)
            .max_by_key(|edge| (edge.priority, edge.id.clone()))
    });
    let next_step = best_edge.is_some();
    let current_target = !target_id.is_empty() && source_id.as_deref() == Some(target_id);
    let route_rank = if next_step {
        2
    } else if current_target {
        1
    } else {
        0
    };
    let car_override = Some(event.sponsor_object_id.trim()).filter(|value| !value.is_empty());
    let season_cost = if target_id.is_empty() {
        0.0
    } else {
        championship_season_cost(game, target_id, car_override)
    };
    let support_value = sponsor_event_support_value(game, event);
    let coverage = if season_cost > 0.0 {
        support_value / season_cost
    } else {
        0.0
    };
    let manager_penalty = if target_id.is_empty() {
        0.0
    } else {
        manager_scope_penalty_for_target(game, "championship", target_id).unwrap_or(0.0)
    };
    let effective_coverage = coverage * (1.0 - manager_penalty).max(0.0);
    ManagerOfferMetrics {
        route_rank,
        next_step,
        next_step_edge_id: best_edge.map(|edge| edge.id.clone()).unwrap_or_default(),
        next_step_edge_type: best_edge
            .map(|edge| edge.edge_type.clone())
            .unwrap_or_default(),
        next_step_reason: best_edge
            .map(|edge| edge.reason.clone())
            .unwrap_or_default(),
        next_step_priority: best_edge.map(|edge| edge.priority).unwrap_or(0),
        next_step_minimum_position: best_edge.map(|edge| edge.minimum_position).unwrap_or(0),
        target_level,
        season_cost,
        support_value,
        coverage,
        manager_penalty,
        effective_coverage,
    }
}

fn refresh_manager_sponsor_offers(game: &mut GameState) {
    let active_manager_level = manager_level(game);
    let manager_rule = active_manager_type(game);
    if active_manager_level == 0 || manager_rule.is_none() {
        game.manager_sponsor_offer_ids.clear();
        game.manager_sponsor_offer_expires_day = 0;
        return;
    }
    let manager_rule = manager_rule.expect("manager rule checked above");
    if game.manager_sponsor_offer_expires_day > 0
        && game.current_day >= game.manager_sponsor_offer_expires_day
    {
        game.manager_sponsor_offer_ids.clear();
        game.manager_sponsor_offer_expires_day = 0;
    }
    game.manager_sponsor_offer_ids.retain(|offer_id| {
        game.catalog.activities.iter().any(|activity| {
            !activity.scheduled
                && activity.id == *offer_id
                && game.catalog.events.iter().any(|event| {
                    event.id == activity.id && event.event_type.eq_ignore_ascii_case("sponsor")
                })
        })
    });
    if game.manager_sponsor_offer_ids.len() > 2 {
        game.manager_sponsor_offer_ids.truncate(2);
    }
    if !game.manager_sponsor_offer_ids.is_empty()
        || game.current_day < game.manager_sponsor_offer_cooldown_until_day
    {
        return;
    }
    let legal_ids: HashSet<String> = legal_event_ids(game).into_iter().collect();
    let has_current_route = latest_route_id(game).is_some();
    let mut candidates: Vec<(String, ManagerOfferMetrics)> = game
        .catalog
        .activities
        .iter()
        .filter(|activity| !activity.scheduled)
        .filter_map(|activity| {
            let event = game.catalog.events.iter().find(|event| {
                event.id == activity.id && event.event_type.eq_ignore_ascii_case("sponsor")
            })?;
            if !legal_ids.contains(&activity.id) {
                return None;
            }
            let target_quest_id = event.sponsor_quest_id.trim();
            if !target_quest_id.is_empty() {
                let band_min = manager_rule.min_level;
                let band_max = manager_rule.scope_max_level();
                let target_step = game
                    .catalog
                    .quests
                    .iter()
                    .find(|quest| quest.id == target_quest_id)
                    .map(|quest| quest.progression_step.unwrap_or(quest.level))
                    .unwrap_or(0);
                if target_step < band_min || target_step > band_max {
                    return None;
                }
            }
            let metrics = manager_offer_metrics(game, event);
            if has_current_route && metrics.route_rank == 0 {
                return None;
            }
            Some((activity.id.clone(), metrics))
        })
        .collect();
    candidates.sort_by(|(left_id, left), (right_id, right)| {
        right
            .route_rank
            .cmp(&left.route_rank)
            .then_with(|| right.effective_coverage.total_cmp(&left.effective_coverage))
            .then_with(|| right.next_step_priority.cmp(&left.next_step_priority))
            .then_with(|| right.coverage.total_cmp(&left.coverage))
            .then_with(|| left_id.cmp(right_id))
    });
    game.manager_sponsor_offer_ids = candidates.into_iter().take(2).map(|(id, _)| id).collect();
    game.manager_sponsor_offer_expires_day = game.current_day.saturating_add(30);
    game.manager_promises.retain(|promise| {
        promise.expires_day > game.current_day
            && game
                .manager_sponsor_offer_ids
                .iter()
                .any(|id| id == &promise.sponsor_event_id)
    });
    let source_id = latest_route_id(game).map(str::to_string);
    for offer_id in game.manager_sponsor_offer_ids.clone() {
        let Some(event) = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == offer_id)
        else {
            continue;
        };
        let target_id = event.sponsor_quest_id.trim().to_string();
        let Some(edge) = source_id.as_deref().and_then(|source| {
            game.catalog
                .progression_edges
                .iter()
                .filter(|edge| edge.source_id == source && edge.target_id == target_id)
                .filter(|edge| progression_edge_result_allows(game, edge, source))
                .max_by_key(|edge| edge.priority)
                .cloned()
        }) else {
            continue;
        };
        let promise_id = format!("manager_promise_{}_{}", game.current_day, offer_id);
        if game
            .manager_promises
            .iter()
            .any(|promise| promise.id == promise_id)
        {
            continue;
        }
        game.manager_promises.push(ManagerPromise {
            id: promise_id,
            edge_id: edge.id.clone(),
            source_id: edge.source_id.clone(),
            target_id: edge.target_id.clone(),
            sponsor_event_id: offer_id.clone(),
            offered_day: game.current_day,
            expires_day: game.manager_sponsor_offer_expires_day,
            status: "offered".into(),
            minimum_position: edge.minimum_position,
            requires_win: false,
            fallback_route_id: String::new(),
        });
    }
}

fn history_definition_id(game: &GameState, object_id: &str) -> String {
    if let Some(owned) = game
        .player
        .inventory
        .iter()
        .find(|object| object.id == object_id)
    {
        return owned.definition_id.clone();
    }
    if game.catalog.object(object_id).is_some() {
        return object_id.to_string();
    }
    if let Some((prefix, suffix)) = object_id.rsplit_once('_') {
        if !suffix.is_empty() && suffix.chars().all(|character| character.is_ascii_digit()) {
            return prefix.to_string();
        }
    }
    object_id.to_string()
}

fn progression_edge_result_allows(
    game: &GameState,
    edge: &crate::engine::loader::ProgressionEdgeData,
    source_id: &str,
) -> bool {
    if edge.minimum_position == 0 && edge.car_used.trim().is_empty() {
        return true;
    }
    if !edge.car_used.trim().is_empty() {
        let source_event_ids = game
            .catalog
            .events
            .iter()
            .filter(|event| event.quest_id == source_id)
            .map(|event| event.id.as_str())
            .collect::<HashSet<_>>();
        let used_car = game
            .event_history
            .iter()
            .filter(|history| {
                source_event_ids.contains(history.event_id.as_str())
                    && !history.object_id.is_empty()
            })
            .any(|history| history_definition_id(game, &history.object_id) == edge.car_used);
        if !used_car {
            return false;
        }
    }
    if edge.minimum_position == 0 {
        return true;
    }
    let result = game
        .achievement_history
        .iter()
        .filter(|record| record.championship_id == source_id)
        .min_by_key(|record| record.position);
    let Some(result) = result else {
        return false;
    };
    result.position <= edge.minimum_position
}

fn winning_car_results(game: &GameState) -> Vec<serde_json::Value> {
    let event_championships: HashMap<&str, &str> = game
        .catalog
        .events
        .iter()
        .filter(|event| !event.quest_id.trim().is_empty())
        .map(|event| (event.id.as_str(), event.quest_id.as_str()))
        .collect();
    let mut entries = Vec::new();
    let mut seen = HashSet::<(String, u32, String, &'static str)>::new();
    for record in &game.achievement_history {
        let mut cars = game
            .event_history
            .iter()
            .filter(|history| {
                event_championships.get(history.event_id.as_str()).copied()
                    == Some(record.championship_id.as_str())
                    && !history.object_id.trim().is_empty()
            })
            .map(|history| history_definition_id(game, &history.object_id))
            .collect::<Vec<_>>();
        cars.sort();
        cars.dedup();
        for car in cars {
            if !seen.insert((
                record.championship_id.clone(),
                record.position,
                car.clone(),
                "championship",
            )) {
                continue;
            }
            entries.push(serde_json::json!({
                "event_id": "",
                "championship_id": &record.championship_id,
                "car_object_id": car,
                "position": record.position,
                "win": record.position == 1,
                "race_day": record.achieved_day,
                "source": "championship",
            }));
        }
    }
    for history in &game.event_history {
        if history.player_position != 1 || history.object_id.trim().is_empty() {
            continue;
        }
        let Some(championship_id) = event_championships.get(history.event_id.as_str()) else {
            continue;
        };
        let car = history_definition_id(game, &history.object_id);
        if !seen.insert(((*championship_id).to_string(), 1, car.clone(), "race")) {
            continue;
        }
        entries.push(serde_json::json!({
            "event_id": &history.event_id,
            "championship_id": championship_id,
            "car_object_id": car,
            "position": 1,
            "win": true,
            "race_day": history.entered_day,
            "source": "race",
        }));
    }
    entries
}

fn manager_view_payload(
    game: &GameState,
    companion: &OwnedObject,
    debug_mode: bool,
) -> serde_json::Value {
    let current_route_id = latest_route_id(game);
    let current_quest =
        current_route_id.and_then(|id| game.catalog.quests.iter().find(|quest| quest.id == id));
    let current_membership = current_route_id.and_then(|id| {
        game.quest_memberships
            .iter()
            .find(|membership| membership.quest_id == id)
    });
    let latest_result = current_route_id.and_then(|id| {
        game.achievement_history
            .iter()
            .filter(|record| record.championship_id == id)
            .max_by_key(|record| record.achieved_day)
    });
    let quest_name = |id: &str| {
        game.catalog
            .quests
            .iter()
            .find(|quest| quest.id == id)
            .map(|quest| quest.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let quest_level = |id: &str| {
        game.catalog
            .quests
            .iter()
            .find(|quest| quest.id == id)
            .map(|quest| quest.progression_step.unwrap_or(quest.level))
            .unwrap_or(0)
    };
    let mut applicable_edges = current_route_id
        .map(|source_id| {
            game.catalog
                .progression_edges
                .iter()
                .filter(|edge| edge.source_id == source_id)
                .filter(|edge| progression_edge_result_allows(game, edge, source_id))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    applicable_edges.sort_by(|left, right| {
        right
            .priority
            .cmp(&left.priority)
            .then(left.target_id.cmp(&right.target_id))
    });
    let applicable = applicable_edges
        .iter()
        .map(|edge| {
            serde_json::json!({
                "id": &edge.id,
                "source_id": &edge.source_id,
                "target_id": &edge.target_id,
                "target_name": quest_name(&edge.target_id),
                "target_level": quest_level(&edge.target_id),
                "edge_type": &edge.edge_type,
                "minimum_position": edge.minimum_position,
                "priority": edge.priority,
                "reason": &edge.reason,
                "required_tags": &edge.required_tags,
                "blocked_tags": &edge.blocked_tags,
                "car_used": &edge.car_used,
            })
        })
        .collect::<Vec<_>>();
    let championships = game
        .catalog
        .quests
        .iter()
        .filter(|quest| quest.quest_type == "championship")
        .map(|quest| {
            serde_json::json!({
                "id": &quest.id,
                "name": &quest.name,
                "level": quest.progression_step.unwrap_or(quest.level),
                "required_license_id": &quest.required_license_id,
                "image_path": &quest.image_path,
            })
        })
        .collect::<Vec<_>>();
    let edges = game
        .catalog
        .progression_edges
        .iter()
        .map(|edge| {
            serde_json::json!({
                "id": &edge.id,
                "source_id": &edge.source_id,
                "target_id": &edge.target_id,
                "edge_type": &edge.edge_type,
                "minimum_position": edge.minimum_position,
                "priority": edge.priority,
                "reason": &edge.reason,
                "car_used": &edge.car_used,
            })
        })
        .collect::<Vec<_>>();
    let manager_offers = game
        .manager_sponsor_offer_ids
        .iter()
        .filter_map(|offer_id| {
            let event = game.catalog.events.iter().find(|event| &event.id == offer_id)?;
            let target_id = event.sponsor_quest_id.trim();
            let metrics = manager_offer_metrics(game, event);
            Some(serde_json::json!({
                "event_id": &event.id,
                "name": &event.name,
                "target_championship_id": target_id,
                "target_name": if target_id.is_empty() { String::new() } else { quest_name(target_id) },
                "target_level": metrics.target_level,
                "description_html": &event.description_html,
                "image_path": &event.image_path,
                "sponsor_object_id": &event.sponsor_object_id,
                "sponsor_payouts": &event.sponsor_payouts,
                "route_rank": metrics.route_rank,
                "next_step": metrics.next_step,
                "next_step_edge_id": metrics.next_step_edge_id,
                "next_step_edge_type": metrics.next_step_edge_type,
                "next_step_reason": metrics.next_step_reason,
                "next_step_priority": metrics.next_step_priority,
                "next_step_minimum_position": metrics.next_step_minimum_position,
                "season_cost": metrics.season_cost,
                "support_value": metrics.support_value,
                "coverage": metrics.coverage,
                "manager_penalty": metrics.manager_penalty,
                "effective_coverage": metrics.effective_coverage,
            }))
        })
        .collect::<Vec<_>>();
    let invitations = game
        .player
        .inventory
        .iter()
        .filter(|object| object.object_type.eq_ignore_ascii_case("invitation"))
        .map(|object| {
            serde_json::json!({
                "id": &object.id,
                "object_id": &object.definition_id,
                "name": &object.name,
                "description_html": &object.description_html,
                "image_path": game
                    .catalog
                    .object(&object.definition_id)
                    .map(|definition| definition.image_path.clone())
                    .unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();
    let invitation_ids: HashSet<&str> = invitations
        .iter()
        .filter_map(|invitation| {
            invitation
                .get("object_id")
                .and_then(serde_json::Value::as_str)
        })
        .collect();
    let mut invitation_tests = Vec::new();
    if !invitation_ids.is_empty() {
        for event in game
            .catalog
            .events
            .iter()
            .filter(|event| !event.quest_id.trim().is_empty())
        {
            let invitation_id = event
                .required_object_ids
                .split(';')
                .map(str::trim)
                .find(|id| invitation_ids.contains(id));
            let Some(invitation_id) = invitation_id else {
                continue;
            };
            let Some(quest) = game
                .catalog
                .quests
                .iter()
                .find(|quest| quest.id == event.quest_id)
            else {
                continue;
            };
            invitation_tests.push(serde_json::json!({
                "quest_id": &quest.id,
                "name": &quest.name,
                "invitation_id": invitation_id,
                "event_id": &event.id,
                "day_of_year": event.day_of_year,
                "level": quest.progression_step.unwrap_or(quest.level),
            }));
        }
    }
    invitation_tests.sort_by(|left, right| {
        left.get("name")
            .and_then(serde_json::Value::as_str)
            .cmp(&right.get("name").and_then(serde_json::Value::as_str))
    });
    invitation_tests.dedup_by(|left, right| left.get("quest_id") == right.get("quest_id"));
    let suggested_tests = invitation_tests.iter().take(2).cloned().collect::<Vec<_>>();
    let manager_promises = game
        .manager_promises
        .iter()
        .map(|promise| {
            serde_json::json!({
                "id": &promise.id,
                "edge_id": &promise.edge_id,
                "source_id": &promise.source_id,
                "source_name": quest_name(&promise.source_id),
                "target_id": &promise.target_id,
                "target_name": quest_name(&promise.target_id),
                "sponsor_event_id": &promise.sponsor_event_id,
                "offered_day": promise.offered_day,
                "expires_day": promise.expires_day,
                "status": &promise.status,
                "minimum_position": promise.minimum_position,
            })
        })
        .collect::<Vec<_>>();
    let sponsor_contracts = game
        .sponsor_contracts
        .iter()
        .map(|contract| {
            serde_json::json!({
                "id": &contract.id,
                "sponsor_id": &contract.sponsor_id,
                "sponsor_name": &contract.sponsor_name,
                "sponsor_tier": &contract.sponsor_tier,
                "scope": &contract.scope,
                "target_id": &contract.target_id,
                "target_name": if contract.target_id.trim().is_empty() { String::new() } else { quest_name(contract.target_id.trim()) },
                "car_object_id": &contract.car_object_id,
                "monthly_payment": contract.monthly_payment,
                "result_bonus": contract.result_bonus,
                "repair_coverage": contract.repair_coverage,
                "signed_day": contract.signed_day,
                "starts_day": contract.starts_day,
                "expires_day": contract.expires_day,
            })
        })
        .collect::<Vec<_>>();
    let achievements = game
        .achievement_history
        .iter()
        .map(|record| {
            serde_json::json!({
                "id": &record.id,
                "championship_id": &record.championship_id,
                "championship_name": &record.championship_name,
                "level": record.level,
                "position": record.position,
                "win": record.win,
                "achieved_day": record.achieved_day,
            })
        })
        .collect::<Vec<_>>();
    let results = game
        .championship_results
        .iter()
        .map(|result| {
            serde_json::json!({
                "event_id": &result.event_id,
                "race_day": result.race_day,
                "player_position": result.player_position,
                "pole_position": result.pole_position,
            })
        })
        .collect::<Vec<_>>();
    let paddock_cred = current_route_id
        .map(|id| {
            game.catalog
                .events
                .iter()
                .filter(|event| event.quest_id == id)
                .map(|event| event.charisma_reward)
                .sum::<f64>()
        })
        .unwrap_or(0.0);
    let current_event_ids = current_route_id
        .map(|id| {
            game.catalog
                .events
                .iter()
                .filter(|event| event.quest_id == id)
                .map(|event| event.id.as_str())
                .collect::<HashSet<_>>()
        })
        .unwrap_or_default();
    let current_results = game
        .championship_results
        .iter()
        .filter(|result| current_event_ids.contains(result.event_id.as_str()))
        .collect::<Vec<_>>();
    let current_performance = serde_json::json!({
        "completed": current_results.len(),
        "podiums": current_results.iter().filter(|result| result.player_position >= 1 && result.player_position <= 3).count(),
        "wins": current_results.iter().filter(|result| result.player_position == 1).count(),
    });
    let player = serde_json::json!({
        "name": &game.player.name,
        "characteristics": &game.player.characteristics,
        "xp": characteristic_value(game, "xp"),
        "charisma": characteristic_value(game, "charisma"),
        "budget": characteristic_value(game, "budget"),
        "paddock_cred": paddock_cred,
        "manager_level": manager_level(game),
    });
    let current = current_quest
        .map(|quest| {
            serde_json::json!({
                "id": &quest.id,
                "name": &quest.name,
                "level": quest.progression_step.unwrap_or(quest.level),
                "status": if current_membership.is_some() { "active" } else { "completed" },
                "position": latest_result.map(|result| result.position),
                "won": latest_result.map(|result| result.win),
                "performance": current_performance,
            })
        })
        .unwrap_or(serde_json::Value::Null);
    let companion_image_path = game
        .catalog
        .objects
        .iter()
        .find(|object| object.id == companion.definition_id)
        .map(|object| object.image_path.clone())
        .unwrap_or_default();
    let manager_type = manager_type_for(game, &companion.definition_id).map(|rule| {
        serde_json::json!({
            "id": rule.id,
            "name": rule.name,
            "min_level": rule.min_level,
            "max_level": rule.max_level,
            "sponsor_tier": rule.sponsor_tier,
            "reach_above": rule.reach_above,
            "penalty_per_level": rule.penalty_per_level,
            "factory_access": rule.factory_access,
            "commission_percent": config_f64(&game.catalog, "manager_commission_percent", 0.10),
        })
    });
    serde_json::json!({
        "companion": {
            "id": &companion.id,
            "name": &companion.name,
            "level": companion.level,
            "price": companion.price,
            "monthly_fee": manager_monthly_fee_for_rank(
                game,
                manager_rank(&companion.definition_id),
            ),
            "annual_fee": manager_annual_fee_for_rank(
                game,
                manager_rank(&companion.definition_id),
            ),
            "description_html": &companion.description_html,
            "image_path": companion_image_path,
        },
        "dataset_path": &game.dataset_path,
        "debug_mode": debug_mode,
        "manager_type": manager_type,
        "player": player,
        "current": current,
        "championships": championships,
        "edges": edges,
        "applicable_edges": applicable,
        "manager_offers": manager_offers,
        "invitations": invitations,
        "invitation_tests": invitation_tests,
        "suggested_tests": suggested_tests,
        "manager_promises": manager_promises,
        "sponsor_contracts": sponsor_contracts,
        "achievements": achievements,
        "results": results,
        "winning_cars": winning_car_results(game),
    })
}

#[derive(Debug, Serialize)]
struct ManagerView {
    html: String,
}

fn manager_view_companion(
    game: &GameState,
    companion_id: &str,
) -> Result<(OwnedObject, bool), String> {
    if let Some(owned) = game
        .player
        .inventory
        .iter()
        .find(|object| object.id == companion_id)
        .cloned()
    {
        return Ok((owned, false));
    }
    let definition = game
        .catalog
        .objects
        .iter()
        .find(|object| object.id == companion_id)
        .cloned()
        .ok_or_else(|| format!("Companion not found: {companion_id}"))?;
    if !definition.object_type.eq_ignore_ascii_case("companion")
        || manager_rank(&definition.id) == 0
    {
        return Err(format!("Object is not a manager: {companion_id}"));
    }
    let mut preview_game = game.clone();
    Ok((
        build_owned_object(&definition, &mut preview_game, false, 0),
        true,
    ))
}

#[tauri::command]
fn get_manager_advice(state: State<'_, AppState>) -> Result<ManagerAdvice, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?;
    Ok(manager_advice(&game))
}

#[tauri::command]
fn get_manager_view(
    companion_id: String,
    state: State<'_, AppState>,
) -> Result<ManagerView, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?;
    let plugin_id = label(&game.catalog, "manager_view_plugin_id", "")
        .trim()
        .to_string();
    if plugin_id.is_empty() {
        return Err("No manager view plugin is configured".into());
    }
    let manifest = game
        .catalog
        .plugin_manifest(&plugin_id)?
        .ok_or_else(|| format!("Manager view plugin '{}' was not found", plugin_id))?;
    if !manifest.supports(&engine::plugin::PluginCapability::ProvideCompanionDetail) {
        return Err(format!(
            "Plugin '{}' does not declare the provide_companion_detail capability",
            plugin_id
        ));
    }
    let (companion, preview) = manager_view_companion(&game, &companion_id)?;
    let mut payload = manager_view_payload(&game, &companion, read_app_config_file().debug_mode);
    if let Some(root) = payload.as_object_mut() {
        root.insert("preview".into(), serde_json::json!(preview));
    }
    if preview {
        if let Some(player) = payload
            .get_mut("player")
            .and_then(serde_json::Value::as_object_mut)
        {
            player.insert(
                "manager_level".into(),
                serde_json::json!(companion.level.max(manager_rank(&companion.definition_id))),
            );
        }
    }
    let response = manifest
        .execute_operation(
            Path::new(&game.dataset_path),
            PluginOperation::ProvideCompanionDetail,
            payload,
            PluginExecutionLimits::default(),
        )
        .map_err(|error| error.to_string())?;
    let html = response
        .results
        .iter()
        .find(|result| result.id == "manager_path")
        .and_then(|result| result.value.get("html"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "Manager view plugin did not return manager_path HTML".to_string())?;
    Ok(ManagerView {
        html: html.to_string(),
    })
}

fn consume_manager_sponsor_offer(game: &mut GameState, event_id: &str) {
    if game
        .manager_sponsor_offer_ids
        .iter()
        .any(|id| id == event_id)
    {
        game.manager_sponsor_offer_ids.retain(|id| id != event_id);
        if game.manager_sponsor_offer_ids.is_empty() {
            game.manager_sponsor_offer_expires_day = 0;
        }
        game.manager_sponsor_offer_cooldown_until_day = game.current_day.saturating_add(30);
    }
}

#[tauri::command]
fn default_dataset_dialog_path() -> String {
    let mut candidates = Vec::new();
    if let Ok(dataset_path) = std::env::var("DATASET_PATH") {
        let configured = PathBuf::from(dataset_path);
        let absolute = if configured.is_absolute() {
            configured
        } else {
            std::env::current_dir()
                .map(|directory| directory.join(configured))
                .unwrap_or_default()
        };
        if absolute.is_dir() {
            return absolute.to_string_lossy().into_owned();
        }

        if let Some(parent) = absolute.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(current) = std::env::current_dir() {
        candidates.push(current);
    }

    for candidate in candidates {
        for directory in candidate.ancestors() {
            if directory.join("gtr2career").is_dir() {
                return directory.join("gtr2career").to_string_lossy().into_owned();
            }
        }
    }

    std::env::current_dir()
        .map(|directory| {
            let dataset = directory.join("gtr2career");
            if dataset.is_dir() {
                dataset.to_string_lossy().into_owned()
            } else {
                directory.to_string_lossy().into_owned()
            }
        })
        .unwrap_or_else(|_| ".".into())
}

#[tauri::command]
fn is_dataset_path(path: String) -> bool {
    let directory = Path::new(path.trim());
    directory.is_dir()
        && directory.join("objects.csv").is_file()
        && directory.join("events.csv").is_file()
}

fn config_f64(catalog: &GameCatalog, key: &str, fallback: f64) -> f64 {
    catalog
        .labels
        .values
        .get(key)
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(fallback)
}

fn has_configured_rule(catalog: &GameCatalog, keys: &[&str]) -> bool {
    keys.iter()
        .any(|key| catalog.labels.values.contains_key(*key))
}

fn weekday(day: u32) -> u32 {
    ((day - 1) % 7) + 1
}

fn obligation_interval_days(obligation: &ObligationData) -> u32 {
    calculate_interval_days(obligation.interval, &obligation.interval_unit)
}

fn event_has_obligation(game: &GameState, event_id: &str) -> bool {
    game.catalog
        .obligations
        .iter()
        .any(|obligation| obligation.event_id == event_id)
}

fn is_one_time_job(event: &EventData) -> bool {
    event.event_type.eq_ignore_ascii_case("work")
        && event.payout_freq_type.eq_ignore_ascii_case("once")
}

fn remove_one_time_job_active_events(game: &mut GameState) -> bool {
    let before = game.player.active_events.len();
    game.player.active_events.retain(|active| {
        game.catalog
            .events
            .iter()
            .find(|event| event.id == active.event_id)
            .is_none_or(|event| !is_one_time_job(event))
    });
    before != game.player.active_events.len()
}

fn job_start_blocked(game: &GameState, event: &EventData) -> bool {
    let Some(candidate_obligations) = obligations_for_event(game, &event.id) else {
        return false;
    };
    candidate_obligations.iter().any(|candidate| {
        let group = candidate.active_group.trim();
        if group.is_empty() {
            return false;
        }
        let active_in_group = game.player.active_events.iter().filter(|active| {
            let active_is_job = game
                .catalog
                .events
                .iter()
                .find(|candidate| candidate.id == active.event_id)
                .is_some_and(|candidate| {
                    candidate.event_type.eq_ignore_ascii_case("job")
                        || candidate
                            .tags
                            .split(';')
                            .any(|tag| normalized(tag) == "job")
                });
            if !active_is_job {
                return false;
            }
            obligations_for_event(game, &active.event_id).is_some_and(|obligations| {
                obligations
                    .iter()
                    .any(|obligation| obligation.active_group.trim().eq_ignore_ascii_case(group))
            })
        });
        candidate.active_exclusive
            || active_in_group.clone().any(|active| {
                obligations_for_event(game, &active.event_id).is_some_and(|obligations| {
                    obligations.iter().any(|obligation| {
                        obligation.active_group.trim().eq_ignore_ascii_case(group)
                            && obligation.active_exclusive
                    })
                })
            })
            || (candidate.active_group_limit > 0
                && active_in_group.count() >= candidate.active_group_limit as usize)
    })
}

fn event_upfront_stamina_cost(game: &GameState, event: &EventData) -> f64 {
    if event_has_obligation(game, &event.id) && event.stamina_cost <= 0.0 {
        config_f64(&game.catalog, "job_attempt_stamina_cost", 4.0)
    } else {
        event.stamina_cost.max(0.0)
    }
}

fn obligation_due_on_day(
    obligation: &ObligationData,
    active: &ActiveEvent,
    state: &ObligationState,
    current_day: u32,
) -> bool {
    let interval = obligation_interval_days(obligation);
    let elapsed = current_day.saturating_sub(active.start_day);
    if interval == 0 || elapsed == 0 || elapsed % interval != 0 {
        return false;
    }
    if obligation.max_payments > 0 && state.payments >= obligation.max_payments {
        return false;
    }
    let due_days = obligation
        .due_days
        .split(';')
        .filter_map(|value| value.trim().parse::<u32>().ok())
        .collect::<Vec<_>>();
    due_days.is_empty() || due_days.contains(&weekday(current_day))
}

fn obligation_message(
    template: &str,
    state: &ObligationState,
    obligation: &ObligationData,
) -> String {
    template
        .replace("{faults}", &state.faults.to_string())
        .replace("{fault_limit}", &obligation.fault_limit.to_string())
        .replace("{payments}", &state.payments.to_string())
        .replace("{amount}", &obligation.amount.to_string())
}

fn process_obligations(game: &mut GameState, current_day: u32) -> Vec<usize> {
    let obligations = game.catalog.obligations.clone();
    let mut failed_payout_events = Vec::new();
    let mut ended_event_indices = std::collections::HashSet::new();

    for index in 0..game.player.active_events.len() {
        let active_snapshot = game.player.active_events[index].clone();
        let event_obligations = obligations
            .iter()
            .filter(|obligation| obligation.event_id == active_snapshot.event_id)
            .collect::<Vec<_>>();
        if event_obligations.is_empty() {
            continue;
        }

        let legacy_state = if active_snapshot.obligation_states.is_empty() {
            Some(ObligationState {
                payments: active_snapshot.obligation_payments,
                faults: active_snapshot.obligation_faults,
            })
        } else {
            None
        };
        for obligation in event_obligations {
            let state = game.player.active_events[index]
                .obligation_states
                .entry(obligation.id.clone())
                .or_insert_with(|| legacy_state.clone().unwrap_or_default())
                .clone();
            if obligation.skip_when_sick && game.player.sickness_start_day.is_some()
                || !obligation_due_on_day(obligation, &active_snapshot, &state, current_day)
            {
                continue;
            }

            let can_pay = characteristic_value(game, &obligation.resource) >= obligation.amount;
            if can_pay {
                adjust_characteristic(game, &obligation.resource, -obligation.amount);
                game.player.active_events[index]
                    .obligation_states
                    .get_mut(&obligation.id)
                    .expect("obligation state was initialized")
                    .payments = state.payments.saturating_add(1);
                if obligation
                    .completion_consequence
                    .eq_ignore_ascii_case("end_event")
                    && obligation.max_payments > 0
                    && game.player.active_events[index]
                        .obligation_states
                        .get(&obligation.id)
                        .is_some_and(|state| state.payments >= obligation.max_payments)
                {
                    let completion_reward = game
                        .catalog
                        .events
                        .iter()
                        .find(|event| event.id == active_snapshot.event_id)
                        .map(|event| (event.name.clone(), event.charisma_reward));
                    if let Some((event_name, charisma_reward)) = completion_reward {
                        adjust_characteristic(game, "charisma", charisma_reward);
                        if charisma_reward != 0.0 {
                            log_event(
                                game,
                                format!(
                                    "{} completed: {} Paddock Cred awarded",
                                    event_name, charisma_reward
                                ),
                            );
                        }
                    }
                    ended_event_indices.insert(index);
                }
                continue;
            }

            let faults = state.faults.saturating_add(1);
            game.player.active_events[index]
                .obligation_states
                .get_mut(&obligation.id)
                .expect("obligation state was initialized")
                .faults = faults;
            if obligation.fault_blocks_payout {
                failed_payout_events.push(index);
            }
            let fault_title = obligation.fault_title.clone();
            let fault_message = obligation_message(&obligation.fault_message, &state, obligation);
            let fault_log = obligation_message(&obligation.fault_log, &state, obligation);
            if !fault_log.is_empty() {
                log_event(game, fault_log);
            }
            game.pending_alerts.push(GameAlert {
                id: format!(
                    "obligation_fault_{}_{}",
                    active_snapshot.event_id, current_day
                ),
                title: fault_title,
                message: fault_message,
            });

            if obligation.fault_limit > 0 && faults >= obligation.fault_limit {
                let limit_title = obligation.limit_title.clone();
                let limit_message =
                    obligation_message(&obligation.limit_message, &state, obligation);
                let limit_log = obligation_message(&obligation.limit_log, &state, obligation);
                if !limit_log.is_empty() {
                    log_event(game, limit_log);
                }
                game.pending_alerts.push(GameAlert {
                    id: format!(
                        "obligation_limit_{}_{}",
                        active_snapshot.event_id, current_day
                    ),
                    title: limit_title,
                    message: limit_message,
                });
                if obligation
                    .fault_consequence
                    .eq_ignore_ascii_case("end_event")
                {
                    ended_event_indices.insert(index);
                } else if obligation.fault_consequence.eq_ignore_ascii_case("death") {
                    game.player.dead = true;
                    game.time_speed = TimeSpeed::Paused;
                }
            }
        }
    }

    if !ended_event_indices.is_empty() {
        game.player.active_events = game
            .player
            .active_events
            .drain(..)
            .enumerate()
            .filter_map(|(index, active)| (!ended_event_indices.contains(&index)).then_some(active))
            .collect();
    }
    failed_payout_events
}

fn obligations_for_event<'a>(
    game: &'a GameState,
    event_id: &str,
) -> Option<Vec<&'a ObligationData>> {
    let obligations = game
        .catalog
        .obligations
        .iter()
        .filter(|obligation| obligation.event_id == event_id)
        .collect::<Vec<_>>();
    (!obligations.is_empty()).then_some(obligations)
}

fn active_obligation_count(game: &GameState, event_id: &str) -> usize {
    game.player
        .active_events
        .iter()
        .filter(|active| active.event_id == event_id)
        .count()
}

fn required_event_type_is_active(game: &GameState, required_type: &str) -> bool {
    let required_type = normalized(required_type);
    !required_type.is_empty()
        && game.player.active_events.iter().any(|active| {
            game.catalog
                .events
                .iter()
                .find(|event| event.id == active.event_id)
                .is_some_and(|event| normalized(&event.event_type) == required_type)
        })
}

fn mark_event_services_needed(game: &mut GameState, object_id: &str, event: &EventData) {
    if object_id.trim().is_empty() {
        return;
    }
    let tags: Vec<String> = event_tags(event)
        .into_iter()
        .map(|tag| normalized(&tag))
        .collect();
    let configured_cost_ids: Vec<String> = game
        .player
        .inventory
        .iter()
        .find(|object| object.id == object_id)
        .map(|object| {
            [
                object.cost_1.as_str(),
                object.cost_2.as_str(),
                object.cost_3.as_str(),
                object.cost_4.as_str(),
                object.cost_5.as_str(),
                object.cost_6.as_str(),
                object.cost_7.as_str(),
                object.cost_8.as_str(),
                object.cost_9.as_str(),
                object.cost_10.as_str(),
                object.cost_11.as_str(),
                object.cost_12.as_str(),
                object.cost_13.as_str(),
                object.cost_14.as_str(),
                object.cost_15.as_str(),
            ]
            .into_iter()
            .filter(|cost_id| !cost_id.trim().is_empty())
            .map(str::to_string)
            .collect()
        })
        .unwrap_or_default();
    let service_costs: Vec<String> = configured_cost_ids
        .into_iter()
        .filter(|cost_id| {
            game.catalog
                .costs
                .iter()
                .find(|cost| cost.id == *cost_id)
                .is_some_and(|cost| {
                    !cost.event_tags.trim().is_empty()
                        && cost
                            .event_tags
                            .split(';')
                            .map(normalized)
                            .any(|tag| tags.iter().any(|event_tag| event_tag == &tag))
                })
        })
        .collect();
    for cost_id in service_costs {
        let _ = mark_object_service_needed(game, object_id, &cost_id, None);
    }
}

fn selected_event_count(game: &GameState, selector: &str) -> u32 {
    let selector = normalized(selector);
    game.event_history
        .iter()
        .filter(|history| {
            game.catalog
                .events
                .iter()
                .find(|event| event.id == history.event_id)
                .is_some_and(|event| {
                    selector.is_empty()
                        || event_tags(event)
                            .iter()
                            .any(|tag| normalized(tag) == selector)
                })
        })
        .count() as u32
}

fn selected_event_last_day(game: &GameState, selector: &str) -> Option<u32> {
    let selector = normalized(selector);
    game.event_history
        .iter()
        .filter(|history| {
            game.catalog
                .events
                .iter()
                .find(|event| event.id == history.event_id)
                .is_some_and(|event| {
                    selector.is_empty()
                        || event_tags(event)
                            .iter()
                            .any(|tag| normalized(tag) == selector)
                })
        })
        .map(|history| history.entered_day)
        .max()
}

pub fn characteristic_value(game: &GameState, id: &str) -> f64 {
    let role_id = resource_id(game, id);
    game.player
        .characteristics
        .get(role_id)
        .copied()
        .unwrap_or_default()
}

fn is_exhausted(game: &GameState) -> bool {
    game.catalog
        .resource_roles
        .recovery
        .as_ref()
        .is_some_and(|id| characteristic_value(game, id) <= 0.0)
}

fn exhausted_error(game: &GameState) -> String {
    label(
        &game.catalog,
        "exhausted_message",
        "You are exhausted. Rest until stamina recovers before doing anything.",
    )
}

fn resource_id<'a>(game: &'a GameState, id: &'a str) -> &'a str {
    match id {
        "budget" => game.catalog.resource_roles.currency.as_deref(),
        "stamina" => game.catalog.resource_roles.recovery.as_deref(),
        "age" => game.catalog.resource_roles.age.as_deref(),
        _ => None,
    }
    .unwrap_or(id)
}

fn require_resource(
    game: &GameState,
    id: &str,
    amount: f64,
    operation: &str,
) -> Result<(), String> {
    if amount > 0.0
        && !game
            .player
            .characteristics
            .contains_key(resource_id(game, id))
    {
        return Err(format!(
            "Cannot {operation}: dataset resource '{}' is not declared",
            resource_id(game, id)
        ));
    }
    Ok(())
}

fn adjust_characteristic(game: &mut GameState, id: &str, amount: f64) {
    let role_id = resource_id(game, id).to_string();
    let amount = if normalized(&role_id) == "xp"
        && amount > 0.0
        && (game.dataset_path.ends_with("/gtr2career")
            || game.dataset_path.ends_with("\\gtr2career"))
    {
        (amount * 0.75).ceil()
    } else {
        amount
    };
    let definition = game
        .catalog
        .player_characteristics
        .iter()
        .find(|entry| entry.id == role_id);
    if definition.is_none() {
        return;
    }
    let value = (characteristic_value(game, id) + amount).clamp(
        definition
            .map(|entry| entry.min_value)
            .unwrap_or(f64::NEG_INFINITY),
        definition
            .map(|entry| entry.max_value)
            .unwrap_or(f64::INFINITY),
    );
    game.player.characteristics.insert(role_id.clone(), value);
    if game.catalog.resource_roles.recovery.as_deref() == Some(role_id.as_str()) && value <= 0.0 {
        let penalty_days = config_u32(&game.catalog, "exhaustion_recovery_penalty_days", 2);
        game.player.exhaustion_until_day = game
            .player
            .exhaustion_until_day
            .max(game.current_day.saturating_add(penalty_days));
    }
}

fn apply_event_effects(game: &mut GameState, effects: &str) -> Result<(), String> {
    let mut staged = game.clone();
    apply_event_effects_in_place(&mut staged, effects)?;
    *game = staged;
    Ok(())
}

fn apply_event_effects_in_place(game: &mut GameState, effects: &str) -> Result<(), String> {
    for raw_effect in effects.split(';') {
        let effect = raw_effect.trim();
        if effect.is_empty() {
            continue;
        }
        let parts = effect.split(':').map(str::trim).collect::<Vec<_>>();
        let is_operation = matches!(
            parts
                .first()
                .map(|value| value.to_ascii_lowercase())
                .as_deref(),
            Some(
                "add_characteristic"
                    | "characteristic_delta"
                    | "set_characteristic"
                    | "grant_object"
                    | "consume_object"
                    | "remove_object"
                    | "set_object_availability"
                    | "set_object_service"
            )
        );
        if parts.len() == 2 && !is_operation {
            let target = non_empty_effect_part(parts[0], effect)?;
            let amount = parse_effect_number(parts[1], effect)?;
            adjust_characteristic(game, target, amount);
            if !game
                .catalog
                .player_characteristics
                .iter()
                .any(|entry| entry.id == target)
                && !matches!(target, "budget" | "stamina" | "age")
            {
                return Err(format!(
                    "Effect '{effect}' targets unknown characteristic '{target}'"
                ));
            }
            continue;
        }
        if parts.len() < 2 || parts.len() > 3 {
            return Err(format!(
                "Effect '{effect}' must be operation:target[:value]"
            ));
        }

        let operation = parts[0].to_ascii_lowercase();
        let target = non_empty_effect_part(parts[1], effect)?;
        if matches!(
            operation.as_str(),
            "add_characteristic"
                | "characteristic_delta"
                | "set_characteristic"
                | "multiply_characteristic"
        ) && !game
            .catalog
            .player_characteristics
            .iter()
            .any(|entry| entry.id == target)
            && !matches!(target, "budget" | "stamina" | "age")
        {
            return Err(format!(
                "Effect '{effect}' targets unknown characteristic '{target}'"
            ));
        }
        match operation.as_str() {
            "add_characteristic" | "characteristic_delta" => {
                let amount = parse_effect_number(
                    parts
                        .get(2)
                        .copied()
                        .ok_or_else(|| format!("Effect '{effect}' is missing an amount"))?,
                    effect,
                )?;
                adjust_characteristic(game, target, amount);
            }
            "set_characteristic" => {
                let value = parse_effect_number(
                    parts
                        .get(2)
                        .copied()
                        .ok_or_else(|| format!("Effect '{effect}' is missing a value"))?,
                    effect,
                )?;
                let role_id = resource_id(game, target);
                if game
                    .catalog
                    .player_characteristics
                    .iter()
                    .any(|entry| entry.id == role_id)
                {
                    engine::effects::validate_characteristic_value(
                        &game.catalog.player_characteristics,
                        role_id,
                        value,
                    )
                    .map_err(|error| format!("Effect '{effect}' is invalid: {error}"))?;
                }
                let current = characteristic_value(game, target);
                adjust_characteristic(game, target, value - current);
            }
            "multiply_characteristic" => {
                let factor = parse_effect_number(
                    parts
                        .get(2)
                        .copied()
                        .ok_or_else(|| format!("Effect '{effect}' is missing a multiplier"))?,
                    effect,
                )?;
                let current = characteristic_value(game, target);
                let result = current * factor;
                let role_id = resource_id(game, target);
                if game
                    .catalog
                    .player_characteristics
                    .iter()
                    .any(|entry| entry.id == role_id)
                {
                    engine::effects::validate_characteristic_value(
                        &game.catalog.player_characteristics,
                        role_id,
                        result,
                    )
                    .map_err(|error| format!("Effect '{effect}' is invalid: {error}"))?;
                }
                adjust_characteristic(game, target, current * (factor - 1.0));
            }
            "grant_object" => {
                let quantity = parse_effect_quantity(parts.get(2).copied(), effect)?;
                let definition = game
                    .catalog
                    .objects
                    .iter()
                    .find(|object| object.id == target)
                    .cloned()
                    .ok_or_else(|| {
                        format!("Effect '{effect}' targets unknown object '{target}'")
                    })?;
                let policy = definition.policy();
                let quantity_u32 = u32::try_from(quantity)
                    .map_err(|_| format!("Effect '{effect}' quantity is too large"))?;
                let owned_count = game
                    .player
                    .inventory
                    .iter()
                    .filter(|owned| {
                        if definition.object_type.eq_ignore_ascii_case("insurance") {
                            owned.object_type.eq_ignore_ascii_case("insurance")
                        } else {
                            owned_matches_definition(owned, target)
                        }
                    })
                    .count() as u32;
                if policy.unique && owned_count.saturating_add(quantity_u32) > 1
                    || policy.max_owned > 0
                        && owned_count.saturating_add(quantity_u32) > policy.max_owned
                {
                    return Err(format!(
                        "Effect '{effect}' exceeds ownership limit for object '{target}'"
                    ));
                }
                for _ in 0..quantity {
                    let owned = build_owned_object(&definition, game, false, 0);
                    game.player.inventory.push(owned);
                }
            }
            "consume_object" | "remove_object" => {
                let quantity = parse_effect_quantity(parts.get(2).copied(), effect)?;
                let matching = game
                    .player
                    .inventory
                    .iter()
                    .enumerate()
                    .filter(|(_, owned)| owned_matches_definition(owned, target))
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                if matching.len() < quantity {
                    return Err(format!(
                        "Effect '{effect}' requires {quantity} owned instance(s) of '{target}', found {}",
                        matching.len()
                    ));
                }
                for index in matching.into_iter().take(quantity).rev() {
                    game.player.inventory.remove(index);
                }
            }
            "set_object_availability" => {
                let days = parse_effect_quantity(parts.get(2).copied(), effect)?;
                let until = game.current_day.saturating_add(days as u32);
                let object = game
                    .player
                    .inventory
                    .iter_mut()
                    .find(|owned| owned_matches_definition(owned, target))
                    .ok_or_else(|| {
                        format!("Effect '{effect}' targets an unowned object '{target}'")
                    })?;
                object.unavailable_until_day = until;
            }
            "set_object_service" => {
                let slot = parts
                    .get(2)
                    .copied()
                    .ok_or_else(|| format!("Effect '{effect}' is missing a service slot"))?
                    .strip_prefix("service_")
                    .and_then(|value| value.strip_suffix("_needed").or(Some(value)))
                    .and_then(|value| value.parse::<usize>().ok())
                    .filter(|slot| (1..=15).contains(slot))
                    .ok_or_else(|| {
                        format!("Effect '{effect}' requires service_1 through service_15")
                    })?;
                let object = game
                    .player
                    .inventory
                    .iter_mut()
                    .find(|owned| owned_matches_definition(owned, target))
                    .ok_or_else(|| {
                        format!("Effect '{effect}' targets an unowned object '{target}'")
                    })?;
                set_service_needed(object, slot, true);
            }
            _ => {
                return Err(format!(
                    "Effect '{effect}' uses unsupported operation '{operation}'"
                ));
            }
        }
    }
    Ok(())
}

fn apply_bound_effects(
    game: &mut GameState,
    trigger_type: &str,
    trigger_ref: &str,
    reported_result: &str,
) -> Result<(), String> {
    let bindings = game.catalog.effect_bindings.clone();
    let effects = game.catalog.effects.clone();
    let mut effect_strings = Vec::new();
    for binding in bindings.into_iter().filter(|binding| {
        normalized(&binding.trigger_type) == normalized(trigger_type)
            && (binding.trigger_ref.trim().is_empty()
                || normalized(&binding.trigger_ref) == normalized(trigger_ref))
            && (binding.reported_result.trim().is_empty()
                || normalized(&binding.reported_result) == normalized(reported_result))
    }) {
        if binding.probability <= 0.0
            || (binding.probability < 1.0 && roll(game) > binding.probability)
        {
            continue;
        }
        let effect = effects
            .iter()
            .find(|effect| effect.id == binding.effect_id)
            .ok_or_else(|| {
                format!(
                    "Effect binding '{}' references unknown effect '{}'",
                    binding.id, binding.effect_id
                )
            })?;
        let operation = normalized(&effect.operation);
        let target = effect.target.trim();
        if target.is_empty() {
            return Err(format!("Effect '{}' has an empty target", effect.id));
        }
        let encoded = match operation.as_str() {
            "add_characteristic" | "set_characteristic" | "multiply_characteristic" => {
                let value = effect.value.trim();
                if value.is_empty() {
                    return Err(format!("Effect '{}' is missing a value", effect.id));
                }
                let expression =
                    engine::expressions::Expression::parse(value).map_err(|error| {
                        format!(
                            "Effect '{}' has invalid value expression: {error}",
                            effect.id
                        )
                    })?;
                let evaluated =
                    expression
                        .evaluate(&numeric_modifier_facts(game))
                        .map_err(|error| {
                            format!("Effect '{}' could not be evaluated: {error}", effect.id)
                        })?;
                if !evaluated.is_finite() {
                    return Err(format!(
                        "Effect '{}' evaluated to a non-finite value",
                        effect.id
                    ));
                }
                format!("{}:{}:{}", operation, target, evaluated)
            }
            "grant_object" | "remove_object" | "consume_object" => {
                let quantity = effective_effect_quantity(game, effect, 1.0, false)?;
                format!("{}:{}:{}", operation, target, quantity)
            }
            "set_object_availability" => {
                let quantity = effective_effect_quantity(game, effect, 0.0, true)?;
                format!("{}:{}:{}", operation, target, quantity)
            }
            "set_object_service" => {
                format!("{}:{}:{}", operation, target, effect.value.trim())
            }
            _ => {
                return Err(format!(
                    "Effect '{}' uses unsupported operation '{}'",
                    effect.id, effect.operation
                ))
            }
        };
        effect_strings.push(encoded);
    }
    if effect_strings.is_empty() {
        return Ok(());
    }
    apply_event_effects(game, &effect_strings.join(";"))
}

fn effective_effect_quantity(
    game: &GameState,
    effect: &EffectData,
    default: f64,
    allow_zero: bool,
) -> Result<String, String> {
    let base = if effect.quantity.trim().is_empty() {
        default
    } else {
        parse_effect_number(effect.quantity.trim(), &effect.id)?
    };
    let modified =
        apply_numeric_modifier_target(game, &format!("effect_quantity:{}", effect.id), base)?;
    if modified < 0.0 || (!allow_zero && modified < 1.0) || modified.fract() != 0.0 {
        return Err(format!(
            "Effect '{}' quantity must be a {} integral value, got {}",
            effect.id,
            if allow_zero {
                "non-negative"
            } else {
                "positive"
            },
            modified
        ));
    }
    let quantity = usize::try_from(modified as u128)
        .map_err(|_| format!("Effect '{}' quantity is too large", effect.id))?;
    Ok(quantity.to_string())
}

fn non_empty_effect_part<'a>(value: &'a str, effect: &str) -> Result<&'a str, String> {
    if value.is_empty() {
        Err(format!("Effect '{effect}' has an empty target"))
    } else {
        Ok(value)
    }
}

fn parse_effect_number(value: &str, effect: &str) -> Result<f64, String> {
    let number = value
        .parse::<f64>()
        .map_err(|_| format!("Effect '{effect}' has invalid numeric value '{value}'"))?;
    if !number.is_finite() {
        return Err(format!("Effect '{effect}' must use a finite numeric value"));
    }
    Ok(number)
}

fn parse_effect_quantity(value: Option<&str>, effect: &str) -> Result<usize, String> {
    let value = value.unwrap_or("1");
    let number = parse_effect_number(value, effect)?;
    if number < 1.0 || number.fract() != 0.0 {
        return Err(format!(
            "Effect '{effect}' requires a positive integral quantity"
        ));
    }
    usize::try_from(number as u128).map_err(|_| format!("Effect '{effect}' quantity is too large"))
}

fn set_service_needed(object: &mut OwnedObject, slot: usize, needed: bool) {
    match slot {
        1 => object.service_1_needed = needed,
        2 => object.service_2_needed = needed,
        3 => object.service_3_needed = needed,
        4 => object.service_4_needed = needed,
        5 => object.service_5_needed = needed,
        6 => object.service_6_needed = needed,
        7 => object.service_7_needed = needed,
        8 => object.service_8_needed = needed,
        9 => object.service_9_needed = needed,
        10 => object.service_10_needed = needed,
        11 => object.service_11_needed = needed,
        12 => object.service_12_needed = needed,
        13 => object.service_13_needed = needed,
        14 => object.service_14_needed = needed,
        15 => object.service_15_needed = needed,
        _ => unreachable!("service slots are validated before mutation"),
    }
}

fn log_event(game: &mut GameState, event: impl Into<String>) {
    let id = format!("event_log_{}_{}", game.current_day, game.event_log.len());
    game.event_log.push(EventLogEntry {
        id: id.clone(),
        day: game.current_day,
        event: event.into(),
    });
}

fn popup_category_enabled(game: &GameState, category: &str) -> bool {
    game.popup_categories.iter().any(|entry| entry == category)
}

fn random_text(game: &mut GameState, variable: &str) -> Option<String> {
    let variants = game
        .catalog
        .texts
        .iter()
        .find(|entry| entry.variable == variable)?
        .values
        .clone();
    if variants.is_empty() {
        return None;
    }
    let index = (roll(game) * variants.len() as f64).floor() as usize;
    variants.get(index.min(variants.len() - 1)).cloned()
}

fn resolve_text_variables(game: &mut GameState, template: impl Into<String>) -> String {
    let mut result = template.into();
    let mut search_from = 0;
    while let Some(relative_start) = result[search_from..].find("{text:") {
        let start = search_from + relative_start;
        let Some(relative_end) = result[start..].find('}') else {
            break;
        };
        let end = start + relative_end;
        let variable = &result[start + 6..end];
        let Some(replacement) = random_text(game, variable.trim()) else {
            search_from = end + 1;
            continue;
        };
        result.replace_range(start..=end, &replacement);
        search_from = start + replacement.len();
    }
    result
}

fn push_popup_alert(
    game: &mut GameState,
    category: &str,
    id: impl Into<String>,
    title: impl Into<String>,
    message: impl Into<String>,
) {
    if popup_category_enabled(game, category) {
        let title = resolve_text_variables(game, title);
        let message = resolve_text_variables(game, message);
        game.pending_alerts.push(GameAlert {
            id: id.into(),
            title,
            message,
        });
    }
}

fn initial_characteristics(catalog: &GameCatalog) -> std::collections::HashMap<String, f64> {
    catalog
        .player_characteristics
        .iter()
        .map(|characteristic| (characteristic.id.clone(), characteristic.value))
        .collect()
}

fn starting_age_days(catalog: &GameCatalog) -> u32 {
    catalog
        .player_characteristics
        .iter()
        .find(|characteristic| {
            catalog
                .resource_roles
                .age
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(&characteristic.id))
                || (catalog.resource_roles.age.is_none()
                    && characteristic.id.eq_ignore_ascii_case("age"))
        })
        .map(|characteristic| characteristic.value.max(0.0) as u32)
        .map(|years| years.saturating_mul(config_u32(catalog, "days_per_year", 365).max(1)))
        .unwrap_or_else(|| {
            catalog
                .labels
                .values
                .get("starting_age_days")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or_else(|| {
                    18u32.saturating_mul(config_u32(catalog, "days_per_year", 365).max(1))
                })
        })
}

fn merge_characteristics(
    current: &mut std::collections::HashMap<String, f64>,
    definitions: &[engine::loader::PlayerCharacteristicData],
) {
    for characteristic in definitions {
        current
            .entry(characteristic.id.clone())
            .or_insert(characteristic.value);
    }
}

fn cost_id(object: &OwnedObject, service_type: ServiceType) -> Option<&str> {
    match service_type {
        ServiceType::Service1 => Some(&object.cost_1),
        ServiceType::Service2 => Some(&object.cost_2),
        ServiceType::Service3 => Some(&object.cost_3),
        ServiceType::Service4 => Some(&object.cost_4),
        ServiceType::Service5 => Some(&object.cost_5),
        ServiceType::Service6 => Some(&object.cost_6),
        ServiceType::Service7 => Some(&object.cost_7),
        ServiceType::Service8 => Some(&object.cost_8),
        ServiceType::Service9 => Some(&object.cost_9),
        ServiceType::Service10 => Some(&object.cost_10),
        ServiceType::Service11 => Some(&object.cost_11),
        ServiceType::Service12 => Some(&object.cost_12),
        ServiceType::Service13 => Some(&object.cost_13),
        ServiceType::Service14 => Some(&object.cost_14),
        ServiceType::Service15 => Some(&object.cost_15),
    }
}

fn cost_amount(
    catalog: &GameCatalog,
    object: &OwnedObject,
    service_type: ServiceType,
) -> Result<f64, String> {
    let id =
        cost_id(object, service_type).ok_or_else(|| "Cost reference is missing".to_string())?;
    let amount = catalog
        .costs
        .iter()
        .find(|cost| cost.id == id)
        .map(|cost| cost.amount)
        .ok_or_else(|| format!("Cost '{}' not found in costs.csv", id))?;
    Ok(scaled_vehicle_cost(object.price, id, amount))
}

fn scaled_vehicle_cost(vehicle_value: f64, cost_id: &str, base: f64) -> f64 {
    let id = normalized(cost_id);
    if id.contains("tires") || id.contains("brakes") {
        let ratio = if id.contains("tires") { 0.012 } else { 0.02 };
        return base.max(250.0 + vehicle_value.max(0.0) * ratio);
    }
    base
}

fn round_up_to_five(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return value.max(0.0);
    }
    (value / 5.0).ceil() * 5.0
}

fn round_up_to_integer(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return value.max(0.0);
    }
    value.ceil()
}

fn round_calculated_value(game: &GameState, value: f64) -> f64 {
    if game.dataset_path.ends_with("/gtr2career") || game.dataset_path.ends_with("\\gtr2career") {
        round_up_to_five(value)
    } else {
        value
    }
}

fn dynamic_cost_amount(game: &GameState, cost_id: &str, base: f64, source_id: &str) -> f64 {
    if normalized(cost_id) == "living_cost" {
        let garage_value: f64 = game
            .player
            .inventory
            .iter()
            .filter(|object| object.object_type.eq_ignore_ascii_case("vehicle"))
            .map(|object| object.price.max(0.0))
            .sum();
        let insurance_monthly = game
            .player
            .inventory
            .iter()
            .find(|object| object.object_type.eq_ignore_ascii_case("insurance"))
            .map(|insurance| insurance_premium(game, &insurance.definition_id) / 12.0)
            .unwrap_or(0.0);
        let manager_monthly = if manager_level(game) > 0 {
            manager_monthly_fee_amount(game)
        } else {
            0.0
        };
        return round_up_to_integer(
            base + garage_value * 0.01 + insurance_monthly + manager_monthly,
        );
    }
    let id = normalized(cost_id);
    if id == "manager_monthly_fee" {
        return manager_monthly_fee_amount(game);
    }
    if matches!(
        id.as_str(),
        "insurance_third_party_monthly" | "insurance_basic_monthly" | "insurance_full_monthly"
    ) {
        return game
            .player
            .inventory
            .iter()
            .find(|object| object.object_type.eq_ignore_ascii_case("insurance"))
            .map(|insurance| {
                round_up_to_integer(insurance_premium(game, &insurance.definition_id) / 12.0)
            })
            .unwrap_or(0.0);
    }

    fn insurance_premium(game: &GameState, definition_id: &str) -> f64 {
        let garage_value: f64 = game
            .player
            .inventory
            .iter()
            .filter(|object| object.object_type.eq_ignore_ascii_case("vehicle"))
            .map(|object| object.price.max(0.0))
            .sum();
        let (base, rate, cap) = match normalized(definition_id).as_str() {
            "insurance_full" => (750.0, 0.05, 30_000.0),
            "insurance_basic" => (500.0, 0.03, 7_500.0),
            "insurance_third_party" => (250.0, 0.015, 2_000.0),
            _ => return 0.0,
        };
        round_calculated_value(game, (base + garage_value * rate).min(cap))
    }

    let vehicle_value = game
        .player
        .inventory
        .iter()
        .find(|object| object.id == source_id)
        .map(|object| object.price)
        .unwrap_or_default();
    scaled_vehicle_cost(vehicle_value, cost_id, base)
}

fn insurance_tier(definition_id: &str) -> u8 {
    match normalized(definition_id).as_str() {
        "insurance_full" => 3,
        "insurance_basic" => 2,
        "insurance_third_party" => 1,
        _ => 0,
    }
}

fn required_object_definition<'a>(
    game: &'a GameState,
    id: &str,
) -> Option<&'a engine::loader::ObjectData> {
    game.catalog.object(id).or_else(|| {
        game.frozen_definitions
            .objects
            .iter()
            .find(|object| object.id == id)
    })
}

fn owned_object_definition<'a>(
    game: &'a GameState,
    owned: &OwnedObject,
) -> Option<&'a engine::loader::ObjectData> {
    game.catalog
        .objects
        .iter()
        .find(|definition| owned_matches_definition(owned, &definition.id))
        .or_else(|| {
            game.frozen_definitions
                .objects
                .iter()
                .find(|definition| owned_matches_definition(owned, &definition.id))
        })
}

fn owned_satisfies_requirement_id(
    game: &GameState,
    owned: &OwnedObject,
    required_id: &str,
) -> bool {
    if owned_matches_definition(owned, required_id) {
        return true;
    }
    required_object_definition(game, required_id)
        .is_some_and(|required| owned_satisfies_object_requirement(game, owned, required))
}

fn missing_object_prerequisites(
    game: &GameState,
    object: &engine::loader::ObjectData,
) -> Vec<String> {
    let owns = |id: &str| {
        game.player
            .inventory
            .iter()
            .any(|owned| owned_satisfies_requirement_id(game, owned, id))
    };
    let mut requirements: Vec<String> = object
        .requires_object_ids
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter(|id| !owns(id))
        .map(str::to_string)
        .collect();
    if !object.license_previous_id.trim().is_empty() && !owns(&object.license_previous_id) {
        requirements.push(object.license_previous_id.clone());
    }
    requirements
}

fn object_requirement_name(game: &GameState, object_id: &str) -> String {
    let Some(object) = game
        .catalog
        .objects
        .iter()
        .find(|candidate| candidate.id == object_id)
    else {
        return object_id.to_string();
    };
    object.name.clone()
}

fn mark_object_service_needed(
    game: &mut GameState,
    object_id: &str,
    cost_id: &str,
    service_slot: Option<usize>,
) -> Result<(), String> {
    let object = game
        .player
        .inventory
        .iter_mut()
        .find(|object| object.id == object_id)
        .ok_or_else(|| format!("Object '{}' not found for service cost", object_id))?;
    if let Some(slot) = service_slot {
        let (configured_cost, needed) = match slot {
            1 => (&object.cost_1, &mut object.service_1_needed),
            2 => (&object.cost_2, &mut object.service_2_needed),
            3 => (&object.cost_3, &mut object.service_3_needed),
            4 => (&object.cost_4, &mut object.service_4_needed),
            5 => (&object.cost_5, &mut object.service_5_needed),
            6 => (&object.cost_6, &mut object.service_6_needed),
            7 => (&object.cost_7, &mut object.service_7_needed),
            8 => (&object.cost_8, &mut object.service_8_needed),
            9 => (&object.cost_9, &mut object.service_9_needed),
            10 => (&object.cost_10, &mut object.service_10_needed),
            11 => (&object.cost_11, &mut object.service_11_needed),
            12 => (&object.cost_12, &mut object.service_12_needed),
            13 => (&object.cost_13, &mut object.service_13_needed),
            14 => (&object.cost_14, &mut object.service_14_needed),
            15 => (&object.cost_15, &mut object.service_15_needed),
            _ => unreachable!("service slots are validated during dataset loading"),
        };
        if configured_cost != cost_id {
            return Err(format!(
                "Cost rule for '{}' targets service slot {}, configured cost is '{}'",
                cost_id, slot, configured_cost
            ));
        }
        *needed = true;
        return Ok(());
    }

    let mut slots = [
        (&mut object.cost_1, &mut object.service_1_needed),
        (&mut object.cost_2, &mut object.service_2_needed),
        (&mut object.cost_3, &mut object.service_3_needed),
        (&mut object.cost_4, &mut object.service_4_needed),
        (&mut object.cost_5, &mut object.service_5_needed),
        (&mut object.cost_6, &mut object.service_6_needed),
        (&mut object.cost_7, &mut object.service_7_needed),
        (&mut object.cost_8, &mut object.service_8_needed),
        (&mut object.cost_9, &mut object.service_9_needed),
        (&mut object.cost_10, &mut object.service_10_needed),
        (&mut object.cost_11, &mut object.service_11_needed),
        (&mut object.cost_12, &mut object.service_12_needed),
        (&mut object.cost_13, &mut object.service_13_needed),
        (&mut object.cost_14, &mut object.service_14_needed),
        (&mut object.cost_15, &mut object.service_15_needed),
    ];
    if let Some((_, needed)) = slots.iter_mut().find(|(slot, _)| **slot == cost_id) {
        **needed = true;
    } else if let Some((slot, needed)) = slots.iter_mut().find(|(slot, _)| slot.is_empty()) {
        **slot = cost_id.to_string();
        **needed = true;
    } else {
        return Err(format!(
            "No free service slot is available for cost '{}'",
            cost_id
        ));
    }
    Ok(())
}

fn cost_is_cosmetic(game: &GameState, cost_id: &str) -> bool {
    game.catalog
        .costs
        .iter()
        .find(|cost| cost.id == cost_id)
        .is_some_and(|cost| cost.cosmetic)
}

fn event_is_motorsport(event: &EventData) -> bool {
    event
        .tags
        .split(';')
        .any(|tag| matches!(normalized(tag).as_str(), "race" | "track_day" | "trackday"))
}

fn event_championship_level(game: &GameState, event: &EventData) -> u32 {
    if event.quest_id.trim().is_empty() {
        return 1;
    }
    game.catalog
        .quests
        .iter()
        .find(|quest| quest.id == event.quest_id)
        .map(|quest| quest.progression_step.unwrap_or(quest.level))
        .unwrap_or(1)
        .clamp(1, 5)
}

fn event_stamina_cost_and_minimum(game: &GameState, event: &EventData) -> (f64, f64) {
    if event_is_motorsport(event) && event.tags.split(';').any(|tag| normalized(tag) == "race") {
        let level = event_championship_level(game, event);
        let base_cost = config_f64(
            &game.catalog,
            &format!("race_day_stamina_cost_level_{level}"),
            config_f64(&game.catalog, "race_day_stamina_cost", 20.0),
        )
        .max(0.0);
        let base_minimum = config_f64(
            &game.catalog,
            &format!("race_day_min_stamina_level_{level}"),
            base_cost,
        )
        .max(base_cost);
        let duration_multiplier = event_duration_days(event).max(1) as f64;
        (
            base_cost * duration_multiplier,
            base_minimum * duration_multiplier,
        )
    } else {
        let cost = event.stamina_cost.max(0.0);
        (cost, cost)
    }
}

fn event_is_track_day(event: &EventData) -> bool {
    event
        .tags
        .split(';')
        .any(|tag| matches!(normalized(tag).as_str(), "track_day" | "trackday"))
}

fn event_allows_any_vehicle(game: &GameState, event: &EventData) -> bool {
    let is_track_day = event
        .tags
        .split(';')
        .any(|tag| matches!(normalized(tag).as_str(), "track_day" | "trackday"));
    let is_open_race = normalized(&event.name).contains("open race");
    let requires_specific_vehicle = event
        .required_object_ids
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .any(|id| {
            required_object_definition(game, id)
                .is_some_and(|object| object.object_type.eq_ignore_ascii_case("vehicle"))
        });
    (is_track_day && !requires_specific_vehicle) || is_open_race
}

fn owns_object_id(game: &GameState, required_id: &str) -> bool {
    game.player
        .inventory
        .iter()
        .any(|owned| owned_matches_definition(owned, required_id))
}

fn same_requirement_group(left: &str, right: &str) -> bool {
    !left.trim().is_empty() && normalized(left) == normalized(right)
}

fn owned_satisfies_object_requirement(
    game: &GameState,
    owned: &OwnedObject,
    required: &engine::loader::ObjectData,
) -> bool {
    if owned_matches_definition(owned, &required.id) {
        return true;
    }
    if required.requirement_group.trim().is_empty() {
        return false;
    }
    let Some(owned_definition) = owned_object_definition(game, owned) else {
        return false;
    };
    if !same_requirement_group(
        &owned_definition.requirement_group,
        &required.requirement_group,
    ) {
        return false;
    }
    if required.object_type.eq_ignore_ascii_case("trailer")
        || owned_definition.object_type.eq_ignore_ascii_case("trailer")
    {
        return owned_definition.object_type.eq_ignore_ascii_case("trailer")
            && owned_definition.price >= required.price;
    }
    true
}

fn missing_event_object_prerequisite(game: &GameState, event: &EventData) -> Option<String> {
    if !event_is_motorsport(event) {
        return None;
    }
    event
        .required_object_ids
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter_map(|id| {
            let definition = required_object_definition(game, id)?;
            let satisfied = game
                .player
                .inventory
                .iter()
                .any(|owned| owned_satisfies_object_requirement(game, owned, definition));
            (!definition.object_type.eq_ignore_ascii_case("vehicle") && !satisfied)
                .then(|| definition.name.clone())
        })
        .next()
}

fn owned_matches_definition(object: &OwnedObject, definition_id: &str) -> bool {
    if !object.definition_id.trim().is_empty() {
        return object.definition_id == definition_id;
    }
    object.id == definition_id
}

fn next_instance_id(game: &mut GameState, definition_id: &str) -> String {
    loop {
        let candidate = format!("{definition_id}_{}", game.next_object_instance_id);
        game.next_object_instance_id = game.next_object_instance_id.saturating_add(1);
        if !game.player.inventory.iter().any(|object| {
            object.id == candidate
                || (!object.instance_id.is_empty() && object.instance_id == candidate)
        }) {
            return candidate;
        }
    }
}

fn race_gear_missing(game: &GameState) -> Vec<String> {
    let groups = label(
        &game.catalog,
        "dashboard_readiness_object_groups",
        "helmet|helm;tracksuit|sponsored_track_suit;gloves|sponsored_gloves;shoes|sponsored_shoes",
    );
    groups
        .split(';')
        .map(|group| group.split('|').map(str::trim).filter(|id| !id.is_empty()))
        .filter(|group| group.clone().next().is_some())
        .filter_map(|group| {
            let ids = group.collect::<Vec<_>>();
            let direct_groups = ids
                .iter()
                .filter_map(|id| {
                    let requirement_group = game
                        .catalog
                        .objects
                        .iter()
                        .find(|object| object.id == *id)
                        .and_then(|object| {
                            let requirement_group = object.requirement_group.trim();
                            (!requirement_group.is_empty()).then_some(requirement_group)
                        })
                        .or_else(|| {
                            game.catalog
                                .objects
                                .iter()
                                .find(|object| {
                                    same_requirement_group(&object.requirement_group, id)
                                })
                                .map(|_| *id)
                        });
                    requirement_group
                })
                .collect::<Vec<_>>();
            let satisfied = game.player.inventory.iter().any(|owned| {
                ids.iter().any(|id| owns_object_id(game, id))
                    || direct_groups.iter().any(|requirement_group| {
                        game.catalog
                            .objects
                            .iter()
                            .find(|definition| {
                                definition.id == owned.definition_id || definition.id == owned.id
                            })
                            .is_some_and(|definition| {
                                same_requirement_group(
                                    &definition.requirement_group,
                                    requirement_group,
                                )
                            })
                    })
            });
            if satisfied {
                return None;
            }
            let name = ids
                .first()
                .and_then(|id| game.catalog.object(id))
                .map(|object| object.name.clone())
                .or_else(|| {
                    direct_groups.first().and_then(|requirement_group| {
                        game.catalog
                            .objects
                            .iter()
                            .find(|object| {
                                same_requirement_group(&object.requirement_group, requirement_group)
                            })
                            .map(|object| object.name.clone())
                    })
                })
                .unwrap_or_else(|| ids.join(" / "));
            Some(name)
        })
        .collect()
}

fn rental_object_for(game: &GameState, object_id: &str) -> Option<engine::loader::ObjectData> {
    game.catalog
        .objects
        .iter()
        .find(|object| {
            object.id == object_id
                && (object.transfer_policy() == TransferPolicy::Rental
                    || (!object.has_explicit_transfer_policy()
                        && object.object_type.eq_ignore_ascii_case("vehicle")))
        })
        .cloned()
}

fn rental_expiry_day(game: &GameState, object_id: &str, entered_day: u32) -> u32 {
    rental_object_for(game, object_id)
        .map(|object| object.rental_duration_days.saturating_add(entered_day))
        .unwrap_or(0)
}

fn rental_event_error(game: &GameState, event: &EventData, object_id: &str) -> Result<f64, String> {
    if is_exhausted(game) {
        return Err(exhausted_error(game));
    }
    validate_requirement_binding(game, "rent", &event.id)?;
    let car = rental_object_for(game, object_id)
        .ok_or_else(|| "The selected object is not configured for rental".to_string())?;
    let explicit_rental = car.transfer_policy() == TransferPolicy::Rental;
    if !explicit_rental && !event_allows_any_vehicle(game, event) {
        return Err("Only open races and track days offer car rental".into());
    }
    let day_of_year = ((game.current_day - 1) % game.days_per_year) + 1;
    if event.day_of_year != day_of_year {
        return Err(format!(
            "Event is scheduled for {}, today is {}.",
            format_calendar_day(&game.catalog, event.day_of_year),
            format_calendar_day(&game.catalog, day_of_year)
        ));
    }
    let entry_id = format!("event_entry_{}_{}", event.id, game.current_day);
    if game.pending_events.iter().any(|entry| entry.id == entry_id)
        || game
            .event_history
            .iter()
            .any(|entry| entry.event_id == event.id && entry.entered_day == game.current_day)
    {
        return Err("This event has already been entered today".into());
    }
    if !event.quest_id.trim().is_empty()
        && !game
            .quest_memberships
            .iter()
            .any(|membership| membership.quest_id == event.quest_id)
    {
        return Err("Join the event's championship before renting a car for it".into());
    }
    if !event.required_license_id.trim().is_empty()
        && !owns_object_id(game, event.required_license_id.trim())
    {
        return Err(format!(
            "Cannot enter '{}': required licence '{}' is missing.",
            event.name, event.required_license_id
        ));
    }
    if let Some(missing) = missing_event_object_prerequisite(game, event) {
        return Err(format!(
            "Cannot enter '{}': required equipment '{}' is missing.",
            event.name, missing
        ));
    }
    if !explicit_rental && event_is_track_day(event) {
        // Track days only require the event's configured objects; full race
        // gear is not required for a rental track-day entry.
    } else if !explicit_rental {
        let missing = race_gear_missing(game);
        if !missing.is_empty() {
            return Err(format!(
                "All required race gear must be owned before renting a car (missing: {})",
                missing.join(", ")
            ));
        }
    }
    let rental_cost = if car.rental_cost > 0.0 {
        car.rental_cost
    } else {
        car.price / 25.0
    };
    let (event_stamina_cost, event_stamina_minimum) = event_stamina_cost_and_minimum(game, event);
    let entry_fee = if sponsor_entry_fee_covered(game, event) {
        0.0
    } else {
        event.entry_fee
    };
    require_resource(game, "budget", entry_fee + rental_cost, "rent a car")?;
    if event_stamina_minimum > 0.0 {
        require_resource(game, "stamina", event_stamina_minimum, "enter this event")?;
    }
    if entry_fee + rental_cost > 0.0
        && characteristic_value(game, "budget") < entry_fee + rental_cost
    {
        return Err("Insufficient funds for event entry and car rental".into());
    }
    if event_stamina_minimum > 0.0 && characteristic_value(game, "stamina") < event_stamina_minimum
    {
        return Err(format!(
            "Not enough stamina to enter '{}': {} required before entry (race cost {}).",
            event.name, event_stamina_minimum, event_stamina_cost
        ));
    }
    Ok(rental_cost)
}

fn object_has_needed_service(object: &OwnedObject, cost_id: &str) -> bool {
    [
        (object.service_1_needed, object.cost_1.as_str()),
        (object.service_2_needed, object.cost_2.as_str()),
        (object.service_3_needed, object.cost_3.as_str()),
        (object.service_4_needed, object.cost_4.as_str()),
        (object.service_5_needed, object.cost_5.as_str()),
        (object.service_6_needed, object.cost_6.as_str()),
        (object.service_7_needed, object.cost_7.as_str()),
        (object.service_8_needed, object.cost_8.as_str()),
        (object.service_9_needed, object.cost_9.as_str()),
        (object.service_10_needed, object.cost_10.as_str()),
        (object.service_11_needed, object.cost_11.as_str()),
        (object.service_12_needed, object.cost_12.as_str()),
        (object.service_13_needed, object.cost_13.as_str()),
        (object.service_14_needed, object.cost_14.as_str()),
        (object.service_15_needed, object.cost_15.as_str()),
    ]
    .iter()
    .any(|(needed, configured_cost)| *needed && *configured_cost == cost_id)
}

fn cosmetic_cred_penalty(game: &GameState, object: &OwnedObject, event: &EventData) -> f64 {
    if !event_is_motorsport(event) {
        return 0.0;
    }
    let has_cosmetic_damage = [
        object.cost_1.as_str(),
        object.cost_2.as_str(),
        object.cost_3.as_str(),
        object.cost_4.as_str(),
        object.cost_5.as_str(),
        object.cost_6.as_str(),
        object.cost_7.as_str(),
        object.cost_8.as_str(),
        object.cost_9.as_str(),
        object.cost_10.as_str(),
        object.cost_11.as_str(),
        object.cost_12.as_str(),
        object.cost_13.as_str(),
        object.cost_14.as_str(),
        object.cost_15.as_str(),
    ]
    .iter()
    .any(|cost_id| cost_is_cosmetic(game, cost_id) && object_has_needed_service(object, cost_id));
    if has_cosmetic_damage {
        config_f64(&game.catalog, "cosmetic_race_cred_penalty", 2.0)
    } else {
        0.0
    }
}

fn object_requirement_error(game: &GameState, object: &OwnedObject) -> Option<String> {
    let mut requirements = Vec::new();
    if object.unavailable_until_day > game.current_day {
        requirements.push(format!(
            "temporarily unavailable for {} more day(s)",
            object.unavailable_until_day - game.current_day
        ));
    }
    for (needed, cost_id) in [
        (object.service_1_needed, object.cost_1.as_str()),
        (object.service_2_needed, object.cost_2.as_str()),
        (object.service_3_needed, object.cost_3.as_str()),
        (object.service_4_needed, object.cost_4.as_str()),
        (object.service_5_needed, object.cost_5.as_str()),
        (object.service_6_needed, object.cost_6.as_str()),
        (object.service_7_needed, object.cost_7.as_str()),
        (object.service_8_needed, object.cost_8.as_str()),
        (object.service_9_needed, object.cost_9.as_str()),
        (object.service_10_needed, object.cost_10.as_str()),
        (object.service_11_needed, object.cost_11.as_str()),
        (object.service_12_needed, object.cost_12.as_str()),
        (object.service_13_needed, object.cost_13.as_str()),
        (object.service_14_needed, object.cost_14.as_str()),
        (object.service_15_needed, object.cost_15.as_str()),
    ] {
        if needed && !cost_id.trim().is_empty() && !cost_is_cosmetic(game, cost_id) {
            let cost_name = game
                .catalog
                .costs
                .iter()
                .find(|cost| cost.id == cost_id)
                .map(|cost| format!("{} (cost {:.0})", cost.name, cost.amount))
                .unwrap_or_else(|| cost_id.to_string());
            requirements.push(format!("service required: {}", cost_name));
        }
    }
    if requirements.is_empty() {
        None
    } else {
        Some(requirements.join("; "))
    }
}

fn normalized(value: &str) -> String {
    value.trim().to_lowercase()
}

fn numeric_modifier_facts(game: &GameState) -> HashMap<String, f64> {
    let mut facts = HashMap::new();
    for characteristic in &game.catalog.player_characteristics {
        let value = game
            .player
            .characteristics
            .get(&characteristic.id)
            .copied()
            .unwrap_or(characteristic.value);
        facts.insert(characteristic.id.clone(), value);
        facts.insert(format!("characteristic({})", characteristic.id), value);
    }
    for object in &game.catalog.objects {
        let definition_count = game
            .player
            .inventory
            .iter()
            .filter(|owned| owned_matches_definition(owned, &object.id))
            .count() as f64;
        facts.insert(
            format!("inventory_count(definition,{})", object.id),
            definition_count,
        );
        facts.insert(
            format!("inventory_count(type,{})", object.object_type),
            game.player
                .inventory
                .iter()
                .filter(|owned| {
                    game.catalog
                        .objects
                        .iter()
                        .find(|definition| owned_matches_definition(owned, &definition.id))
                        .is_some_and(|definition| definition.object_type == object.object_type)
                })
                .count() as f64,
        );
    }
    facts.insert("calendar_day".into(), game.current_day as f64);
    facts.insert("age_days".into(), game.player.age_days as f64);
    facts
}

pub fn numeric_modifier_breakdown_for_sim(
    game: &GameState,
    target: &str,
    base: f64,
) -> Result<engine::modifiers::NumericModifierResult, String> {
    let modifiers = game
        .catalog
        .numeric_modifiers
        .iter()
        .filter(|modifier| normalized(&modifier.target) == normalized(target))
        .cloned()
        .collect::<Vec<_>>();
    if modifiers.is_empty() {
        return Ok(engine::modifiers::NumericModifierResult {
            base,
            contributions: Vec::new(),
            final_value: base,
        });
    }
    let conditions = if modifiers
        .iter()
        .any(|modifier| !modifier.condition_group.trim().is_empty())
    {
        Some(
            engine::conditions::ConditionSet::from_rows(
                &game.catalog.condition_groups,
                &game.catalog.conditions,
            )
            .map_err(|errors| format!("Invalid numeric modifier conditions: {errors:?}"))?,
        )
    } else {
        None
    };
    let facts = numeric_modifier_facts(game);
    let result = engine::modifiers::apply_numeric_modifiers(base, &modifiers, &facts, |group| {
        conditions
            .as_ref()
            .ok_or_else(|| format!("Modifier condition group '{group}' is unavailable"))?
            .evaluate(game, group)
            .map(|explanation| explanation.passed)
            .map_err(|error| format!("Cannot evaluate modifier condition '{group}': {error:?}"))
    })?;
    Ok(if normalized(target).contains("probability") {
        engine::modifiers::NumericModifierResult {
            final_value: result.final_value.clamp(0.0, 1.0),
            ..result
        }
    } else {
        result
    })
}

fn apply_numeric_modifier_target(game: &GameState, target: &str, base: f64) -> Result<f64, String> {
    Ok(numeric_modifier_breakdown_for_sim(game, target, base)?.final_value)
}

fn validate_requirement_binding(
    game: &GameState,
    operation: &str,
    target: &str,
) -> Result<(), String> {
    let bindings = game
        .catalog
        .requirement_bindings
        .iter()
        .filter(|binding| {
            normalized(&binding.operation) == normalized(operation)
                && binding.target_ref.trim() == target
        })
        .collect::<Vec<_>>();
    if bindings.is_empty() {
        return Ok(());
    }
    let conditions = engine::conditions::ConditionSet::from_rows(
        &game.catalog.condition_groups,
        &game.catalog.conditions,
    )
    .map_err(|errors| format!("Invalid requirement bindings: {errors:?}"))?;
    for binding in bindings {
        let explanation = conditions
            .evaluate(game, binding.requirement_group.trim())
            .map_err(|error| {
                format!(
                    "Cannot evaluate requirement '{}' for {} '{}': {error:?}",
                    binding.requirement_group, operation, target
                )
            })?;
        if !explanation.passed {
            return Err(format!(
                "Requirement '{}' is not satisfied for {} '{}'",
                binding.requirement_group, operation, target
            ));
        }
    }
    Ok(())
}

fn reported_result_matches(expected: &str, actual: &str) -> bool {
    fn canonical(value: &str) -> String {
        match normalized(value).as_str() {
            "success" | "successful" | "win" | "won" | "1" | "yes" | "true" => "success".into(),
            "failure" | "failed" | "unsuccessful" | "lose" | "lost" | "0" | "no" | "false" => {
                "failure".into()
            }
            value => value.to_string(),
        }
    }

    canonical(expected) == canonical(actual)
}

fn format_cost_message(
    template: &str,
    cost_name: &str,
    object_id: &str,
    currency: &str,
    amount: f64,
) -> String {
    template
        .replace("{cost_name}", cost_name)
        .replace("{object_id}", object_id)
        .replace("{currency}", currency)
        .replace("{amount}", &format!("{amount:.2}"))
}

fn matches_value(actual: &str, operator: &str, expected: &str) -> bool {
    match normalized(operator).as_str() {
        "equals" | "eq" => normalized(actual) == normalized(expected),
        "not_equals" | "neq" => normalized(actual) != normalized(expected),
        "contains" => normalized(actual).contains(&normalized(expected)),
        "starts_with" => normalized(actual).starts_with(&normalized(expected)),
        "greater_than" => {
            actual.parse::<f64>().unwrap_or_default() > expected.parse::<f64>().unwrap_or_default()
        }
        "less_than" => {
            actual.parse::<f64>().unwrap_or_default() < expected.parse::<f64>().unwrap_or_default()
        }
        _ => false,
    }
}

fn condition_value(
    game: &GameState,
    context: &TriggerContext,
    subject_type: &str,
    subject_ref: &str,
) -> Option<String> {
    match normalized(subject_type).as_str() {
        "event" => match normalized(subject_ref).as_str() {
            "id" => Some(context.trigger_ref.clone()),
            "outcome" => context.outcome.clone(),
            "tag" => Some(context.tags.join(",")),
            _ => None,
        },
        "action" => match normalized(subject_ref).as_str() {
            "id" => Some(context.trigger_ref.clone()),
            "outcome" => context.outcome.clone(),
            _ => None,
        },
        "object" => match normalized(subject_ref).as_str() {
            "id" => Some(context.source_id.clone()),
            "type" => context.object_type.clone(),
            _ => None,
        },
        "player" => match normalized(subject_ref).as_str() {
            "inventory_count" => Some(game.player.inventory.len().to_string()),
            characteristic => game
                .player
                .characteristics
                .get(characteristic)
                .map(ToString::to_string),
        },
        _ => None,
    }
}

fn rule_matches(
    game: &GameState,
    rule: &engine::loader::CostRule,
    context: &TriggerContext,
) -> bool {
    let trigger_type = normalized(&rule.trigger_type);
    let context_type = normalized(&context.trigger_type);
    if trigger_type != context_type {
        return false;
    }

    let reference = normalized(&rule.trigger_ref);
    if !reference.is_empty()
        && reference != normalized(&context.trigger_ref)
        && !context.tags.iter().any(|tag| normalized(tag) == reference)
    {
        return false;
    }
    if !rule.damage_type.trim().is_empty()
        && normalized(&rule.damage_type)
            != normalized(context.damage_type.as_deref().unwrap_or_default())
    {
        return false;
    }

    game.catalog
        .cost_conditions
        .iter()
        .filter(|condition| condition.rule_id == rule.id)
        .all(|condition| {
            condition_value(
                game,
                context,
                &condition.subject_type,
                &condition.subject_ref,
            )
            .is_some_and(|actual| matches_value(&actual, &condition.operator, &condition.value))
        })
}

fn evaluate_cost_rules(
    game: &mut GameState,
    context: &TriggerContext,
    day: u32,
) -> Result<(), String> {
    let rules = game.catalog.cost_rules.clone();
    let selected_damage = context
        .damage_type
        .as_deref()
        .filter(|damage| !damage.eq_ignore_ascii_case("none") && !damage.trim().is_empty())
        .map(str::to_string);
    let automatic_damage =
        normalized(&context.trigger_type) == "event_completed" && selected_damage.is_none();
    let automatic_damage_choice = if automatic_damage {
        let candidates: Vec<&engine::loader::CostRule> = rules
            .iter()
            .filter(|rule| {
                normalized(&rule.trigger_type) == "event_completed"
                    && !rule.damage_type.trim().is_empty()
                    && (rule.event_interval == 0
                        || selected_event_count(game, &rule.trigger_ref).saturating_add(1)
                            % rule.event_interval
                            == 0)
                    && rule_matches(
                        game,
                        rule,
                        &TriggerContext {
                            damage_type: Some(rule.damage_type.clone()),
                            ..context.clone()
                        },
                    )
            })
            .collect();
        let total_probability: f64 = candidates
            .iter()
            .map(|rule| rule.probability.clamp(0.0, 1.0))
            .sum();
        if total_probability > 0.0 && roll(game) <= total_probability.min(1.0) {
            let mut pick = roll(game) * total_probability;
            candidates
                .iter()
                .find(|rule| {
                    pick -= rule.probability.clamp(0.0, 1.0);
                    pick <= 0.0
                })
                .map(|rule| rule.damage_type.clone())
        } else {
            None
        }
    } else {
        selected_damage.clone()
    };

    for rule in rules {
        let object_scoped = normalized(&rule.trigger_type) == "day_elapsed"
            && game.catalog.cost_conditions.iter().any(|condition| {
                condition.rule_id == rule.id && normalized(&condition.subject_type) == "object"
            });
        let contexts: Vec<TriggerContext> = if object_scoped {
            game.player
                .inventory
                .iter()
                .map(|object| TriggerContext {
                    source_type: "object".into(),
                    source_id: object.id.clone(),
                    object_type: Some(object.object_type.clone()),
                    ..context.clone()
                })
                .collect()
        } else {
            vec![context.clone()]
        };

        for rule_context in contexts {
            let mut evaluation_context = rule_context.clone();
            if !rule.damage_type.trim().is_empty() {
                evaluation_context.damage_type = automatic_damage_choice.clone();
            }
            if !rule_matches(game, &rule, &evaluation_context) {
                continue;
            }
            if normalized(&rule.trigger_type) == "day_elapsed"
                && (rule.interval_days == 0 || day % rule.interval_days != 0)
            {
                continue;
            }
            if normalized(&rule.trigger_type) == "day_elapsed" && rule.no_event_days > 0 {
                let days_without_event = selected_event_last_day(game, &rule.trigger_ref)
                    .or_else(|| {
                        if normalized(&rule.trigger_ref) == "race" {
                            game.last_race_day
                        } else {
                            None
                        }
                    })
                    .map(|last_day| day.saturating_sub(last_day))
                    .unwrap_or(day);
                if days_without_event != rule.no_event_days {
                    continue;
                }
            }
            if normalized(&rule.trigger_type) == "event_completed"
                && !rule.damage_type.trim().is_empty()
                && selected_damage.is_none()
                && automatic_damage_choice.as_deref() != Some(rule.damage_type.as_str())
            {
                continue;
            }
            if normalized(&rule.trigger_type) == "event_completed"
                && !rule.damage_type.trim().is_empty()
                && selected_damage.is_some()
                && selected_damage.as_deref() != Some(rule.damage_type.as_str())
            {
                continue;
            }
            if normalized(&rule.trigger_type) == "event_completed"
                && !rule.damage_type.trim().is_empty()
                && selected_damage.is_none()
                && (rule.event_interval == 0
                    || selected_event_count(game, &rule.trigger_ref).saturating_add(1)
                        % rule.event_interval
                        != 0)
            {
                continue;
            }
            if rule.probability <= 0.0
                || (!rule.damage_type.trim().is_empty() && selected_damage.is_some())
                || roll(game) > rule.probability.clamp(0.0, 1.0)
            {
                if !rule.damage_type.trim().is_empty() && selected_damage.is_some() {
                    // A player-selected damage type is authoritative for this race.
                } else {
                    continue;
                }
            }

            let base_amount = game
                .catalog
                .costs
                .iter()
                .find(|cost| cost.id == rule.cost_id)
                .map(|cost| cost.amount)
                .ok_or_else(|| format!("Cost '{}' not found in costs.csv", rule.cost_id))?;
            let amount =
                dynamic_cost_amount(game, &rule.cost_id, base_amount, &rule_context.source_id)
                    * rule.amount_multiplier;
            let object_service = normalized(&rule.resolution_mode) == "object_service";
            if object_service {
                mark_object_service_needed(
                    game,
                    &rule_context.source_id,
                    &rule.cost_id,
                    rule.service_slot,
                )?;
            }
            if rule.unavailable_days > 0 && !rule_context.source_id.is_empty() {
                if let Some(object) = game
                    .player
                    .inventory
                    .iter_mut()
                    .find(|object| object.id == rule_context.source_id)
                {
                    object.unavailable_until_day = day.saturating_add(rule.unavailable_days);
                }
            }
            let immediate = normalized(&rule.charge_mode) == "immediate";
            let charged = !object_service && immediate;
            if charged {
                adjust_characteristic(game, "budget", -amount);
            }

            let occurrence_id = format!("cost_{}_{}_{}", rule.id, day, game.cost_ledger.len());
            let status = if charged { "charged" } else { "pending" };
            game.cost_ledger.push(CostOccurrence {
                id: occurrence_id.clone(),
                cost_id: rule.cost_id.clone(),
                rule_id: rule.id.clone(),
                amount,
                created_day: day,
                due_day: if charged { day } else { day.saturating_add(1) },
                status: status.into(),
                source_type: if object_service {
                    "object_service".into()
                } else {
                    rule_context.source_type.clone()
                },
                source_id: rule_context.source_id.clone(),
            });

            let cost_name = game
                .catalog
                .costs
                .iter()
                .find(|cost| cost.id == rule.cost_id)
                .map(|cost| cost.name.clone())
                .unwrap_or_else(|| rule.cost_id.clone());
            let currency = label(&game.catalog, "currency_symbol", "$");
            let custom_message = rule
                .message
                .replace("{cost_name}", &cost_name)
                .replace("{object_id}", &rule_context.source_id)
                .replace("{currency}", &currency)
                .replace("{amount}", &format!("{amount:.2}"));
            let message = if !custom_message.trim().is_empty() {
                custom_message
            } else if charged {
                format!(
                    "{} cost of {}{:.2} was applied.",
                    cost_name, currency, amount
                )
            } else if object_service {
                if rule.pending_message.trim().is_empty() {
                    format!(
                        "{} is required for {} and remains unpaid until completed in the {}.",
                        cost_name,
                        rule_context.source_id,
                        label(&game.catalog, "inventory_name", "inventory").to_lowercase()
                    )
                } else {
                    format_cost_message(
                        &rule.pending_message,
                        &cost_name,
                        &rule_context.source_id,
                        &currency,
                        amount,
                    )
                }
            } else {
                format!(
                    "{} cost of {}{:.2} is pending until sufficient funds are available.",
                    cost_name, currency, amount
                )
            };
            log_event(
                game,
                if charged {
                    format!("Cost applied: {} ({:.2})", cost_name, amount)
                } else {
                    format!("Cost pending: {} ({:.2})", cost_name, amount)
                },
            );
            push_popup_alert(
                game,
                "Costs applied",
                format!("alert_{}", occurrence_id),
                if object_service {
                    "Service Required"
                } else if charged {
                    "Cost Applied"
                } else {
                    "Cost Pending"
                },
                message,
            );
        }
    }
    Ok(())
}

fn event_tags(event: &EventData) -> Vec<String> {
    event
        .tags
        .split(';')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

fn create_initial_state() -> GameState {
    let dataset_path = std::env::var("DATASET_PATH").unwrap_or_else(|_| "gtr2career".to_string());
    // The startup screen does not need a catalog. Loading it here caused the
    // default dataset to be parsed again when the user started a new game.
    let catalog = GameCatalog::default();
    let pending_alerts = Vec::new();
    GameState {
        save_version: engine::save::CURRENT_SAVE_VERSION,
        schema_version: engine::save::CURRENT_SCHEMA_VERSION,
        engine_version: default_engine_version(),
        dataset_revision: String::new(),
        dataset_revision_number: config_u32(&catalog, "dataset_revision", 1),
        dataset_id: dataset_identity(&dataset_path, &catalog),
        dataset_addons: installed_addon_ids(Path::new(&dataset_path)),
        frozen_definitions: FrozenDefinitions::default(),
        current_day: 1,
        days_per_year: config_u32(&catalog, "days_per_year", 365).max(1),
        time_speed: TimeSpeed::Paused,
        player: Player {
            name: String::new(),
            portrait_data_url: None,
            age_days: starting_age_days(&catalog),
            characteristics: initial_characteristics(&catalog),
            inventory: vec![],
            active_events: vec![],
            last_event_day: None,
            sickness_start_day: None,
            sickness_salary_blocked_until_day: None,
            exhaustion_until_day: 0,
            budget_negative_since_day: None,
            budget_negative_grace_days: None,
            dead: false,
        },
        catalog,
        dataset_path,
        pending_alerts,
        cost_ledger: vec![],
        pending_events: vec![],
        event_history: vec![],
        achievement_history: vec![],
        quest_memberships: vec![],
        quest_runs: vec![],
        reward_receipts: vec![],
        championship_results: vec![],
        event_log: vec![],
        last_race_day: None,
        active_encounter: None,
        last_encounter_result: None,
        pending_sponsor_event_id: None,
        sponsor_contracts: vec![],
        manager_sponsor_offer_ids: vec![],
        manager_sponsor_offer_cooldown_until_day: 0,
        manager_sponsor_offer_expires_day: 0,
        manager_promises: vec![],
        rng_state: rand::rng().random(),
        alarm_event_ids: vec![],
        popup_categories: vec![
            "Income".into(),
            "Costs applied".into(),
            "Event incoming".into(),
            "My Alarms".into(),
        ],
        next_object_instance_id: 1,
    }
}

/// Construct a UI-independent game.  The Tauri frontend uses the same state
/// shape, which also makes this useful to simulations and external tools.
pub fn new_game(dataset_path: impl Into<String>) -> GameState {
    new_game_seeded(dataset_path, rand::rng().random())
}

pub fn new_game_seeded(dataset_path: impl Into<String>, seed: u64) -> GameState {
    let dataset_path = dataset_path.into();
    let catalog = GameCatalog::load_from_directory_cached(&dataset_path);
    let pending_alerts = dataset_warning_alerts(&catalog);
    GameState {
        save_version: engine::save::CURRENT_SAVE_VERSION,
        schema_version: engine::save::CURRENT_SCHEMA_VERSION,
        engine_version: default_engine_version(),
        dataset_revision: String::new(),
        dataset_revision_number: config_u32(&catalog, "dataset_revision", 1),
        dataset_id: dataset_identity(&dataset_path, &catalog),
        dataset_addons: installed_addon_ids(Path::new(&dataset_path)),
        frozen_definitions: FrozenDefinitions::default(),
        current_day: 1,
        days_per_year: config_u32(&catalog, "days_per_year", 365).max(1),
        time_speed: TimeSpeed::Paused,
        player: Player {
            name: String::new(),
            portrait_data_url: None,
            age_days: starting_age_days(&catalog),
            characteristics: initial_characteristics(&catalog),
            inventory: vec![],
            active_events: vec![],
            last_event_day: None,
            sickness_start_day: None,
            sickness_salary_blocked_until_day: None,
            exhaustion_until_day: 0,
            budget_negative_since_day: None,
            budget_negative_grace_days: None,
            dead: false,
        },
        catalog,
        dataset_path,
        pending_alerts,
        cost_ledger: vec![],
        pending_events: vec![],
        event_history: vec![],
        achievement_history: vec![],
        quest_memberships: vec![],
        quest_runs: vec![],
        reward_receipts: vec![],
        championship_results: vec![],
        event_log: vec![],
        last_race_day: None,
        active_encounter: None,
        last_encounter_result: None,
        pending_sponsor_event_id: None,
        sponsor_contracts: vec![],
        manager_sponsor_offer_ids: vec![],
        manager_sponsor_offer_cooldown_until_day: 0,
        manager_sponsor_offer_expires_day: 0,
        manager_promises: vec![],
        rng_state: if seed == 0 { 1 } else { seed },
        alarm_event_ids: vec![],
        popup_categories: vec![
            "Income".into(),
            "Costs applied".into(),
            "Event incoming".into(),
            "My Alarms".into(),
        ],
        next_object_instance_id: 1,
    }
}

fn dataset_warning_alerts(catalog: &GameCatalog) -> Vec<GameAlert> {
    catalog
        .dataset_warnings
        .iter()
        .enumerate()
        .map(|(index, warning)| GameAlert {
            id: format!("dataset_warning_{index}"),
            title: "Dataset loading warning".into(),
            message: warning.clone(),
        })
        .collect()
}

fn catalog_reload_diagnostics(game: &GameState) -> Vec<String> {
    let object_ids = game
        .catalog
        .objects
        .iter()
        .map(|object| object.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let event_ids = game
        .catalog
        .events
        .iter()
        .map(|event| event.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let quest_ids = game
        .catalog
        .quests
        .iter()
        .map(|quest| quest.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let mut diagnostics = Vec::new();
    for object in &game.player.inventory {
        if !object_ids.contains(object.definition_id.as_str()) {
            diagnostics.push(format!(
                "Inventory object '{}' references missing definition '{}'; identity was preserved.",
                object.id, object.definition_id
            ));
        }
    }
    for event_id in game
        .player
        .active_events
        .iter()
        .map(|event| event.event_id.as_str())
        .chain(
            game.pending_events
                .iter()
                .map(|event| event.event_id.as_str()),
        )
        .chain(
            game.event_history
                .iter()
                .map(|event| event.event_id.as_str()),
        )
    {
        if !event_ids.contains(event_id) {
            diagnostics.push(format!(
                "Saved event reference '{}' is missing from the reloaded catalog.",
                event_id
            ));
        }
    }
    for membership in &game.quest_memberships {
        if !quest_ids.contains(membership.quest_id.as_str()) {
            diagnostics.push(format!(
                "Saved quest reference '{}' is missing from the reloaded catalog.",
                membership.quest_id
            ));
        }
    }
    diagnostics.sort();
    diagnostics.dedup();
    diagnostics
}

pub fn legal_event_ids(game: &GameState) -> Vec<String> {
    if game.active_encounter.is_some() {
        return Vec::new();
    }
    game.catalog
        .events
        .iter()
        .filter(|action| action.day_of_year == 0)
        .filter(|action| validate_player_started_event(game, action).is_ok())
        .map(|action| action.id.clone())
        .collect()
}

fn validate_player_started_event(game: &GameState, event: &EventData) -> Result<(), String> {
    if is_exhausted(game) {
        return Err(exhausted_error(game));
    }
    if event.day_of_year != 0 {
        return Err("This event is scheduled and cannot be started directly.".into());
    }
    validate_requirement_binding(game, "event_start", &event.id)?;
    require_resource(game, "budget", event.base_cost, "start this action")?;
    require_resource(
        game,
        "stamina",
        event_upfront_stamina_cost(game, event),
        "start this action",
    )?;
    if event.base_cost > 0.0 && characteristic_value(game, "budget") < event.base_cost {
        return Err("Insufficient funds to start action".into());
    }
    if characteristic_value(game, "stamina") < event_upfront_stamina_cost(game, event) {
        return Err("Not enough stamina to start action".into());
    }
    if event.payout_freq_type.eq_ignore_ascii_case("recurring")
        && game
            .player
            .active_events
            .iter()
            .any(|active| active.event_id == event.id)
    {
        return Err("This action is already active".into());
    }
    if let Some(obligations) = obligations_for_event(game, &event.id) {
        for obligation in obligations {
            if !obligation.required_event_type.trim().is_empty()
                && !required_event_type_is_active(game, &obligation.required_event_type)
            {
                return Err(format!(
                    "This action requires an active {}.",
                    obligation.required_event_type
                ));
            }
            if obligation.max_active > 0
                && active_obligation_count(game, &event.id) >= obligation.max_active as usize
            {
                return Err(format!(
                    "You cannot have more than {} active instances of this action.",
                    obligation.max_active
                ));
            }
        }
    }
    if job_start_blocked(game, event) {
        return Err("This job cannot be started alongside your current jobs.".into());
    }
    if !event.required_license_id.trim().is_empty()
        && !owns_object_id(game, event.required_license_id.trim())
    {
        return Err(format!(
            "Cannot start '{}': required licence '{}' is missing.",
            event.name, event.required_license_id
        ));
    }
    for required_id in event
        .required_object_ids
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        let Some(definition) = game.catalog.object(required_id) else {
            return Err(format!(
                "Action '{}' references unknown required object '{}'",
                event.name, required_id
            ));
        };
        let required_is_manager = definition.object_type.eq_ignore_ascii_case("companion")
            && manager_rank(&definition.id) > 0;
        let satisfied = if required_is_manager {
            let target_quest_id = if event.sponsor_quest_id.trim().is_empty() {
                event.quest_id.trim()
            } else {
                event.sponsor_quest_id.trim()
            };
            let target_level = game
                .catalog
                .quests
                .iter()
                .find(|quest| quest.id == target_quest_id)
                .map(|quest| quest.progression_step.unwrap_or(quest.level))
                .unwrap_or(0);
            active_manager_type(game)
                .and_then(|rule| rule.scope_penalty(target_level))
                .is_some()
                || game
                    .player
                    .inventory
                    .iter()
                    .any(|owned| owned_satisfies_object_requirement(game, owned, definition))
        } else {
            game.player
                .inventory
                .iter()
                .any(|owned| owned_satisfies_object_requirement(game, owned, definition))
        };
        if !satisfied {
            return Err(format!(
                "Cannot start '{}': required equipment '{}' is missing.",
                event.name, definition.name
            ));
        }
    }
    let needs_encounter = event.resolution_method.eq_ignore_ascii_case("encounter")
        || !event.encounter_id.trim().is_empty();
    if needs_encounter
        && (event.encounter_id.trim().is_empty()
            || !game
                .catalog
                .encounter_configs
                .iter()
                .any(|config| config.encounter_id == event.encounter_id))
    {
        return Err(format!(
            "Action '{}' references an unknown encounter '{}'",
            event.name, event.encounter_id
        ));
    }
    Ok(())
}

fn event_required_vehicle_names(game: &GameState, event: &EventData) -> Vec<String> {
    event
        .required_object_ids
        .split(';')
        .map(str::trim)
        .filter(|required_id| !required_id.is_empty())
        .filter_map(|required_id| required_object_definition(game, required_id))
        .filter(|definition| definition.object_type.eq_ignore_ascii_case("vehicle"))
        .map(|definition| definition.name.clone())
        .collect()
}

fn join_requirement_choices(choices: &[String]) -> String {
    match choices {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} or {second}"),
        _ => {
            let (last, rest) = choices.split_last().expect("choices are non-empty");
            format!("{} or {}", rest.join(", "), last)
        }
    }
}

fn validate_event_entry(
    game: &GameState,
    event: &EventData,
    object_id: &str,
) -> Result<f64, String> {
    if is_exhausted(game) {
        return Err(exhausted_error(game));
    }
    validate_requirement_binding(game, "event_entry", &event.id)?;
    let day_of_year = ((game.current_day - 1) % game.days_per_year) + 1;
    if event.day_of_year != day_of_year {
        return Err(format!(
            "Event is scheduled for {}, today is {}.",
            format_calendar_day(&game.catalog, event.day_of_year),
            format_calendar_day(&game.catalog, day_of_year)
        ));
    }
    if !event.quest_id.trim().is_empty()
        && !game
            .quest_memberships
            .iter()
            .any(|membership| membership.quest_id == event.quest_id)
    {
        return Err("Join the event's quest before entering it".into());
    }
    if matches!(event.id.as_str(), "act_personal_loan" | "act_bank_loan")
        && !required_event_type_is_active(game, "work")
    {
        return Err("A current job is required to apply for this loan.".into());
    }
    if event_is_motorsport(event)
        && event.tags.split(';').any(|tag| normalized(tag) == "race")
        && !game
            .player
            .inventory
            .iter()
            .any(|object| object.object_type.eq_ignore_ascii_case("insurance"))
    {
        return Err("Cannot enter a race without active insurance.".into());
    }
    if !event.requirement_group.trim().is_empty() && !game.catalog.condition_groups.is_empty() {
        let conditions = engine::conditions::ConditionSet::from_rows(
            &game.catalog.condition_groups,
            &game.catalog.conditions,
        )
        .map_err(|errors| format!("Invalid event requirements: {errors:?}"))?;
        let explanation = conditions
            .evaluate(game, event.requirement_group.trim())
            .map_err(|error| format!("Cannot evaluate event requirements: {error:?}"))?;
        if !explanation.passed {
            return Err(format!(
                "Event requirements are not satisfied: {}",
                explanation_summary(&explanation)
            ));
        }
    }
    let entry_fee = if sponsor_entry_fee_covered(game, event) {
        0.0
    } else {
        event.entry_fee
    };
    require_resource(game, "budget", entry_fee, "enter this event")?;
    if entry_fee > 0.0 && characteristic_value(game, "budget") < entry_fee {
        return Err("Insufficient funds for event entry".into());
    }

    fn explanation_summary(node: &engine::conditions::ExplanationNode) -> String {
        if node.children.is_empty() {
            return node.id.clone();
        }
        let children = node
            .children
            .iter()
            .map(explanation_summary)
            .collect::<Vec<_>>()
            .join(", ");
        format!("{} [{}]", node.kind, children)
    }
    let (event_stamina_cost, event_stamina_minimum) = event_stamina_cost_and_minimum(game, event);
    if event_stamina_minimum > 0.0 {
        require_resource(game, "stamina", event_stamina_minimum, "enter this event")?;
    }
    if characteristic_value(game, "stamina") < event_stamina_minimum {
        return Err(format!(
            "Not enough stamina to enter '{}': {} required before entry (race cost {}).",
            event.name, event_stamina_minimum, event_stamina_cost
        ));
    }
    if !event.required_license_id.trim().is_empty()
        && !owns_object_id(game, event.required_license_id.trim())
    {
        return Err(format!(
            "Cannot enter '{}': required licence '{}' is missing.",
            event.name, event.required_license_id
        ));
    }
    if let Some(missing) = missing_event_object_prerequisite(game, event) {
        return Err(format!(
            "Cannot enter '{}': required equipment '{}' is missing.",
            event.name, missing
        ));
    }
    let object = if object_id.trim().is_empty() {
        if event_is_motorsport(event) || !event.required_object_ids.trim().is_empty() {
            let vehicle_name = label(&game.catalog, "object_name", "vehicle").to_lowercase();
            let required_vehicles = event_required_vehicle_names(game, event);
            let requirement_detail = if required_vehicles.is_empty() {
                format!("a {vehicle_name} owned by the player is required")
            } else {
                format!(
                    "an eligible {vehicle_name} is required (allowed: {})",
                    join_requirement_choices(&required_vehicles)
                )
            };
            return Err(requirement_detail);
        }
        None
    } else {
        Some(
            game.player
                .inventory
                .iter()
                .find(|object| object.id == object_id)
                .ok_or_else(|| "Object not found in inventory".to_string())?,
        )
    };
    if event_is_motorsport(event) && object.is_some_and(|object| object.object_type != "vehicle") {
        return Err(format!(
            "Cannot enter '{}': a vehicle owned by the player is required.",
            event.name
        ));
    }
    if let Some(owned) = object {
        if let Some(definition) = owned_object_definition(game, owned) {
            if let Some(missing) = missing_object_prerequisites(game, definition).first() {
                let missing_name = required_object_definition(game, missing)
                    .map(|candidate| candidate.name.clone())
                    .unwrap_or_else(|| missing.clone());
                return Err(format!(
                    "Cannot enter '{}': required equipment '{}' is missing.",
                    event.name, missing_name
                ));
            }
        }
    }
    if !event_allows_any_vehicle(game, event)
        && object.is_some_and(|object| {
            player_object_does_not_match_requirement(game, object, &event.required_object_ids)
        })
    {
        let vehicle_name = label(&game.catalog, "object_name", "vehicle").to_lowercase();
        let required_vehicles = event_required_vehicle_names(game, event);
        let requirement_detail = if required_vehicles.is_empty() {
            format!("a {vehicle_name} owned by the player is required")
        } else {
            format!(
                "an eligible {vehicle_name} is required (allowed: {})",
                join_requirement_choices(&required_vehicles)
            )
        };
        return Err(requirement_detail);
    }
    if let Some(requirements) = object.and_then(|object| object_requirement_error(game, object)) {
        return Err(format!("Cannot enter '{}': {}.", event.name, requirements));
    }
    let entry_id = format!("event_entry_{}_{}", event.id, game.current_day);
    if game.pending_events.iter().any(|entry| entry.id == entry_id)
        || game
            .event_history
            .iter()
            .any(|entry| entry.event_id == event.id && entry.entered_day == game.current_day)
    {
        return Err("This event has already been entered today".into());
    }
    Ok(object
        .map(|object| cosmetic_cred_penalty(game, object, event))
        .unwrap_or(0.0))
}

pub fn eligible_event_entries(game: &GameState) -> Vec<(String, String)> {
    game.catalog
        .events
        .iter()
        .flat_map(|event| {
            let inventory_free = validate_event_entry(game, event, "")
                .ok()
                .map(|_| (event.id.clone(), String::new()));
            inventory_free
                .into_iter()
                .chain(game.player.inventory.iter().filter_map(move |object| {
                    validate_event_entry(game, event, &object.id)
                        .ok()
                        .map(|_| (event.id.clone(), object.id.clone()))
                }))
        })
        .collect()
}

pub fn object_transaction_eligibility(game: &GameState) -> Vec<ObjectTransactionEligibility> {
    game.catalog
        .objects
        .iter()
        .map(|definition| {
            let policy = definition.policy();
            let owned_count = game
                .player
                .inventory
                .iter()
                .filter(|owned| owned_matches_definition(owned, &definition.id))
                .count() as u32;
            let acquire_result = can_buy_object(game, definition);
            let (can_acquire, acquire_reason) = match acquire_result {
                Ok(()) => (true, String::new()),
                Err(error) => (false, error),
            };
            let owned = game
                .player
                .inventory
                .iter()
                .find(|owned| owned_matches_definition(owned, &definition.id));
            let (can_sell, sell_reason) = if let Some(owned) = owned {
                match can_sell_object(game, owned) {
                    Ok(()) => (true, String::new()),
                    Err(error) => (false, error),
                }
            } else {
                (false, "No owned instance is available to sell".into())
            };
            ObjectTransactionEligibility {
                object_id: definition.id.clone(),
                owned_count,
                can_acquire,
                acquire_reason,
                can_sell,
                sell_reason,
                buyable: policy.buyable,
                sellable: policy.sellable
                    && !definition.object_type.eq_ignore_ascii_case("insurance"),
                reward_only: policy.reward_only,
                max_owned: policy.max_owned,
                transfer_policy: definition.transfer_policy.clone(),
            }
        })
        .collect()
}

fn can_buy_object(game: &GameState, object: &engine::loader::ObjectData) -> Result<(), String> {
    validate_requirement_binding(game, "acquire", &object.id)?;
    let policy = object.policy();
    if !policy.buyable || policy.reward_only {
        return Err(format!(
            "'{}' is earned through gameplay and cannot be bought",
            object.name
        ));
    }
    let owned_count = game
        .player
        .inventory
        .iter()
        .filter(|owned| {
            if object.object_type.eq_ignore_ascii_case("insurance") {
                owned.object_type.eq_ignore_ascii_case("insurance")
            } else {
                owned_matches_definition(owned, &object.id)
            }
        })
        .count() as u32;
    if policy.unique && owned_count > 0 {
        if object.object_type.eq_ignore_ascii_case("license") {
            return Err(format!(
                "Licence '{}' has already been purchased",
                object.name
            ));
        }
        if object.object_type.eq_ignore_ascii_case("insurance") {
            return Err("Only one insurance policy can be active at a time".into());
        }
        return Err(format!("'{}' is unique and is already owned", object.name));
    }
    if policy.max_owned > 0 && owned_count >= policy.max_owned {
        return Err(format!(
            "Cannot acquire '{}': maximum owned count is {}",
            object.name, policy.max_owned
        ));
    }
    let acquisition_cost = if object.object_type == "license" && object.license_fee > 0.0 {
        object.license_fee
    } else {
        object.price
    };
    let acquisition_cost =
        apply_numeric_modifier_target(game, "object_acquisition_cost", acquisition_cost)?.max(0.0);
    require_resource(game, "budget", acquisition_cost, "acquire this object")?;
    if acquisition_cost > 0.0 && characteristic_value(game, "budget") < acquisition_cost {
        return Err(format!(
            "Cannot acquire '{}': you don't have enough money",
            object.name
        ));
    }
    let missing = missing_object_prerequisites(game, object);
    if !missing.is_empty() {
        return Err(format!(
            "Cannot acquire '{}'! You need: {}",
            object.name,
            missing
                .iter()
                .map(|id| object_requirement_name(game, id))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(())
}

fn can_sell_object(game: &GameState, object: &OwnedObject) -> Result<(), String> {
    validate_requirement_binding(game, "sell", &object.id)?;
    if object.loaned {
        return Err("Loaned sponsor objects cannot be sold".into());
    }
    if object.object_type.eq_ignore_ascii_case("insurance") {
        return Err("Insurance policies cannot be sold".into());
    }
    let sellable = game
        .catalog
        .objects
        .iter()
        .find(|definition| owned_matches_definition(object, &definition.id))
        .map(|definition| definition.policy().sellable)
        .unwrap_or(object.sellable);
    if !sellable {
        if object.object_type.eq_ignore_ascii_case("license") {
            return Err("Licences cannot be resold".into());
        }
        return Err("This object cannot be resold".into());
    }
    Ok(())
}

pub fn event_entry_eligibility(game: &GameState, event_id: &str) -> Vec<EventEligibility> {
    let Some(event) = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == event_id)
    else {
        return vec![EventEligibility {
            event_id: event_id.to_string(),
            selection_id: String::new(),
            definition_id: String::new(),
            available: false,
            rented: false,
            ready_apart_from_schedule: false,
            reason: "Event not found in catalog".into(),
            reason_code: "event_not_found".into(),
            failed_facts: vec!["event not found".into()],
            entry_fee: 0.0,
            stamina_cost: 0.0,
            rental_cost: 0.0,
        }];
    };
    let (_, stamina_cost) = event_stamina_cost_and_minimum(game, event);
    let event_day_state = if event.day_of_year > 0 {
        let today = ((game.current_day - 1) % game.days_per_year) + 1;
        let days_until = if event.day_of_year >= today {
            event.day_of_year - today
        } else {
            game.days_per_year - today + event.day_of_year
        };
        let mut state = game.clone();
        state.current_day = game.current_day.saturating_add(days_until);
        Some(state)
    } else {
        None
    };
    let mut options = Vec::new();
    let mut add_option = |selection_id: String,
                          definition_id: String,
                          rented: bool,
                          result: Result<f64, String>,
                          rental_cost: f64| {
        let (available, reason, reason_code, failed_facts) = match result {
            Ok(_) => (true, String::new(), String::new(), Vec::new()),
            Err(error) => {
                let reason_code = eligibility_reason_code(&error);
                let failed_facts = vec![error.clone()];
                (false, error, reason_code, failed_facts)
            }
        };
        let available_without_schedule = available
            || (reason_code == "scheduled"
                && event_day_state.as_ref().is_some_and(|state| {
                    if rented {
                        rental_event_error(state, event, &selection_id).is_ok()
                    } else {
                        validate_event_entry(state, event, &selection_id).is_ok()
                    }
                }));
        options.push(EventEligibility {
            event_id: event.id.clone(),
            selection_id,
            definition_id,
            available,
            rented,
            ready_apart_from_schedule: available_without_schedule,
            reason,
            reason_code,
            failed_facts,
            entry_fee: event.entry_fee,
            stamina_cost,
            rental_cost,
        });
    };

    add_option(
        String::new(),
        String::new(),
        false,
        validate_event_entry(game, event, ""),
        0.0,
    );
    for object in &game.player.inventory {
        let definition_id = if object.definition_id.is_empty() {
            object.id.clone()
        } else {
            object.definition_id.clone()
        };
        add_option(
            object.id.clone(),
            definition_id,
            false,
            validate_event_entry(game, event, &object.id),
            0.0,
        );
    }

    fn eligibility_reason_code(reason: &str) -> String {
        let normalized_reason = normalized(reason);
        [
            ("event_not_found", "event not found"),
            ("scheduled", "scheduled"),
            ("duplicate_entry", "already been entered"),
            ("membership_required", "join the event"),
            ("missing_license", "licence"),
            ("missing_object", "eligible object"),
            ("insufficient_resource", "insufficient"),
            ("exhausted", "exhausted"),
            ("missing_resource", "dataset resource"),
            ("unavailable_object", "unavailable"),
            ("service_required", "service"),
        ]
        .iter()
        .find(|(_, marker)| normalized_reason.contains(marker))
        .map(|(code, _)| (*code).to_string())
        .unwrap_or_else(|| "ineligible".into())
    }
    for object in &game.catalog.objects {
        if rental_object_for(game, &object.id).is_some() {
            let rental_cost = if object.rental_cost > 0.0 {
                object.rental_cost
            } else {
                object.price / 25.0
            };
            add_option(
                object.id.clone(),
                object.id.clone(),
                true,
                rental_event_error(game, event, &object.id),
                rental_cost,
            );
        }
    }
    options
}

fn player_object_does_not_match_requirement(
    game: &GameState,
    object: &OwnedObject,
    required_ids: &str,
) -> bool {
    let required = required_ids
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty());
    required.clone().next().is_some()
        && !required
            .into_iter()
            .any(|id| owned_satisfies_requirement_id(game, object, id))
}

pub fn apply_event(game: &mut GameState, event_id: &str) -> Result<EventStartResult, String> {
    perform_event_for_sim(game, event_id)
}

pub fn advance_day(game: &mut GameState) -> Result<(), String> {
    let mut staged = game.clone();
    advance_one_day(&mut staged)?;
    refresh_manager_sponsor_offers(&mut staged);
    *game = staged;
    Ok(())
}

pub fn enter_event_for_sim(
    game: &mut GameState,
    event_id: &str,
    object_id: &str,
) -> Result<(), String> {
    let mut staged = game.clone();
    enter_event_in_place(&mut staged, event_id, object_id)?;
    *game = staged;
    Ok(())
}

fn enter_event_in_place(
    game: &mut GameState,
    event_id: &str,
    object_id: &str,
) -> Result<(), String> {
    let event = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == event_id)
        .cloned()
        .ok_or_else(|| "Event not found in catalog".to_string())?;
    let cosmetic_penalty = validate_event_entry(game, &event, object_id)?;
    if !sponsor_entry_fee_covered(game, &event) {
        adjust_characteristic(game, "budget", -event.entry_fee);
    }
    let (event_stamina_cost, _) = event_stamina_cost_and_minimum(game, &event);
    adjust_characteristic(game, "stamina", -event_stamina_cost);
    if cosmetic_penalty > 0.0 {
        adjust_characteristic(game, "charisma", -cosmetic_penalty);
    }
    let id = format!("event_entry_{}_{}", event.id, game.current_day);
    game.pending_events.push(PendingEvent {
        id: id.clone(),
        event_id: event.id.clone(),
        object_id: object_id.into(),
        entered_day: game.current_day,
        duration_days: event_duration_days(&event),
        rented: false,
        rental_expires_day: 0,
    });
    apply_bound_effects(game, "event_entered", &event.id, "")?;
    Ok(())
}

pub fn submit_event_for_sim(
    game: &mut GameState,
    entry_id: &str,
    result: &str,
) -> Result<EventResult, String> {
    submit_event_for_sim_with_details(game, entry_id, result, None)
}

pub fn submit_event_for_sim_with_details(
    game: &mut GameState,
    entry_id: &str,
    result: &str,
    player_position: Option<u32>,
) -> Result<EventResult, String> {
    submit_event_for_sim_with_approach(game, entry_id, result, player_position, "balanced")
}

pub fn submit_event_for_sim_with_approach(
    game: &mut GameState,
    entry_id: &str,
    result: &str,
    player_position: Option<u32>,
    approach: &str,
) -> Result<EventResult, String> {
    resolve_event_result(
        game,
        entry_id.to_string(),
        result.to_string(),
        String::new(),
        player_position,
        Vec::new(),
        None,
        false,
        approach,
    )
}
#[tauri::command]
fn get_game_state(state: State<'_, AppState>) -> Result<GameState, String> {
    Ok(state.0.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
fn start_trajectory_recording(state: State<'_, AppState>) -> Result<(), String> {
    let game = state.0.lock().map_err(|e| e.to_string())?.clone();
    state.1.lock().map_err(|e| e.to_string())?.start(&game);
    Ok(())
}

#[tauri::command]
fn stop_trajectory_recording(
    state: State<'_, AppState>,
) -> Result<Option<replay::Trajectory>, String> {
    Ok(state.1.lock().map_err(|e| e.to_string())?.stop())
}

#[tauri::command]
fn export_trajectory(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let trajectory = state
        .1
        .lock()
        .map_err(|e| e.to_string())?
        .snapshot()
        .ok_or_else(|| "Trajectory recording is not active".to_string())?;
    replay::write(path, &trajectory)
}

#[tauri::command]
fn get_resource_forecast(
    days: u32,
    state: State<'_, AppState>,
) -> Result<planning::ResourceForecast, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?.clone();
    planning::resource_forecast(&game, days)
}

#[tauri::command]
fn get_commitment_preview(
    event_id: String,
    state: State<'_, AppState>,
) -> Result<planning::CommitmentPreview, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?.clone();
    planning::commitment_preview(&game, &event_id)
}

#[tauri::command]
fn get_quest_entry_plan(
    quest_id: String,
    state: State<'_, AppState>,
) -> Result<planning::QuestEntryPlan, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?.clone();
    planning::quest_entry_plan(&game, &quest_id)
}

#[tauri::command]
fn get_quest_join_eligibility(
    state: State<'_, AppState>,
) -> Result<Vec<planning::QuestJoinEligibility>, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?.clone();
    Ok(game
        .catalog
        .quests
        .iter()
        .map(|quest| planning::quest_join_eligibility(&game, &quest.id))
        .collect())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ManagerOfferMetricsView {
    pub activity_id: String,
    pub season_cost: f64,
    pub support_value: f64,
    pub sponsor_budget: f64,
    pub coverage: f64,
    pub manager_penalty: f64,
    pub effective_coverage: f64,
}

#[tauri::command]
fn get_manager_sponsor_offer_metrics(
    state: State<'_, AppState>,
) -> Result<Vec<ManagerOfferMetricsView>, String> {
    let game = state.0.lock().map_err(|error| error.to_string())?;
    // The pinned programme sponsor's budget is the pot a negotiated package
    // can draw from, so it is the honest "offer value" for the offer table.
    let pinned_budget = |sponsor_quest_id: &str| -> f64 {
        let path = PathBuf::from(&game.dataset_path).join("sponsors.csv");
        let Ok(mut reader) = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_path(&path)
        else {
            return 0.0;
        };
        let Ok(headers) = reader.headers().map(|headers| headers.clone()) else {
            return 0.0;
        };
        reader
            .records()
            .filter_map(Result::ok)
            .find_map(|record| {
                let value = |key: &str| {
                    headers
                        .iter()
                        .position(|header| header == key)
                        .and_then(|index| record.get(index))
                        .unwrap_or("")
                        .trim()
                        .to_string()
                };
                (value("target_championship_id") == sponsor_quest_id)
                    .then(|| value("budget").parse::<f64>().unwrap_or(0.0))
            })
            .unwrap_or(0.0)
    };
    Ok(game
        .manager_sponsor_offer_ids
        .iter()
        .filter_map(|offer_id| {
            let event = game
                .catalog
                .events
                .iter()
                .find(|event| event.id == *offer_id)?;
            let metrics = manager_offer_metrics(&game, event);
            let sponsor_budget = pinned_budget(event.sponsor_quest_id.trim());
            Some(ManagerOfferMetricsView {
                activity_id: offer_id.clone(),
                season_cost: metrics.season_cost,
                support_value: metrics.support_value,
                sponsor_budget,
                coverage: metrics.coverage,
                manager_penalty: metrics.manager_penalty,
                effective_coverage: metrics.effective_coverage,
            })
        })
        .collect())
}

#[tauri::command]
fn start_encounter(
    encounter_id: String,
    opponent_id: String,
    state: State<'_, AppState>,
) -> Result<EncounterState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let encounter = engine::encounter::start(
        &game.catalog,
        &encounter_id,
        &opponent_id,
        &game.player.characteristics,
        game.rng_state,
    )?;
    game.active_encounter = Some(encounter.clone());
    Ok(encounter)
}

pub fn resolve_encounter_for_sim(
    game: &mut GameState,
    action_id: Option<&str>,
) -> Result<serde_json::Value, String> {
    resolve_encounter_for_sim_with_policy(game, action_id, false)
}

pub fn resolve_encounter_for_sim_with_policy(
    game: &mut GameState,
    action_id: Option<&str>,
    deterministic_interactions: bool,
) -> Result<serde_json::Value, String> {
    let mut staged = game.clone();
    let result = resolve_encounter_in_place(&mut staged, action_id, deterministic_interactions)?;
    *game = staged;
    Ok(result)
}

fn resolve_encounter_in_place(
    game: &mut GameState,
    action_id: Option<&str>,
    deterministic_interactions: bool,
) -> Result<serde_json::Value, String> {
    let mut encounter = game
        .active_encounter
        .take()
        .ok_or_else(|| "No active encounter".to_string())?;
    if let Some(action_id) = action_id {
        validate_requirement_binding(game, "encounter_action", action_id)?;
    }
    let mut encounter_catalog = game.catalog.clone();
    for action in &mut encounter_catalog.encounter_actions {
        action.base_success_rate = apply_numeric_modifier_target(
            game,
            &format!("encounter_action_success_probability:{}", action.action_id),
            action.base_success_rate,
        )?
        .clamp(0.0, 1.0);
        action.effect_on_success = apply_numeric_modifier_target(
            game,
            &format!("encounter_action_effect_success:{}", action.action_id),
            action.effect_on_success,
        )?;
        action.effect_on_failure = apply_numeric_modifier_target(
            game,
            &format!("encounter_action_effect_failure:{}", action.action_id),
            action.effect_on_failure,
        )?;
        action.resource_cost_amount = apply_numeric_modifier_target(
            game,
            &format!("encounter_action_resource_cost:{}", action.action_id),
            action.resource_cost_amount,
        )?
        .max(0.0);
        if deterministic_interactions
            && game.pending_sponsor_event_id.is_some()
            && matches!(
                action.usable_by.to_ascii_lowercase().as_str(),
                "player" | "both"
            )
        {
            action.base_success_rate = 1.0;
        }
    }
    let mut inventory: Vec<String> = game.player.inventory.iter().map(|o| o.id.clone()).collect();
    engine::encounter::play_turn(
        &encounter_catalog,
        &mut encounter,
        action_id,
        &mut inventory,
    )?;
    while !encounter.finished && encounter.current_actor == "opponent" {
        engine::encounter::play_turn(&encounter_catalog, &mut encounter, None, &mut inventory)?;
    }
    game.rng_state = encounter.rng_state;
    if let Some(mut result) = engine::encounter::result(&encounter) {
        let outcomes: Vec<_> = game
            .catalog
            .encounter_outcomes
            .iter()
            .filter(|o| {
                o.trigger.eq_ignore_ascii_case(&result.outcome)
                    && (o.applies_to_encounter_id.is_empty()
                        || o.applies_to_encounter_id == encounter.encounter_id)
            })
            .cloned()
            .collect();
        for outcome in outcomes {
            if roll(game) > outcome.probability {
                continue;
            }
            match outcome.consequence_type.to_ascii_lowercase().as_str() {
                "grant_object" => {
                    if let Some(def) = game
                        .catalog
                        .objects
                        .iter()
                        .find(|o| o.id == outcome.consequence_target)
                        .cloned()
                    {
                        let owned = build_owned_object(&def, game, false, 0);
                        game.player.inventory.push(owned);
                        result
                            .consequences_applied
                            .push(format!("Granted {}", outcome.consequence_target));
                    }
                }
                "attribute_delta" => {
                    let delta = outcome
                        .consequence_value
                        .strip_prefix("config:")
                        .map(|key| config_f64(&game.catalog, key, 0.0))
                        .or_else(|| outcome.consequence_value.parse::<f64>().ok());
                    if let Some(delta) = delta {
                        let (minimum, maximum) = game
                            .catalog
                            .player_characteristics
                            .iter()
                            .find(|entry| entry.id == outcome.consequence_target)
                            .map(|entry| (entry.min_value, entry.max_value))
                            .unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
                        if let Some(value) = game
                            .player
                            .characteristics
                            .get_mut(&outcome.consequence_target)
                        {
                            *value = (*value + delta).clamp(minimum, maximum);
                            result
                                .consequences_applied
                                .push(format!("{} {:+}", outcome.consequence_target, delta));
                        }
                    }
                }
                "custom_event" => {
                    let target_action_id = game
                        .pending_sponsor_event_id
                        .as_deref()
                        .unwrap_or(&outcome.consequence_target);
                    if let Some(action) = game
                        .catalog
                        .events
                        .iter()
                        .find(|action| {
                            action.id == target_action_id
                                && action.event_type.eq_ignore_ascii_case("sponsor")
                        })
                        .cloned()
                    {
                        let current_day = game.current_day;
                        let sponsor_value = action
                            .sponsor_payouts
                            .split(';')
                            .filter_map(|entry| entry.split_once(':'))
                            .filter_map(|(_, value)| value.trim().parse::<f64>().ok())
                            .fold(0.0, f64::max);
                        award_sponsor_charisma(game, sponsor_value);
                        if !game
                            .quest_memberships
                            .iter()
                            .any(|membership| membership.quest_id == action.sponsor_quest_id)
                        {
                            game.quest_memberships.push(QuestMembership {
                                quest_id: action.sponsor_quest_id.clone(),
                                joined_day: current_day,
                            });
                        }
                        add_quest_events_to_alarms(game, &action.sponsor_quest_id);
                        if !game
                            .player
                            .active_events
                            .iter()
                            .any(|active| active.event_id == action.id)
                        {
                            game.player.active_events.push(ActiveEvent {
                                event_id: action.id.clone(),
                                start_day: current_day,
                                obligation_payments: 0,
                                obligation_faults: 0,
                                obligation_states: HashMap::new(),
                            });
                        }
                        let sponsored_trailer = game
                            .catalog
                            .object(action.sponsor_object_id.trim())
                            .and_then(|car| {
                                car.requires_object_ids
                                    .split(';')
                                    .map(str::trim)
                                    .find(|id| {
                                        !id.is_empty()
                                            && game.catalog.object(id).is_some_and(|object| {
                                                object.object_type.eq_ignore_ascii_case("trailer")
                                            })
                                    })
                            })
                            .map(str::to_string);
                        let sponsored_ids = std::iter::once(action.sponsor_object_id.clone())
                            .chain(
                                action
                                    .sponsor_equipment_ids
                                    .split(';')
                                    .map(str::trim)
                                    .filter(|id| !id.is_empty())
                                    .map(str::to_string),
                            )
                            .chain(sponsored_trailer);
                        for object_id in sponsored_ids {
                            if game
                                .player
                                .inventory
                                .iter()
                                .any(|object| owned_matches_definition(object, &object_id))
                            {
                                continue;
                            }
                            if let Some(definition) = game
                                .catalog
                                .objects
                                .iter()
                                .find(|object| object.id == object_id)
                                .cloned()
                            {
                                let is_sponsored_car = object_id == action.sponsor_object_id;
                                let next_year =
                                    ((game.current_day.saturating_sub(1) / game.days_per_year) + 1)
                                        .saturating_mul(game.days_per_year)
                                        .saturating_add(1);
                                let equipment_lifetime =
                                    if !is_sponsored_car && definition.lifetime_days > 0 {
                                        ((definition.lifetime_days as f64) * 1.5).ceil() as u32
                                    } else {
                                        0
                                    };
                                let expires_day = if is_sponsored_car {
                                    next_year
                                } else if equipment_lifetime > 0 {
                                    game.current_day.saturating_add(equipment_lifetime)
                                } else {
                                    0
                                };
                                let mut loaned = build_owned_object(
                                    &definition,
                                    game,
                                    is_sponsored_car,
                                    expires_day,
                                );
                                loaned.unavailable_until_day = game.current_day;
                                game.player.inventory.push(loaned);
                            }
                        }
                        result
                            .consequences_applied
                            .push(format!("Activated {}", action.name));
                    }
                }
                _ => {}
            }
        }
        game.last_encounter_result = Some(result.clone());
        game.pending_sponsor_event_id = None;
        apply_bound_effects(
            game,
            "encounter_completed",
            &encounter.encounter_id,
            &result.outcome,
        )?;
        return serde_json::to_value(result).map_err(|e| e.to_string());
    }
    game.active_encounter = Some(encounter.clone());
    serde_json::to_value(encounter).map_err(|e| e.to_string())
}

pub fn legal_encounter_action_ids(game: &GameState) -> Vec<String> {
    game.active_encounter
        .as_ref()
        .map(|encounter| {
            let inventory = game
                .player
                .inventory
                .iter()
                .map(|object| object.id.clone())
                .collect::<Vec<_>>();
            engine::encounter::available_player_action_ids(&game.catalog, encounter, &inventory)
                .into_iter()
                .filter(|action_id| {
                    validate_requirement_binding(game, "encounter_action", action_id).is_ok()
                })
                .collect()
        })
        .unwrap_or_default()
}

#[tauri::command]
fn resolve_encounter_turn(
    action_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    let action_key = action_id
        .as_deref()
        .map(|id| format!("resolve_encounter:{id}"))
        .unwrap_or_else(|| "resolve_encounter:random".into());
    let result = resolve_encounter_for_sim(&mut game, action_id.as_deref())?;
    let after = game.clone();
    record_transition(
        &state,
        action_key,
        &before,
        &after,
        action_id.is_some(),
        None,
    );
    Ok(result)
}

#[tauri::command]
fn retreat_encounter(state: State<'_, AppState>) -> Result<EncounterResult, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let mut encounter = game
        .active_encounter
        .take()
        .ok_or_else(|| "No active encounter".to_string())?;
    let allow_retreat = game
        .catalog
        .encounter_configs
        .iter()
        .find(|c| c.encounter_id == encounter.encounter_id)
        .map(|c| c.allow_retreat)
        .unwrap_or(false);
    if !allow_retreat {
        game.active_encounter = Some(encounter);
        return Err("Retreat is not allowed for this encounter".into());
    }
    encounter.finished = true;
    encounter.outcome = Some("lose".into());
    let result = engine::encounter::result(&encounter)
        .ok_or_else(|| "Encounter did not resolve".to_string())?;
    game.last_encounter_result = Some(result.clone());
    Ok(result)
}

#[tauri::command]
fn get_catalog(state: State<'_, AppState>) -> Result<GameCatalog, String> {
    Ok(state.0.lock().map_err(|e| e.to_string())?.catalog.clone())
}

#[tauri::command]
fn get_theme_colors(state: State<'_, AppState>) -> Result<HashMap<String, String>, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    Ok(read_theme_colors(&game.dataset_path))
}

fn save_file_path(dataset_path: &str) -> Result<PathBuf, String> {
    let dataset = Path::new(dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    if !dataset.is_dir() {
        return Err("Dataset path is not a folder".into());
    }

    Ok(dataset.join("saves").join("savegame.json"))
}

fn save_database_path(dataset_path: &str) -> Result<PathBuf, String> {
    let dataset = Path::new(dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    if !dataset.is_dir() {
        return Err("Dataset path is not a folder".into());
    }
    Ok(dataset.join("saves").join("savegame.db"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSlot {
    pub name: String,
    pub dataset_revision_number: u32,
    pub current_dataset_revision_number: u32,
    pub dataset_revision_matches: bool,
    pub can_migrate: bool,
    pub can_load_at_own_risk: bool,
    pub migration_steps: u32,
}

fn save_database_path_for_slot(dataset_path: &str, slot: &str) -> Result<PathBuf, String> {
    let slot = slot.trim();
    if slot.is_empty()
        || slot == "."
        || slot == ".."
        || !slot.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
    {
        return Err("Save slot names may contain only letters, numbers, '.', '-' and '_'".into());
    }
    let dataset = Path::new(dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    if !dataset.is_dir() {
        return Err("Dataset path is not a folder".into());
    }
    Ok(dataset.join("saves").join(format!("{slot}.db")))
}

fn dataset_revision(dataset_path: &str) -> Result<String, String> {
    fn collect_files(root: &Path, current: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
        let mut entries = std::fs::read_dir(current)
            .map_err(|error| format!("Cannot read dataset for revision: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Cannot inspect dataset for revision: {error}"))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|error| format!("Cannot identify dataset file: {error}"))?;
            if relative
                .components()
                .next()
                .is_some_and(|component| component.as_os_str() == "saves")
            {
                continue;
            }
            if path.is_dir() {
                collect_files(root, &path, files)?;
            } else if path.is_file() {
                files.push(path);
            }
        }
        Ok(())
    }

    let root = Path::new(dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    if !root.is_dir() {
        return Err("Dataset path is not a folder".into());
    }
    let mut files = Vec::new();
    collect_files(&root, &root, &mut files)?;
    files.sort();

    let mut hasher = Sha256::new();
    for path in files {
        let relative = path
            .strip_prefix(&root)
            .map_err(|error| format!("Cannot identify dataset file: {error}"))?;
        hasher.update(relative.to_string_lossy().as_bytes());
        hasher.update([0]);
        let contents = std::fs::read(&path)
            .map_err(|error| format!("Cannot read dataset file '{}': {error}", path.display()))?;
        hasher.update(contents);
        hasher.update([0]);
    }
    Ok(format!("sha256:{:x}", hasher.finalize()))
}

fn dataset_revision_number(dataset_path: &str) -> Result<u32, String> {
    let catalog = GameCatalog::load_from_directory_cached(dataset_path);
    Ok(config_u32(&catalog, "dataset_revision", 1))
}

fn adopt_known_legacy_dataset_revision(
    payload: &str,
    dataset_path: &str,
    current_revision_number: u32,
) -> Result<Option<String>, String> {
    let mut value: serde_json::Value = serde_json::from_str(payload)
        .map_err(|error| format!("Cannot decode save JSON: {error}"))?;
    let saved_revision = value
        .get("dataset_revision_number")
        .and_then(serde_json::Value::as_u64)
        .and_then(|number| u32::try_from(number).ok())
        .unwrap_or(0);
    let catalog = GameCatalog::load_from_directory_cached(dataset_path);
    let legacy_max = config_u32(&catalog, "dataset_revision_baseline_reset_max", 0);
    if saved_revision <= current_revision_number || saved_revision > legacy_max {
        return Ok(None);
    }
    let saved_dataset_id = value
        .get("dataset_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let current_dataset_id = dataset_identity(dataset_path, &catalog);
    if !saved_dataset_id.is_empty() && saved_dataset_id != current_dataset_id {
        return Ok(None);
    }
    if let Some(root) = value.as_object_mut() {
        root.insert(
            "dataset_revision_number".into(),
            serde_json::Value::Number(current_revision_number.into()),
        );
        root.insert(
            "dataset_revision".into(),
            serde_json::Value::String(dataset_revision(dataset_path)?),
        );
    }
    serde_json::to_string(&value)
        .map(Some)
        .map_err(|error| format!("Cannot serialize adopted save: {error}"))
}

fn is_icon_label(key: &str) -> bool {
    key.contains("_icon")
}

/// Presentation-only icon paths must follow the current dataset, not the save.
fn strip_icon_labels(catalog: &mut GameCatalog) {
    catalog.labels.values.retain(|key, _| !is_icon_label(key));
}

fn apply_current_icon_labels(catalog: &mut GameCatalog, current: &GameCatalog) {
    strip_icon_labels(catalog);
    for (key, value) in &current.labels.values {
        if is_icon_label(key) {
            catalog.labels.values.insert(key.clone(), value.clone());
        }
    }
}

fn write_save(game: &GameState, path: &Path) -> Result<String, String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Invalid save path".to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("Cannot create save folder: {error}"))?;
    let mut persisted = game.clone();
    persisted.engine_version = default_engine_version();
    persisted.dataset_revision = dataset_revision(&persisted.dataset_path)?;
    persisted.dataset_revision_number = dataset_revision_number(&persisted.dataset_path)?;
    persisted.dataset_id = dataset_identity(&persisted.dataset_path, &persisted.catalog);
    persisted.dataset_addons = installed_addon_ids(Path::new(&persisted.dataset_path));
    strip_icon_labels(&mut persisted.catalog);
    capture_frozen_definitions(&mut persisted);
    persisted.save_version = engine::save::CURRENT_SAVE_VERSION;
    persisted.schema_version = engine::save::CURRENT_SCHEMA_VERSION;
    let mut payload_value =
        serde_json::to_value(&persisted).map_err(|error| format!("Cannot encode save: {error}"))?;
    compact_overlay_payload(&mut payload_value, &persisted.catalog)?;
    payload_value
        .as_object_mut()
        .ok_or_else(|| "Cannot encode save as a JSON object".to_string())?
        .remove("dataset_path");
    let payload = serde_json::to_string(&payload_value)
        .map_err(|error| format!("Cannot encode save: {error}"))?;
    let connection =
        Connection::open(path).map_err(|error| format!("Cannot open save database: {error}"))?;
    connection.execute(
        "CREATE TABLE IF NOT EXISTS game_state (id INTEGER PRIMARY KEY CHECK (id = 1), payload TEXT NOT NULL)",
        [],
    ).map_err(|error| format!("Cannot initialize save database: {error}"))?;
    connection
        .execute(
            "INSERT INTO game_state (id, payload) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET payload = excluded.payload",
            params![payload],
        )
        .map_err(|error| format!("Cannot write save database: {error}"))?;
    Ok(path.to_string_lossy().into_owned())
}

fn capture_frozen_definitions(game: &mut GameState) {
    for owned in &game.player.inventory {
        if game
            .frozen_definitions
            .objects
            .iter()
            .any(|object| object.id == owned.definition_id)
        {
            continue;
        }
        if let Some(definition) = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == owned.definition_id)
        {
            game.frozen_definitions.objects.push(definition.clone());
        } else if let Some(definition) = dynamic_trophy_definition(
            &game.catalog,
            &owned.definition_id,
            Some(&owned.name),
            Some(&owned.trophy_championship),
            Some(owned.trophy_position),
            Some(owned.trophy_level),
        ) {
            game.frozen_definitions.objects.push(definition);
        }
    }

    let active_quest_ids: Vec<String> = game
        .quest_memberships
        .iter()
        .map(|membership| membership.quest_id.clone())
        .chain(
            game.quest_runs
                .iter()
                .filter(|run| run.status != QuestRunStatus::Finalized)
                .map(|run| run.quest_id.clone()),
        )
        .collect();
    let active_event_ids: Vec<String> = game
        .player
        .active_events
        .iter()
        .map(|event| event.event_id.clone())
        .chain(
            game.pending_events
                .iter()
                .map(|event| event.event_id.clone()),
        )
        .collect();
    game.frozen_definitions
        .quests
        .retain(|quest| active_quest_ids.iter().any(|id| id == &quest.id));
    game.frozen_definitions.events.retain(|event| {
        active_event_ids.iter().any(|id| id == &event.id)
            || active_quest_ids.iter().any(|id| id == &event.quest_id)
    });
    for quest_id in active_quest_ids {
        if !game
            .frozen_definitions
            .quests
            .iter()
            .any(|quest| quest.id == quest_id)
        {
            if let Some(quest) = game
                .catalog
                .quests
                .iter()
                .find(|quest| quest.id == quest_id)
            {
                game.frozen_definitions.quests.push(quest.clone());
            }
        }
        for event in game
            .catalog
            .events
            .iter()
            .filter(|event| event.quest_id == quest_id)
        {
            if !game
                .frozen_definitions
                .events
                .iter()
                .any(|saved| saved.id == event.id)
            {
                game.frozen_definitions.events.push(event.clone());
            }
        }
    }

    for event_id in active_event_ids {
        if game
            .frozen_definitions
            .events
            .iter()
            .any(|event| event.id == event_id)
        {
            continue;
        }
        if let Some(event) = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == event_id)
        {
            game.frozen_definitions.events.push(event.clone());
        }
    }
}

fn dynamic_trophy_definition(
    catalog: &GameCatalog,
    definition_id: &str,
    name: Option<&str>,
    championship: Option<&str>,
    position: Option<u32>,
    level: Option<u32>,
) -> Option<ObjectData> {
    let suffix = definition_id.strip_prefix("trophy_")?;
    let (quest_id, level_text) = suffix.rsplit_once("_level_")?;
    let (quest_id, position_text) = quest_id.rsplit_once('_')?;
    let position = position
        .filter(|value| *value > 0)
        .or_else(|| position_text.parse().ok())?;
    let level = level
        .filter(|value| *value > 0)
        .or_else(|| level_text.parse().ok())?;
    let base = catalog
        .objects
        .iter()
        .find(|object| object.object_type == "achievements")?
        .clone();
    let quest_name = catalog
        .quests
        .iter()
        .find(|quest| quest.id == quest_id)
        .map(|quest| quest.name.as_str());
    let championship = championship
        .filter(|value| !value.trim().is_empty())
        .or(quest_name)
        .unwrap_or_default();
    let mut definition = base;
    definition.id = definition_id.to_string();
    definition.name = name
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} - {} place Trophy (Level {})",
                championship, position, level
            )
        });
    definition.trophy_championship = championship.to_string();
    definition.trophy_position = position;
    definition.trophy_level = level;
    Some(definition)
}

fn compact_overlay_payload(
    payload: &mut serde_json::Value,
    catalog: &GameCatalog,
) -> Result<(), String> {
    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Cannot encode save: state is not an object".to_string())?;
    root.remove("catalog");

    let player = root
        .get_mut("player")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| "Cannot encode save: player is missing".to_string())?;

    if let Some(characteristics) = player
        .get_mut("characteristics")
        .and_then(serde_json::Value::as_object_mut)
    {
        let base_values = catalog
            .player_characteristics
            .iter()
            .map(|definition| (definition.id.as_str(), definition.value))
            .collect::<std::collections::HashMap<_, _>>();
        characteristics.retain(|id, value| {
            let Some(base) = base_values.get(id.as_str()) else {
                return true;
            };
            value
                .as_f64()
                .map(|current| (current - base).abs() > f64::EPSILON)
                .unwrap_or(true)
        });
    }

    if let Some(inventory) = player
        .get_mut("inventory")
        .and_then(serde_json::Value::as_array_mut)
    {
        for entry in inventory {
            let object = entry.as_object_mut().ok_or_else(|| {
                "Cannot encode save: inventory entry is not an object".to_string()
            })?;
            let definition_id = object
                .get("definition_id")
                .and_then(serde_json::Value::as_str)
                .filter(|id| !id.is_empty())
                .or_else(|| object.get("id").and_then(serde_json::Value::as_str))
                .unwrap_or_default()
                .to_string();
            let mut compact = serde_json::Map::new();
            for field in [
                "id",
                "definition_id",
                "instance_id",
                "purchase_price",
                "service_1_needed",
                "service_2_needed",
                "service_3_needed",
                "service_4_needed",
                "service_5_needed",
                "service_6_needed",
                "service_7_needed",
                "service_8_needed",
                "service_9_needed",
                "service_10_needed",
                "service_11_needed",
                "service_12_needed",
                "service_13_needed",
                "service_14_needed",
                "service_15_needed",
                "purchase_day",
                "expires_day",
                "loaned",
                "unavailable_until_day",
            ] {
                if let Some(value) = object.get(field) {
                    compact.insert(field.to_string(), value.clone());
                }
            }
            if compact.get("definition_id").is_none() && !definition_id.is_empty() {
                compact.insert(
                    "definition_id".to_string(),
                    serde_json::Value::String(definition_id),
                );
            }
            *entry = serde_json::Value::Object(compact);
        }
    }
    Ok(())
}

fn hydrate_overlay_payload(
    payload: &mut serde_json::Value,
    catalog: &GameCatalog,
) -> Result<(), String> {
    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;
    let frozen_objects = root
        .get("frozen_definitions")
        .and_then(serde_json::Value::as_object)
        .and_then(|definitions| definitions.get("objects"))
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let player = root
        .get_mut("player")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| "Save payload is missing player state".to_string())?;

    let mut characteristics = catalog
        .player_characteristics
        .iter()
        .map(|definition| {
            (
                definition.id.clone(),
                serde_json::Value::from(definition.value),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    if let Some(saved) = player
        .get("characteristics")
        .and_then(serde_json::Value::as_object)
    {
        characteristics.extend(saved.clone());
    }
    player.insert(
        "characteristics".to_string(),
        serde_json::Value::Object(characteristics),
    );

    if let Some(inventory) = player
        .get_mut("inventory")
        .and_then(serde_json::Value::as_array_mut)
    {
        for entry in inventory {
            let saved = entry
                .as_object()
                .ok_or_else(|| "Save inventory entry is not an object".to_string())?
                .clone();
            let definition_id = saved
                .get("definition_id")
                .and_then(serde_json::Value::as_str)
                .or_else(|| saved.get("id").and_then(serde_json::Value::as_str))
                .unwrap_or_default();
            let definition = catalog
                .objects
                .iter()
                .find(|object| object.id == definition_id);
            let frozen_definition = frozen_objects.iter().find(|object| {
                object.get("id").and_then(serde_json::Value::as_str) == Some(definition_id)
            });
            let mut hydrated = frozen_definition
                .cloned()
                .or_else(|| definition.and_then(|object| serde_json::to_value(object).ok()))
                .or_else(|| {
                    dynamic_trophy_definition(catalog, definition_id, None, None, None, None)
                        .and_then(|object| serde_json::to_value(object).ok())
                })
                .ok_or_else(|| "Cannot hydrate object definition".to_string())?
                .as_object()
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "Save inventory entry references missing object definition '{definition_id}'"
                    )
                })?;
            hydrated.insert(
                "id".to_string(),
                saved
                    .get("id")
                    .cloned()
                    .unwrap_or_else(|| serde_json::Value::String(definition_id.to_string())),
            );
            hydrated.insert(
                "object_type".to_string(),
                hydrated
                    .get("object_type")
                    .or_else(|| hydrated.get("type"))
                    .cloned()
                    .unwrap_or_else(|| serde_json::Value::String(String::new())),
            );
            for (key, value) in saved {
                hydrated.insert(key, value);
            }
            if hydrated
                .get("purchase_price")
                .and_then(serde_json::Value::as_f64)
                .is_none_or(|price| price == 0.0)
            {
                hydrated.insert(
                    "purchase_price".to_string(),
                    hydrated.get("price").cloned().unwrap_or_else(|| {
                        serde_json::Value::from(
                            definition.map(|object| object.price).unwrap_or_default(),
                        )
                    }),
                );
            }
            if hydrated.get("instance_id").is_none() {
                if let Some(id) = hydrated.get("id").cloned() {
                    hydrated.insert("instance_id".to_string(), id);
                }
            }
            *entry = serde_json::Value::Object(hydrated);
        }
    }
    Ok(())
}

struct DecodedSave {
    state: GameState,
    needs_upgrade: bool,
}

fn load_save_from_path(path: &Path, dataset_path: &str) -> Result<DecodedSave, String> {
    let payload = read_save_payload(path)?;
    decode_save_payload_for_dataset(&payload, Some(dataset_path))
}

fn read_save_payload(path: &Path) -> Result<String, String> {
    let connection =
        Connection::open(path).map_err(|error| format!("Cannot open save database: {error}"))?;
    connection
        .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
            row.get::<_, String>(0)
        })
        .map_err(|error| {
            let text = error.to_string();
            if text.contains("no such table") {
                "Save file is empty or is not a valid save".to_string()
            } else {
                format!("Cannot read save: {text}")
            }
        })
}

/// True when the file opens as a save database and holds a game_state payload;
/// used to skip stray, truncated, or non-save .db files in the saves folder.
fn is_readable_save_database(path: &Path) -> bool {
    Connection::open(path)
        .ok()
        .and_then(|connection| {
            connection
                .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                    row.get::<_, String>(0)
                })
                .ok()
                .filter(|payload| !payload.trim().is_empty())
        })
        .is_some()
}

fn saved_dataset_revision_number(payload: &str) -> Result<u32, String> {
    let value: serde_json::Value = serde_json::from_str(payload)
        .map_err(|error| format!("Cannot decode save JSON: {error}"))?;
    Ok(value
        .get("dataset_revision_number")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0))
}

fn migrate_save_payload_to_state(payload: &str, dataset_path: &str) -> Result<GameState, String> {
    let value: serde_json::Value = serde_json::from_str(payload)
        .map_err(|error| format!("Cannot decode save JSON: {error}"))?;
    let current_revision_number = dataset_revision_number(dataset_path)?;
    let current_revision = dataset_revision(dataset_path)?;
    let saved_revision_number = value
        .get("dataset_revision_number")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    let schema_migrated = engine::save::migrate_payload(value)?;
    let mut migrated = engine::dataset_migrations::migrate_payload(
        schema_migrated,
        saved_revision_number,
        current_revision_number,
    )?;
    let root = migrated
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;
    root.insert(
        "dataset_revision".to_string(),
        serde_json::Value::String(current_revision.clone()),
    );
    root.insert(
        "dataset_revision_number".to_string(),
        serde_json::Value::Number(current_revision_number.into()),
    );
    // Decode through the normal overlay hydration path so compact inventory
    // entries regain their captured object definitions and current catalog
    // defaults instead of being interpreted as full catalog rows.
    let decoded = decode_save_payload_for_dataset(
        &serde_json::to_string(&migrated)
            .map_err(|error| format!("Cannot serialize migrated save: {error}"))?,
        Some(dataset_path),
    )?;
    let mut migrated_state = decoded.state;
    migrated_state.dataset_path = Path::new(dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?
        .to_string_lossy()
        .into_owned();
    migrated_state.dataset_revision = current_revision;
    migrated_state.dataset_revision_number = current_revision_number;
    migrated_state.dataset_id = dataset_identity(dataset_path, &migrated_state.catalog);
    repair_sponsored_vehicle_prerequisites(&mut migrated_state);
    Ok(migrated_state)
}

fn save_slot_for_path(path: &Path, current_revision_number: u32) -> Result<SaveSlot, String> {
    let payload = read_save_payload(path)?;
    let value: serde_json::Value = serde_json::from_str(&payload)
        .map_err(|error| format!("Cannot decode save JSON: {error}"))?;
    let saved_revision_number = value
        .get("dataset_revision_number")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    let dataset_path = path
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "Save path has no dataset folder".to_string())?;
    let current_catalog = GameCatalog::load_from_directory_cached(dataset_path);
    let current_dataset_id = dataset_identity(&dataset_path.to_string_lossy(), &current_catalog);
    let legacy_max = config_u32(&current_catalog, "dataset_revision_baseline_reset_max", 0);
    let displayed_revision_number =
        if saved_revision_number > current_revision_number && saved_revision_number <= legacy_max {
            current_revision_number
        } else {
            saved_revision_number
        };
    let saved_dataset_id = value
        .get("dataset_id")
        .and_then(serde_json::Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| {
            Path::new(
                value
                    .get("dataset_path")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_else(|| dataset_path.to_str().unwrap_or("dataset")),
            )
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("dataset")
        });
    let revision_matches = saved_dataset_id == current_dataset_id;
    let migration_steps = if revision_matches && saved_revision_number < current_revision_number {
        engine::dataset_migrations::migration_steps(saved_revision_number, current_revision_number)
            .map(|steps| steps.len() as u32)
            .unwrap_or(0)
    } else {
        0
    };
    Ok(SaveSlot {
        name: path
            .file_stem()
            .ok_or_else(|| "Save slot has no name".to_string())?
            .to_string_lossy()
            .into_owned(),
        dataset_revision_number: displayed_revision_number,
        current_dataset_revision_number: current_revision_number,
        dataset_revision_matches: revision_matches,
        can_migrate: migration_steps > 0,
        can_load_at_own_risk: !revision_matches,
        migration_steps,
    })
}

#[cfg(test)]
fn decode_save_payload(payload: &str) -> Result<DecodedSave, String> {
    decode_save_payload_for_dataset(payload, None)
}

fn decode_save_payload_for_dataset(
    payload: &str,
    dataset_path: Option<&str>,
) -> Result<DecodedSave, String> {
    let value: serde_json::Value = serde_json::from_str(payload)
        .map_err(|error| format!("Cannot decode save JSON: {error}"))?;
    let mut value = value;
    if let Some(dataset_path) = dataset_path {
        value
            .as_object_mut()
            .ok_or_else(|| "Save payload must be a JSON object".to_string())?
            .insert(
                "dataset_path".to_string(),
                serde_json::Value::String(dataset_path.to_string()),
            );
    }
    let mut needs_upgrade = value
        .get("save_version")
        .and_then(serde_json::Value::as_u64)
        .map(|version| version != engine::save::CURRENT_SAVE_VERSION as u64)
        .unwrap_or(true)
        || value
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .map(|version| version != engine::save::CURRENT_SCHEMA_VERSION as u64)
            .unwrap_or(true)
        || value
            .get("engine_version")
            .and_then(serde_json::Value::as_str)
            .is_none()
        || value
            .get("dataset_revision")
            .and_then(serde_json::Value::as_str)
            .is_none();
    let migrated = engine::save::migrate_payload(value)?;
    let mut hydrated = migrated;
    if hydrated.get("catalog").is_none() {
        let dataset_path = hydrated
            .get("dataset_path")
            .and_then(serde_json::Value::as_str)
            .filter(|path| !path.trim().is_empty())
            .ok_or_else(|| "Overlay save is missing dataset_path".to_string())?;
        let catalog = GameCatalog::load_from_directory_cached(dataset_path);
        let mut catalog = catalog;
        hydrate_overlay_payload(&mut hydrated, &catalog)?;
        if let Some(definitions) = hydrated
            .get("frozen_definitions")
            .and_then(serde_json::Value::as_object)
        {
            if let Some(saved_events) = definitions
                .get("events")
                .and_then(serde_json::Value::as_array)
            {
                for saved in saved_events {
                    if let Ok(mut event) = serde_json::from_value::<EventData>(saved.clone()) {
                        if let Some(current) =
                            catalog.events.iter_mut().find(|item| item.id == event.id)
                        {
                            if !current.quest_id.trim().is_empty()
                                && current.quest_id != event.quest_id
                            {
                                event.quest_id = current.quest_id.clone();
                                needs_upgrade = true;
                            }
                            if event.image_path.trim().is_empty()
                                || event.image_path.contains("event_placeholder")
                            {
                                event.image_path = current.image_path.clone();
                            }
                            *current = event;
                        } else {
                            catalog.events.push(event);
                        }
                    }
                }
            }
            if let Some(saved_quests) = definitions
                .get("quests")
                .and_then(serde_json::Value::as_array)
            {
                for saved in saved_quests {
                    if let Ok(mut quest) = serde_json::from_value::<QuestData>(saved.clone()) {
                        if let Some(current) =
                            catalog.quests.iter_mut().find(|item| item.id == quest.id)
                        {
                            if !current.image_path.trim().is_empty()
                                && current.image_path != quest.image_path
                            {
                                quest.image_path = current.image_path.clone();
                                needs_upgrade = true;
                            }
                            if current.organizer_image_path.trim().is_empty() == false
                                && current.organizer_image_path != quest.organizer_image_path
                            {
                                quest.organizer_image_path = current.organizer_image_path.clone();
                                needs_upgrade = true;
                            }
                            *current = quest;
                        } else {
                            catalog.quests.push(quest);
                        }
                    }
                }
            }
        }
        hydrated
            .as_object_mut()
            .ok_or_else(|| "Save payload must be a JSON object".to_string())?
            .insert(
                "catalog".to_string(),
                serde_json::to_value(catalog)
                    .map_err(|error| format!("Cannot hydrate save catalog: {error}"))?,
            );
    }
    let mut state = serde_json::from_value(hydrated)
        .map_err(|error| format!("Cannot decode save state: {error}"))?;
    let achievements_repaired = backfill_achievement_history(&mut state);
    let removed_one_time_jobs = remove_one_time_job_active_events(&mut state);
    Ok(DecodedSave {
        state,
        needs_upgrade: needs_upgrade || achievements_repaired || removed_one_time_jobs,
    })
}

fn backup_before_migration(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Save path has no file name".to_string())?;
    let mut backup = path.with_file_name(format!("{file_name}.pre-migration.bak"));
    if backup.exists() {
        for index in 2.. {
            let candidate = path.with_file_name(format!("{file_name}.pre-migration.{index}.bak"));
            if !candidate.exists() {
                backup = candidate;
                break;
            }
        }
    }
    std::fs::copy(path, &backup)
        .map_err(|error| format!("Cannot back up save before migration: {error}"))?;
    Ok(())
}

#[tauri::command]
fn list_save_slots(dataset_path: String) -> Result<Vec<SaveSlot>, String> {
    let dataset = Path::new(&dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    let saves = dataset.join("saves");
    if !saves.exists() {
        return Ok(Vec::new());
    }
    let current_revision_number = dataset_revision_number(&dataset_path)?;
    let mut slots = std::fs::read_dir(saves)
        .map_err(|error| format!("Cannot read save folder: {error}"))?
        .filter_map(Result::ok)
        .filter_map(|entry| -> Option<std::path::PathBuf> {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("db") {
                return None;
            }
            // stray/truncated .db files (0 bytes, no game_state table) would
            // fail every slot read and break the whole save list - skip them
            if !is_readable_save_database(&path) {
                return None;
            }
            Some(path)
        })
        .map(|path| save_slot_for_path(&path, current_revision_number))
        .collect::<Result<Vec<_>, _>>()?;
    slots.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(slots)
}

#[tauri::command]
fn latest_save_slot(dataset_path: String) -> Result<Option<SaveSlot>, String> {
    let dataset = Path::new(&dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    let saves = dataset.join("saves");
    if !saves.exists() {
        return Ok(None);
    }
    let current_revision_number = dataset_revision_number(&dataset_path)?;
    let latest = std::fs::read_dir(&saves)
        .map_err(|error| format!("Cannot read save folder: {error}"))?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|extension| extension.to_str())
                == Some("db")
        })
        .filter(|entry| is_readable_save_database(&entry.path()))
        .filter_map(|entry| {
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, entry.path()))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path);
    match latest {
        Some(path) => Ok(Some(save_slot_for_path(&path, current_revision_number)?)),
        None => Ok(None),
    }
}

#[tauri::command]
fn start_new_game(
    dataset_path: String,
    player_name: String,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut new_state = new_game(dataset_path);
    new_state.popup_categories = read_app_config_file().popup_categories;
    new_state.player.name = player_name.trim().to_string();
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    *game = new_state.clone();
    Ok(new_state)
}

#[tauri::command]
fn update_player_profile(
    name: String,
    portrait_data_url: Option<String>,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Player name cannot be empty".into());
    }
    if name.chars().count() > 80 {
        return Err("Player name cannot exceed 80 characters".into());
    }
    if let Some(portrait) = &portrait_data_url {
        let valid_image = portrait.starts_with("data:image/")
            && portrait.contains(";base64,")
            && portrait.len() <= 2_500_000;
        if !valid_image {
            return Err("Player image must be a base64-encoded image no larger than 2 MB".into());
        }
    }
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    game.player.name = name.to_string();
    game.player.portrait_data_url = portrait_data_url;
    Ok(game.clone())
}

#[tauri::command]
fn save_game_as(slot: String, state: State<'_, AppState>) -> Result<String, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?.clone();
    let path = save_database_path_for_slot(&game.dataset_path, &slot)?;
    write_save(&game, &path)
}

#[tauri::command]
fn load_game_from(
    dataset_path: String,
    slot: String,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    load_game_from_with_options(dataset_path, slot, state, false)
}

#[tauri::command]
fn load_save_game_at_own_risk(
    dataset_path: String,
    slot: String,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    load_game_from_with_options(dataset_path, slot, state, true)
}

fn load_game_from_with_options(
    dataset_path: String,
    slot: String,
    state: State<'_, AppState>,
    allow_dataset_revision_mismatch: bool,
) -> Result<GameState, String> {
    let path = save_database_path_for_slot(&dataset_path, &slot)?;
    let original_payload = read_save_payload(&path)?;
    let current_revision_number = dataset_revision_number(&dataset_path)?;
    let adopted_legacy_payload = adopt_known_legacy_dataset_revision(
        &original_payload,
        &dataset_path,
        current_revision_number,
    )?;
    let payload = adopted_legacy_payload
        .as_deref()
        .unwrap_or(&original_payload);
    let saved_revision_number = saved_dataset_revision_number(&payload)?;
    if !allow_dataset_revision_mismatch && saved_revision_number > current_revision_number {
        return Err(format!(
            "This save uses a newer unsupported dataset revision {saved_revision_number}; supported revision is {current_revision_number}"
        ));
    }
    let decoded =
        if !allow_dataset_revision_mismatch && saved_revision_number < current_revision_number {
            engine::dataset_migrations::migration_steps(
                saved_revision_number,
                current_revision_number,
            )?;
            DecodedSave {
                state: migrate_save_payload_to_state(&payload, &dataset_path)?,
                needs_upgrade: true,
            }
        } else {
            decode_save_payload_for_dataset(&payload, Some(&dataset_path))?
        };
    let mut loaded = decoded.state;
    loaded.popup_categories = read_app_config_file().popup_categories;
    let selected = Path::new(&dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be resolved: {error}"))?;
    loaded.dataset_path = selected.to_string_lossy().into_owned();
    let current_revision = dataset_revision(&dataset_path)?;
    let current_catalog = GameCatalog::load_from_directory_cached(&dataset_path);
    apply_current_icon_labels(&mut loaded.catalog, &current_catalog);
    let current_dataset_id = dataset_identity(&dataset_path, &current_catalog);
    if !loaded.dataset_id.is_empty() && loaded.dataset_id != current_dataset_id {
        return Err("This save belongs to a different dataset family".into());
    }
    let current_addons = installed_addon_ids(Path::new(&dataset_path));
    if let Some(message) = addon_mismatch_message(&loaded.dataset_addons, &current_addons) {
        return Err(message);
    }
    if (adopted_legacy_payload.is_some()
        || decoded.needs_upgrade
        || loaded.dataset_revision.is_empty()
        || loaded.dataset_id.is_empty())
        && !allow_dataset_revision_mismatch
    {
        backup_before_migration(&path)?;
        loaded.dataset_revision = current_revision;
        loaded.dataset_revision_number = config_u32(&current_catalog, "dataset_revision", 1);
        loaded.dataset_id = current_dataset_id;
        write_save(&loaded, &path)?;
    }
    refresh_manager_sponsor_offers(&mut loaded);
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    *game = loaded.clone();
    Ok(loaded)
}

#[tauri::command]
fn migrate_save_game_from(
    dataset_path: String,
    slot: String,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let path = save_database_path_for_slot(&dataset_path, &slot)?;
    let payload = read_save_payload(&path)?;
    let saved_revision_number = saved_dataset_revision_number(&payload)?;
    let current_revision_number = dataset_revision_number(&dataset_path)?;
    if saved_revision_number == current_revision_number {
        return load_game_from(dataset_path, slot, state);
    }
    if saved_revision_number > current_revision_number {
        return Err(format!(
            "This save uses a newer unsupported dataset revision {saved_revision_number}; supported revision is {current_revision_number}"
        ));
    }
    let migrated_state = migrate_save_payload_to_state(&payload, &dataset_path)?;
    backup_before_migration(&path)?;
    write_save(&migrated_state, &path)?;
    load_game_from(dataset_path, slot, state)
}

#[tauri::command]
fn delete_save_slot(dataset_path: String, slot: String) -> Result<(), String> {
    let path = save_database_path_for_slot(&dataset_path, &slot)?;
    if !path.exists() {
        return Err("Save slot not found".into());
    }
    std::fs::remove_file(&path).map_err(|error| format!("Cannot delete save: {error}"))
}

#[tauri::command]
fn export_save_game(
    dataset_path: String,
    slot: String,
    destination: String,
) -> Result<String, String> {
    let source = save_database_path_for_slot(&dataset_path, &slot)?;
    if !source.exists() {
        return Err("Save slot not found".into());
    }
    let destination = PathBuf::from(destination);
    if destination.as_os_str().is_empty() {
        return Err("Export destination is required".into());
    }
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create export folder: {error}"))?;
    }
    std::fs::copy(&source, &destination).map_err(|error| format!("Cannot export save: {error}"))?;
    Ok(destination.to_string_lossy().into_owned())
}

#[tauri::command]
fn import_save_game(dataset_path: String, source: String, slot: String) -> Result<String, String> {
    let source = PathBuf::from(source);
    if !source.is_file() {
        return Err("Selected save file does not exist".into());
    }
    let destination = save_database_path_for_slot(&dataset_path, &slot)?;
    let decoded = load_save_from_path(&source, &dataset_path)?;
    let current_catalog = GameCatalog::load_from_directory_cached(&dataset_path);
    let current_dataset_id = dataset_identity(&dataset_path, &current_catalog);
    if !decoded.state.dataset_id.is_empty() && decoded.state.dataset_id != current_dataset_id {
        return Err("This save belongs to a different dataset family".into());
    }
    let current_revision = dataset_revision_number(&dataset_path)?;
    if decoded.state.dataset_revision_number > current_revision {
        return Err("This save uses a newer unsupported dataset revision".into());
    }
    let temporary = destination.with_extension("db.importing");
    std::fs::copy(&source, &temporary)
        .map_err(|error| format!("Cannot stage imported save: {error}"))?;
    if let Err(error) = std::fs::rename(&temporary, &destination) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("Cannot install imported save: {error}"));
    }
    Ok(destination.to_string_lossy().into_owned())
}

#[tauri::command]
fn save_game(state: State<'_, AppState>) -> Result<String, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?.clone();
    let path = save_database_path(&game.dataset_path)?;
    write_save(&game, &path)
}

#[tauri::command]
fn load_game(state: State<'_, AppState>) -> Result<GameState, String> {
    let current_path = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .dataset_path
        .clone();
    let database_path = save_database_path(&current_path)?;
    let decoded = if database_path.exists() {
        let connection = Connection::open(&database_path)
            .map_err(|error| format!("Cannot open save database: {error}"))?;
        let payload = connection
            .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|error| {
                let text = error.to_string();
                if text.contains("no such table") {
                    "Save file is empty or is not a valid save".to_string()
                } else {
                    format!("Cannot read save database: {text}")
                }
            })?;
        decode_save_payload_for_dataset(&payload, Some(&current_path))?
    } else {
        let path = save_file_path(&current_path)?;
        let data = std::fs::read(&path).map_err(|error| format!("Cannot read save: {error}"))?;
        decode_save_payload_for_dataset(
            std::str::from_utf8(&data)
                .map_err(|error| format!("Cannot decode save as UTF-8: {error}"))?,
            Some(&current_path),
        )?
    };
    let mut loaded = decoded.state;
    let current_revision = dataset_revision(&current_path)?;
    let current_catalog = GameCatalog::load_from_directory_cached(&current_path);
    apply_current_icon_labels(&mut loaded.catalog, &current_catalog);
    let current_dataset_id = dataset_identity(&current_path, &current_catalog);
    if !loaded.dataset_id.is_empty() && loaded.dataset_id != current_dataset_id {
        return Err("This save belongs to a different dataset family".into());
    }
    if decoded.needs_upgrade || loaded.dataset_revision.is_empty() || loaded.dataset_id.is_empty() {
        let legacy_path = if database_path.exists() {
            database_path.clone()
        } else {
            save_file_path(&current_path)?
        };
        backup_before_migration(&legacy_path)?;
        loaded.dataset_revision = current_revision;
        loaded.dataset_revision_number = config_u32(&current_catalog, "dataset_revision", 1);
        loaded.dataset_id = current_dataset_id;
        write_save(&loaded, &database_path)?;
    }
    let mut loaded = loaded;
    refresh_manager_sponsor_offers(&mut loaded);
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    *game = loaded.clone();
    Ok(loaded)
}

#[tauri::command]
fn join_quest(quest_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    join_quest_for_sim(&mut game, &quest_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("join_quest:{quest_id}"),
        &before,
        &after,
        true,
        None,
    );
    Ok(after)
}

pub fn join_quest_for_sim(game: &mut GameState, quest_id: &str) -> Result<(), String> {
    let mut staged = game.clone();
    join_quest_in_place(&mut staged, quest_id)?;
    *game = staged;
    Ok(())
}

fn join_quest_in_place(game: &mut GameState, quest_id: &str) -> Result<(), String> {
    validate_requirement_binding(game, "quest_join", quest_id)?;
    if game
        .quest_memberships
        .iter()
        .any(|membership| membership.quest_id == quest_id)
    {
        return Err("You have already joined this quest".into());
    }
    let quest = game
        .catalog
        .quests
        .iter()
        .find(|quest| quest.id == quest_id)
        .cloned()
        .ok_or_else(|| "Quest not found in catalog".to_string())?;
    if planning::next_current_season_event_day(game, quest_id).is_none() {
        return Err(format!(
            "Cannot join '{}': no scheduled championship event remains this year. Enrol next year.",
            quest.name
        ));
    }
    require_resource(game, "budget", quest.join_fee, "join this quest")?;
    if quest.level > 1
        && !game.player.inventory.iter().any(|object| {
            object.object_type == "achievements" && object.trophy_level == quest.level - 1
        })
    {
        return Err(format!(
            "Cannot join '{}': a level {} trophy is required.",
            quest.name,
            quest.level - 1
        ));
    }
    if !quest.required_license_id.trim().is_empty()
        && !game
            .player
            .inventory
            .iter()
            .any(|object| owned_matches_definition(object, &quest.required_license_id))
    {
        return Err(format!(
            "Cannot join '{}': required licence '{}' is missing.",
            quest.name, quest.required_license_id
        ));
    }
    // Championship regulations require the personal racing kit before a
    // driver can enrol; the kit list is dataset configuration.
    let join_required_objects = label(&game.catalog, "championship_join_required_object_ids", "");
    if quest.quest_type.eq_ignore_ascii_case("championship")
        && !join_required_objects.trim().is_empty()
    {
        let missing: Vec<String> = join_required_objects
            .split(';')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .filter(|id| {
                !game
                    .player
                    .inventory
                    .iter()
                    .any(|owned| owned_satisfies_requirement_id(game, owned, id))
            })
            .map(|id| {
                required_object_definition(game, id)
                    .map(|definition| definition.name.clone())
                    .unwrap_or_else(|| id.to_string())
            })
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Cannot join '{}': the championship regulations require the racing kit. Missing: {}.",
                quest.name,
                missing.join(", ")
            ));
        }
    }
    if quest.join_fee > 0.0 && characteristic_value(game, "budget") < quest.join_fee {
        return Err("Insufficient funds to join quest".into());
    }
    adjust_characteristic(game, "budget", -quest.join_fee);
    let joined_day = game.current_day;
    let quest_name = label(&game.catalog, "quest_name", "quest");
    log_event(
        game,
        format!("Joined {} '{}'", quest_name.to_lowercase(), quest.name),
    );
    game.quest_memberships.push(QuestMembership {
        quest_id: quest_id.to_string(),
        joined_day,
    });
    add_quest_events_to_alarms(game, quest_id);
    apply_bound_effects(game, "quest_joined", quest_id, "")?;
    Ok(())
}

fn add_quest_events_to_alarms(game: &mut GameState, quest_id: &str) {
    let championship_alarm_ids: Vec<String> = game
        .catalog
        .events
        .iter()
        .filter(|event| event.quest_id == quest_id)
        .map(|event| event.id.clone())
        .filter(|id| !game.alarm_event_ids.contains(id))
        .collect();
    game.alarm_event_ids.extend(championship_alarm_ids);
}

#[tauri::command]
fn set_time_speed(speed: TimeSpeed, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    game.time_speed = speed;
    Ok(game.clone())
}

#[tauri::command]
fn dismiss_alert(alert_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    game.pending_alerts.retain(|alert| alert.id != alert_id);
    if alert_id.starts_with("debt_")
        || game.player.dead
        || (game.player.budget_negative_since_day.is_some()
            && characteristic_value(&game, "budget") < 0.0)
    {
        game.time_speed = TimeSpeed::Paused;
    }
    Ok(game.clone())
}

#[tauri::command]
fn pay_cost(cost_occurrence_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let index = game
        .cost_ledger
        .iter()
        .position(|occurrence| occurrence.id == cost_occurrence_id)
        .ok_or_else(|| "Cost occurrence not found".to_string())?;
    if game.cost_ledger[index].status != "pending" {
        return Err("Cost has already been settled".into());
    }
    if game.cost_ledger[index].source_type == "object_service" {
        return Err("This cost must be completed through the object's service action".into());
    }
    let amount = game.cost_ledger[index].amount;
    if characteristic_value(&game, "budget") < amount {
        return Err("Insufficient funds to pay pending cost".into());
    }
    adjust_characteristic(&mut game, "budget", -amount);
    game.cost_ledger[index].status = "charged".into();
    let currency = label(&game.catalog, "currency_symbol", "$");
    log_event(&mut game, format!("Pending cost paid ({:.2})", amount));
    push_popup_alert(
        &mut game,
        "Costs applied",
        format!("paid_{}", cost_occurrence_id),
        "Pending Cost Paid",
        format!("Paid pending cost of {}{:.2}.", currency, amount),
    );
    Ok(game.clone())
}

#[tauri::command]
fn reload_dataset(new_path: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    GameCatalog::clear_cached_directory(&new_path);
    game.catalog = GameCatalog::load_from_directory_cached(&new_path);
    let characteristic_definitions = game.catalog.player_characteristics.clone();
    merge_characteristics(
        &mut game.player.characteristics,
        &characteristic_definitions,
    );
    game.days_per_year = config_u32(&game.catalog, "days_per_year", 365).max(1);
    game.dataset_path = new_path.clone();
    let current_day = game.current_day;
    let dataset_warnings = dataset_warning_alerts(&game.catalog);
    game.pending_alerts.extend(dataset_warnings);
    for (index, diagnostic) in catalog_reload_diagnostics(&game).into_iter().enumerate() {
        game.pending_alerts.push(GameAlert {
            id: format!("dataset_reload_diagnostic_{current_day}_{index}"),
            title: "Saved state reference warning".into(),
            message: diagnostic,
        });
    }
    game.pending_alerts.push(GameAlert {
        id: format!("dataset_reload_{}", current_day),
        title: "Dataset Reloaded".into(),
        message: format!("Loaded game data from '{}'.", new_path),
    });
    Ok(game.clone())
}

#[tauri::command]
fn tick_game_day(state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    if game.time_speed == TimeSpeed::Paused {
        let after = game.clone();
        record_transition(&state, "wait", &before, &after, true, None);
        return Ok(after);
    }
    advance_one_day(&mut game)?;
    let after = game.clone();
    record_transition(&state, "wait", &before, &after, true, None);
    Ok(after)
}

fn advance_one_day(game: &mut GameState) -> Result<(), String> {
    let previous_day = game.current_day;
    record_missed_races(game, previous_day);
    game.current_day += 1;
    game.player.age_days += 1;
    let current_day = game.current_day;
    if current_day > 1 && (current_day - 1) % game.days_per_year.max(1) == 0 {
        game.quest_memberships.clear();
        game.alarm_event_ids.clear();
        game.pending_alerts.push(GameAlert {
            id: format!("championship_enrollment_{}", current_day),
            title: "New championship year".into(),
            message: "Championship enrolments have expired. Enrol again for the new year.".into(),
        });
    }
    activate_sponsor_contracts(game, current_day);
    apply_sponsor_monthly_payments(game, current_day);
    let mut expired_names = Vec::new();
    let mut expired_loaned_object_ids = Vec::new();
    let mut expired_loaned_definition_ids = Vec::new();
    let mut expired_rental_ids = Vec::new();
    game.pending_events.retain(|entry| {
        let expired =
            entry.rented && entry.rental_expires_day > 0 && entry.rental_expires_day <= current_day;
        if expired {
            expired_rental_ids.push(entry.id.clone());
        }

        !expired
    });
    if !expired_rental_ids.is_empty() {
        game.pending_alerts.push(GameAlert {
            id: format!("expired_rentals_{current_day}"),
            title: "Rental Expired".into(),
            message: format!(
                "{} rental event(s) expired and were returned.",
                expired_rental_ids.len()
            ),
        });
    }
    game.player.inventory.retain(|object| {
        let expired = object.expires_day > 0 && object.expires_day <= current_day;
        if expired {
            expired_names.push(object.name.clone());
            if object.loaned {
                expired_loaned_object_ids.push(object.id.clone());
                expired_loaned_definition_ids.push(object.definition_id.clone());
            }
        }
        !expired
    });
    if !expired_loaned_object_ids.is_empty() {
        game.player.active_events.retain(|active| {
            let Some(action) = game
                .catalog
                .events
                .iter()
                .find(|action| action.id == active.event_id)
            else {
                return true;
            };
            if !action.event_type.eq_ignore_ascii_case("sponsor") {
                return true;
            }
            let sponsor_object_expired = expired_loaned_definition_ids
                .iter()
                .any(|definition_id| definition_id == &action.sponsor_object_id);
            !sponsor_object_expired
                || game.player.inventory.iter().any(|object| {
                    object.loaned && owned_matches_definition(object, &action.sponsor_object_id)
                })
        });
    }
    if !expired_names.is_empty() {
        game.pending_alerts.push(GameAlert {
            id: format!("expired_equipment_{current_day}"),
            title: "Equipment Expired".into(),
            message: format!(
                "The following equipment expired: {}.",
                expired_names.join(", ")
            ),
        });
    }

    let daily_context = TriggerContext {
        trigger_type: "day_elapsed".into(),
        trigger_ref: String::new(),
        source_type: "day".into(),
        source_id: current_day.to_string(),
        ..TriggerContext::default()
    };
    evaluate_cost_rules(game, &daily_context, current_day)?;
    apply_bound_effects(game, "day_elapsed", &current_day.to_string(), "")?;

    for object in &mut game.player.inventory {
        for (interval, needed) in [
            (object.service_1_interval_days, &mut object.service_1_needed),
            (object.service_2_interval_days, &mut object.service_2_needed),
            (object.service_3_interval_days, &mut object.service_3_needed),
            (object.service_4_interval_days, &mut object.service_4_needed),
            (object.service_5_interval_days, &mut object.service_5_needed),
            (object.service_6_interval_days, &mut object.service_6_needed),
            (object.service_7_interval_days, &mut object.service_7_needed),
            (object.service_8_interval_days, &mut object.service_8_needed),
            (object.service_9_interval_days, &mut object.service_9_needed),
            (
                object.service_10_interval_days,
                &mut object.service_10_needed,
            ),
            (
                object.service_11_interval_days,
                &mut object.service_11_needed,
            ),
            (
                object.service_12_interval_days,
                &mut object.service_12_needed,
            ),
            (
                object.service_13_interval_days,
                &mut object.service_13_needed,
            ),
            (
                object.service_14_interval_days,
                &mut object.service_14_needed,
            ),
            (
                object.service_15_interval_days,
                &mut object.service_15_needed,
            ),
        ] {
            if interval > 0 && current_day % interval == 0 {
                *needed = true;
            }
        }
    }

    let had_event = game.player.last_event_day == Some(previous_day);
    let recovery_rules_configured = game.catalog.resource_roles.recovery.is_some()
        && has_configured_rule(
            &game.catalog,
            &[
                "nightly_stamina_recovery",
                "daily_stamina_recovery",
                "weekend_stamina_recovery",
            ],
        );
    let sickness_rules_configured = game.catalog.resource_roles.recovery.is_some()
        && game
            .catalog
            .labels
            .values
            .contains_key("sickness_daily_probability");
    if sickness_rules_configured {
        if let Some(start_day) = game.player.sickness_start_day {
            let sickness_day = current_day.saturating_sub(start_day);
            if sickness_day < 2 {
                let current = characteristic_value(game, "stamina");
                adjust_characteristic(game, "stamina", 10.0 - current);
            } else if sickness_day < 6 {
                let target = config_f64(&game.catalog, "sickness_recovery_stamina", 50.0);
                let current = characteristic_value(game, "stamina");
                adjust_characteristic(game, "stamina", target - current);
            } else {
                adjust_characteristic(
                    game,
                    "stamina",
                    config_f64(&game.catalog, "sickness_final_recovery", 50.0),
                );
                game.player.sickness_start_day = None;
            }
        }
    }
    let failed_obligation_events = process_obligations(game, current_day);
    if recovery_rules_configured && game.player.sickness_start_day.is_none() && !had_event {
        let recovery_key = if weekday(current_day) >= 6 {
            "weekend_stamina_recovery"
        } else {
            "daily_stamina_recovery"
        };
        let recovery = config_f64(
            &game.catalog,
            recovery_key,
            config_f64(&game.catalog, "nightly_stamina_recovery", 25.0),
        );
        let recovery = if game.player.exhaustion_until_day >= current_day {
            recovery
                * config_f64(&game.catalog, "exhaustion_recovery_multiplier", 0.5).clamp(0.0, 1.0)
        } else {
            recovery
        };
        adjust_characteristic(&mut *game, "stamina", recovery);
    }

    if sickness_rules_configured && game.player.sickness_start_day.is_none() {
        let sickness_probability =
            config_f64(&game.catalog, "sickness_daily_probability", 0.001111111).clamp(0.0, 1.0);
        if roll(game) < sickness_probability {
            game.player.sickness_start_day = Some(current_day);
            game.player.sickness_salary_blocked_until_day = Some(current_day.saturating_add(6));
            let current = characteristic_value(game, "stamina");
            adjust_characteristic(
                game,
                "stamina",
                config_f64(&game.catalog, "sickness_initial_stamina", 10.0) - current,
            );
            game.pending_alerts.push(GameAlert {
                id: format!("sickness_{current_day}"),
                title: label(&game.catalog, "sickness_event_name", "Sickness"),
                message: label(
                    &game.catalog,
                    "sickness_event_message",
                    "You are sick. Stamina falls to around 10, then recovers to around 50. Sick days do not count as missed work days.",
                ),
            });
        }
    }

    let mut total_payout = 0.0;
    let mut salary_events = Vec::new();
    let salary_blocked = game
        .player
        .sickness_salary_blocked_until_day
        .map(|day| current_day <= day)
        .unwrap_or(false);
    for (active_index, active) in game.player.active_events.iter().enumerate() {
        if let Some(action) = game.catalog.events.iter().find(|a| a.id == active.event_id) {
            if action.payout_freq_type.eq_ignore_ascii_case("recurring") {
                let interval =
                    calculate_interval_days(action.payout_freq, &action.payout_freq_unit);
                let elapsed = current_day.saturating_sub(active.start_day);
                let unpaid_job_week =
                    salary_blocked && action.event_type.eq_ignore_ascii_case("work");
                if interval > 0
                    && elapsed > 0
                    && elapsed % interval == 0
                    && !unpaid_job_week
                    && !failed_obligation_events.contains(&active_index)
                {
                    total_payout += action.payout;
                    salary_events.push(format!(
                        "Salary received from '{}': {}",
                        action.name, action.payout
                    ));
                }
            }
        }
    }
    adjust_characteristic(&mut *game, "budget", total_payout);
    for event in salary_events {
        log_event(game, event.clone());
        push_popup_alert(
            game,
            "Income",
            format!("income_{}_{}", current_day, game.pending_alerts.len()),
            "Income received",
            event,
        );
    }

    let day_of_year = ((current_day - 1) % game.days_per_year) + 1;
    let events: Vec<EventData> = game
        .catalog
        .events
        .iter()
        .filter(|event| event.day_of_year == day_of_year)
        .cloned()
        .collect();
    for event in events {
        let event_title = format!("{} Today", label(&game.catalog, "event_name", "Event"));
        log_event(game, format!("Event incoming: {}", event.name));
        let is_alarm = game.alarm_event_ids.iter().any(|id| id == &event.id);
        let category = if is_alarm && popup_category_enabled(game, "My Alarms") {
            Some("My Alarms")
        } else if popup_category_enabled(game, "Event incoming") {
            Some("Event incoming")
        } else {
            None
        };
        if let Some(category) = category {
            push_popup_alert(
                game,
                category,
                format!("event_{}_{}", event.id, current_day),
                if category == "My Alarms" {
                    format!("My Alarm: {}", event_title)
                } else {
                    event_title
                },
                format!(
                    "Today is {}: '{}' is scheduled.",
                    format_calendar_day(&game.catalog, day_of_year),
                    event.name
                ),
            );
        }
    }
    if !game.pending_alerts.is_empty() {
        game.time_speed = TimeSpeed::Paused;
    }
    let budget = characteristic_value(game, "budget");
    if budget < 0.0 {
        if game.player.budget_negative_since_day.is_none() {
            game.player.budget_negative_since_day = Some(current_day);
            let debt_blocks = (budget.abs() / 500.0).ceil().max(1.0) as u32;
            game.player.budget_negative_grace_days = Some((debt_blocks * 7).min(28));
        }
        let since = game.player.budget_negative_since_day.unwrap_or(current_day);
        let grace_days = game.player.budget_negative_grace_days.unwrap_or(7);
        if current_day.saturating_sub(since) >= grace_days && !game.player.dead {
            game.player.dead = true;
            game.time_speed = TimeSpeed::Paused;
            game.pending_alerts.push(GameAlert {
                id: format!("debt_game_over_{current_day}"),
                title: "Game over".into(),
                message: format!(
                    "The debt collectors found you. After {} days in the red, there was nowhere left to hide.",
                    grace_days
                ),
            });
        } else if since == current_day {
            game.pending_alerts.push(GameAlert {
                id: format!("debt_warning_{current_day}"),
                title: "Debt collectors are watching".into(),
                message: format!(
                    "Your budget has fallen below zero. The debt collectors have given you {} days to recover before they come for you.",
                    grace_days
                ),
            });
        }
    } else {
        game.player.budget_negative_since_day = None;
        game.player.budget_negative_grace_days = None;
    }
    if game.player.dead {
        game.time_speed = TimeSpeed::Paused;
    }
    Ok(())
}

/// Private manufacturer test invitations (e.g. the Lister/Maserati FIA GT
/// tests): completing a configured championship outside the top 3 earns a
/// number of invitations from marques other than the one whose car the player
/// raced. Each invitation pins its test race to the calendar.
fn test_invitation_count(thresholds: &str, position: u32) -> u32 {
    let mut parsed: Vec<(u32, u32)> = thresholds
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let (max_position, count) = entry.split_once(':')?;
            Some((
                max_position.trim().parse::<u32>().ok()?,
                count.trim().parse::<u32>().ok()?,
            ))
        })
        .collect();
    parsed.sort_by_key(|(max_position, _)| *max_position);
    parsed
        .into_iter()
        .find(|(max_position, _)| position <= *max_position)
        .map(|(_, count)| count)
        .unwrap_or(0)
}

fn most_raced_car_definition(game: &GameState, quest_id: &str) -> Option<String> {
    let event_ids: HashSet<&str> = game
        .catalog
        .events
        .iter()
        .filter(|event| event.quest_id == quest_id)
        .map(|event| event.id.as_str())
        .collect();
    let mut counts: HashMap<String, u32> = HashMap::new();
    for history in &game.event_history {
        if !event_ids.contains(history.event_id.as_str()) || history.object_id.trim().is_empty() {
            continue;
        }
        let definition = history_definition_id(game, &history.object_id);
        *counts.entry(definition).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(definition, _)| definition)
}

fn grant_test_invitations(
    game: &mut GameState,
    quest: &QuestData,
    final_position: Option<u32>,
) -> bool {
    let Some(position) = final_position else {
        return false;
    };
    if position <= 3 {
        // Top 3 uses the normal promotion path; no test needed.
        return false;
    }
    let sources = label(&game.catalog, "test_invitation_source_championships", "");
    if !sources
        .split(';')
        .map(str::trim)
        .any(|id| id.eq_ignore_ascii_case(&quest.id))
    {
        return false;
    }
    let thresholds = label(&game.catalog, "test_invitation_thresholds", "10:1;7:2;4:3");
    let invite_count = test_invitation_count(&thresholds, position);
    if invite_count == 0 {
        return false;
    }
    // The marque whose car the player raced most keeps its invitation to
    // itself: they already know what the driver can do in their car.
    let raced_car = most_raced_car_definition(game, &quest.id);
    let blocked_by = label(&game.catalog, "test_invitation_blocked_by", "");
    let blocked_invitation = blocked_by
        .split(';')
        .map(str::trim)
        .filter(|pair| !pair.is_empty())
        .find_map(|pair| {
            let (invitation_id, car_id) = pair.split_once('=')?;
            (raced_car.as_deref() == Some(car_id.trim())).then(|| invitation_id.trim().to_string())
        });
    let candidates: Vec<ObjectData> = game
        .catalog
        .objects
        .iter()
        .filter(|object| object.object_type.eq_ignore_ascii_case("invitation"))
        .filter(|object| {
            !game
                .player
                .inventory
                .iter()
                .any(|owned| owned_matches_definition(owned, &object.id))
        })
        .filter(|object| blocked_invitation.as_deref() != Some(object.id.as_str()))
        .cloned()
        .collect();
    let mut granted_tests: Vec<String> = Vec::new();
    let mut changed = false;
    for invitation in candidates.into_iter().take(invite_count as usize) {
        if let Some(test_event) = game
            .catalog
            .events
            .iter()
            .find(|event| {
                event
                    .required_object_ids
                    .split(';')
                    .map(str::trim)
                    .any(|id| id == invitation.id)
            })
            .cloned()
        {
            if !game.alarm_event_ids.iter().any(|id| id == &test_event.id) {
                game.alarm_event_ids.push(test_event.id.clone());
            }
            granted_tests.push(test_event.name.clone());
        }
        let mut owned = build_owned_object(&invitation, game, false, 0);
        owned.purchase_day = game.current_day;
        game.player.inventory.push(owned);
        changed = true;
    }
    if changed {
        let message = if granted_tests.is_empty() {
            "Your manager arranged private manufacturer tests; check the event calendar."
                .to_string()
        } else {
            format!(
                "Your manager arranged private tests with: {}. They have been added to your calendar.",
                granted_tests.join(", ")
            )
        };
        game.pending_alerts.push(GameAlert {
            id: format!("test_invitation_{}_{}", quest.id, game.current_day),
            title: "Private test invitation".into(),
            message,
        });
        log_event(
            game,
            format!("Private test invitations earned after {}", quest.name),
        );
    }
    changed
}

fn grant_championship_completion_objects(
    game: &mut GameState,
    quest: &QuestData,
    final_position: Option<u32>,
    announce: bool,
) -> bool {
    let mut changed = false;
    let mut granted = Vec::new();
    for entry in quest
        .completion_object_ids
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let (object_id, required_position) = match entry.split_once(':') {
            Some((position, object_id)) => {
                let position = position.trim();
                let (low, high) = match position.split_once('-') {
                    Some((low, high)) => (
                        low.trim().parse::<u32>().ok(),
                        high.trim().parse::<u32>().ok(),
                    ),
                    None => {
                        let value = position.parse::<u32>().ok();
                        (value, value)
                    }
                };
                let (Some(low), Some(high)) = (low, high) else {
                    continue;
                };
                (object_id.trim(), Some((low, high)))
            }
            None => (entry, None),
        };
        if let Some((low, high)) = required_position {
            let Some(position) = final_position else {
                continue;
            };
            if position < low || position > high {
                continue;
            }
        }
        let Some(definition) = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == object_id)
            .cloned()
        else {
            continue;
        };
        if game
            .player
            .inventory
            .iter()
            .any(|owned| owned_matches_definition(owned, object_id))
        {
            continue;
        }
        let mut owned = build_owned_object(&definition, game, false, 0);
        owned.purchase_day = game.current_day;
        game.player.inventory.push(owned);
        granted.push(definition.name);
        changed = true;
    }
    if announce && !granted.is_empty() {
        game.pending_alerts.push(GameAlert {
            id: format!("championship_objects_{}_{}", quest.id, game.current_day),
            title: "Programme access received".into(),
            message: format!(
                "{} completion unlocked: {}.",
                quest.name,
                granted.join(", ")
            ),
        });
    }
    changed
}

fn record_missed_races(game: &mut GameState, race_day: u32) {
    let day_of_year = ((race_day.saturating_sub(1)) % game.days_per_year) + 1;
    let races = game
        .catalog
        .events
        .iter()
        .filter(|event| {
            event.day_of_year == day_of_year
                && event.tags.split(';').any(|tag| normalized(tag) == "race")
                && !event.quest_id.trim().is_empty()
                && game
                    .quest_memberships
                    .iter()
                    .any(|membership| membership.quest_id == event.quest_id)
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut missed_sponsor_bonus = 0.0;
    let mut completed_contract_ids = Vec::new();
    let mut completed_championships = Vec::new();
    for event in races {
        let was_entered = game
            .pending_events
            .iter()
            .any(|entry| entry.event_id == event.id && entry.entered_day == race_day)
            || game
                .event_history
                .iter()
                .any(|entry| entry.event_id == event.id && entry.entered_day == race_day);
        if was_entered {
            continue;
        }
        game.event_history.push(EventHistory {
            id: format!("event_missed_{}_{}", event.id, race_day),
            event_id: event.id.clone(),
            object_id: String::new(),
            entered_day: race_day,
            result: "DNF".into(),
            outcome: "Unsuccessful".into(),
            reward_awarded: 0.0,
            charisma_reward_awarded: 0.0,
            damage_type: String::new(),
            player_position: 0,
            pole_position: false,
        });
        if !game
            .championship_results
            .iter()
            .any(|result| result.event_id == event.id && result.race_day == race_day)
        {
            game.championship_results.push(ChampionshipResult {
                event_id: event.id.clone(),
                race_day,
                player_position: 0,
                competitors: Vec::new(),
                pole_position: false,
            });
        }
        if is_final_championship_race(game, &event) {
            completed_championships.push(event.quest_id.clone());
        }
        game.alarm_event_ids.retain(|id| id != &event.id);
        for contract in &game.sponsor_contracts {
            if sponsor_contract_active(game, contract)
                && sponsor_contract_matches_event(contract, &event)
            {
                missed_sponsor_bonus -= contract.dnf_penalty;
                if contract.scope.eq_ignore_ascii_case("race") {
                    completed_contract_ids.push(contract.id.clone());
                }
            }
        }
        log_event(
            game,
            format!("Event finished: {} (DNF - not entered)", event.name),
        );
        game.pending_alerts.push(GameAlert {
            id: format!("event_missed_{}_{}", event.id, race_day),
            title: "Race missed".into(),
            message: format!(
                "You did not join '{}'. The result was recorded as DNF.",
                event.name
            ),
        });
    }
    if missed_sponsor_bonus != 0.0 {
        adjust_characteristic(
            game,
            "budget",
            -round_calculated_value(game, missed_sponsor_bonus.abs()),
        );
    }
    if !completed_contract_ids.is_empty() {
        game.sponsor_contracts
            .retain(|contract| !completed_contract_ids.iter().any(|id| id == &contract.id));
    }
    for quest_id in completed_championships {
        let Some(quest) = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == quest_id)
            .cloned()
        else {
            continue;
        };
        let standings = championship_standings_for_season(game, &quest.id, race_day);
        let final_position = if player_has_classified_championship_result(game, &quest.id, race_day)
        {
            player_championship_position(game, &standings)
        } else {
            None
        };
        complete_championship_season(game, &quest, race_day, &standings, final_position);
    }
}

fn sponsor_contract_matches_event(contract: &SponsorContract, event: &EventData) -> bool {
    match contract.scope.to_ascii_lowercase().as_str() {
        "season" => !contract.target_id.is_empty() && contract.target_id == event.quest_id,
        "year" => true,
        "championship" | "quest" => {
            !contract.target_id.is_empty() && contract.target_id == event.quest_id
        }
        _ => contract.target_id.is_empty() || contract.target_id == event.id,
    }
}

fn sponsor_contract_active(game: &GameState, contract: &SponsorContract) -> bool {
    (contract.starts_day == 0 || game.current_day >= contract.starts_day)
        && (contract.expires_day == 0 || game.current_day < contract.expires_day)
}

fn review_sponsor_contracts(game: &mut GameState, quest_id: &str, final_position: u32) {
    if quest_id.trim().is_empty() || final_position == 0 {
        return;
    }
    let current_day = game.current_day;
    let mut alerts = Vec::new();
    let contracts = game.sponsor_contracts.clone();
    for (index, snapshot) in contracts.iter().enumerate() {
        if !(snapshot.scope.eq_ignore_ascii_case("season")
            || snapshot.scope.eq_ignore_ascii_case("championship"))
            || snapshot.target_id != quest_id
            || snapshot.renewal_top_position == 0
            || snapshot.last_review_day == current_day
        {
            continue;
        }
        let contract = &mut game.sponsor_contracts[index];
        contract.last_review_day = current_day;
        if final_position <= contract.renewal_top_position {
            contract.expires_day = current_day.saturating_add(game.days_per_year);
            alerts.push(GameAlert {
                id: format!("sponsor_renewed_{}_{}", contract.id, current_day),
                title: "Sponsor partnership renewed".into(),
                message: format!(
                    "{} renewed the partnership for another year after your final {}th-place championship result.",
                    contract.sponsor_name, final_position
                ),
            });
        } else {
            contract.expires_day = current_day.saturating_add(1);
            alerts.push(GameAlert {
                id: format!("sponsor_terminated_{}_{}", contract.id, current_day),
                title: "Sponsor partnership ended".into(),
                message: format!(
                    "{} ended the partnership because your final championship position was {}. The contract required a top-{} finish.",
                    contract.sponsor_name,
                    final_position,
                    contract.renewal_top_position
                ),
            });
        }
    }
    game.pending_alerts.extend(alerts);
}

fn sponsor_entry_fee_covered(game: &GameState, event: &EventData) -> bool {
    game.sponsor_contracts.iter().any(|contract| {
        contract.entry_fees
            && sponsor_contract_active(game, contract)
            && sponsor_contract_matches_event(contract, event)
    })
}

fn sponsor_repair_coverage(game: &GameState) -> f64 {
    game.sponsor_contracts
        .iter()
        .filter(|contract| contract.maintenance && sponsor_contract_active(game, contract))
        .map(|contract| contract.repair_coverage)
        .sum::<f64>()
        .max(0.0)
}

fn activate_sponsor_contracts(game: &mut GameState, current_day: u32) {
    let mut total = 0.0;
    for contract in &mut game.sponsor_contracts {
        if contract.initial_money > 0.0
            && contract.starts_day > contract.signed_day
            && current_day >= contract.starts_day
        {
            total += contract.initial_money;
            contract.initial_money = 0.0;
        }
    }
    if total > 0.0 {
        adjust_characteristic(game, "budget", total);
        award_sponsor_charisma(game, total);
        game.pending_alerts.push(GameAlert {
            id: format!("sponsor_activation_{current_day}"),
            title: "Sponsor agreement active".into(),
            message: format!("Deferred sponsor payments received: {:.0}.", total),
        });
    }
}

fn apply_sponsor_monthly_payments(game: &mut GameState, current_day: u32) {
    if current_day == 0 || current_day % 30 != 0 {
        return;
    }
    let mut total = 0.0;
    for contract in &mut game.sponsor_contracts {
        if contract.monthly_payment > 0.0
            && (contract.starts_day == 0 || current_day >= contract.starts_day)
            && current_day > contract.signed_day
            && (contract.expires_day == 0 || current_day < contract.expires_day)
            && contract.last_payment_day < current_day
        {
            total += contract.monthly_payment;
            contract.last_payment_day = current_day;
        }
    }
    if total > 0.0 {
        adjust_characteristic(game, "budget", total);
        game.pending_alerts.push(GameAlert {
            id: format!("sponsor_payment_{current_day}"),
            title: "Sponsor payment received".into(),
            message: format!("Monthly sponsor payments received: {:.0}.", total),
        });
    }
    game.sponsor_contracts
        .retain(|contract| contract.expires_day == 0 || contract.expires_day > current_day);
}

#[tauri::command]
fn rent_event(
    object_id: String,
    event_id: String,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    rent_event_for_sim(&mut game, &event_id, &object_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("rent_event:{event_id}:{object_id}"),
        &before,
        &after,
        false,
        None,
    );
    Ok(after)
}

pub fn rent_event_for_sim(
    game: &mut GameState,
    event_id: &str,
    object_id: &str,
) -> Result<(), String> {
    let mut staged = game.clone();
    rent_event_in_place(&mut staged, event_id, object_id)?;
    *game = staged;
    Ok(())
}

fn rent_event_in_place(
    game: &mut GameState,
    event_id: &str,
    object_id: &str,
) -> Result<(), String> {
    let event = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == event_id)
        .cloned()
        .ok_or_else(|| "Event not found in catalog".to_string())?;
    let rental_cost = rental_event_error(game, &event, object_id)?;
    let entry_id = format!("event_entry_{}_{}", event.id, game.current_day);
    if game.pending_events.iter().any(|entry| entry.id == entry_id)
        || game
            .event_history
            .iter()
            .any(|entry| entry.event_id == event.id && entry.entered_day == game.current_day)
    {
        return Err("This event has already been entered today".into());
    }
    let (event_stamina_cost, event_stamina_minimum) = event_stamina_cost_and_minimum(game, &event);
    let entered_day = game.current_day;
    let duration_days = event_duration_days(&event);
    let event_id = event.id.clone();
    let entry_fee = if sponsor_entry_fee_covered(game, &event) {
        0.0
    } else {
        event.entry_fee
    };
    require_resource(game, "budget", entry_fee + rental_cost, "rent this event")?;
    if event_stamina_minimum > 0.0 {
        require_resource(game, "stamina", event_stamina_minimum, "enter this event")?;
    }
    adjust_characteristic(game, "budget", -(entry_fee + rental_cost));
    adjust_characteristic(game, "stamina", -event_stamina_cost);
    let rental_expires_day = rental_expiry_day(game, object_id, entered_day)
        .max(entered_day.saturating_add(duration_days));
    game.pending_events.push(PendingEvent {
        id: entry_id,
        event_id,
        object_id: object_id.to_string(),
        entered_day,
        duration_days,
        rented: true,
        rental_expires_day,
    });
    apply_bound_effects(game, "event_entered", &event.id, "")?;
    Ok(())
}

#[tauri::command]
fn build_owned_object(
    object: &ObjectData,
    game: &mut GameState,
    loaned: bool,
    expires_day: u32,
) -> OwnedObject {
    let instance_id = next_instance_id(game, &object.id);
    let expires_day = if loaned && expires_day == 0 && object.rental_duration_days > 0 {
        game.current_day.saturating_add(object.rental_duration_days)
    } else {
        expires_day
    };
    OwnedObject {
        id: instance_id.clone(),
        definition_id: object.id.clone(),
        instance_id,
        object_type: object.object_type.clone(),
        name: object.name.clone(),
        price: object.price,
        purchase_price: object.price,
        level: object.level,
        policy_version: object.policy_version,
        buyable: object.buyable,
        sellable: object.sellable,
        reward_only: object.reward_only,
        unique: object.unique,
        max_owned: object.max_owned,
        use_policy: object.use_policy.clone(),
        consume_policy: object.consume_policy.clone(),
        cost_1: object.cost_1.clone(),
        cost_2: object.cost_2.clone(),
        cost_3: object.cost_3.clone(),
        cost_4: object.cost_4.clone(),
        cost_5: object.cost_5.clone(),
        cost_6: object.cost_6.clone(),
        cost_7: object.cost_7.clone(),
        cost_8: object.cost_8.clone(),
        cost_9: object.cost_9.clone(),
        cost_10: object.cost_10.clone(),
        cost_11: object.cost_11.clone(),
        cost_12: object.cost_12.clone(),
        cost_13: object.cost_13.clone(),
        cost_14: object.cost_14.clone(),
        cost_15: object.cost_15.clone(),
        service_1_needed: false,
        service_2_needed: false,
        service_3_needed: false,
        service_4_needed: false,
        service_5_needed: false,
        service_6_needed: false,
        service_7_needed: false,
        service_8_needed: false,
        service_9_needed: false,
        service_10_needed: false,
        service_11_needed: false,
        service_12_needed: false,
        service_13_needed: false,
        service_14_needed: false,
        service_15_needed: false,
        service_1_interval_days: object.service_1_interval_days,
        service_2_interval_days: object.service_2_interval_days,
        service_3_interval_days: object.service_3_interval_days,
        service_4_interval_days: object.service_4_interval_days,
        service_5_interval_days: object.service_5_interval_days,
        service_6_interval_days: object.service_6_interval_days,
        service_7_interval_days: object.service_7_interval_days,
        service_8_interval_days: object.service_8_interval_days,
        service_9_interval_days: object.service_9_interval_days,
        service_10_interval_days: object.service_10_interval_days,
        service_11_interval_days: object.service_11_interval_days,
        service_12_interval_days: object.service_12_interval_days,
        service_13_interval_days: object.service_13_interval_days,
        service_14_interval_days: object.service_14_interval_days,
        service_15_interval_days: object.service_15_interval_days,
        resale_initial_percent: object.resale_initial_percent,
        resale_annual_percent: object.resale_annual_percent,
        resale_min_percent: object.resale_min_percent,
        purchase_day: game.current_day,
        description_html: object.description_html.clone(),
        license_level: object.license_level,
        license_previous_id: object.license_previous_id.clone(),
        requires_object_ids: object.requires_object_ids.clone(),
        license_fee: object.license_fee,
        lifetime_days: object.lifetime_days,
        expires_day,
        loaned,
        unavailable_until_day: if object.availability_days > 0 {
            game.current_day.saturating_add(object.availability_days)
        } else {
            0
        },
        trophy_championship: object.trophy_championship.clone(),
        trophy_position: object.trophy_position,
        trophy_level: object.trophy_level,
    }
}

#[tauri::command]
fn buy_object(object_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    buy_object_for_sim(&mut game, &object_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("buy_object:{object_id}"),
        &before,
        &after,
        true,
        None,
    );
    Ok(after)
}

#[tauri::command]
fn submit_licence_exam(
    object_id: String,
    passed: bool,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    submit_licence_exam_for_sim(&mut game, &object_id, passed)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("submit_licence_exam:{object_id}:{passed}"),
        &before,
        &after,
        true,
        None,
    );
    Ok(after)
}

/// Pay the licence theory-exam fee for one sitting and, when the exam was
/// passed, grant the licence. The fee is taken whether the exam is passed or
/// not so that every attempt has a cost; the licence is only issued on a
/// pass.
pub fn submit_licence_exam_for_sim(
    game: &mut GameState,
    object_id: &str,
    passed: bool,
) -> Result<(), String> {
    let mut staged = game.clone();
    validate_requirement_binding(&mut staged, "acquire", object_id)?;
    let object = staged
        .catalog
        .objects
        .iter()
        .find(|object| object.id == object_id)
        .cloned()
        .ok_or_else(|| "Object not found in catalog".to_string())?;
    if !object.object_type.eq_ignore_ascii_case("license") {
        return Err(format!("'{}' is not a licence", object.name));
    }
    if staged
        .player
        .inventory
        .iter()
        .any(|owned| owned_matches_definition(owned, object_id))
    {
        return Err(format!("Licence '{}' is already held", object.name));
    }
    let missing = missing_object_prerequisites(&staged, &object);
    if !missing.is_empty() {
        return Err(format!(
            "Cannot sit the {} theory exam! You need: {}",
            object.name,
            missing
                .iter()
                .map(|id| object_requirement_name(&staged, id))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let fee = if object.license_fee > 0.0 {
        object.license_fee
    } else {
        object.price
    };
    let fee = apply_numeric_modifier_target(&staged, "object_acquisition_cost", fee)?.max(0.0);
    require_resource(&staged, "budget", fee, "sit the licence theory exam")?;
    if fee > 0.0 && characteristic_value(&staged, "budget") < fee {
        return Err(format!(
            "You need {:.0} to sit the {} theory exam",
            fee, object.name
        ));
    }
    let object_name = object.name.clone();
    adjust_characteristic(&mut staged, "budget", -fee);
    log_event(
        &mut staged,
        format!("Paid {:.0} to sit the {} theory exam", fee, object_name),
    );
    if passed {
        let expiry = if object.lifetime_days > 0 {
            staged.current_day.saturating_add(object.lifetime_days)
        } else {
            0
        };
        let owned = build_owned_object(&object, &mut staged, false, expiry);
        if object.paddock_cred_bonus != 0.0 {
            adjust_characteristic(&mut staged, "charisma", object.paddock_cred_bonus);
        }
        staged.player.inventory.push(owned);
        log_event(
            &mut staged,
            format!(
                "You passed the {} theory exam and were granted the licence.",
                object_name
            ),
        );
        queue_progression_alert(
            &mut staged,
            &format!("achievement_license_{}", object.id),
            "Licence advanced",
            format!(
                "You passed the theory exam and obtained {}. Review the championship calendar to see which new events you can now apply for.",
                object_name
            ),
        );
    } else {
        log_event(
            &mut staged,
            format!(
                "You failed the {} theory exam; the fee is not refunded.",
                object_name
            ),
        );
    }
    *game = staged;
    Ok(())
}

#[tauri::command]
fn switch_insurance(object_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    switch_insurance_for_sim(&mut game, &object_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("switch_insurance:{object_id}"),
        &before,
        &after,
        false,
        None,
    );
    Ok(after)
}

pub fn switch_insurance_for_sim(game: &mut GameState, object_id: &str) -> Result<(), String> {
    let mut staged = game.clone();
    let target = staged
        .catalog
        .objects
        .iter()
        .find(|object| {
            object.id == object_id && object.object_type.eq_ignore_ascii_case("insurance")
        })
        .cloned()
        .ok_or_else(|| "Insurance policy not found".to_string())?;
    let current_index = staged
        .player
        .inventory
        .iter()
        .position(|object| object.object_type.eq_ignore_ascii_case("insurance"))
        .ok_or_else(|| "No active insurance policy to replace".to_string())?;
    let current = staged.player.inventory[current_index].clone();
    let year_end = staged.current_day % staged.days_per_year.max(1) == 0;
    if insurance_tier(&target.id) < insurance_tier(&current.definition_id) && !year_end {
        return Err("Insurance downgrades are only available at the end of the year".into());
    }
    if target.id == current.definition_id {
        return Err("This insurance policy is already active".into());
    }
    staged.player.inventory.remove(current_index);
    buy_object_in_place(&mut staged, object_id)?;
    log_event(
        &mut staged,
        format!(
            "Insurance changed from '{}' to '{}'",
            current.name, target.name
        ),
    );
    *game = staged;
    Ok(())
}

#[tauri::command]
fn terminate_insurance(object_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    terminate_insurance_for_sim(&mut game, &object_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("terminate_insurance:{object_id}"),
        &before,
        &after,
        false,
        None,
    );
    Ok(after)
}

pub fn terminate_insurance_for_sim(game: &mut GameState, object_id: &str) -> Result<(), String> {
    let index = game
        .player
        .inventory
        .iter()
        .position(|object| {
            object.id == object_id && object.object_type.eq_ignore_ascii_case("insurance")
        })
        .ok_or_else(|| "Insurance policy not found".to_string())?;
    let policy_name = game.player.inventory[index].name.clone();
    game.player.inventory.remove(index);
    log_event(
        game,
        format!("Insurance policy '{}' terminated", policy_name),
    );
    Ok(())
}

#[tauri::command]
fn get_object_transaction_eligibility(
    state: State<'_, AppState>,
) -> Result<Vec<ObjectTransactionEligibility>, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    Ok(object_transaction_eligibility(&game))
}

pub fn buy_object_for_sim(game: &mut GameState, object_id: &str) -> Result<(), String> {
    let mut staged = game.clone();
    buy_object_in_place(&mut staged, object_id)?;
    refresh_manager_sponsor_offers(&mut staged);
    *game = staged;
    Ok(())
}

fn buy_object_in_place(game: &mut GameState, object_id: &str) -> Result<(), String> {
    validate_requirement_binding(game, "acquire", object_id)?;
    let object = game
        .catalog
        .objects
        .iter()
        .find(|object| object.id == object_id)
        .cloned()
        .ok_or_else(|| "Object not found in catalog".to_string())?;
    let policy = object.policy();
    if !policy.buyable || policy.reward_only {
        return Err(format!(
            "'{}' is earned through gameplay and cannot be bought",
            object.name
        ));
    }
    let owned_count = game
        .player
        .inventory
        .iter()
        .filter(|owned| {
            if object.object_type.eq_ignore_ascii_case("insurance") {
                owned.object_type.eq_ignore_ascii_case("insurance")
            } else {
                owned_matches_definition(owned, &object.id)
            }
        })
        .count() as u32;
    if policy.unique && owned_count > 0 {
        if object.object_type.eq_ignore_ascii_case("license") {
            return Err(format!(
                "Licence '{}' has already been purchased",
                object.name
            ));
        }
        if object.object_type.eq_ignore_ascii_case("insurance") {
            return Err("Only one insurance policy can be active at a time".into());
        }
        return Err(format!("'{}' is unique and is already owned", object.name));
    }
    if policy.max_owned > 0 && owned_count >= policy.max_owned {
        return Err(format!(
            "Cannot acquire '{}': maximum owned count is {}",
            object.name, policy.max_owned
        ));
    }
    let acquisition_cost = if object.object_type == "license" && object.license_fee > 0.0 {
        object.license_fee
    } else {
        object.price
    };
    let acquisition_cost =
        apply_numeric_modifier_target(game, "object_acquisition_cost", acquisition_cost)?.max(0.0);
    require_resource(game, "budget", acquisition_cost, "acquire this object")?;
    if acquisition_cost > 0.0 && characteristic_value(game, "budget") < acquisition_cost {
        return Err(format!(
            "Cannot acquire '{}': you don't have enough money",
            object.name
        ));
    }

    let missing = missing_object_prerequisites(game, &object);
    if !missing.is_empty() {
        return Err(format!(
            "Cannot acquire '{}'! You need: {}",
            object.name,
            missing
                .iter()
                .map(|id| object_requirement_name(game, id))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    adjust_characteristic(game, "budget", -acquisition_cost);
    if object.paddock_cred_bonus != 0.0 {
        adjust_characteristic(game, "charisma", object.paddock_cred_bonus);
    }
    let object_name = object.name.clone();
    let owned = build_owned_object(
        &object,
        game,
        false,
        if object.lifetime_days > 0 {
            game.current_day.saturating_add(object.lifetime_days)
        } else {
            0
        },
    );
    game.player.inventory.push(owned);
    match object.object_type.to_ascii_lowercase().as_str() {
        "license" => queue_progression_alert(
            game,
            &format!("achievement_license_{}", object.id),
            "Licence advanced",
            format!(
                "You obtained {}. Review the championship calendar to see which new events you can now apply for.",
                object.name
            ),
        ),
        "companion" if object.id.starts_with("manager") => queue_progression_alert(
            game,
            &format!("achievement_manager_{}", object.id),
            "Manager upgraded",
            format!(
                "{} is now active. Higher-tier sponsor negotiations and championship applications may now be available.",
                object.name
            ),
        ),
        "trailer" => queue_progression_alert(
            game,
            &format!("achievement_trailer_{}", object.id),
            "Transport capacity unlocked",
            format!(
                "You acquired {}. Your transport setup is ready for the vehicle class described in its catalogue entry; review the next championship requirements before applying.",
                object.name
            ),
        ),
        _ => {}
    }
    log_event(
        game,
        format!("{} bought for {}", object_name, acquisition_cost),
    );
    let acquired_id = format!("{}_{}", object_id, game.player.inventory.len());
    let acquired_context = TriggerContext {
        trigger_type: "object_acquired".into(),
        trigger_ref: object_id.to_string(),
        source_type: "object".into(),
        source_id: acquired_id,
        object_type: Some(object.object_type),
        ..TriggerContext::default()
    };
    let current_day = game.current_day;
    evaluate_cost_rules(game, &acquired_context, current_day)?;
    apply_bound_effects(game, "object_acquired", object_id, "")?;
    Ok(())
}

pub fn apply_override(game: &mut GameState, path: &str, value: &str) -> Result<(), String> {
    let parts: Vec<&str> = path.split('.').collect();
    if parts.len() != 3 {
        return Err(format!("Override '{path}' must be <kind>.<id>.<parameter>"));
    }
    let parsed = value
        .parse::<f64>()
        .map_err(|_| format!("Override '{path}' requires a numeric value"))?;
    match (parts[0], parts[2]) {
        ("action", "success_rate" | "success_probability") => {
            let matching_actions = game
                .catalog
                .events
                .iter_mut()
                .filter(|action| parts[1] == "*" || action.id == parts[1])
                .count();
            if matching_actions == 0 {
                return Err(format!("Unknown action '{}'", parts[1]));
            }
            for action in game
                .catalog
                .events
                .iter_mut()
                .filter(|action| parts[1] == "*" || action.id == parts[1])
            {
                action.success_rate = parsed.clamp(0.0, 1.0);
            }
        }
        ("event", "success_rate" | "success_probability") => {
            let matching_events = game
                .catalog
                .events
                .iter_mut()
                .filter(|event| parts[1] == "*" || event.id == parts[1])
                .count();
            if matching_events == 0 {
                return Err(format!("Unknown event '{}'", parts[1]));
            }
            for event in game
                .catalog
                .events
                .iter_mut()
                .filter(|event| parts[1] == "*" || event.id == parts[1])
            {
                event.success_rate = parsed.clamp(0.0, 1.0);
            }
        }
        ("object", "price") => {
            let object = game
                .catalog
                .objects
                .iter_mut()
                .find(|object| object.id == parts[1])
                .ok_or_else(|| format!("Unknown object '{}'", parts[1]))?;
            object.price = parsed.max(0.0);
        }
        ("cost_rule", "probability") => {
            let rule = game
                .catalog
                .cost_rules
                .iter_mut()
                .find(|rule| rule.id == parts[1])
                .ok_or_else(|| format!("Unknown cost rule '{}'", parts[1]))?;
            rule.probability = parsed.clamp(0.0, 1.0);
        }
        _ => return Err(format!("Unsupported override '{path}'")),
    }
    Ok(())
}

#[tauri::command]
fn service_object(
    object_id: String,
    service_type: ServiceType,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    service_object_for_sim(&mut game, &object_id, service_type)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("service_object:{object_id}:{service_type:?}"),
        &before,
        &after,
        false,
        None,
    );
    Ok(after)
}

pub fn service_object_for_sim(
    game: &mut GameState,
    object_id: &str,
    service_type: ServiceType,
) -> Result<(), String> {
    let mut staged = game.clone();
    service_object_in_place(&mut staged, object_id, service_type)?;
    *game = staged;
    Ok(())
}

fn service_object_in_place(
    game: &mut GameState,
    object_id: &str,
    service_type: ServiceType,
) -> Result<(), String> {
    let index = game
        .player
        .inventory
        .iter()
        .position(|object| object.id == object_id)
        .ok_or_else(|| "Object not found in inventory".to_string())?;
    let (cost, needed) = match service_type {
        ServiceType::Service1 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_1_needed,
            )
        }
        ServiceType::Service2 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_2_needed,
            )
        }
        ServiceType::Service3 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_3_needed,
            )
        }
        ServiceType::Service4 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_4_needed,
            )
        }
        ServiceType::Service5 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_5_needed,
            )
        }
        ServiceType::Service6 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_6_needed,
            )
        }
        ServiceType::Service7 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_7_needed,
            )
        }
        ServiceType::Service8 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_8_needed,
            )
        }
        ServiceType::Service9 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_9_needed,
            )
        }
        ServiceType::Service10 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_10_needed,
            )
        }
        ServiceType::Service11 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_11_needed,
            )
        }
        ServiceType::Service12 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_12_needed,
            )
        }
        ServiceType::Service13 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_13_needed,
            )
        }
        ServiceType::Service14 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_14_needed,
            )
        }
        ServiceType::Service15 => {
            let object = &game.player.inventory[index];
            (
                cost_amount(&game.catalog, object, service_type)?,
                object.service_15_needed,
            )
        }
    };
    if !needed {
        return Err("That service is not currently required".into());
    }
    let pending_occurrence = game.cost_ledger.iter().position(|occurrence| {
        occurrence.status == "pending"
            && occurrence.source_type == "object_service"
            && occurrence.source_id == object_id
            && occurrence.cost_id
                == cost_id(&game.player.inventory[index], service_type).unwrap_or_default()
    });
    let payable_cost = pending_occurrence
        .map(|occurrence| game.cost_ledger[occurrence].amount)
        .unwrap_or(cost);
    let payable_cost = apply_numeric_modifier_target(game, "service_cost", payable_cost)?.max(0.0);
    let payable_cost = (payable_cost - sponsor_repair_coverage(game)).max(0.0);
    require_resource(game, "budget", payable_cost, "service this object")?;
    if payable_cost > 0.0 && characteristic_value(game, "budget") < payable_cost {
        return Err("Insufficient funds for service".into());
    }
    adjust_characteristic(game, "budget", -payable_cost);
    if let Some(occurrence) = pending_occurrence {
        game.cost_ledger[occurrence].amount = payable_cost;
        game.cost_ledger[occurrence].status = "charged".into();
    }
    let serviced_object_name = game.player.inventory[index].name.clone();
    let object = &mut game.player.inventory[index];
    match service_type {
        ServiceType::Service1 => object.service_1_needed = false,
        ServiceType::Service2 => object.service_2_needed = false,
        ServiceType::Service3 => object.service_3_needed = false,
        ServiceType::Service4 => object.service_4_needed = false,
        ServiceType::Service5 => object.service_5_needed = false,
        ServiceType::Service6 => object.service_6_needed = false,
        ServiceType::Service7 => object.service_7_needed = false,
        ServiceType::Service8 => object.service_8_needed = false,
        ServiceType::Service9 => object.service_9_needed = false,
        ServiceType::Service10 => object.service_10_needed = false,
        ServiceType::Service11 => object.service_11_needed = false,
        ServiceType::Service12 => object.service_12_needed = false,
        ServiceType::Service13 => object.service_13_needed = false,
        ServiceType::Service14 => object.service_14_needed = false,
        ServiceType::Service15 => object.service_15_needed = false,
    }
    log_event(game, format!("{} serviced", serviced_object_name));
    Ok(())
}

pub fn perform_event_for_sim(
    game: &mut GameState,
    event_id: &str,
) -> Result<EventStartResult, String> {
    perform_event_for_sim_with_policy(game, event_id, false)
}

pub fn perform_event_for_sim_with_policy(
    game: &mut GameState,
    event_id: &str,
    deterministic_interactions: bool,
) -> Result<EventStartResult, String> {
    let mut staged = game.clone();
    let result = perform_event_in_place(&mut staged, event_id, deterministic_interactions)?;
    *game = staged;
    Ok(result)
}

fn perform_event_in_place(
    game: &mut GameState,
    event_id: &str,
    deterministic_interactions: bool,
) -> Result<EventStartResult, String> {
    let action: EventData = game
        .catalog
        .events
        .iter()
        .find(|action| action.id == event_id)
        .cloned()
        .ok_or_else(|| "Action not found in catalog".to_string())?;
    validate_player_started_event(game, &action)?;
    let upfront_stamina_cost = event_upfront_stamina_cost(game, &action);
    if action.event_type.eq_ignore_ascii_case("sponsor") {
        if action.sponsor_quest_id.trim().is_empty() || action.sponsor_object_id.trim().is_empty() {
            return Err("Sponsor action is missing its objective or sponsored object".into());
        }
        let already_member = game
            .quest_memberships
            .iter()
            .any(|membership| membership.quest_id == action.sponsor_quest_id);
        if !already_member {
            let quest = game
                .catalog
                .quests
                .iter()
                .find(|quest| quest.id == action.sponsor_quest_id)
                .ok_or_else(|| {
                    format!(
                        "Sponsor action references an unknown {}",
                        label(&game.catalog, "quest_name", "quest").to_lowercase()
                    )
                })?;
            if quest.level > 1
                && !game.player.inventory.iter().any(|object| {
                    object.object_type == "achievements" && object.trophy_level == quest.level - 1
                })
            {
                return Err(format!(
                    "Cannot join '{}': a level {} trophy is required.",
                    quest.name,
                    quest.level - 1
                ));
            }
            if !quest.required_license_id.trim().is_empty()
                && !game
                    .player
                    .inventory
                    .iter()
                    .any(|object| owned_matches_definition(object, &quest.required_license_id))
            {
                return Err(format!(
                    "Cannot join '{}': required licence '{}' is missing.",
                    quest.name, quest.required_license_id
                ));
            }
        }
        if !game
            .catalog
            .objects
            .iter()
            .any(|object| object.id == action.sponsor_object_id)
        {
            return Err("Sponsor action references an unknown object".into());
        }
        for equipment_id in action
            .sponsor_equipment_ids
            .split(';')
            .map(str::trim)
            .filter(|id| !id.is_empty())
        {
            if !game
                .catalog
                .objects
                .iter()
                .any(|object| object.id == equipment_id)
            {
                return Err(format!(
                    "Sponsor action references unknown equipment '{}'",
                    equipment_id
                ));
            }
        }
    }
    let follow_up_encounter: Option<(String, String)> = if action.encounter_id.trim().is_empty()
        && (!action.resolution_method.eq_ignore_ascii_case("encounter")
            || action.event_type.eq_ignore_ascii_case("sponsor"))
    {
        None
    } else {
        let encounter_config = game
            .catalog
            .encounter_configs
            .iter()
            .find(|config| config.encounter_id == action.encounter_id)
            .ok_or_else(|| {
                format!(
                    "Action '{}' references an unknown encounter '{}'",
                    action.name, action.encounter_id
                )
            })?;
        let opponent_id = if encounter_config.opponent_id.trim().is_empty() {
            return Err(format!(
                "Encounter '{}' does not define an opponent",
                action.encounter_id
            ));
        } else {
            encounter_config.opponent_id.clone()
        };
        if !game
            .catalog
            .encounter_opponents
            .iter()
            .any(|opponent| opponent.opponent_id == opponent_id)
        {
            return Err(format!(
                "Encounter '{}' references an unknown opponent '{}'",
                action.encounter_id, opponent_id
            ));
        }
        Some((action.encounter_id.clone(), opponent_id))
    };
    if action.payout_freq_type.eq_ignore_ascii_case("recurring")
        && game
            .player
            .active_events
            .iter()
            .any(|active| active.event_id == action.id)
    {
        return Err("This action is already active".into());
    }
    if let Some(obligations) = obligations_for_event(game, &action.id) {
        for obligation in obligations {
            if !obligation.required_event_type.trim().is_empty()
                && !required_event_type_is_active(game, &obligation.required_event_type)
            {
                return Err(format!(
                    "This action requires an active {}.",
                    obligation.required_event_type
                ));
            }
            if obligation.max_active > 0
                && active_obligation_count(game, &action.id) >= obligation.max_active as usize
            {
                return Err(format!(
                    "You cannot have more than {} active instances of this action.",
                    obligation.max_active
                ));
            }
        }
    }
    if job_start_blocked(game, &action) {
        return Err("This job cannot be started alongside your current jobs.".into());
    }

    adjust_characteristic(game, "budget", -action.base_cost);
    adjust_characteristic(game, "stamina", -upfront_stamina_cost);
    game.player.last_event_day = Some(game.current_day);
    apply_bound_effects(game, "event_started", &action.id, "")?;
    let deterministic_success = deterministic_interactions
        && (action.event_type.eq_ignore_ascii_case("work")
            || action.event_type.eq_ignore_ascii_case("sponsor"));
    let success =
        if deterministic_success || action.resolution_method.eq_ignore_ascii_case("encounter") {
            true
        } else {
            let success_target = if action.event_type.eq_ignore_ascii_case("sponsor") {
                "sponsor_success_probability"
            } else {
                "action_success_probability"
            };
            let success_probability =
                apply_numeric_modifier_target(game, success_target, action.success_rate)?;
            roll(game) <= success_probability
        };
    let payout = if success
        && (!action.payout_freq_type.eq_ignore_ascii_case("recurring")
            || action.event_type.eq_ignore_ascii_case("sponsor"))
    {
        action.payout
    } else {
        0.0
    };
    let payout = apply_numeric_modifier_target(game, "action_payout", payout)?.max(0.0);
    require_resource(game, "budget", payout, "apply this action's payout")?;
    adjust_characteristic(game, "budget", payout);
    if success
        && (action.payout_freq_type.eq_ignore_ascii_case("recurring")
            || (event_has_obligation(game, &action.id) && !is_one_time_job(&action)))
        && !action.event_type.eq_ignore_ascii_case("sponsor")
    {
        let start_day = game.current_day;
        game.player.active_events.push(ActiveEvent {
            event_id: action.id.clone(),
            start_day,
            obligation_payments: 0,
            obligation_faults: 0,
            obligation_states: HashMap::new(),
        });
    }
    let action_context = TriggerContext {
        trigger_type: "event_completed".into(),
        trigger_ref: action.id.clone(),
        source_type: "event".into(),
        source_id: action.id.clone(),
        outcome: Some(if success { "success" } else { "failure" }.into()),
        tags: event_tags(&action),
        ..TriggerContext::default()
    };
    let current_day = game.current_day;
    evaluate_cost_rules(game, &action_context, current_day)?;
    log_event(
        game,
        if success {
            format!("Action completed: {}", action.name)
        } else {
            format!("Action failed: {}", action.name)
        },
    );
    if success {
        if let Some((encounter_id, opponent_id)) = follow_up_encounter {
            if action.event_type.eq_ignore_ascii_case("sponsor") {
                game.pending_sponsor_event_id = Some(action.id.clone());
            }
            let encounter = engine::encounter::start(
                &game.catalog,
                &encounter_id,
                &opponent_id,
                &game.player.characteristics,
                game.rng_state,
            )?;
            game.active_encounter = Some(encounter);
        }
    }

    let failure_template = label(
        &game.catalog,
        "action_failed_message",
        "Getting '{action}' did not work.",
    );
    let failure_message =
        resolve_text_variables(game, failure_template).replace("{action}", &action.name);
    Ok(EventStartResult {
        event_name: action.name.clone(),
        success,
        payout_received: payout,
        cost_paid: action.base_cost,
        message: if success {
            if action.event_type.eq_ignore_ascii_case("sponsor") {
                format!(
                    "Started '{}'. Win the sponsor challenge to receive the {} deal.",
                    action.name,
                    label(&game.catalog, "quest_name", "quest").to_lowercase()
                )
            } else if action.payout_freq_type.eq_ignore_ascii_case("recurring") {
                format!(
                    "Started '{}'. It pays {} every {}.",
                    action.name, action.payout, action.payout_freq_unit
                )
            } else {
                format!("Completed '{}'.", action.name)
            }
        } else {
            failure_message
        },
    })
}

#[tauri::command]
fn perform_event(event_id: String, state: State<'_, AppState>) -> Result<EventStartResult, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    let result = perform_event_for_sim(&mut game, &event_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("start_activity:{event_id}"),
        &before,
        &after,
        true,
        None,
    );
    Ok(result)
}

#[tauri::command]
fn quit_event(event_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    quit_event_for_sim(&mut game, &event_id)?;
    Ok(game.clone())
}

pub fn quit_event_for_sim(game: &mut GameState, event_id: &str) -> Result<(), String> {
    let index = game
        .player
        .active_events
        .iter()
        .position(|active| active.event_id == event_id)
        .ok_or_else(|| "That recurring action is not active".to_string())?;
    let active = game.player.active_events[index].clone();
    if matches!(event_id, "act_bank_loan" | "act_personal_loan") {
        let obligation = game
            .catalog
            .obligations
            .iter()
            .find(|obligation| obligation.event_id == event_id)
            .cloned()
            .ok_or_else(|| "Loan repayment terms are missing".to_string())?;
        let paid = active
            .obligation_states
            .get(&obligation.id)
            .map(|state| state.payments)
            .unwrap_or(active.obligation_payments);
        let remaining = obligation.max_payments.saturating_sub(paid);
        let payoff = obligation.amount * remaining as f64;
        if characteristic_value(game, &obligation.resource) < payoff {
            return Err(format!(
                "This loan can only be stopped by paying the full remaining balance of {payoff:.0}."
            ));
        }
        adjust_characteristic(game, &obligation.resource, -payoff);
    }
    game.player.active_events.remove(index);
    Ok(())
}

#[tauri::command]
fn enter_event(
    object_id: String,
    event_id: String,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    enter_event_for_sim(&mut game, &event_id, &object_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("enter_event:{event_id}:{object_id}"),
        &before,
        &after,
        true,
        None,
    );
    Ok(after)
}

#[tauri::command]
fn get_event_eligibility(
    event_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<EventEligibility>, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    Ok(event_entry_eligibility(&game, &event_id))
}

#[tauri::command]
fn sell_object(object_id: String, state: State<'_, AppState>) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    sell_object_for_sim(&mut game, &object_id)?;
    let after = game.clone();
    record_transition(
        &state,
        format!("sell_object:{object_id}"),
        &before,
        &after,
        true,
        None,
    );
    Ok(after)
}

pub fn sell_object_for_sim(game: &mut GameState, object_id: &str) -> Result<(), String> {
    let mut staged = game.clone();
    sell_object_in_place(&mut staged, object_id)?;
    *game = staged;
    Ok(())
}

fn sell_object_in_place(game: &mut GameState, object_id: &str) -> Result<(), String> {
    validate_requirement_binding(game, "sell", object_id)?;
    let index = game
        .player
        .inventory
        .iter()
        .position(|object| object.id == object_id)
        .ok_or_else(|| "Object not found in inventory".to_string())?;
    if game.player.inventory[index].loaned {
        return Err("Loaned sponsor objects cannot be sold".into());
    }
    if game.player.inventory[index]
        .object_type
        .eq_ignore_ascii_case("insurance")
    {
        return Err("Insurance policies cannot be sold".into());
    }
    let object_policy = game
        .catalog
        .objects
        .iter()
        .find(|definition| owned_matches_definition(&game.player.inventory[index], &definition.id))
        .map(ObjectData::policy);
    let sellable = object_policy
        .as_ref()
        .map(|policy| policy.sellable)
        .unwrap_or(game.player.inventory[index].sellable);
    if !sellable {
        if game.player.inventory[index]
            .object_type
            .eq_ignore_ascii_case("license")
        {
            return Err("Licences cannot be resold".into());
        }
        return Err("This object cannot be resold".into());
    }
    let (price, purchase_day, initial, annual, minimum) = {
        let object = &game.player.inventory[index];
        (
            object.price,
            object.purchase_day,
            object.resale_initial_percent.clamp(0.0, 1.0),
            object.resale_annual_percent.clamp(0.0, 1.0),
            object.resale_min_percent.clamp(0.0, 1.0),
        )
    };
    let years_owned = game.current_day.saturating_sub(purchase_day) / game.days_per_year;
    let value =
        round_up_to_integer(price * (initial * annual.powi(years_owned as i32)).max(minimum));
    let sold_object_name = game.player.inventory[index].name.clone();
    adjust_characteristic(game, "budget", value);
    log_event(game, format!("{} sold for {}", sold_object_name, value));
    game.player.inventory.remove(index);
    apply_bound_effects(game, "object_sold", object_id, "")?;
    Ok(())
}

#[tauri::command]
fn open_race_results_plugin(
    entry_id: String,
    state: State<'_, AppState>,
) -> Result<RaceResultsPluginResponse, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    let entry = game
        .pending_events
        .iter()
        .find(|entry| entry.id == entry_id)
        .ok_or_else(|| "Pending event entry not found".to_string())?;
    let event = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == entry.event_id)
        .cloned()
        .ok_or_else(|| "Event not found in catalog".to_string())?;
    let initial_competitors = game
        .championship_results
        .iter()
        .filter(|result| {
            game.catalog
                .events
                .iter()
                .find(|candidate| candidate.id == result.event_id)
                .map(|candidate| candidate.quest_id == event.quest_id)
                .unwrap_or(false)
        })
        .flat_map(|result| result.competitors.clone())
        .collect::<Vec<_>>();
    run_race_results_plugin(&game, &event, "", None, &initial_competitors, false, true)
}

#[tauri::command]
fn run_quiz_plugin(
    payload: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    // Licence theory exams route through the pit_lane_quiz plugin declared in
    // plugins.csv. The frontend plays the interactive part and submits the
    // session request here; the plugin answers with the typed session or a
    // scored result.
    const QUIZ_PLUGIN_ID: &str = "pit_lane_quiz";
    let (dataset_path, manifest) = {
        let game = state.0.lock().map_err(|error| error.to_string())?;
        let manifest = game
            .catalog
            .plugin_manifest(QUIZ_PLUGIN_ID)?
            .ok_or_else(|| {
                format!("Quiz plugin '{QUIZ_PLUGIN_ID}' is not declared in plugins.csv")
            })?;
        (game.dataset_path.clone(), manifest)
    };
    let response = manifest
        .execute_operation(
            Path::new(&dataset_path),
            PluginOperation::ProvideResult,
            payload,
            PluginExecutionLimits::default(),
        )
        .map_err(|error| error.to_string())?;
    let result = response
        .results
        .first()
        .ok_or_else(|| "Quiz plugin returned no result".to_string())?;
    serde_json::from_value(result.value.clone()).map_err(|error| error.to_string())
}

/// The corner timing plugin's scenario (vehicle + game parameters, including
/// the corner pool) as JSON — the minigames hub uses it for the best-times
/// screen without launching a game.
#[tauri::command]
fn corner_timing_scenario() -> Result<String, String> {
    let plugin_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../gtr2career/plugins/corner_timing_game.py");
    if !plugin_path.is_file() {
        return Err(format!(
            "Corner timing plugin was not found at '{}'.",
            plugin_path.display()
        ));
    }
    let python = plugin_python_command();
    let output = Command::new(&python)
        .arg(&plugin_path)
        .arg("--scenario")
        .output()
        .map_err(|error| {
            format!("Could not start corner timing plugin with '{python}': {error}")
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("corner timing plugin exited with {}", output.status)
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[tauri::command]
fn run_corner_timing_page(mode: Option<String>) -> Result<String, String> {
    // The corner timing mini-game ships as a self-contained HTML5 canvas page
    // generated by the corner_timing_game plugin (``--html``). The minigames
    // hub embeds it in an iframe so the player gets the full tuned game and
    // the app keeps the levels separate.
    let plugin_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../gtr2career/plugins/corner_timing_game.py");
    if !plugin_path.is_file() {
        return Err(format!(
            "Corner timing plugin was not found at '{}'.",
            plugin_path.display()
        ));
    }
    let python = plugin_python_command();
    let mut command = Command::new(&python);
    command.arg(&plugin_path).arg("--html");
    if let Some(mode) = mode {
        if !mode.trim().is_empty() {
            command.arg("--mode").arg(mode);
        }
    }
    let output = command.output().map_err(|error| {
        format!("Could not start corner timing plugin with '{python}': {error}")
    })?;
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        let detail = if stderr.is_empty() {
            format!("corner timing plugin exited with {}", output.status)
        } else {
            stderr.clone()
        };
        return Err(format!("Corner timing plugin failed: {detail}"));
    }
    if !stderr.is_empty() {
        eprintln!("[corner-timing] {stderr}");
    }
    String::from_utf8(output.stdout)
        .map_err(|error| format!("Corner timing plugin output was not UTF-8: {error}"))
}

#[tauri::command]
fn autodetect_race_results_plugin(
    entry_id: String,
    results_file: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaceResultsPluginResponse, String> {
    eprintln!(
        "[race-results] autodetect entry={} requested_file={}",
        entry_id,
        results_file.as_deref().unwrap_or("<automatic>")
    );
    let game = state.0.lock().map_err(|e| e.to_string())?;
    let entry = game
        .pending_events
        .iter()
        .find(|entry| entry.id == entry_id)
        .ok_or_else(|| "Pending event entry not found".to_string())?;
    let event = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == entry.event_id)
        .cloned()
        .ok_or_else(|| "Event not found in catalog".to_string())?;
    let response = run_race_results_plugin_with_file(
        &game,
        &event,
        "",
        None,
        &[],
        false,
        true,
        results_file.as_deref(),
    )?;
    Ok(response)
}

fn sponsor_value<'a>(agreement: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    agreement
        .get("proposal")
        .and_then(|proposal| proposal.get(key))
}

fn sponsor_number(agreement: &serde_json::Value, key: &str) -> f64 {
    sponsor_value(agreement, key)
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0)
        .max(0.0)
}

fn sponsor_bool(agreement: &serde_json::Value, key: &str) -> bool {
    sponsor_value(agreement, key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

fn sponsor_contract_start_day(game: &GameState, scope: &str, target_id: &str) -> u32 {
    if scope.eq_ignore_ascii_case("year") || scope.eq_ignore_ascii_case("career") {
        return ((game.current_day.saturating_sub(1) / game.days_per_year) + 1)
            .saturating_mul(game.days_per_year)
            .saturating_add(1);
    }
    if scope.eq_ignore_ascii_case("championship") || scope.eq_ignore_ascii_case("season") {
        let current_day = (game.current_day.saturating_sub(1) % game.days_per_year) + 1;
        let started = game.catalog.events.iter().any(|event| {
            event.quest_id == target_id && event.day_of_year > 0 && event.day_of_year <= current_day
        });
        if started {
            return ((game.current_day.saturating_sub(1) / game.days_per_year) + 1)
                .saturating_mul(game.days_per_year)
                .saturating_add(1);
        }
    }
    game.current_day
}

fn sponsor_contract_expiry(game: &GameState, scope: &str, target_id: &str, starts_day: u32) -> u32 {
    if scope.eq_ignore_ascii_case("season") {
        // A season programme runs to the end of the activation calendar year:
        // the loaned car and money remain usable for the rest of the season,
        // even after the primary championship's final round.
        let days_per_year = game.days_per_year.max(1);
        return ((starts_day.saturating_sub(1)) / days_per_year) * days_per_year
            + days_per_year
            + 1;
    }
    if scope.eq_ignore_ascii_case("year") || scope.eq_ignore_ascii_case("career") {
        return starts_day.saturating_add(game.days_per_year);
    }
    if scope.eq_ignore_ascii_case("championship") {
        let final_day = game
            .catalog
            .events
            .iter()
            .filter(|event| event.quest_id == target_id)
            .map(|event| event.day_of_year)
            .max()
            .unwrap_or_else(|| ((game.current_day - 1) % game.days_per_year) + 1);
        let current_day = (starts_day.saturating_sub(1) % game.days_per_year) + 1;
        let offset = if final_day >= current_day {
            final_day - current_day
        } else {
            game.days_per_year - current_day + final_day
        };
        return starts_day.saturating_add(offset).saturating_add(1);
    }
    starts_day.saturating_add(1)
}

fn sponsor_vehicle_prerequisite_ids(game: &GameState, car_object_id: &str) -> Vec<String> {
    let Some(car) = required_object_definition(game, car_object_id) else {
        return Vec::new();
    };
    car.requires_object_ids
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter(|id| {
            required_object_definition(game, id)
                .is_some_and(|object| object.object_type.eq_ignore_ascii_case("trailer"))
        })
        .map(str::to_string)
        .collect()
}

fn grant_sponsored_vehicle_prerequisites(
    game: &mut GameState,
    car_object_id: &str,
    starts_day: u32,
) {
    for object_id in sponsor_vehicle_prerequisite_ids(game, car_object_id) {
        if game
            .player
            .inventory
            .iter()
            .any(|owned| owned_matches_definition(owned, &object_id))
        {
            continue;
        }
        let Some(definition) = required_object_definition(game, &object_id).cloned() else {
            continue;
        };
        let expires_day = if definition.lifetime_days > 0 {
            game.current_day
                .saturating_add(((definition.lifetime_days as f64) * 1.5).ceil() as u32)
        } else {
            0
        };
        let mut granted = build_owned_object(&definition, game, false, expires_day);
        granted.unavailable_until_day = starts_day;
        game.player.inventory.push(granted);
    }
}

fn repair_sponsored_vehicle_prerequisites(game: &mut GameState) {
    let contracts = game.sponsor_contracts.clone();
    for contract in contracts {
        if contract.car
            && !contract.car_object_id.trim().is_empty()
            && (contract.expires_day == 0 || contract.expires_day >= game.current_day)
        {
            grant_sponsored_vehicle_prerequisites(
                game,
                &contract.car_object_id,
                contract.starts_day,
            );
        }
    }
}

fn apply_sponsor_agreement(
    game: &mut GameState,
    agreement: &serde_json::Value,
    stamina_cost: f64,
) -> Result<(), String> {
    let sponsor_id = agreement
        .get("sponsor_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let sponsor_name = agreement
        .get("sponsor_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Sponsor")
        .to_string();
    let sponsor_tier = agreement
        .get("sponsor_tier")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("local")
        .to_string();
    let scope = agreement
        .get("scope")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("race")
        .to_string();
    // The negotiation plugin models the merged scope as a year-long deal; the
    // stored contract records it as a season programme anchored to a target.
    let contract_scope =
        if scope.eq_ignore_ascii_case("year") || scope.eq_ignore_ascii_case("season") {
            "season".to_string()
        } else {
            scope.clone()
        };
    let mut target_id = agreement
        .get("target_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let target_name = agreement
        .get("target_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    if contract_scope.eq_ignore_ascii_case("championship")
        || contract_scope.eq_ignore_ascii_case("quest")
        || contract_scope.eq_ignore_ascii_case("season")
    {
        target_id = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == target_id || quest.name == target_name)
            .map(|quest| quest.id.clone())
            .or_else(|| {
                game.catalog
                    .events
                    .iter()
                    .find(|event| event.id == target_id && !event.quest_id.is_empty())
                    .map(|event| event.quest_id.clone())
            })
            .unwrap_or(target_id);
    }
    let initial_money = sponsor_number(agreement, "initial_money");
    let monthly_payment = sponsor_number(agreement, "monthly_payment");
    let entry_fees = sponsor_bool(agreement, "entry_fees");
    let maintenance = sponsor_bool(agreement, "maintenance");
    let repair_coverage = if maintenance {
        agreement
            .get("repair_value")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
            .max(0.0)
    } else {
        0.0
    };
    let car = sponsor_bool(agreement, "car");
    let gear = sponsor_bool(agreement, "gear");
    let result_bonus = sponsor_number(agreement, "result_bonus");
    let dnf_penalty = sponsor_number(agreement, "dnf_penalty");
    let evaluation_races = agreement
        .get("evaluation_races")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default() as u32;
    let renewal_top_position = agreement
        .get("renewal_top_position")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default() as u32;
    let car_value = agreement
        .get("car_object_id")
        .and_then(serde_json::Value::as_str)
        .and_then(|car_id| {
            game.catalog.objects.iter().find(|object| {
                object.id == car_id && object.object_type.eq_ignore_ascii_case("vehicle")
            })
        })
        .map(|car| car.price.max(0.0));
    let dnf_penalty = match car_value {
        Some(value) => dnf_penalty.min(value / 2.0),
        None => dnf_penalty,
    };
    let starts_day = sponsor_contract_start_day(game, &contract_scope, &target_id);
    if starts_day <= game.current_day {
        adjust_characteristic(game, "budget", initial_money);
        award_sponsor_charisma(game, initial_money);
    }

    let requested_car_id = agreement
        .get("car_object_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let mut car_object_id = String::new();
    if car {
        car_object_id = game
            .catalog
            .objects
            .iter()
            .find(|object| {
                object.object_type.eq_ignore_ascii_case("vehicle") && object.id == requested_car_id
            })
            .or_else(|| {
                game.catalog
                    .objects
                    .iter()
                    .find(|object| object.object_type.eq_ignore_ascii_case("vehicle"))
            })
            .map(|object| object.id.clone())
            .unwrap_or_default();
        if !car_object_id.is_empty() {
            if let Some(definition) = game
                .catalog
                .objects
                .iter()
                .find(|object| object.id == car_object_id)
                .cloned()
            {
                let expires_day =
                    sponsor_contract_expiry(game, &contract_scope, &target_id, starts_day);
                let mut loaned = build_owned_object(&definition, game, true, expires_day);
                loaned.unavailable_until_day = starts_day;
                game.player.inventory.push(loaned);
            }
            grant_sponsored_vehicle_prerequisites(game, &car_object_id, starts_day);
        }
    }
    let expires_day = sponsor_contract_expiry(game, &contract_scope, &target_id, starts_day);
    let contract = SponsorContract {
        id: format!(
            "sponsor_contract_{}_{}",
            game.current_day,
            game.sponsor_contracts.len() + 1
        ),
        sponsor_id,
        sponsor_name: sponsor_name.clone(),
        sponsor_tier,
        scope: contract_scope.clone(),
        race_tier: agreement
            .get("race_tier")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        target_id,
        target_name: target_name.clone(),
        signed_day: game.current_day,
        starts_day,
        expires_day,
        initial_money: if starts_day > game.current_day {
            initial_money
        } else {
            0.0
        },
        monthly_payment,
        entry_fees,
        maintenance,
        repair_coverage,
        car,
        car_object_id,
        gear,
        result_bonus,
        dnf_penalty,
        last_payment_day: game.current_day,
        evaluation_races,
        renewal_top_position,
        last_review_day: 0,
        progression_edge_id: agreement
            .get("progression_edge_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        manager_promise_id: agreement
            .get("manager_promise_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        evaluation_races_completed: 0,
    };
    game.sponsor_contracts.push(contract);
    game.pending_alerts.push(GameAlert {
        id: format!(
            "sponsor_signed_{}_{}",
            game.current_day,
            game.sponsor_contracts.len()
        ),
        title: "Sponsor agreement signed".into(),
        message: format!(
            "{} agreement signed for {}. Negotiation cost {:.0} stamina; initial payment {:.0}{}.",
            sponsor_name,
            scope,
            stamina_cost,
            initial_money,
            if starts_day > game.current_day {
                let day_of_year = ((starts_day - 1) % game.days_per_year) + 1;
                format!(
                    "; benefits begin on {}",
                    format_calendar_day(&game.catalog, day_of_year)
                )
            } else {
                String::new()
            }
        ),
    });
    Ok(())
}

fn award_sponsor_charisma(game: &mut GameState, sponsor_value: f64) {
    let per_thousand = config_f64(&game.catalog, "sponsor_charisma_per_1000", 0.2).max(0.0);
    let reward = (sponsor_value / 1000.0 * per_thousand).max(1.0);
    adjust_characteristic(game, "charisma", reward);
}

fn enrich_sponsor_negotiation_state(
    state: &mut serde_json::Value,
    game: &GameState,
    selected_target: &str,
    selected_target_id: &str,
    selected_car_id: &str,
) {
    let selected_car = if selected_car_id.trim().is_empty() {
        "No car included".to_string()
    } else {
        game.catalog
            .objects
            .iter()
            .find(|object| object.id == selected_car_id)
            .map(|object| object.name.clone())
            .unwrap_or_else(|| "No car included".to_string())
    };
    let scope = state
        .get("scope")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("race");
    let target_options: Vec<serde_json::Value> = if scope.eq_ignore_ascii_case("championship") {
        game.catalog
            .quests
            .iter()
            .map(|quest| serde_json::json!({ "id": quest.id, "name": quest.name }))
            .collect()
    } else if scope.eq_ignore_ascii_case("year") || scope.eq_ignore_ascii_case("career") {
        Vec::new()
    } else {
        game.catalog
            .events
            .iter()
            .filter(|event| !event.event_type.eq_ignore_ascii_case("sponsor"))
            .map(|event| serde_json::json!({ "id": event.id, "name": event.name }))
            .collect()
    };
    let target_id = if !selected_target_id.trim().is_empty() {
        Some(selected_target_id.trim().to_string())
    } else if scope.eq_ignore_ascii_case("championship") {
        game.catalog
            .quests
            .iter()
            .find(|quest| quest.name == selected_target || quest.id == selected_target)
            .map(|quest| quest.id.clone())
    } else {
        game.catalog
            .events
            .iter()
            .find(|event| event.name == selected_target || event.id == selected_target)
            .map(|event| event.id.clone())
    };
    let target_championship_id = target_id.as_deref().and_then(|id| {
        game.catalog
            .quests
            .iter()
            .find(|quest| quest.id == id)
            .map(|quest| quest.id.as_str())
    });
    let required_vehicle_ids: std::collections::HashSet<&str> = game
        .catalog
        .events
        .iter()
        .filter(|event| {
            if let Some(championship_id) = target_championship_id {
                event.quest_id == championship_id
            } else if scope.eq_ignore_ascii_case("year") || scope.eq_ignore_ascii_case("career") {
                false
            } else {
                target_id.as_deref().is_some_and(|id| event.id == id)
            }
        })
        .flat_map(|event| event.required_object_ids.split(';'))
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .collect();
    let vehicle_options: Vec<serde_json::Value> = if target_id.is_none() {
        Vec::new()
    } else {
        game.catalog
            .objects
            .iter()
            .filter(|object| {
                object.object_type.eq_ignore_ascii_case("vehicle")
                    && (required_vehicle_ids.is_empty()
                        || required_vehicle_ids.contains(object.id.as_str()))
            })
            .map(|object| {
                serde_json::json!({
                    "id": object.id,
                    "name": object.name,
                    "price": object.price,
                })
            })
            .collect()
    };
    let supplied_car_id = state
        .get("supplied_car_object_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let vehicle_options = if supplied_car_id.is_empty() {
        vehicle_options
    } else {
        vehicle_options
            .into_iter()
            .filter(|option| {
                option.get("id").and_then(serde_json::Value::as_str)
                    == Some(supplied_car_id.as_str())
            })
            .collect()
    };
    let applies_next_year = scope.eq_ignore_ascii_case("year")
        || scope.eq_ignore_ascii_case("career")
        || (scope.eq_ignore_ascii_case("championship")
            && target_id.as_deref().is_some_and(|id| {
                let day = (game.current_day.saturating_sub(1) % game.days_per_year) + 1;
                game.catalog
                    .events
                    .iter()
                    .any(|event| event.quest_id == id && event.day_of_year <= day)
            }));
    let activation_day = if applies_next_year {
        ((game.current_day.saturating_sub(1) / game.days_per_year) + 1)
            .saturating_mul(game.days_per_year)
            .saturating_add(1)
    } else {
        game.current_day
    };
    if let Some(object) = state.as_object_mut() {
        object.insert(
            "target_options".into(),
            serde_json::Value::Array(target_options),
        );
        object.insert(
            "vehicle_options".into(),
            serde_json::Value::Array(vehicle_options),
        );
        object.insert(
            "selected_target".into(),
            serde_json::Value::String(selected_target.to_string()),
        );
        object.insert(
            "selected_car".into(),
            serde_json::Value::String(selected_car),
        );
        object.insert(
            "applies_next_year".into(),
            serde_json::Value::Bool(applies_next_year),
        );
        object.insert(
            "activation_day".into(),
            serde_json::Value::Number(activation_day.into()),
        );
    }
}

/// Resolve the championship's pinned programme sponsor for manager-arranged
/// offers. Returns the sponsor id only when the player currently satisfies the
/// sponsor's basic access rules; otherwise the negotiation falls back to a
/// random eligible sponsor.
fn resolve_pinned_programme_sponsor(
    game: &GameState,
    sponsor_quest_id: &str,
    race_tier: &str,
    xp: f64,
    manager_level: u32,
) -> Option<String> {
    let target = sponsor_quest_id.trim();
    if target.is_empty() {
        return None;
    }
    let path = PathBuf::from(&game.dataset_path).join("sponsors.csv");
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(&path)
        .ok()?;
    let headers = reader.headers().ok()?.clone();
    for record in reader.records() {
        let Ok(record) = record else { continue };
        let value = |key: &str| {
            headers
                .iter()
                .position(|header| header == key)
                .and_then(|index| record.get(index))
                .unwrap_or("")
                .trim()
                .to_string()
        };
        if value("target_championship_id") != target {
            continue;
        }
        let tier_level = match value("tier").as_str() {
            "regional" => 1,
            "national" => 2,
            "continental" => 3,
            "world" => 4,
            _ => 0,
        };
        let max_tier = if manager_level <= 1 {
            1
        } else if manager_level == 2 {
            2
        } else {
            4
        };
        if tier_level > max_tier {
            continue;
        }
        if xp < value("minimum_xp").parse::<f64>().unwrap_or(0.0) {
            continue;
        }
        if !value("interested_race_tiers")
            .split(';')
            .any(|tier| tier.trim().eq_ignore_ascii_case(race_tier))
        {
            continue;
        }
        if value("requires_manager").eq_ignore_ascii_case("true") && manager_level == 0 {
            continue;
        }
        let required_license_id = value("required_license_id");
        if !required_license_id.is_empty() {
            let required_level = game
                .catalog
                .objects
                .iter()
                .find(|object| object.id == required_license_id)
                .map(|object| object.license_level)
                .unwrap_or(0);
            let highest_owned_level = game
                .player
                .inventory
                .iter()
                .filter(|object| object.license_level > 0)
                .map(|object| object.license_level)
                .max()
                .unwrap_or(0);
            if required_level > 0 && highest_owned_level < required_level {
                continue;
            }
        }
        return Some(value("id"));
    }
    None
}

#[tauri::command]
fn open_sponsor_negotiation(
    event_id: String,
    sponsor_id: Option<String>,
    approach: String,
    race_tier: Option<String>,
    scope_override: Option<String>,
    target_id_override: Option<String>,
    target_name_override: Option<String>,
    state: State<'_, AppState>,
    plugin_state: State<'_, SponsorNegotiationProcessState>,
) -> Result<SponsorNegotiationStart, String> {
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let mut active_process = plugin_state.0.lock().map_err(|e| e.to_string())?;
    if active_process.is_some() {
        return Err("A sponsor negotiation is already in progress".into());
    }

    let podiums = game
        .event_history
        .iter()
        .filter(|history| history.player_position > 0 && history.player_position <= 3)
        .count() as u32;
    let poles = game
        .event_history
        .iter()
        .filter(|history| history.pole_position)
        .count() as u32;
    let victories = game
        .event_history
        .iter()
        .filter(|history| history.player_position == 1)
        .count() as u32;
    let championship_win_levels = game
        .achievement_history
        .iter()
        .filter(|record| record.win)
        .map(|record| record.level.to_string())
        .collect::<Vec<_>>();
    let championships_won = championship_win_levels.len() as u32;
    let completed_races = game
        .event_history
        .iter()
        .filter(|history| history.player_position > 0)
        .count() as u32;
    let dnfs = game
        .event_history
        .iter()
        .filter(|history| {
            history.result.eq_ignore_ascii_case("DNF") || history.player_position == 0
        })
        .count() as u32;
    let xp = characteristic_value(&game, "xp");
    let license_level = game
        .player
        .inventory
        .iter()
        .filter(|object| object.license_level > 0)
        .map(|object| object.license_level)
        .max()
        .unwrap_or(0);
    let minimum_xp = sponsor_id
        .as_deref()
        .and_then(|requested| {
            let path = PathBuf::from(&game.dataset_path).join("sponsors.csv");
            let mut reader = csv::ReaderBuilder::new()
                .trim(csv::Trim::All)
                .from_path(path)
                .ok()?;
            let headers = reader.headers().ok()?.clone();
            reader.records().filter_map(Result::ok).find_map(|record| {
                let value = |key: &str| {
                    headers
                        .iter()
                        .position(|header| header == key)
                        .and_then(|index| record.get(index))
                        .unwrap_or("")
                        .trim()
                };
                (value("id").eq_ignore_ascii_case(requested)
                    || value("name").eq_ignore_ascii_case(requested))
                .then(|| value("minimum_xp").parse::<f64>().unwrap_or(0.0))
            })
        })
        .unwrap_or(0.0);
    if xp < minimum_xp {
        return Err(format!(
            "This sponsor requires at least {:.0} XP. You currently have {:.0} XP.",
            minimum_xp, xp
        ));
    }
    if let Some(requested_sponsor_id) = sponsor_id.as_deref() {
        let required_license_id = {
            let path = PathBuf::from(&game.dataset_path).join("sponsors.csv");
            let mut reader = csv::ReaderBuilder::new()
                .trim(csv::Trim::All)
                .from_path(path)
                .map_err(|error| format!("Cannot read sponsors.csv: {error}"))?;
            let headers = reader
                .headers()
                .map_err(|error| format!("Cannot read sponsors.csv headers: {error}"))?
                .clone();
            reader
                .records()
                .filter_map(Result::ok)
                .find_map(|record| {
                    let value = |key: &str| {
                        headers
                            .iter()
                            .position(|header| header == key)
                            .and_then(|index| record.get(index))
                            .unwrap_or("")
                            .trim()
                    };
                    (value("id").eq_ignore_ascii_case(requested_sponsor_id)
                        || value("name").eq_ignore_ascii_case(requested_sponsor_id))
                    .then(|| value("required_license_id").to_string())
                })
                .unwrap_or_default()
        };
        if !required_license_id.is_empty() {
            let required_level = game
                .catalog
                .objects
                .iter()
                .find(|object| object.id == required_license_id)
                .map(|object| object.license_level)
                .unwrap_or(0);
            let highest_owned_level = game
                .player
                .inventory
                .iter()
                .filter(|object| object.license_level > 0)
                .map(|object| object.license_level)
                .max()
                .unwrap_or(0);
            if required_level > 0 && highest_owned_level < required_level {
                return Err(format!(
                    "This sponsor requires the {}.",
                    game.catalog
                        .objects
                        .iter()
                        .find(|object| object.id == required_license_id)
                        .map(|object| object.name.as_str())
                        .unwrap_or(required_license_id.as_str())
                ));
            }
        }
    }
    let plugin_path = PathBuf::from(&game.dataset_path).join("plugins/sponsor_negotiator.py");
    if !plugin_path.is_file() {
        return Err(format!(
            "Sponsor negotiation plugin was not found at '{}'",
            plugin_path.display()
        ));
    }
    let python = plugin_python_command();
    let default_scope = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == event_id && event.event_type.eq_ignore_ascii_case("sponsor"))
        .map(|event| {
            if event.payout_freq_unit.eq_ignore_ascii_case("year") {
                "season"
            } else {
                "season"
            }
        })
        .unwrap_or("race");
    let scope = scope_override
        .as_deref()
        .filter(|value| matches!(*value, "race" | "season" | "career"))
        .unwrap_or(default_scope);
    // The negotiation plugin models the merged scope as a year-long deal.
    let plugin_scope = if scope == "season" { "year" } else { scope };
    let default_race_tier = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == event_id)
        .and_then(|event| {
            // Sponsor activities describe the championship they fund through
            // sponsor_quest_id; their own quest_id is a generic shared quest.
            let tier_quest_id = if event.sponsor_quest_id.trim().is_empty() {
                event.quest_id.as_str()
            } else {
                event.sponsor_quest_id.trim()
            };
            game.catalog
                .quests
                .iter()
                .find(|quest| quest.id == tier_quest_id)
                .map(|quest| match quest.level {
                    0 | 1 => "local",
                    2 => "regional",
                    3 => "national",
                    4 => "continental",
                    _ => "world",
                })
        })
        .unwrap_or("local");
    let race_tier = race_tier
        .as_deref()
        .filter(|value| {
            matches!(
                *value,
                "local" | "regional" | "national" | "continental" | "world"
            )
        })
        .unwrap_or(default_race_tier);
    let default_target_id = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == event_id)
        .map(|event| {
            let sponsor_target = event.sponsor_quest_id.trim();
            if !sponsor_target.is_empty() {
                sponsor_target.to_string()
            } else if scope == "championship" || scope == "season" {
                event.quest_id.clone()
            } else {
                event.id.clone()
            }
        })
        .unwrap_or_default();
    let target_id = target_id_override
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(default_target_id);
    let default_target_name = if game
        .catalog
        .quests
        .iter()
        .any(|quest| quest.id == target_id)
    {
        game.catalog
            .quests
            .iter()
            .find(|quest| quest.id == target_id)
            .map(|quest| quest.name.clone())
            .unwrap_or_default()
    } else {
        game.catalog
            .events
            .iter()
            .find(|event| event.id == target_id)
            .map(|event| event.name.clone())
            .unwrap_or_default()
    };
    let target_name = target_name_override
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(default_target_name);
    if scope == "championship" || scope == "season" {
        // Private manufacturer tests are invitation-only races, not
        // sponsorable properties.
        let invitation_ids: HashSet<&str> = game
            .catalog
            .objects
            .iter()
            .filter(|object| object.object_type.eq_ignore_ascii_case("invitation"))
            .map(|object| object.id.as_str())
            .collect();
        let is_private_test = game
            .catalog
            .events
            .iter()
            .filter(|event| event.quest_id == target_id)
            .any(|event| {
                event
                    .required_object_ids
                    .split(';')
                    .map(str::trim)
                    .any(|id| invitation_ids.contains(id))
            });
        if is_private_test {
            return Err("Private test events cannot be sponsored.".into());
        }
    }
    let stamina_cost = 8.0 + (roll(&mut game) * 9.0).floor();
    require_resource(
        &game,
        "stamina",
        stamina_cost,
        "attempt sponsor negotiations",
    )?;
    adjust_characteristic(&mut game, "stamina", -stamina_cost);
    let active_manager_level = manager_level(&game);
    let mut requested_sponsor = sponsor_id.clone().filter(|value| !value.trim().is_empty());
    let mut pinned_sponsor = false;
    if requested_sponsor.is_none() && approach.eq_ignore_ascii_case("proposal") {
        // Manager-arranged offers pin the championship's programme sponsor so
        // reopening the same offer always shows the same business.
        let sponsor_quest_id = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == event_id)
            .map(|event| event.sponsor_quest_id.trim().to_string())
            .unwrap_or_default();
        if let Some(pinned) = resolve_pinned_programme_sponsor(
            &game,
            &sponsor_quest_id,
            race_tier,
            xp,
            active_manager_level,
        ) {
            eprintln!("[sponsor-negotiator] pinned programme sponsor {}", pinned);
            requested_sponsor = Some(pinned);
            pinned_sponsor = true;
        }
    }
    let sponsor_label = requested_sponsor
        .clone()
        .unwrap_or_else(|| "random".to_string());
    let negotiation_seed = if approach.eq_ignore_ascii_case("proposal") {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        game.dataset_path.hash(&mut hasher);
        event_id.hash(&mut hasher);
        target_id.hash(&mut hasher);
        Some(hasher.finish())
    } else {
        None
    };
    let mut fell_back_to_random = false;
    let (mut process, mut initial_state) = loop {
        let mut command = Command::new(&python);
        command
            .arg(&plugin_path)
            .arg("--json")
            .arg("--interactive")
            .args([
                "--dataset-path",
                &game.dataset_path,
                "--approach",
                if approach.eq_ignore_ascii_case("proposal") {
                    "proposal"
                } else {
                    "cold_call"
                },
                "--race-tier",
                race_tier,
                "--scope",
                plugin_scope,
                "--target-id",
                &target_id,
                "--target-name",
                &target_name,
                "--exp",
                &xp.to_string(),
                "--license-level",
                &license_level.to_string(),
                "--results",
                &game.event_history.len().to_string(),
                "--podiums",
                &podiums.to_string(),
                "--wins",
                &victories.to_string(),
                "--championships-won",
                &championships_won.to_string(),
                "--championship-win-levels",
                &championship_win_levels.join(","),
                "--completed-races",
                &completed_races.to_string(),
                "--dnfs",
                &dnfs.to_string(),
                "--poles",
                &poles.to_string(),
            ]);
        let feeder_results =
            serde_json::to_string(&winning_car_results(&game)).unwrap_or_else(|_| "[]".to_string());
        command.args(["--feeder-results", &feeder_results]);
        if let Some(id) = requested_sponsor
            .as_deref()
            .filter(|_| !fell_back_to_random)
        {
            command.args(["--sponsor", id]);
        }
        if let Some(seed) = negotiation_seed {
            command.args(["--seed", &seed.to_string()]);
        }
        if let (true, Some(scope_penalty)) = (
            active_manager_level > 0,
            manager_scope_penalty_for_target(&game, scope, &target_id),
        ) {
            command.args([
                "--has-agent",
                "--agent-level",
                &active_manager_level.to_string(),
                "--scope-penalty",
                &scope_penalty.to_string(),
            ]);
        }
        let mut child = match command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                return Err(format!(
                    "Could not start sponsor negotiation plugin with '{python}': {error}"
                ));
            }
        };
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Sponsor negotiation plugin stdin was unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Sponsor negotiation plugin stdout was unavailable".to_string())?;
        let mut attempt = SponsorNegotiationProcess {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            event_id: event_id.clone(),
            target_id: target_id.clone(),
            target_name: target_name.clone(),
            car_object_id: String::new(),
            stamina_cost,
        };
        let mut line = String::new();
        attempt
            .stdout
            .read_line(&mut line)
            .map_err(|error| format!("Could not read sponsor negotiation state: {error}"))?;
        if line.trim().is_empty() {
            let _ = attempt.child.kill();
            return Err("Sponsor negotiation plugin returned no initial state".into());
        }
        let parsed: serde_json::Value = serde_json::from_str(line.trim())
            .map_err(|error| format!("Invalid sponsor negotiation state: {error}"))?;
        if parsed.get("status").and_then(serde_json::Value::as_str) == Some("ERROR") {
            let message = parsed
                .get("error")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown sponsor negotiation error")
                .to_string();
            let _ = attempt.child.kill();
            if pinned_sponsor && !fell_back_to_random {
                eprintln!(
                    "[sponsor-negotiator-plugin] pinned sponsor rejected ({}); retrying with an eligible sponsor",
                    message
                );
                fell_back_to_random = true;
                continue;
            }
            eprintln!(
                "[sponsor-negotiator-plugin] negotiation rejected: {}",
                message
            );
            return Err(message);
        }
        break (attempt, parsed);
    };
    if let Some(car_id) = initial_state
        .get("supplied_car_object_id")
        .and_then(serde_json::Value::as_str)
    {
        process.car_object_id = car_id.trim().to_string();
    }
    enrich_sponsor_negotiation_state(
        &mut initial_state,
        &game,
        &target_name,
        &process.target_id,
        &process.car_object_id,
    );
    *active_process = Some(process);
    eprintln!(
        "[sponsor-negotiator-plugin] started sponsor={} scope={} race_tier={} manager_level={}",
        sponsor_label, scope, race_tier, active_manager_level
    );
    Ok(SponsorNegotiationStart {
        state: initial_state,
        game_state: game.clone(),
    })
}

#[tauri::command]
fn sponsor_negotiation_action(
    action: serde_json::Value,
    state: State<'_, AppState>,
    plugin_state: State<'_, SponsorNegotiationProcessState>,
) -> Result<SponsorNegotiationActionResult, String> {
    let mut process_guard = plugin_state.0.lock().map_err(|e| e.to_string())?;
    let process = process_guard
        .as_mut()
        .ok_or_else(|| "No sponsor negotiation is in progress".to_string())?;
    let mut plugin_action = action;
    let action_name = plugin_action
        .get("action")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    if action_name == "select_target" {
        if let Some(target_name) = plugin_action
            .get("target_name")
            .and_then(serde_json::Value::as_str)
        {
            process.target_name = target_name.to_string();
        }
        process.car_object_id.clear();
    } else if action_name == "new_session" {
        process.target_name.clear();
        process.car_object_id.clear();
    }
    if let Some(car_object_id) = plugin_action
        .get("car_object_id")
        .and_then(serde_json::Value::as_str)
    {
        process.car_object_id = car_object_id.to_string();
        let car_value = state
            .0
            .lock()
            .map_err(|error| error.to_string())?
            .catalog
            .objects
            .iter()
            .find(|object| object.id == car_object_id)
            .map(|object| object.price);
        if let Some(car) = car_value {
            plugin_action["car_value"] = serde_json::Value::from(car);
        }
    }
    if !action_name.is_empty() {
        plugin_action["action_id"] = serde_json::Value::String(action_name.clone());
    }
    if action_name == "counter_proposal" {
        eprintln!(
            "[sponsor-negotiator] counter proposal payload: {}",
            plugin_action
        );
    }
    let request = serde_json::to_string(&plugin_action)
        .map_err(|error| format!("Invalid sponsor negotiation action: {error}"))?;
    process
        .stdin
        .write_all(request.as_bytes())
        .and_then(|_| process.stdin.write_all(b"\n"))
        .and_then(|_| process.stdin.flush())
        .map_err(|error| format!("Could not send sponsor negotiation action: {error}"))?;
    let mut line = String::new();
    process
        .stdout
        .read_line(&mut line)
        .map_err(|error| format!("Could not read sponsor negotiation response: {error}"))?;
    if line.trim().is_empty() {
        return Err("Sponsor negotiation plugin returned no response".into());
    }
    let mut response: serde_json::Value = serde_json::from_str(line.trim())
        .map_err(|error| format!("Invalid sponsor negotiation response: {error}"))?;
    if response.get("status").and_then(serde_json::Value::as_str) == Some("ERROR") {
        return Err(response
            .get("error")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Sponsor negotiation action failed")
            .to_string());
    }
    eprintln!(
        "[sponsor-negotiator-plugin] status={} log={}",
        response
            .get("status")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("UNKNOWN"),
        response
            .get("final_log")
            .or_else(|| response.get("last_action_log"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
    );
    if matches!(
        action_name.as_str(),
        "new_session" | "select_target" | "select_sponsor"
    ) {
        process.car_object_id = response
            .get("supplied_car_object_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
    }
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let selected_target = process.target_name.clone();
    enrich_sponsor_negotiation_state(
        &mut response,
        &game,
        &selected_target,
        &process.target_id,
        &process.car_object_id,
    );
    let terminal_status = matches!(
        response.get("status").and_then(serde_json::Value::as_str),
        Some("SIGNED") | Some("REJECTED") | Some("BANNED")
    );
    if terminal_status {
        consume_manager_sponsor_offer(&mut game, &process.event_id);
    }
    if response.get("status").and_then(serde_json::Value::as_str) == Some("SIGNED") {
        let mut agreement = response
            .get("agreement")
            .cloned()
            .ok_or_else(|| "Sponsor negotiation signed without an agreement".to_string())?;
        if let Some(agreement_object) = agreement.as_object_mut() {
            agreement_object.insert(
                "target_id".into(),
                serde_json::Value::String(process.target_id.clone()),
            );
            agreement_object.insert(
                "target_name".into(),
                serde_json::Value::String(process.target_name.clone()),
            );
            agreement_object.insert(
                "car_object_id".into(),
                serde_json::Value::String(process.car_object_id.clone()),
            );
            agreement_object.insert(
                "car".into(),
                serde_json::Value::Bool(!process.car_object_id.is_empty()),
            );
            if let Some(promise) = game.manager_promises.iter().find(|promise| {
                promise.sponsor_event_id == process.event_id
                    && promise.target_id == process.target_id
            }) {
                agreement_object.insert(
                    "progression_edge_id".into(),
                    serde_json::Value::String(promise.edge_id.clone()),
                );
                agreement_object.insert(
                    "manager_promise_id".into(),
                    serde_json::Value::String(promise.id.clone()),
                );
            }
        }
        let stamina_cost = process.stamina_cost;
        apply_sponsor_agreement(&mut game, &agreement, stamina_cost)?;
    }
    if terminal_status {
        if let Some(process) = process_guard.take() {
            let mut child = process.child;
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    Ok(SponsorNegotiationActionResult {
        state: response,
        game_state: game.clone(),
    })
}

#[tauri::command]
fn close_sponsor_negotiation(
    plugin_state: State<'_, SponsorNegotiationProcessState>,
) -> Result<(), String> {
    let mut process_guard = plugin_state.0.lock().map_err(|e| e.to_string())?;
    if let Some(process) = process_guard.take() {
        let mut child = process.child;
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
struct SponsorListItem {
    id: String,
    name: String,
    tier: String,
    interested_race_tiers: Vec<String>,
    preferred_categories: Vec<String>,
    base_cash: f64,
    monthly_payment: f64,
    repair_value: f64,
    brand: String,
    minimum_xp: f64,
    required_license_id: String,
    requires_manager: bool,
    feeder_win_required: bool,
    maximum_feeder_level: i64,
    feeder_championship_id: String,
    feeder_car_object_id: String,
    feeder_position_car_object_ids: String,
    target_championship_id: String,
    target_car_object_id: String,
    renewal_top_position: i64,
    logo_image_path: String,
}

#[tauri::command]
fn list_sponsors(state: State<'_, AppState>) -> Result<Vec<SponsorListItem>, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    let path = PathBuf::from(&game.dataset_path).join("sponsors.csv");
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(&path)
        .map_err(|error| format!("Cannot read sponsors.csv: {error}"))?;
    let headers = reader
        .headers()
        .map_err(|error| format!("Cannot read sponsors.csv headers: {error}"))?
        .clone();
    let mut sponsors = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|error| format!("Cannot parse sponsors.csv: {error}"))?;
        let value = |key: &str| {
            headers
                .iter()
                .position(|header| header == key)
                .and_then(|index| record.get(index))
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let split = |key: &str| {
            value(key)
                .split(';')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(String::from)
                .collect()
        };
        sponsors.push(SponsorListItem {
            id: value("id"),
            name: value("name"),
            tier: value("tier"),
            interested_race_tiers: split("interested_race_tiers"),
            preferred_categories: split("preferred_categories"),
            base_cash: value("base_cash").parse().unwrap_or(0.0),
            monthly_payment: value("monthly_payment").parse().unwrap_or(0.0),
            repair_value: value("repair_value").parse().unwrap_or(0.0),
            brand: value("brand"),
            minimum_xp: value("minimum_xp").parse().unwrap_or(0.0),
            required_license_id: value("required_license_id"),
            requires_manager: parse_bool(&value("requires_manager")),
            feeder_win_required: parse_bool(&value("feeder_win_required")),
            maximum_feeder_level: value("maximum_feeder_level").parse().unwrap_or_default(),
            feeder_championship_id: value("feeder_championship_id"),
            feeder_car_object_id: value("feeder_car_object_id"),
            feeder_position_car_object_ids: value("feeder_position_car_object_ids"),
            target_championship_id: value("target_championship_id"),
            target_car_object_id: value("target_car_object_id"),
            renewal_top_position: value("renewal_top_position").parse().unwrap_or_default(),
            logo_image_path: value("logo_image_path"),
        });
    }

    Ok(sponsors)
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://"))
        || url[lower.find("://").unwrap_or(0) + 3..].trim().is_empty()
    {
        return Err("Only http and https URLs can be opened".into());
    }

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        command.arg(&url);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg(&url);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(&url);
        command
    };

    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Unable to open URL in the system browser: {error}"))
}

#[derive(Debug, Clone, Serialize)]
struct RequirementPathCheck {
    path: String,
    exists: bool,
}

#[tauri::command]
fn check_gtr2_requirement_paths(
    gtr2_installation_folder: String,
    paths: Vec<String>,
) -> Result<Vec<RequirementPathCheck>, String> {
    let base = PathBuf::from(gtr2_installation_folder.trim());
    if base.as_os_str().is_empty() {
        return Err("GTR2 installation folder is not configured".into());
    }
    if !base.is_dir() {
        return Err("GTR2 installation folder is not a directory".into());
    }

    paths
        .into_iter()
        .map(|path| {
            let relative = Path::new(&path);
            if relative.is_absolute()
                || relative
                    .components()
                    .any(|component| matches!(component, std::path::Component::ParentDir))
            {
                return Err(format!(
                    "Requirement path must stay inside the GTR2 folder: {path}"
                ));
            }
            Ok(RequirementPathCheck {
                exists: base.join(relative).is_file(),
                path,
            })
        })
        .collect()
}

fn resolve_event_result(
    game: &mut GameState,
    entry_id: String,
    result: String,
    damage_type: String,
    player_position: Option<u32>,
    competitors: Vec<ChampionshipCompetitor>,
    plugin_response: Option<RaceResultsPluginResponse>,
    pole_position: bool,
    approach: &str,
) -> Result<EventResult, String> {
    let mut staged = game.clone();
    let resolved = resolve_event_result_in_place(
        &mut staged,
        entry_id,
        result,
        damage_type,
        player_position,
        competitors,
        plugin_response,
        pole_position,
        approach,
    )?;
    *game = staged;
    Ok(resolved)
}

fn resolve_event_result_in_place(
    game: &mut GameState,
    entry_id: String,
    result: String,
    damage_type: String,
    player_position: Option<u32>,
    competitors: Vec<ChampionshipCompetitor>,
    plugin_response: Option<RaceResultsPluginResponse>,
    pole_position: bool,
    approach: &str,
) -> Result<EventResult, String> {
    let result = result.trim().to_string();
    let damage_type = damage_type.trim().to_string();
    let approach = match normalized(approach).as_str() {
        "conserve" | "safe" => "conserve",
        "push" | "aggressive" => "push",
        _ => "balanced",
    };
    if result.is_empty() {
        return Err("Enter an event result before submitting".into());
    }
    let entry_index = game
        .pending_events
        .iter()
        .position(|entry| entry.id == entry_id)
        .ok_or_else(|| "Pending event entry not found".to_string())?;
    let entry = game.pending_events[entry_index].clone();
    let event = game
        .catalog
        .events
        .iter()
        .find(|event| event.id == entry.event_id)
        .cloned()
        .ok_or_else(|| "Event not found in catalog".to_string())?;
    let plugin_response = if event.tags.split(';').any(|tag| normalized(tag) == "race") {
        Some(plugin_response.unwrap_or(run_race_results_plugin(
            game,
            &event,
            &result,
            player_position,
            &competitors,
            false,
            false,
        )?))
    } else {
        None
    };
    if let Some(response) = plugin_response.as_ref() {
        let driver_name = response.driver_name.trim();
        if !driver_name.is_empty() {
            let mut config = read_app_config_file();
            if !config
                .driver_names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(driver_name))
            {
                config.driver_names.push(driver_name.to_string());
                write_app_config_file(&config)?;
            }
        }
    }
    let (
        result,
        player_position,
        competitors,
        mut championship_standings,
        damage_type,
        pole_position,
    ) = if let Some(response) = plugin_response {
        (
            response.result,
            Some(response.player_position).filter(|position| *position > 0),
            response.competitors,
            response.standings,
            response.damage_type,
            response.pole_position || pole_position,
        )
    } else {
        (
            result,
            player_position,
            competitors,
            Vec::new(),
            damage_type,
            false,
        )
    };
    if championship_standings.is_empty() && !event.quest_id.trim().is_empty() {
        championship_standings = calculate_championship_standings(
            game,
            &event.quest_id,
            &event.id,
            player_position,
            &competitors,
            pole_position,
        );
    }
    if !event.quest_id.trim().is_empty() {
        let player_position = player_position.unwrap_or(0);
        let mut positions = std::collections::HashSet::new();
        if player_position > 0 {
            positions.insert(player_position);
        }
        for competitor in &competitors {
            if competitor.name.trim().is_empty() || competitor.position == 0 {
                continue;
            }
            if !positions.insert(competitor.position) {
                return Err(format!(
                    "{} finishing position {} is already assigned",
                    label(&game.catalog, "quest_name", "Quest"),
                    competitor.position
                ));
            }
        }
    }
    let reported_success = if event.resolution_method.eq_ignore_ascii_case("random") {
        let success_probability =
            apply_numeric_modifier_target(game, "event_success_probability", event.success_rate)?;
        roll(game) <= success_probability
    } else {
        matches!(
            normalized(&result).as_str(),
            "success" | "successful" | "win" | "won" | "1" | "yes" | "true"
        )
    };
    let random_outcome = if reported_success {
        game.catalog
            .event_outcomes
            .clone()
            .into_iter()
            .find(|outcome| {
                outcome.event_id == event.id
                    && outcome.outcome_id.eq_ignore_ascii_case("failure")
                    && outcome.probability > 0.0
                    && roll(game)
                        < (outcome.probability
                            * match approach {
                                "conserve" => 0.5,
                                "push" => 1.5,
                                _ => 1.0,
                            })
                        .clamp(0.0, 1.0)
            })
    } else {
        None
    };
    let random_result = if random_outcome.is_none() {
        let tags = event_tags(&event);
        game.catalog
            .event_results
            .clone()
            .into_iter()
            .find(|candidate| {
                (candidate.event_id.trim().is_empty() || candidate.event_id == event.id)
                    && reported_result_matches(&candidate.reported_result, &result)
                    && candidate
                        .event_tags
                        .split(';')
                        .map(str::trim)
                        .filter(|tag| !tag.is_empty())
                        .all(|required| {
                            tags.iter()
                                .any(|actual| normalized(actual) == normalized(required))
                        })
                    && roll(game)
                        < (candidate.probability
                            * match approach {
                                "conserve" => 0.5,
                                "push" => 1.5,
                                _ => 1.0,
                            })
                        .clamp(0.0, 1.0)
            })
    } else {
        None
    };
    let success = reported_success && random_outcome.is_none() && random_result.is_none();
    let final_championship_race = is_final_championship_race(game, &event);
    let final_championship_reward = if success && final_championship_race {
        championship_standings
            .iter()
            .position(|standing| {
                standing.name.eq_ignore_ascii_case("you")
                    || (!game.player.name.trim().is_empty()
                        && standing.name.eq_ignore_ascii_case(game.player.name.trim()))
            })
            .and_then(|position| {
                game.catalog
                    .quests
                    .iter()
                    .find(|quest| quest.id == event.quest_id)
                    .map(|quest| championship_reward(quest, position as u32 + 1))
            })
            .unwrap_or(0.0)
    } else {
        0.0
    };
    let reward = if success {
        event_reward(&event, player_position.unwrap_or(0)) + final_championship_reward
    } else if let Some(outcome) = &random_outcome {
        outcome.reward_pool_delta
    } else {
        random_result
            .as_ref()
            .map(|outcome| outcome.reward_pool_delta)
            .unwrap_or(0.0)
    };
    let reward_multiplier = match approach {
        "conserve" => 0.85,
        "push" => 1.15,
        _ => 1.0,
    };
    let reward = round_calculated_value(
        game,
        (apply_numeric_modifier_target(game, "event_reward", reward)?.max(0.0) * reward_multiplier)
            .max(0.0),
    );
    let race_xp = if event.tags.split(';').any(|tag| normalized(tag) == "race") {
        let race_level = game
            .catalog
            .quests
            .iter()
            .find(|quest| !event.quest_id.trim().is_empty() && quest.id == event.quest_id)
            .map(|quest| quest.level)
            .unwrap_or(0);
        let multiplier = (race_level + 1) as f64;
        multiplier
            + if player_position == Some(1) {
                5.0 * multiplier
            } else {
                0.0
            }
            + if player_position.is_some_and(|position| position <= 3) {
                2.0 * multiplier
            } else {
                0.0
            }
            + if pole_position { 2.0 * multiplier } else { 0.0 }
    } else {
        0.0
    };
    if race_xp > 0.0 {
        adjust_characteristic(game, "xp", race_xp);
    }
    let charisma_reward = if let Some(outcome) = &random_outcome {
        outcome.charisma_reward_delta
    } else if success {
        event.charisma_reward
    } else {
        0.0
    };
    let charisma_reward = round_calculated_value(
        game,
        apply_numeric_modifier_target(game, "event_charisma_reward", charisma_reward)?.max(0.0),
    );
    require_resource(game, "budget", reward, "apply this event reward")?;
    require_resource(
        game,
        "charisma",
        charisma_reward,
        "apply this event characteristic reward",
    )?;
    adjust_characteristic(game, "budget", reward);
    adjust_characteristic(game, "charisma", charisma_reward);
    if let Some(event_result) = &random_result {
        apply_event_effects(game, &event_result.effects)?;
    }
    apply_bound_effects(
        game,
        "event_completed",
        &event.id,
        if success { "success" } else { "failure" },
    )?;
    let sponsor_payment = if !event.quest_id.trim().is_empty() {
        let position = player_position.unwrap_or(0);
        let sponsor_action = game.player.active_events.iter().find_map(|active| {
            let action = game
                .catalog
                .events
                .iter()
                .find(|action| action.id == active.event_id)?;
            (action.event_type.eq_ignore_ascii_case("sponsor")
                && action.sponsor_quest_id == event.quest_id)
                .then_some(action)
        });
        let payment = sponsor_action
            .map(|action| sponsor_payout(action, position))
            .map(|amount| round_calculated_value(game, amount))
            .unwrap_or(0.0);
        require_resource(game, "budget", payment, "apply this sponsor payment")?;
        adjust_characteristic(game, "budget", payment);
        payment
    } else {
        0.0
    };
    let mut sponsor_bonus = 0.0;
    let mut completed_contract_ids = Vec::new();
    for contract in &game.sponsor_contracts {
        if !sponsor_contract_active(game, contract)
            || !sponsor_contract_matches_event(contract, &event)
        {
            continue;
        }
        let amount = if success {
            contract.result_bonus
        } else {
            -contract.dnf_penalty
        };
        sponsor_bonus += round_calculated_value(game, amount.abs()) * amount.signum();
        if contract.scope.eq_ignore_ascii_case("race") {
            completed_contract_ids.push(contract.id.clone());
        }
    }
    if sponsor_bonus != 0.0 {
        adjust_characteristic(game, "budget", sponsor_bonus);
    }
    if !completed_contract_ids.is_empty() {
        game.sponsor_contracts
            .retain(|contract| !completed_contract_ids.iter().any(|id| id == &contract.id));
    }
    let object_type = game
        .player
        .inventory
        .iter()
        .find(|object| object.id == entry.object_id)
        .map(|object| object.object_type.clone())
        .or_else(|| {
            game.catalog
                .objects
                .iter()
                .find(|object| object.id == entry.object_id)
                .map(|object| object.object_type.clone())
        });
    let event_context = TriggerContext {
        trigger_type: "event_completed".into(),
        trigger_ref: event.id.clone(),
        source_type: "event".into(),
        source_id: entry.object_id.clone(),
        outcome: Some(if success { "success" } else { "failure" }.into()),
        tags: event_tags(&event),
        object_type,
        damage_type: Some(damage_type.clone()),
    };
    let current_day = game.current_day;
    if !entry.rented {
        evaluate_cost_rules(game, &event_context, current_day)?;
        mark_event_services_needed(game, &entry.object_id, &event);
    }
    if event.tags.split(';').any(|tag| normalized(tag) == "race") {
        game.last_race_day = Some(current_day);
    }
    let first_race_win = event.tags.split(';').any(|tag| normalized(tag) == "race")
        && success
        && player_position == Some(1)
        && !game.event_history.iter().any(|history| {
            history.player_position == 1
                && game
                    .catalog
                    .events
                    .iter()
                    .find(|candidate| candidate.id == history.event_id)
                    .is_some_and(|candidate| {
                        candidate
                            .tags
                            .split(';')
                            .any(|tag| normalized(tag) == "race")
                    })
        });
    if first_race_win {
        queue_progression_alert(
            game,
            "achievement_first_race_win",
            "First race victory",
            "You won your first race. Championship applications, higher licences, and stronger sponsor opportunities can now become part of your next progression plan.".into(),
        );
    }
    if !event.quest_id.trim().is_empty() {
        game.championship_results.push(ChampionshipResult {
            event_id: event.id.clone(),
            race_day: entry.entered_day,
            player_position: player_position.unwrap_or(0),
            competitors,
            pole_position,
        });
    }
    if final_championship_race {
        let final_championship_position = if player_has_classified_championship_result(
            game,
            &event.quest_id,
            entry.entered_day,
        ) {
            player_championship_position(game, &championship_standings)
        } else {
            None
        };
        if let Some(quest) = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == event.quest_id)
            .cloned()
        {
            complete_championship_season(
                game,
                &quest,
                entry.entered_day,
                &championship_standings,
                final_championship_position,
            );
        }
    }
    game.pending_events.remove(entry_index);
    game.event_history.push(EventHistory {
        id: entry.id,
        event_id: event.id.clone(),
        object_id: entry.object_id,
        entered_day: entry.entered_day,
        result: result.clone(),
        outcome: if success {
            "Success".into()
        } else {
            "Unsuccessful".into()
        },
        reward_awarded: reward,
        charisma_reward_awarded: charisma_reward,
        damage_type: damage_type.clone(),
        player_position: player_position.unwrap_or(0),
        pole_position,
    });
    if event.tags.split(';').any(|tag| normalized(tag) == "race") {
        let mut evaluation_alerts = Vec::new();
        for contract in &mut game.sponsor_contracts {
            if contract.evaluation_races == 0
                || !((contract.starts_day == 0 || current_day >= contract.starts_day)
                    && (contract.expires_day == 0 || current_day < contract.expires_day))
                || !sponsor_contract_matches_event(contract, &event)
            {
                continue;
            }
            contract.evaluation_races_completed =
                contract.evaluation_races_completed.saturating_add(1);
            if contract.evaluation_races_completed >= contract.evaluation_races {
                evaluation_alerts.push(GameAlert {
                    id: format!("sponsor_evaluation_complete_{}_{}", contract.id, current_day),
                    title: "Sponsor evaluation complete".into(),
                    message: format!(
                        "{} evaluation period complete after {} race(s). Review the partnership for renewal, promotion, or termination.",
                        contract.sponsor_name, contract.evaluation_races_completed
                    ),
                });
            }
        }
        game.pending_alerts.extend(evaluation_alerts);
    }
    log_event(
        game,
        format!(
            "Event finished: {} ({}){}",
            event.name,
            result,
            if pole_position {
                " (pole position)"
            } else {
                ""
            }
        ),
    );

    for _ in 0..entry.duration_days {
        advance_one_day(game)?;
    }
    let entry_fee_covered = sponsor_entry_fee_covered(game, &event);
    Ok(EventResult {
        event_name: event.name,
        outcome: if success {
            "Success".into()
        } else {
            "Unsuccessful".into()
        },
        entry_fee_paid: if entry_fee_covered {
            0.0
        } else {
            event.entry_fee
        },
        reward_awarded: reward,
        charisma_reward_awarded: charisma_reward,
        message: if let Some(outcome) = random_outcome {
            if outcome.message.trim().is_empty() {
                format!("The event went wrong: {}.", result)
            } else {
                outcome.message
            }
        } else if let Some(outcome) = random_result {
            if outcome.message.trim().is_empty() {
                format!("The event went wrong: {}.", result)
            } else {
                outcome.message
            }
        } else if success {
            format!(
                "The event was successful: {}. Rewards: {} budget and {} paddock cred{}.",
                result,
                reward,
                charisma_reward,
                format!(
                    "{}{}{}{}",
                    if sponsor_payment > 0.0 {
                        format!("; sponsor payment {}", sponsor_payment)
                    } else {
                        String::new()
                    },
                    if sponsor_bonus != 0.0 {
                        format!("; sponsor adjustment {}", sponsor_bonus)
                    } else {
                        String::new()
                    },
                    if pole_position { "; pole position" } else { "" },
                    match approach {
                        "push" => "; you pushed beyond the safe line",
                        "conserve" => "; you brought it home cleanly",
                        _ => "",
                    }
                )
            )
        } else {
            format!(
                "The event ended without a reward: {}{}{}{}.",
                result,
                if sponsor_payment > 0.0 {
                    format!(" Sponsor payment: {}", sponsor_payment)
                } else {
                    String::new()
                },
                if sponsor_bonus != 0.0 {
                    format!(" Sponsor adjustment: {}", sponsor_bonus)
                } else {
                    String::new()
                },
                match approach {
                    "push" => " You took the aggressive line.",
                    "conserve" => " You limited the damage.",
                    _ => "",
                },
            )
        },
        sponsor_payment,
        sponsor_bonus,
        damage_type,
        championship_standings,
    })
}

#[tauri::command]
fn submit_event_result(
    entry_id: String,
    result: String,
    damage_type: String,
    player_position: Option<u32>,
    competitors: Vec<ChampionshipCompetitor>,
    plugin_response: Option<RaceResultsPluginResponse>,
    pole_position: bool,
    approach: Option<String>,
    state: State<'_, AppState>,
) -> Result<EventResult, String> {
    eprintln!(
        "[race-results] submit entry={} result={} plugin_response={}",
        entry_id,
        result,
        plugin_response.is_some()
    );
    let mut game = state.0.lock().map_err(|e| e.to_string())?;
    let before = game.clone();
    let event_id = game
        .pending_events
        .iter()
        .find(|entry| entry.id == entry_id)
        .map(|entry| entry.event_id.clone())
        .unwrap_or_else(|| entry_id.clone());
    let _requested_approach = approach;
    let approach = "balanced".to_string();
    let action_key = format!(
        "resolve_pending_event:{event_id}:{result}:{}:{approach}",
        player_position.map_or_else(|| "none".into(), |position| position.to_string()),
    );
    let replayable = plugin_response.is_none()
        && damage_type.is_empty()
        && competitors.is_empty()
        && approach.eq_ignore_ascii_case("balanced");
    let resolved = resolve_event_result(
        &mut game,
        entry_id,
        result,
        damage_type,
        player_position,
        competitors,
        plugin_response,
        pole_position,
        &approach,
    )?;
    let after = game.clone();
    record_transition(&state, action_key, &before, &after, replayable, None);
    Ok(resolved)
}

#[tauri::command]
fn edit_championship_result(
    event_id: String,
    race_day: u32,
    player_position: u32,
    competitors: Vec<ChampionshipCompetitor>,
    pole_position: bool,
    state: State<'_, AppState>,
) -> Result<GameState, String> {
    let mut game = state.0.lock().map_err(|error| error.to_string())?;
    let result = game
        .championship_results
        .iter_mut()
        .find(|result| result.event_id == event_id && result.race_day == race_day)
        .ok_or_else(|| "Recorded championship result not found".to_string())?;
    let mut positions = std::collections::HashSet::new();
    if player_position > 0 && !positions.insert(player_position) {
        return Err("Duplicate finishing position".into());
    }
    for competitor in &competitors {
        if competitor.name.trim().is_empty() || competitor.position == 0 {
            continue;
        }
        if !positions.insert(competitor.position) {
            return Err(format!(
                "Finishing position {} is assigned more than once",
                competitor.position
            ));
        }
    }
    result.player_position = player_position;
    result.competitors = competitors;
    result.pole_position = pole_position;
    if let Some(history) = game
        .event_history
        .iter_mut()
        .find(|history| history.event_id == event_id && history.entered_day == race_day)
    {
        history.player_position = player_position;
    }
    Ok(game.clone())
}

#[tauri::command]
fn load_description(
    path: String,
    thumbnails: Option<bool>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    let base = std::path::Path::new(&game.dataset_path);
    let requested = base.join(&path);
    let canonical_base = base
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be read: {}", error))?;
    let canonical_file = requested
        .canonicalize()
        .map_err(|error| format!("Description file cannot be read: {}", error))?;
    if !canonical_file.starts_with(&canonical_base) {
        return Err("Description path must remain inside the dataset folder".into());
    }

    let html = std::fs::read_to_string(&canonical_file)
        .map_err(|error| format!("Description file cannot be read: {}", error))?;
    embed_description_assets(
        &html,
        &canonical_file,
        &canonical_base,
        thumbnails.unwrap_or(false),
    )
}

#[tauri::command]
fn load_dataset_asset(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    let base = Path::new(&game.dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be read: {error}"))?;
    let canonical = base
        .join(path)
        .canonicalize()
        .map_err(|error| format!("Dataset asset cannot be read: {error}"))?;
    if !canonical.starts_with(&base) {
        return Err("Dataset asset path must remain inside the dataset folder".into());
    }
    let mime = match canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return Err("Unsupported dataset image format".into()),
    };
    let bytes = std::fs::read(&canonical)
        .map_err(|error| format!("Dataset asset cannot be read: {error}"))?;
    Ok(format!("data:{mime};base64,{}", BASE64.encode(bytes)))
}

#[tauri::command]
fn load_dataset_text(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let game = state.0.lock().map_err(|e| e.to_string())?;
    let base = Path::new(&game.dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be read: {error}"))?;
    let canonical = base
        .join(path)
        .canonicalize()
        .map_err(|error| format!("Dataset text file cannot be read: {error}"))?;
    if !canonical.starts_with(&base) {
        return Err("Dataset text path must remain inside the dataset folder".into());
    }
    std::fs::read_to_string(&canonical)
        .map_err(|error| format!("Dataset text file cannot be read: {error}"))
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorCar {
    id: String,
    name: String,
    price: i64,
    weight_kg: i64,
    max_power_hp: i64,
    trailer_id: String,
    image_path: String,
    maintenance_costs: HashMap<String, i64>,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorTrailer {
    id: String,
    name: String,
}

#[derive(Debug, Serialize)]
struct DatasetEditorCatalog {
    cars: Vec<DatasetEditorCar>,
    trailers: Vec<DatasetEditorTrailer>,
    requirement_options: Vec<DatasetEditorRequirementOption>,
    event_options: Vec<DatasetEditorEventOption>,
    races: Vec<DatasetEditorRace>,
    championships: Vec<DatasetEditorChampionship>,
    jobs: Vec<DatasetEditorJob>,
    ventures: Vec<DatasetEditorVenture>,
    sponsors: Vec<DatasetEditorSponsor>,
    progression_edges: Vec<DatasetEditorProgressionEdge>,
    progression_layout: Vec<DatasetEditorProgressionLayout>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DatasetEditorProgressionLayout {
    id: String,
    step: i64,
    row: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DatasetEditorProgressionEdge {
    id: String,
    source_id: String,
    target_id: String,
    edge_type: String,
    minimum_position: i64,
    priority: i64,
    reason: String,
    required_tags: String,
    blocked_tags: String,
    car_used: String,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorSponsor {
    id: String,
    name: String,
    tier: String,
    interested_race_tiers: String,
    preferred_categories: String,
    base_cash: f64,
    monthly_payment: f64,
    repair_value: f64,
    brand: String,
    minimum_xp: f64,
    required_license_id: String,
    requires_manager: bool,
    feeder_win_required: bool,
    maximum_feeder_level: i64,
    feeder_championship_id: String,
    feeder_car_object_id: String,
    feeder_position_car_object_ids: String,
    target_championship_id: String,
    target_car_object_id: String,
    renewal_top_position: i64,
    logo_image_path: String,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorJob {
    id: String,
    name: String,
    success_rate: f64,
    attempt_stamina: f64,
    workday_stamina: f64,
    payout: f64,
    payout_freq_type: String,
    payout_freq: i64,
    payout_freq_unit: String,
    tags: String,
    description: String,
    image_path: String,
    logo_image_path: String,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorVenture {
    id: String,
    activity_type: String,
    name: String,
    success_rate: f64,
    attempt_stamina: f64,
    payout: f64,
    payout_freq_type: String,
    payout_freq: i64,
    payout_freq_unit: String,
    tags: String,
    description: String,
    image_path: String,
    repayment_amount: f64,
    repayment_interval: u32,
    repayment_interval_unit: String,
    repayment_max_payments: u32,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorRequirementOption {
    id: String,
    name: String,
    object_type: String,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorEventOption {
    id: String,
    name: String,
    event_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DatasetEditorRound {
    round: i64,
    event_id: String,
    event_name: String,
    day_of_year: i64,
    entry_fee: i64,
    reward_pool: i64,
    cars: String,
    points_awarded: String,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorRace {
    id: String,
    event_type: String,
    name: String,
    day_of_year: i64,
    entry_fee: i64,
    reward_pool: i64,
    tags: String,
    required_license_id: String,
    required_object_ids: String,
    quest_id: String,
    position_rewards: String,
    organizer_image_path: String,
    description_html: String,
    image_path: String,
    venue_name: String,
    race_class: String,
    qualifying_sessions: i64,
    race_distance_laps: i64,
    start_grid: String,
    opponent_count: i64,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetEditorChampionship {
    id: String,
    name: String,
    join_fee: i64,
    required_license_id: String,
    championship_rewards: String,
    organizer_image_path: String,
    level: i64,
    description_html: String,
    image_path: String,
    round_count: usize,
    rounds: Vec<DatasetEditorRound>,
}

#[derive(Debug, Deserialize)]
struct DatasetCarRequest {
    dataset_path: String,
    edit_id: Option<String>,
    name: String,
    price: i64,
    weight_kg: i64,
    max_power_hp: i64,
    trailer_id: String,
    maintenance_costs: HashMap<String, i64>,
    image_base64: Option<String>,
    thumbnail_base64: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DatasetRaceRequest {
    dataset_path: String,
    edit_id: Option<String>,
    name: String,
    day_of_year: i64,
    entry_fee: i64,
    reward_pool: i64,
    tags: String,
    required_license_id: String,
    required_object_ids: String,
    quest_id: String,
    position_rewards: String,
    organizer_image_base64: Option<String>,
    description: String,
    image_base64: Option<String>,
    event_type: Option<String>,
    #[serde(default)]
    venue_name: Option<String>,
    #[serde(default)]
    race_class: Option<String>,
    #[serde(default)]
    qualifying_sessions: Option<i64>,
    #[serde(default)]
    race_distance_laps: Option<i64>,
    #[serde(default)]
    start_grid: Option<String>,
    #[serde(default)]
    opponent_count: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct DatasetChampionshipRequest {
    dataset_path: String,
    edit_id: Option<String>,
    name: String,
    join_fee: i64,
    required_license_id: String,
    championship_rewards: String,
    organizer_image_base64: Option<String>,
    level: i64,
    description: String,
    image_base64: Option<String>,
    rounds: Vec<DatasetEditorRound>,
}

#[derive(Debug, Deserialize)]
struct DatasetJobRequest {
    dataset_path: String,
    edit_id: Option<String>,
    name: String,
    success_rate: f64,
    attempt_stamina: f64,
    workday_stamina: f64,
    payout: f64,
    payout_freq_type: String,
    payout_freq: i64,
    payout_freq_unit: String,
    tags: String,
    description: String,
    image_base64: Option<String>,
    logo_image_base64: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DatasetVentureRequest {
    dataset_path: String,
    edit_id: Option<String>,
    activity_type: String,
    name: String,
    success_rate: f64,
    attempt_stamina: f64,
    payout: f64,
    payout_freq_type: String,
    payout_freq: i64,
    payout_freq_unit: String,
    tags: String,
    description: String,
    repayment_amount: f64,
    repayment_interval: u32,
    repayment_interval_unit: String,
    repayment_max_payments: u32,
    image_base64: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DatasetProgressionEdgeRequest {
    dataset_path: String,
    edit_id: Option<String>,
    source_id: String,
    target_id: String,
    edge_type: String,
    minimum_position: i64,
    priority: i64,
    reason: String,
    required_tags: String,
    blocked_tags: String,
    car_used: String,
}

#[derive(Debug, Deserialize)]
struct DatasetProgressionLayoutRequest {
    dataset_path: String,
    layouts: Vec<DatasetEditorProgressionLayout>,
}

#[derive(Debug, Deserialize)]
struct DatasetProgressionEdgesDraftRequest {
    dataset_path: String,
    edges: Vec<DatasetEditorProgressionEdge>,
}

#[derive(Debug, Deserialize)]
struct DatasetSponsorRequest {
    dataset_path: String,
    edit_id: Option<String>,
    name: String,
    tier: String,
    interested_race_tiers: String,
    preferred_categories: String,
    base_cash: f64,
    monthly_payment: f64,
    repair_value: f64,
    brand: String,
    minimum_xp: f64,
    required_license_id: String,
    requires_manager: bool,
    feeder_win_required: bool,
    maximum_feeder_level: i64,
    feeder_championship_id: String,
    feeder_car_object_id: String,
    feeder_position_car_object_ids: String,
    target_championship_id: String,
    target_car_object_id: String,
    renewal_top_position: i64,
    logo_image_base64: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DatasetDeleteRequest {
    dataset_path: String,
    kind: String,
    id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct DatasetAddonManifest {
    id: String,
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    base_dataset_id: String,
    #[serde(default)]
    base_dataset_revision: u32,
}

#[derive(Debug, Clone, Serialize)]
struct DatasetAddonInfo {
    id: String,
    name: String,
    version: String,
    description: String,
}

type DatasetCsvRow = HashMap<String, String>;

fn dataset_editor_root(dataset_path: &str) -> Result<PathBuf, String> {
    let root = Path::new(dataset_path)
        .canonicalize()
        .map_err(|error| format!("Dataset folder cannot be read: {error}"))?;
    if !root.is_dir() {
        return Err("Dataset path is not a folder".into());
    }
    Ok(root)
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct DatasetAddonRegistry {
    #[serde(default)]
    addons: Vec<DatasetAddonManifest>,
}

fn addon_registry_path(root: &Path) -> PathBuf {
    root.join("addons").join("installed.json")
}

fn read_addon_registry(root: &Path) -> Result<DatasetAddonRegistry, String> {
    let path = addon_registry_path(root);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|error| format!("Cannot read add-on registry {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(DatasetAddonRegistry::default())
        }
        Err(error) => Err(format!(
            "Cannot read add-on registry {}: {error}",
            path.display()
        )),
    }
}

fn write_addon_registry(root: &Path, registry: &DatasetAddonRegistry) -> Result<(), String> {
    let path = addon_registry_path(root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create add-on folder: {error}"))?;
    }
    let text = serde_json::to_string_pretty(registry)
        .map_err(|error| format!("Cannot encode add-on registry: {error}"))?;
    std::fs::write(&path, text + "\n")
        .map_err(|error| format!("Cannot write add-on registry: {error}"))
}

fn installed_addon_ids(root: &Path) -> Vec<String> {
    let mut ids = read_addon_registry(root)
        .map(|registry| {
            registry
                .addons
                .into_iter()
                .map(|addon| addon.id)
                .filter(|id| !id.trim().is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    ids.sort();
    ids.dedup();
    ids
}

fn addon_mismatch_message(saved: &[String], current: &[String]) -> Option<String> {
    let mut saved_ids = saved
        .iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();
    let mut current_ids = current
        .iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();
    saved_ids.sort();
    saved_ids.dedup();
    current_ids.sort();
    current_ids.dedup();
    if saved_ids == current_ids {
        return None;
    }
    let missing = saved_ids
        .iter()
        .filter(|id| !current_ids.contains(id))
        .cloned()
        .collect::<Vec<_>>();
    if missing.is_empty() {
        return None;
    }
    Some(format!(
        "This save requires add-on packs that are not installed: {}. Install the missing packs before loading this save.",
        missing.join(", ")
    ))
}

fn read_dataset_table(path: &Path) -> Result<(Vec<String>, Vec<DatasetCsvRow>), String> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    let headers = reader
        .headers()
        .map_err(|error| format!("Cannot read {} headers: {error}", path.display()))?
        .iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
        rows.push(
            headers
                .iter()
                .zip(record.iter())
                .map(|(header, value)| (header.clone(), value.to_string()))
                .collect(),
        );
    }
    Ok((headers, rows))
}

fn write_dataset_table(
    path: &Path,
    headers: &[String],
    rows: &[DatasetCsvRow],
) -> Result<(), String> {
    let temporary = path.with_extension("csv.tmp");
    let result = (|| {
        let mut writer = csv::WriterBuilder::new()
            .has_headers(true)
            .terminator(csv::Terminator::Any(b'\n'))
            .from_path(&temporary)
            .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
        writer
            .write_record(headers)
            .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
        for row in rows {
            writer
                .write_record(
                    headers
                        .iter()
                        .map(|header| row.get(header).map(String::as_str).unwrap_or_default()),
                )
                .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
        }
        writer
            .flush()
            .map_err(|error| format!("Cannot flush {}: {error}", path.display()))?;
        std::fs::rename(&temporary, path)
            .map_err(|error| format!("Cannot install {}: {error}", path.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

fn row_value<'a>(row: &'a DatasetCsvRow, name: &str) -> &'a str {
    row.iter()
        .find(|(header, _)| header.trim() == name)
        .map(|(_, value)| value.as_str())
        .unwrap_or_default()
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn set_row_value(row: &mut DatasetCsvRow, name: &str, value: impl Into<String>) {
    let header = row.keys().find(|header| header.trim() == name).cloned();
    if let Some(header) = header {
        row.insert(header, value.into());
    }
}

fn empty_dataset_row(headers: &[String]) -> DatasetCsvRow {
    headers
        .iter()
        .map(|header| (header.clone(), String::new()))
        .collect()
}

fn dataset_car_id(name: &str) -> Result<String, String> {
    let mut result = String::new();
    let mut separator = false;
    for character in name.trim().chars() {
        if character.is_ascii_alphanumeric() {
            if separator && !result.is_empty() {
                result.push('_');
            }
            result.push(character.to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }
    if result.is_empty() {
        Err("Car name must contain at least one letter or number".into())
    } else {
        Ok(result)
    }
}

fn rounded_cost(price: i64, rate: f64) -> i64 {
    ((price as f64) * rate).ceil() as i64
}

fn update_dataset_references(root: &Path, old_id: &str, new_id: &str) -> Result<(), String> {
    if old_id == new_id {
        return Ok(());
    }

    for entry in std::fs::read_dir(root).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.extension().and_then(|value| value.to_str()) != Some("csv") {
            continue;
        }
        let (headers, mut rows) = read_dataset_table(&path)?;
        let mut changed = false;
        for row in &mut rows {
            for header in &headers {
                if !header.trim().ends_with("_id")
                    && !header.trim().ends_with("_ids")
                    && !matches!(header.trim(), "object_id" | "vehicle_id")
                {
                    continue;
                }
                let current = row.get(header).cloned().unwrap_or_default();
                let replacement = current
                    .split(';')
                    .map(|token| if token == old_id { new_id } else { token })
                    .collect::<Vec<_>>()
                    .join(";");
                if replacement != current {
                    row.insert(header.clone(), replacement);
                    changed = true;
                }
            }
        }
        if changed {
            write_dataset_table(&path, &headers, &rows)?;
        }
    }
    Ok(())
}

fn remove_dataset_file_if_unreferenced(root: &Path, value: &str) {
    let normalized = value.trim().trim_start_matches("./");
    if normalized.is_empty() {
        return;
    }
    let target = root.join(normalized);
    if !target.is_file() {
        return;
    }
    let filename = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path == target {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            if text.contains(normalized) || text.contains(filename) {
                return;
            }
        }
    }
    let _ = std::fs::remove_file(target);
}

fn escape_dataset_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn load_editor_html_template(
    root: &Path,
    filename: &str,
    fallback: &str,
) -> Result<String, String> {
    let path = root.join("html").join("templates").join(filename);
    match std::fs::read_to_string(&path) {
        Ok(template) => Ok(template),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(fallback.into()),
        Err(error) => Err(format!(
            "Cannot read HTML template {}: {error}",
            path.display()
        )),
    }
}

fn editor_config_value(root: &Path, key: &str) -> String {
    let config_path = root.join("config.csv");
    read_dataset_table(&config_path)
        .ok()
        .and_then(|(_, rows)| {
            rows.into_iter()
                .find(|row| row_value(row, "variable") == key)
                .map(|row| row_value(&row, "value").to_string())
        })
        .unwrap_or_default()
}

fn infer_race_venue(name: &str) -> String {
    let trimmed = name.trim();
    let candidate = if let Some((_, suffix)) = trimmed.rsplit_once(" - ") {
        suffix.trim()
    } else if trimmed.to_lowercase().ends_with(" track day") {
        trimmed[..trimmed.len() - " Track Day".len()].trim()
    } else if trimmed.to_lowercase().ends_with(" open race") {
        trimmed[..trimmed.len() - " Open Race".len()].trim()
    } else {
        trimmed
    };
    let without_round = candidate
        .strip_prefix("Round ")
        .and_then(|value| value.split_once(':').map(|(_, rest)| rest.trim()))
        .unwrap_or(candidate);
    if without_round.is_empty() {
        trimmed.to_string()
    } else {
        without_round.to_string()
    }
}

fn editor_race_class(root: &Path, quest_id: &str) -> String {
    if quest_id.trim().is_empty() {
        return String::new();
    }
    let quests_path = root.join("quests.csv");
    read_dataset_table(&quests_path)
        .ok()
        .and_then(|(_, rows)| {
            rows.into_iter()
                .find(|row| row_value(row, "id") == quest_id.trim())
                .map(|row| row_value(&row, "name").to_string())
        })
        .map(|name| name.trim_end_matches(" Championship").trim().to_string())
        .unwrap_or_default()
}

fn render_race_gtr2_instructions(root: &Path, race: &DatasetCsvRow) -> Result<String, String> {
    let template = load_editor_html_template(root, "race_gtr2.html", DEFAULT_RACE_GTR2_TEMPLATE)?;
    let name = row_value(race, "name").trim();
    let venue = {
        let configured = row_value(race, "venue_name").trim();
        if configured.is_empty() {
            infer_race_venue(name)
        } else {
            configured.to_string()
        }
    };
    let race_class = {
        let configured = row_value(race, "race_class").trim();
        if configured.is_empty() {
            let from_quest = editor_race_class(root, row_value(race, "quest_id"));
            if from_quest.is_empty() {
                "Open".to_string()
            } else {
                from_quest
            }
        } else {
            configured.to_string()
        }
    };
    let qualifying_sessions = row_value(race, "qualifying_sessions")
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .unwrap_or_else(|| {
            editor_config_value(root, "gtr2_default_qualifying_sessions")
                .parse::<u32>()
                .ok()
                .filter(|value| *value > 0)
                .unwrap_or(1)
        });
    let qualifying = if qualifying_sessions <= 1 {
        "Choose just one qualifying session".to_string()
    } else {
        format!("Choose {qualifying_sessions} qualifying sessions")
    };
    let laps = row_value(race, "race_distance_laps")
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .unwrap_or_else(|| {
            editor_config_value(root, "gtr2_default_race_laps")
                .parse::<u32>()
                .ok()
                .filter(|value| *value > 0)
                .unwrap_or(10)
        });
    let distance = if laps > 0 {
        format!("{laps} Laps")
    } else {
        "the event distance".to_string()
    };
    let race_time = {
        let configured = row_value(race, "start_time").trim();
        if configured.is_empty() {
            editor_config_value(root, "gtr2_default_race_time")
        } else {
            configured.to_string()
        }
    };
    let start_grid = {
        let configured = row_value(race, "start_grid").trim();
        if configured.is_empty() {
            editor_config_value(root, "gtr2_default_start_grid")
        } else {
            configured.to_string()
        }
    };
    let opponents = row_value(race, "opponent_count")
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .or_else(|| {
            editor_config_value(root, "gtr2_default_opponents")
                .parse::<u32>()
                .ok()
                .filter(|value| *value > 0)
        })
        .map(|value| value.to_string())
        .unwrap_or_else(|| "full grid".to_string());
    Ok(template
        .replace("{track}", &venue)
        .replace("{class}", &race_class)
        .replace("{car}", "{car}")
        .replace("{qualifying}", &qualifying)
        .replace("{distance}", &distance)
        .replace("{race_time}", &race_time)
        .replace("{start_grid}", &start_grid)
        .replace("{opponents}", &opponents))
}

fn render_editor_html_template(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_owned(), |html, (key, value)| {
            html.replace(&format!("{{{{{key}}}}}"), value)
        })
}

fn rewards_html(value: &str) -> String {
    indent_html_lines(
        value
            .split(';')
            .filter_map(|entry| {
                let (position, amount) = entry.split_once(':')?;
                Some(format!(
                    "<li><span class=\"catalog-label\">{}</span> <span class=\"catalog-value\">£{}</span></li>",
                    escape_dataset_html(position.trim()),
                    escape_dataset_html(amount.trim()),
                ))
            })
            .collect(),
        20,
    )
}

const DEFAULT_CAR_HTML_TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{{name}}</title>
    <link rel="stylesheet" href="./gtr-theme.css">
    <link rel="stylesheet" href="./gtr-card.css">
  </head>
  <body class="catalog-page vehicle-page">
    <div class="catalog-container">
      <main class="catalog-card red">
        <div class="catalog-card-inner">
          <div class="catalog-image">
            <img src="../img/{{id}}.jpeg" alt="{{name}}">
          </div>
        </div>
      </main>
      <aside class="catalog-side red">
        <h1>{{name}}</h1>
        <section class="catalog-stats">
          <div class="catalog-stat">
            <span class="catalog-label">PRICE</span>
            <span class="catalog-value">£{{price}}</span>
          </div>
          <div class="catalog-stat">
            <span class="catalog-label">WEIGHT</span>
            <span class="catalog-value">{{weight}} kg</span>
          </div>
          <div class="catalog-stat">
            <span class="catalog-label">POWER</span>
            <span class="catalog-value">{{power}} hp</span>
          </div>
        </section>
        <p>
          <strong>Required equipment:</strong>
          {{trailer}}
        </p>
        <section class="catalog-details">
          <h2>MAINTENANCE COSTS</h2>
          <ul>{{maintenance}}</ul>
        </section>
      </aside>
    </div>
  </body>
</html>"#;

fn concise_maintenance_label(vehicle_name: &str, cost_name: &str) -> String {
    let vehicle = vehicle_name.trim().to_uppercase();
    let cost = cost_name.trim().to_uppercase();
    let label = cost.strip_prefix(&vehicle).unwrap_or_else(|| {
        [
            "RACE TIRE SET",
            "RACING OIL CHANGE",
            "ENGINE REBUILD",
            "GEARBOX REBUILD",
            "BRAKE SERVICE",
            "COSMETIC REPAIR",
            "BOLT-ON REPAIR",
            "FACTORY REBUILD",
        ]
        .iter()
        .find_map(|suffix| cost.find(suffix).map(|index| &cost[index..]))
        .unwrap_or(&cost)
    });
    label
        .trim_start_matches(|character: char| {
            character.is_whitespace() || character == '-' || character == '–'
        })
        .trim()
        .to_string()
}

fn vehicle_html(
    template: &str,
    row: &DatasetCsvRow,
    costs: &HashMap<String, DatasetCsvRow>,
    maintenance_ids: &[&str],
) -> String {
    let vehicle_name = row_value(row, "name");
    let maintenance = indent_html_lines(
        maintenance_ids
            .iter()
            .filter_map(|id| costs.get(*id))
            .map(|cost| {
                let label = concise_maintenance_label(vehicle_name, row_value(cost, "name"));
                format!(
                    "<li><span class=\"catalog-label\">{}</span> <span class=\"catalog-value\">£{}</span></li>",
                    escape_dataset_html(&label),
                    row_value(cost, "amount")
                )
            })
            .collect(),
        12,
    );
    let trailer = {
        let required = row_value(row, "requires_object_ids");
        if required.trim().is_empty() {
            "None".to_string()
        } else {
            escape_dataset_html(required)
        }
    };
    render_editor_html_template(
        template,
        &[
            ("id", &escape_dataset_html(row_value(row, "id"))),
            ("name", &escape_dataset_html(row_value(row, "name"))),
            ("price", &escape_dataset_html(row_value(row, "price"))),
            ("weight", &escape_dataset_html(row_value(row, "weight_kg"))),
            (
                "power",
                &escape_dataset_html(row_value(row, "max_power_hp")),
            ),
            ("trailer", trailer.as_str()),
            ("maintenance", &maintenance),
        ],
    )
}

#[tauri::command]
fn get_dataset_editor_catalog(dataset_path: String) -> Result<DatasetEditorCatalog, String> {
    let root = dataset_editor_root(&dataset_path)?;
    let (_, objects) = read_dataset_table(&root.join("objects.csv"))?;
    let (_, costs) = read_dataset_table(&root.join("costs.csv"))?;
    let (_, event_rows) = read_dataset_table(&root.join("events.csv"))?;
    let (_, quest_rows) = read_dataset_table(&root.join("quests.csv"))?;
    let (_, championship_rows) = read_dataset_table(&root.join("championships.csv"))?;
    let (_, obligation_rows) = read_dataset_table(&root.join("obligations.csv"))?;
    let (_, sponsor_rows) = match read_dataset_table(&root.join("sponsors.csv")) {
        Ok(table) => table,
        Err(_) => (Vec::new(), Vec::new()),
    };
    let progression_path = if root.join("progression_edges_draft.csv").is_file() {
        root.join("progression_edges_draft.csv")
    } else {
        root.join("progression_edges.csv")
    };
    let (_, progression_rows) = match read_dataset_table(&progression_path) {
        Ok(table) => table,
        Err(_) => (Vec::new(), Vec::new()),
    };
    let (_, layout_rows) = match read_dataset_table(&root.join("progression_layout.csv")) {
        Ok(table) => table,
        Err(_) => (Vec::new(), Vec::new()),
    };
    let costs_by_id = costs
        .iter()
        .map(|row| (row_value(row, "id"), row_value(row, "amount")))
        .collect::<HashMap<_, _>>();
    let requirement_options = objects
        .iter()
        .filter(|row| matches!(row_value(row, "type"), "license" | "vehicle" | "equipment"))
        .map(|row| DatasetEditorRequirementOption {
            id: row_value(row, "id").into(),
            name: row_value(row, "name").into(),
            object_type: row_value(row, "type").into(),
        })
        .collect::<Vec<_>>();
    let event_options = event_rows
        .iter()
        .map(|row| DatasetEditorEventOption {
            id: row_value(row, "id").into(),
            name: row_value(row, "name").into(),
            event_type: row_value(row, "type").into(),
        })
        .collect::<Vec<_>>();
    let mut cars = Vec::new();
    let mut trailers = Vec::new();
    let races = event_rows
        .iter()
        .map(|row| DatasetEditorRace {
            id: row_value(row, "id").into(),
            event_type: row_value(row, "type").into(),
            name: row_value(row, "name").into(),
            day_of_year: row_value(row, "day_of_year").parse().unwrap_or_default(),
            entry_fee: row_value(row, "entry_fee").parse().unwrap_or_default(),
            reward_pool: row_value(row, "reward_pool").parse().unwrap_or_default(),
            tags: row_value(row, "tags").into(),
            required_license_id: row_value(row, "required_license_id").into(),
            required_object_ids: row_value(row, "required_object_ids").into(),
            quest_id: row_value(row, "quest_id").into(),
            position_rewards: row_value(row, "position_rewards").into(),
            organizer_image_path: row_value(row, "organizer_image_path").into(),
            description_html: row_value(row, "description_html").into(),
            image_path: row_value(row, "image_path").into(),
            venue_name: row_value(row, "venue_name").into(),
            race_class: row_value(row, "race_class").into(),
            qualifying_sessions: row_value(row, "qualifying_sessions")
                .parse()
                .unwrap_or_default(),
            race_distance_laps: row_value(row, "race_distance_laps")
                .parse()
                .unwrap_or_default(),
            start_grid: row_value(row, "start_grid").into(),
            opponent_count: row_value(row, "opponent_count").parse().unwrap_or_default(),
        })
        .collect();
    let championships = quest_rows
        .iter()
        .filter(|row| row_value(row, "type") == "championship")
        .map(|row| {
            let id = row_value(row, "id");
            let rounds = championship_rows
                .iter()
                .filter(|round| row_value(round, "championship_id") == id)
                .map(|round| DatasetEditorRound {
                    round: row_value(round, "round").parse().unwrap_or_default(),
                    event_id: row_value(round, "event_id").into(),
                    event_name: row_value(round, "event_name").into(),
                    day_of_year: row_value(round, "day_of_year").parse().unwrap_or_default(),
                    entry_fee: row_value(round, "entry_fee").parse().unwrap_or_default(),
                    reward_pool: row_value(round, "reward_pool").parse().unwrap_or_default(),
                    cars: row_value(round, "cars").into(),
                    points_awarded: row_value(round, "points_awarded").into(),
                })
                .collect::<Vec<_>>();
            DatasetEditorChampionship {
                id: id.into(),
                name: row_value(row, "name").into(),
                join_fee: row_value(row, "join_fee").parse().unwrap_or_default(),
                required_license_id: row_value(row, "required_license_id").into(),
                championship_rewards: row_value(row, "championship_rewards").into(),
                organizer_image_path: row_value(row, "organizer_image_path").into(),
                level: row_value(row, "level").parse().unwrap_or_default(),
                description_html: row_value(row, "description_html").into(),
                image_path: row_value(row, "image_path").into(),
                round_count: rounds.len(),
                rounds,
            }
        })
        .collect();
    let jobs = event_rows
        .iter()
        .filter(|row| row_value(row, "type") == "work")
        .map(|row| {
            let id = row_value(row, "id");
            let description_path = row_value(row, "description_html");
            let workday_stamina = obligation_rows
                .iter()
                .find(|obligation| row_value(obligation, "event_id") == id)
                .map(|obligation| row_value(obligation, "amount").parse().unwrap_or_default())
                .unwrap_or_default();
            DatasetEditorJob {
                id: id.into(),
                name: row_value(row, "name").into(),
                success_rate: row_value(row, "success_rate").parse().unwrap_or_default(),
                attempt_stamina: row_value(row, "stamina_cost").parse().unwrap_or_default(),
                workday_stamina,
                payout: row_value(row, "payout").parse().unwrap_or_default(),
                payout_freq_type: row_value(row, "payout_freq_type").into(),
                payout_freq: row_value(row, "payout_freq").parse().unwrap_or_default(),
                payout_freq_unit: row_value(row, "payout_freq_unit").into(),
                tags: row_value(row, "tags").into(),
                description: load_job_description(&root, description_path),
                image_path: row_value(row, "image_path").into(),
                logo_image_path: row_value(row, "logo_image_path").into(),
            }
        })
        .collect();
    let ventures = event_rows
        .iter()
        .filter(|row| matches!(row_value(row, "type"), "trade" | "finance"))
        .map(|row| {
            let repayment = obligation_rows
                .iter()
                .find(|obligation| row_value(obligation, "event_id") == row_value(row, "id"));
            DatasetEditorVenture {
                id: row_value(row, "id").into(),
                activity_type: row_value(row, "type").into(),
                name: row_value(row, "name").into(),
                success_rate: row_value(row, "success_rate").parse().unwrap_or_default(),
                attempt_stamina: row_value(row, "stamina_cost").parse().unwrap_or_default(),
                payout: row_value(row, "payout").parse().unwrap_or_default(),
                payout_freq_type: row_value(row, "payout_freq_type").into(),
                payout_freq: row_value(row, "payout_freq").parse().unwrap_or_default(),
                payout_freq_unit: row_value(row, "payout_freq_unit").into(),
                tags: row_value(row, "tags").into(),
                description: load_job_description(&root, row_value(row, "description_html")),
                image_path: row_value(row, "image_path").into(),
                repayment_amount: repayment
                    .map(|row| row_value(row, "amount").parse().unwrap_or_default())
                    .unwrap_or_default(),
                repayment_interval: repayment
                    .map(|row| row_value(row, "interval").parse().unwrap_or_default())
                    .unwrap_or_default(),
                repayment_interval_unit: repayment
                    .map(|row| row_value(row, "interval_unit").into())
                    .unwrap_or_default(),
                repayment_max_payments: repayment
                    .map(|row| row_value(row, "max_payments").parse().unwrap_or_default())
                    .unwrap_or_default(),
            }
        })
        .collect();
    let sponsors = sponsor_rows
        .iter()
        .map(|row| DatasetEditorSponsor {
            id: row_value(row, "id").into(),
            name: row_value(row, "name").into(),
            tier: row_value(row, "tier").into(),
            interested_race_tiers: row_value(row, "interested_race_tiers").into(),
            preferred_categories: row_value(row, "preferred_categories").into(),
            base_cash: row_value(row, "base_cash").parse().unwrap_or_default(),
            monthly_payment: row_value(row, "monthly_payment")
                .parse()
                .unwrap_or_default(),
            repair_value: row_value(row, "repair_value").parse().unwrap_or_default(),
            brand: row_value(row, "brand").into(),
            minimum_xp: row_value(row, "minimum_xp").parse().unwrap_or_default(),
            required_license_id: row_value(row, "required_license_id").into(),
            requires_manager: parse_bool(row_value(row, "requires_manager")),
            feeder_win_required: parse_bool(row_value(row, "feeder_win_required")),
            maximum_feeder_level: row_value(row, "maximum_feeder_level")
                .parse()
                .unwrap_or_default(),
            feeder_championship_id: row_value(row, "feeder_championship_id").into(),
            feeder_car_object_id: row_value(row, "feeder_car_object_id").into(),
            feeder_position_car_object_ids: row_value(row, "feeder_position_car_object_ids").into(),
            target_championship_id: row_value(row, "target_championship_id").into(),
            target_car_object_id: row_value(row, "target_car_object_id").into(),
            renewal_top_position: row_value(row, "renewal_top_position")
                .parse()
                .unwrap_or_default(),
            logo_image_path: row_value(row, "logo_image_path").into(),
        })
        .collect();
    let progression_edges = progression_rows
        .iter()
        .map(|row| DatasetEditorProgressionEdge {
            id: row_value(row, "id").into(),
            source_id: row_value(row, "source_id").into(),
            target_id: row_value(row, "target_id").into(),
            edge_type: row_value(row, "edge_type").into(),
            minimum_position: row_value(row, "minimum_position")
                .parse()
                .unwrap_or_default(),
            priority: row_value(row, "priority").parse().unwrap_or_default(),
            reason: row_value(row, "reason").into(),
            required_tags: row_value(row, "required_tags").into(),
            blocked_tags: row_value(row, "blocked_tags").into(),
            car_used: row_value(row, "car_used").into(),
        })
        .collect();
    let progression_layout = layout_rows
        .iter()
        .map(|row| DatasetEditorProgressionLayout {
            id: row_value(row, "id").into(),
            step: row_value(row, "step").parse().unwrap_or(1),
            row: row_value(row, "row").parse().unwrap_or(0),
        })
        .collect();
    for row in objects {
        let object_type = row_value(&row, "type");
        if object_type == "vehicle" {
            let maintenance_costs = [
                (1, "tires"),
                (2, "oil"),
                (3, "engine"),
                (4, "gearbox"),
                (6, "brakes"),
                (7, "cosmetic"),
                (8, "bolt_on"),
                (9, "factory"),
            ]
            .into_iter()
            .filter_map(|(slot, key)| {
                row_value(&row, &format!("cost_{slot}"))
                    .parse::<String>()
                    .ok()
                    .and_then(|id| costs_by_id.get(id.as_str()))
                    .and_then(|amount| amount.parse::<i64>().ok())
                    .map(|amount| (key.to_string(), amount))
            })
            .collect();
            cars.push(DatasetEditorCar {
                id: row_value(&row, "id").into(),
                name: row_value(&row, "name").into(),
                price: row_value(&row, "price").parse().unwrap_or_default(),
                weight_kg: row_value(&row, "weight_kg").parse().unwrap_or_default(),
                max_power_hp: row_value(&row, "max_power_hp").parse().unwrap_or_default(),
                trailer_id: row_value(&row, "requires_object_ids").into(),
                image_path: row_value(&row, "image_path").into(),
                maintenance_costs,
            });
        } else if object_type == "trailer" {
            trailers.push(DatasetEditorTrailer {
                id: row_value(&row, "id").into(),
                name: row_value(&row, "name").into(),
            });
        }
    }
    Ok(DatasetEditorCatalog {
        cars,
        trailers,
        requirement_options,
        event_options,
        races,
        championships,
        jobs,
        ventures,
        sponsors,
        progression_edges,
        progression_layout,
    })
}

#[tauri::command]
fn save_dataset_sponsor(request: DatasetSponsorRequest) -> Result<DatasetEditorSponsor, String> {
    if request.name.trim().is_empty()
        || request.tier.trim().is_empty()
        || request.base_cash < 0.0
        || request.monthly_payment < 0.0
        || request.repair_value < 0.0
        || request.minimum_xp < 0.0
        || request.maximum_feeder_level < 0
        || request.renewal_top_position < 0
    {
        return Err("Sponsor name, tier, and non-negative numeric values are required".into());
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let path = root.join("sponsors.csv");
    let (mut headers, mut rows) = match read_dataset_table(&path) {
        Ok(table) => table,
        Err(_) => (Vec::new(), Vec::new()),
    };
    headers.retain(|header| header != "partnership_type");
    for row in &mut rows {
        row.remove("partnership_type");
    }
    let required_headers = [
        "id",
        "name",
        "tier",
        "interested_race_tiers",
        "preferred_categories",
        "base_cash",
        "monthly_payment",
        "repair_value",
        "brand",
        "minimum_xp",
        "required_license_id",
        "requires_manager",
        "feeder_win_required",
        "maximum_feeder_level",
        "feeder_championship_id",
        "feeder_car_object_id",
        "feeder_position_car_object_ids",
        "target_championship_id",
        "target_car_object_id",
        "renewal_top_position",
        "logo_image_path",
    ];
    for header in required_headers {
        if !headers.iter().any(|existing| existing == header) {
            headers.push(header.to_string());
        }
    }
    let id = dataset_car_id(&request.name)?;
    let old_id = request.edit_id.clone().unwrap_or_else(|| id.clone());
    let existing = rows
        .iter()
        .find(|row| row_value(row, "id") == old_id)
        .cloned();
    if request.edit_id.is_some() && existing.is_none() {
        return Err(format!("Sponsor not found: {old_id}"));
    }
    if rows
        .iter()
        .any(|row| row_value(row, "id") == id && row_value(row, "id") != old_id)
    {
        return Err(format!("Sponsor ID already exists: {id}"));
    }
    rows.retain(|row| row_value(row, "id") != old_id);
    let mut sponsor = existing.unwrap_or_else(|| empty_dataset_row(&headers));
    let old_logo_path = row_value(&sponsor, "logo_image_path").to_string();
    for header in &headers {
        sponsor.entry(header.clone()).or_default();
    }
    set_row_value(&mut sponsor, "id", &id);
    set_row_value(&mut sponsor, "name", request.name.trim());
    set_row_value(&mut sponsor, "tier", request.tier.trim());
    set_row_value(
        &mut sponsor,
        "interested_race_tiers",
        request.interested_race_tiers.trim(),
    );
    set_row_value(
        &mut sponsor,
        "preferred_categories",
        request.preferred_categories.trim(),
    );
    set_row_value(&mut sponsor, "base_cash", request.base_cash.to_string());
    set_row_value(
        &mut sponsor,
        "monthly_payment",
        request.monthly_payment.to_string(),
    );
    set_row_value(
        &mut sponsor,
        "repair_value",
        request.repair_value.to_string(),
    );
    set_row_value(&mut sponsor, "brand", request.brand.trim());
    set_row_value(&mut sponsor, "minimum_xp", request.minimum_xp.to_string());
    set_row_value(
        &mut sponsor,
        "required_license_id",
        request.required_license_id.trim(),
    );
    set_row_value(
        &mut sponsor,
        "requires_manager",
        if request.requires_manager {
            "true"
        } else {
            "false"
        },
    );
    set_row_value(
        &mut sponsor,
        "feeder_win_required",
        if request.feeder_win_required {
            "true"
        } else {
            "false"
        },
    );
    set_row_value(
        &mut sponsor,
        "maximum_feeder_level",
        request.maximum_feeder_level.to_string(),
    );
    set_row_value(
        &mut sponsor,
        "feeder_championship_id",
        request.feeder_championship_id.trim(),
    );
    set_row_value(
        &mut sponsor,
        "feeder_car_object_id",
        request.feeder_car_object_id.trim(),
    );
    set_row_value(
        &mut sponsor,
        "feeder_position_car_object_ids",
        request.feeder_position_car_object_ids.trim(),
    );
    set_row_value(
        &mut sponsor,
        "target_championship_id",
        request.target_championship_id.trim(),
    );
    set_row_value(
        &mut sponsor,
        "target_car_object_id",
        request.target_car_object_id.trim(),
    );
    set_row_value(
        &mut sponsor,
        "renewal_top_position",
        request.renewal_top_position.to_string(),
    );
    let logo_image_path = if request.logo_image_base64.is_some() {
        format!("./img/{id}_logo.jpeg")
    } else if !old_logo_path.trim().is_empty() {
        old_logo_path.clone()
    } else {
        "./img/sponsors.jpeg".into()
    };
    set_row_value(&mut sponsor, "logo_image_path", &logo_image_path);
    rows.push(sponsor);
    write_dataset_table(&path, &headers, &rows)?;
    let image_dir = root.join("img");
    std::fs::create_dir_all(&image_dir).map_err(|error| error.to_string())?;
    if request.logo_image_base64.is_some() {
        write_optional_editor_image(
            &root,
            &image_dir.join(format!("{id}_logo.jpeg")),
            (!old_logo_path.trim().is_empty()).then_some(old_logo_path.as_str()),
            request.logo_image_base64,
            "./img/sponsors.jpeg",
        )?;
    }
    if old_logo_path != logo_image_path && !old_logo_path.trim().is_empty() {
        remove_dataset_file_if_unreferenced(&root, &old_logo_path);
    }
    Ok(DatasetEditorSponsor {
        id,
        name: request.name.trim().into(),
        tier: request.tier.trim().into(),
        interested_race_tiers: request.interested_race_tiers,
        preferred_categories: request.preferred_categories,
        base_cash: request.base_cash,
        monthly_payment: request.monthly_payment,
        repair_value: request.repair_value,
        brand: request.brand,
        minimum_xp: request.minimum_xp,
        required_license_id: request.required_license_id,
        requires_manager: request.requires_manager,
        feeder_win_required: request.feeder_win_required,
        maximum_feeder_level: request.maximum_feeder_level,
        feeder_championship_id: request.feeder_championship_id,
        feeder_car_object_id: request.feeder_car_object_id,
        feeder_position_car_object_ids: request.feeder_position_car_object_ids,
        target_championship_id: request.target_championship_id,
        target_car_object_id: request.target_car_object_id,
        renewal_top_position: request.renewal_top_position,
        logo_image_path,
    })
}

fn progression_edges_source_path(root: &Path) -> PathBuf {
    let draft = root.join("progression_edges_draft.csv");
    if draft.is_file() {
        draft
    } else {
        root.join("progression_edges.csv")
    }
}

fn unique_progression_edge_id(rows: &[DatasetCsvRow], source: &str, target: &str) -> String {
    let base = dataset_car_id(&format!("{source}_to_{target}"))
        .unwrap_or_else(|_| "progression_edge".into());
    if !rows.iter().any(|row| row_value(row, "id") == base) {
        return base;
    }
    for index in 2.. {
        let candidate = format!("{base}_{index}");
        if !rows.iter().any(|row| row_value(row, "id") == candidate) {
            return candidate;
        }
    }
    unreachable!()
}

#[tauri::command]
fn save_dataset_progression_edge(
    request: DatasetProgressionEdgeRequest,
) -> Result<DatasetEditorProgressionEdge, String> {
    if request.source_id.trim().is_empty()
        || request.target_id.trim().is_empty()
        || request.edge_type.trim().is_empty()
        || request.minimum_position < 0
        || request.priority < 0
    {
        return Err(
            "Progression source, target, type, and non-negative values are required".into(),
        );
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let source_path = progression_edges_source_path(&root);
    let path = root.join("progression_edges_draft.csv");
    let (mut headers, mut rows) = match read_dataset_table(&source_path) {
        Ok(table) => table,
        Err(_) => (Vec::new(), Vec::new()),
    };
    let required = [
        "id",
        "source_id",
        "target_id",
        "edge_type",
        "minimum_position",
        "priority",
        "reason",
        "required_tags",
        "blocked_tags",
        "car_used",
    ];
    for header in required {
        if !headers.iter().any(|existing| existing == header) {
            headers.push(header.into());
        }
    }
    let edit_id = request
        .edit_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty());
    let (id, old_id) = if let Some(edit_id) = edit_id {
        if !rows.iter().any(|row| row_value(row, "id") == edit_id) {
            return Err(format!("Progression edge not found: {edit_id}"));
        }
        (edit_id.to_string(), Some(edit_id.to_string()))
    } else {
        (
            unique_progression_edge_id(&rows, request.source_id.trim(), request.target_id.trim()),
            None,
        )
    };
    let mut edge = old_id
        .as_deref()
        .and_then(|old_id| {
            rows.iter()
                .find(|row| row_value(row, "id") == old_id)
                .cloned()
        })
        .unwrap_or_else(|| empty_dataset_row(&headers));
    if let Some(old_id) = &old_id {
        rows.retain(|row| row_value(row, "id") != old_id);
    }
    for header in &headers {
        edge.entry(header.clone()).or_default();
    }
    set_row_value(&mut edge, "id", &id);
    set_row_value(&mut edge, "source_id", request.source_id.trim());
    set_row_value(&mut edge, "target_id", request.target_id.trim());
    set_row_value(&mut edge, "edge_type", request.edge_type.trim());
    set_row_value(
        &mut edge,
        "minimum_position",
        request.minimum_position.to_string(),
    );
    set_row_value(&mut edge, "priority", request.priority.to_string());
    set_row_value(&mut edge, "reason", request.reason.trim());
    set_row_value(&mut edge, "required_tags", request.required_tags.trim());
    set_row_value(&mut edge, "blocked_tags", request.blocked_tags.trim());
    set_row_value(&mut edge, "car_used", request.car_used.trim());
    rows.push(edge);
    write_dataset_table(&path, &headers, &rows)?;
    Ok(DatasetEditorProgressionEdge {
        id,
        source_id: request.source_id,
        target_id: request.target_id,
        edge_type: request.edge_type,
        minimum_position: request.minimum_position,
        priority: request.priority,
        reason: request.reason,
        required_tags: request.required_tags,
        blocked_tags: request.blocked_tags,
        car_used: request.car_used,
    })
}

#[tauri::command]
fn apply_dataset_progression_draft(dataset_path: String) -> Result<(), String> {
    let root = dataset_editor_root(&dataset_path)?;
    let draft = root.join("progression_edges_draft.csv");
    let target = root.join("progression_edges.csv");
    if !draft.is_file() {
        return Err("No progression draft exists to apply".into());
    }
    let (headers, rows) = read_dataset_table(&draft)?;
    write_dataset_table(&target, &headers, &rows)?;
    std::fs::remove_file(&draft)
        .map_err(|error| format!("Cannot remove progression draft: {error}"))?;
    Ok(())
}

#[tauri::command]
fn save_dataset_progression_layout(request: DatasetProgressionLayoutRequest) -> Result<(), String> {
    let root = dataset_editor_root(&request.dataset_path)?;
    let path = root.join("progression_layout.csv");
    let headers = vec!["id".into(), "step".into(), "row".into()];
    let rows = request
        .layouts
        .into_iter()
        .filter(|layout| !layout.id.trim().is_empty() && layout.step >= 0 && layout.row >= 0)
        .map(|layout| {
            let mut row = DatasetCsvRow::new();
            row.insert("id".into(), layout.id);
            row.insert("step".into(), layout.step.to_string());
            row.insert("row".into(), layout.row.to_string());
            row
        })
        .collect::<Vec<_>>();
    write_dataset_table(&path, &headers, &rows)
}

#[tauri::command]
fn save_dataset_progression_edges_draft(
    request: DatasetProgressionEdgesDraftRequest,
) -> Result<(), String> {
    let root = dataset_editor_root(&request.dataset_path)?;
    let path = root.join("progression_edges_draft.csv");
    let headers = vec![
        "id",
        "source_id",
        "target_id",
        "edge_type",
        "minimum_position",
        "priority",
        "reason",
        "required_tags",
        "blocked_tags",
        "car_used",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    let rows = request
        .edges
        .into_iter()
        .map(|edge| {
            let mut row = DatasetCsvRow::new();
            row.insert("id".into(), edge.id);
            row.insert("source_id".into(), edge.source_id);
            row.insert("target_id".into(), edge.target_id);
            row.insert("edge_type".into(), edge.edge_type);
            row.insert("minimum_position".into(), edge.minimum_position.to_string());
            row.insert("priority".into(), edge.priority.to_string());
            row.insert("reason".into(), edge.reason);
            row.insert("required_tags".into(), edge.required_tags);
            row.insert("blocked_tags".into(), edge.blocked_tags);
            row.insert("car_used".into(), edge.car_used);
            row
        })
        .collect::<Vec<_>>();
    write_dataset_table(&path, &headers, &rows)
}

#[tauri::command]
fn delete_dataset_entry(request: DatasetDeleteRequest) -> Result<(), String> {
    if request.id.trim().is_empty() {
        return Err("Dataset entry ID is required".into());
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let id = request.id.trim();
    match request.kind.as_str() {
        "car" => {
            let objects_path = root.join("objects.csv");
            let costs_path = root.join("costs.csv");
            let rules_path = root.join("cost_rules.csv");
            let conditions_path = root.join("cost_rule_conditions.csv");
            let (object_headers, mut objects) = read_dataset_table(&objects_path)?;
            let (cost_headers, mut costs) = read_dataset_table(&costs_path)?;
            let (rule_headers, mut rules) = read_dataset_table(&rules_path)?;
            let (condition_headers, mut conditions) = read_dataset_table(&conditions_path)?;
            let car = objects
                .iter()
                .find(|row| row_value(row, "id") == id && row_value(row, "type") == "vehicle")
                .cloned()
                .ok_or_else(|| format!("Car not found: {id}"))?;
            objects.retain(|row| row_value(row, "id") != id);
            let prefix = format!("{id}_");
            costs.retain(|row| !row_value(row, "id").starts_with(&prefix));
            rules.retain(|row| {
                !row_value(row, "id").starts_with(&prefix)
                    && !row_value(row, "cost_id").starts_with(&prefix)
            });
            conditions.retain(|row| !row_value(row, "rule_id").starts_with(&prefix));
            update_dataset_references(&root, id, "")?;
            write_dataset_table(&objects_path, &object_headers, &objects)?;
            write_dataset_table(&costs_path, &cost_headers, &costs)?;
            write_dataset_table(&rules_path, &rule_headers, &rules)?;
            write_dataset_table(&conditions_path, &condition_headers, &conditions)?;
            remove_dataset_file_if_unreferenced(&root, row_value(&car, "description_html"));
            remove_dataset_file_if_unreferenced(&root, row_value(&car, "image_path"));
            remove_dataset_file_if_unreferenced(&root, &format!("./img/thumb_{id}.jpeg"));
        }
        "race" => {
            let events_path = root.join("events.csv");
            let championships_path = root.join("championships.csv");
            let (event_headers, mut events) = read_dataset_table(&events_path)?;
            let (championship_headers, mut championship_rows) =
                read_dataset_table(&championships_path)?;
            let event = events
                .iter()
                .find(|row| row_value(row, "id") == id && row_value(row, "type") != "work")
                .cloned()
                .ok_or_else(|| format!("Race/event not found: {id}"))?;
            events.retain(|row| row_value(row, "id") != id);
            championship_rows.retain(|row| row_value(row, "event_id") != id);
            update_dataset_references(&root, id, "")?;
            write_dataset_table(&events_path, &event_headers, &events)?;
            write_dataset_table(
                &championships_path,
                &championship_headers,
                &championship_rows,
            )?;
            remove_dataset_file_if_unreferenced(&root, row_value(&event, "description_html"));
            remove_dataset_file_if_unreferenced(&root, row_value(&event, "image_path"));
            remove_dataset_file_if_unreferenced(&root, row_value(&event, "organizer_image_path"));
            remove_dataset_file_if_unreferenced(&root, &format!("./html/{id}_gtr2.html"));
        }
        "championship" => {
            let quests_path = root.join("quests.csv");
            let championships_path = root.join("championships.csv");
            let (quest_headers, mut quests) = read_dataset_table(&quests_path)?;
            let (championship_headers, mut championship_rows) =
                read_dataset_table(&championships_path)?;
            let championship = quests
                .iter()
                .find(|row| row_value(row, "id") == id && row_value(row, "type") == "championship")
                .cloned()
                .ok_or_else(|| format!("Championship not found: {id}"))?;
            quests.retain(|row| row_value(row, "id") != id);
            championship_rows.retain(|row| row_value(row, "championship_id") != id);
            update_dataset_references(&root, id, "")?;
            write_dataset_table(&quests_path, &quest_headers, &quests)?;
            write_dataset_table(
                &championships_path,
                &championship_headers,
                &championship_rows,
            )?;
            remove_dataset_file_if_unreferenced(
                &root,
                row_value(&championship, "description_html"),
            );
            remove_dataset_file_if_unreferenced(&root, row_value(&championship, "image_path"));
            remove_dataset_file_if_unreferenced(
                &root,
                row_value(&championship, "organizer_image_path"),
            );
        }
        "job" => {
            let events_path = root.join("events.csv");
            let obligations_path = root.join("obligations.csv");
            let (event_headers, mut events) = read_dataset_table(&events_path)?;
            let (obligation_headers, mut obligations) = read_dataset_table(&obligations_path)?;
            let job = events
                .iter()
                .find(|row| row_value(row, "id") == id && row_value(row, "type") == "work")
                .cloned()
                .ok_or_else(|| format!("Job not found: {id}"))?;
            events.retain(|row| row_value(row, "id") != id);
            obligations.retain(|row| row_value(row, "event_id") != id);
            update_dataset_references(&root, id, "")?;
            write_dataset_table(&events_path, &event_headers, &events)?;
            write_dataset_table(&obligations_path, &obligation_headers, &obligations)?;
            remove_dataset_file_if_unreferenced(&root, row_value(&job, "description_html"));
            remove_dataset_file_if_unreferenced(&root, row_value(&job, "image_path"));
            remove_dataset_file_if_unreferenced(&root, row_value(&job, "logo_image_path"));
            remove_dataset_file_if_unreferenced(&root, &format!("./img/thumb_{id}.jpeg"));
        }
        "venture" => {
            let events_path = root.join("events.csv");
            let obligations_path = root.join("obligations.csv");
            let (event_headers, mut events) = read_dataset_table(&events_path)?;
            let (obligation_headers, mut obligations) = read_dataset_table(&obligations_path)?;
            let venture = events
                .iter()
                .find(|row| {
                    row_value(row, "id") == id
                        && matches!(row_value(row, "type"), "trade" | "finance")
                })
                .cloned()
                .ok_or_else(|| format!("Venture not found: {id}"))?;
            events.retain(|row| row_value(row, "id") != id);
            obligations.retain(|row| row_value(row, "event_id") != id);
            update_dataset_references(&root, id, "")?;
            write_dataset_table(&events_path, &event_headers, &events)?;
            write_dataset_table(&obligations_path, &obligation_headers, &obligations)?;
            remove_dataset_file_if_unreferenced(&root, row_value(&venture, "description_html"));
            remove_dataset_file_if_unreferenced(&root, row_value(&venture, "image_path"));
            remove_dataset_file_if_unreferenced(&root, &format!("./img/thumb_{id}.jpeg"));
        }
        "sponsor" => {
            let path = root.join("sponsors.csv");
            let (headers, mut rows) = read_dataset_table(&path)?;
            if !rows.iter().any(|row| row_value(row, "id") == id) {
                return Err(format!("Sponsor not found: {id}"));
            }
            rows.retain(|row| row_value(row, "id") != id);
            write_dataset_table(&path, &headers, &rows)?;
        }
        "progression_edge" => {
            let path = if root.join("progression_edges_draft.csv").is_file() {
                root.join("progression_edges_draft.csv")
            } else {
                root.join("progression_edges.csv")
            };
            let (headers, mut rows) = read_dataset_table(&path)?;
            if !rows.iter().any(|row| row_value(row, "id") == id) {
                return Err(format!("Progression edge not found: {id}"));
            }
            rows.retain(|row| row_value(row, "id") != id);
            write_dataset_table(&path, &headers, &rows)?;
        }
        _ => return Err(format!("Unsupported dataset entry type: {}", request.kind)),
    }
    Ok(())
}

const ADDON_CSV_FILES: &[&str] = &[
    "objects.csv",
    "costs.csv",
    "cost_rules.csv",
    "cost_rule_conditions.csv",
    "events.csv",
    "event_outcomes.csv",
    "event_results.csv",
    "quests.csv",
    "championships.csv",
    "progression_edges.csv",
    "obligations.csv",
    "conditions.csv",
    "condition_groups.csv",
    "requirement_bindings.csv",
    "effects.csv",
    "effect_bindings.csv",
    "numeric_modifiers.csv",
    "sponsors.csv",
    "encounter_config.csv",
    "encounter_actions.csv",
    "encounter_attributes.csv",
    "encounter_objects.csv",
    "encounter_opponents.csv",
    "encounter_outcomes.csv",
    "texts.csv",
];

fn addon_key_columns(file: &str) -> &'static [usize] {
    match file {
        "championships.csv" => &[0, 1],
        "event_outcomes.csv" => &[0, 1],
        "cost_rule_conditions.csv" => &[0, 1, 2, 3, 4],
        _ => &[0],
    }
}

fn normalize_addon_id(value: &str) -> Result<String, String> {
    let id = dataset_car_id(value)?;
    if id.is_empty() {
        return Err("Add-on manifest must provide a non-empty id".into());
    }
    Ok(id)
}

fn safe_addon_path(name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if path.is_absolute() {
        return Err(format!("Add-on entry '{name}' uses an absolute path"));
    }
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => relative.push(part),
            std::path::Component::CurDir => {}
            _ => return Err(format!("Add-on entry '{name}' contains path traversal")),
        }
    }
    if relative.as_os_str().is_empty() {
        return Err(format!("Add-on entry '{name}' has an empty path"));
    }
    Ok(relative)
}

fn addon_entry_is_allowed(relative: &Path) -> bool {
    let Some(first) = relative.components().next() else {
        return false;
    };
    let std::path::Component::Normal(first) = first else {
        return false;
    };
    let first = first.to_string_lossy();
    if relative
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_lowercase().as_str(),
                "py" | "sh" | "exe" | "dll" | "so" | "dylib" | "js"
            )
        })
    {
        return false;
    }
    if first == "html" || first == "img" || first == "fonts" {
        return true;
    }
    relative.components().count() == 1 && ADDON_CSV_FILES.iter().any(|file| *file == first.as_ref())
}

fn addon_row_key(headers: &[String], row: &DatasetCsvRow, indices: &[usize]) -> String {
    indices
        .iter()
        .map(|index| {
            headers
                .get(*index)
                .map(|header| row_value(row, header).trim().to_string())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn merge_addon_tables(staging: &Path, root: &Path) -> Result<(), String> {
    for filename in ADDON_CSV_FILES {
        let pack_path = staging.join(filename);
        if !pack_path.is_file() {
            continue;
        }
        let (pack_headers, pack_rows) = read_dataset_table(&pack_path)?;
        if pack_headers.is_empty() || pack_rows.is_empty() {
            continue;
        }
        let base_path = root.join(filename);
        if !base_path.is_file() {
            return Err(format!(
                "Add-on table {filename} cannot be merged because the dataset has no such table"
            ));
        }
        let (mut base_headers, mut base_rows) = read_dataset_table(&base_path)?;
        let indices = addon_key_columns(filename);
        let key_headers = indices
            .iter()
            .map(|index| {
                pack_headers
                    .get(*index)
                    .cloned()
                    .ok_or_else(|| format!("Add-on table {filename} has no key column"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if key_headers
            .iter()
            .any(|header| !base_headers.iter().any(|base| base == header))
        {
            return Err(format!(
                "Add-on table {filename} uses a key column that the dataset does not have"
            ));
        }
        let mut existing_keys = base_rows
            .iter()
            .map(|row| {
                key_headers
                    .iter()
                    .map(|header| row_value(row, header).trim().to_string())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect::<HashSet<_>>();
        let mut pack_keys = HashSet::new();
        for row in &pack_rows {
            let key = addon_row_key(&pack_headers, row, indices);
            if key.trim_matches('|').trim().is_empty() {
                return Err(format!(
                    "Add-on table {filename} contains a row without a key"
                ));
            }
            if !pack_keys.insert(key.clone()) {
                return Err(format!(
                    "Add-on table {filename} contains duplicate key '{key}'"
                ));
            }
            if !existing_keys.insert(key.clone()) {
                return Err(format!(
                    "Add-on table {filename} would replace existing key '{key}'"
                ));
            }
        }
        for header in &pack_headers {
            if !base_headers.iter().any(|base| base == header) {
                base_headers.push(header.clone());
            }
        }
        base_rows.extend(pack_rows);
        write_dataset_table(&base_path, &base_headers, &base_rows)?;
    }
    Ok(())
}

fn addon_html_is_readable(path: &Path, text: &str) -> Result<(), String> {
    if text.lines().count() <= 1 && text.len() > 200 {
        return Err(format!(
            "Add-on HTML {} must be human-readable, one element per line",
            path.display()
        ));
    }
    if text.lines().any(|line| line.len() > 1000) {
        return Err(format!(
            "Add-on HTML {} contains an overly long line; keep the HTML human-readable",
            path.display()
        ));
    }
    Ok(())
}

fn copy_addon_assets(staging: &Path, root: &Path, added: &mut Vec<PathBuf>) -> Result<(), String> {
    for folder in ["html", "img", "fonts"] {
        let source_root = staging.join(folder);
        if !source_root.is_dir() {
            continue;
        }
        let mut stack = vec![source_root.clone()];
        while let Some(directory) = stack.pop() {
            for entry in std::fs::read_dir(&directory)
                .map_err(|error| format!("Cannot read add-on assets: {error}"))?
            {
                let entry = entry.map_err(|error| format!("Cannot read add-on asset: {error}"))?;
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let relative = path
                    .strip_prefix(staging)
                    .map_err(|error| format!("Cannot resolve add-on asset path: {error}"))?;
                let destination = root.join(relative);
                if destination.exists() {
                    return Err(format!(
                        "Add-on would replace existing asset {}",
                        destination.display()
                    ));
                }
                if path.extension().and_then(|value| value.to_str()) == Some("html") {
                    let text = std::fs::read_to_string(&path)
                        .map_err(|error| format!("Cannot read add-on HTML: {error}"))?;
                    addon_html_is_readable(&path, &text)?;
                }
                if let Some(parent) = destination.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|error| format!("Cannot create asset folder: {error}"))?;
                }
                std::fs::copy(&path, &destination)
                    .map_err(|error| format!("Cannot install add-on asset: {error}"))?;
                added.push(destination);
            }
        }
    }
    Ok(())
}

fn validate_addon_asset_references(staging: &Path, root: &Path) -> Result<(), String> {
    for filename in ADDON_CSV_FILES {
        let pack_path = staging.join(filename);
        if !pack_path.is_file() {
            continue;
        }
        let (headers, rows) = read_dataset_table(&pack_path)?;
        for row in rows {
            for header in &headers {
                let value = row_value(&row, header).trim();
                let relative = value
                    .strip_prefix("./")
                    .or_else(|| value.strip_prefix(".\\"))
                    .or_else(|| (!value.starts_with('/')).then_some(value));
                let Some(relative) = relative else {
                    continue;
                };
                if !(relative.starts_with("img/")
                    || relative.starts_with("html/")
                    || relative.starts_with("fonts/"))
                {
                    continue;
                }
                let package_asset = staging.join(relative);
                let dataset_asset = root.join(relative);
                if !package_asset.exists() && !dataset_asset.exists() {
                    return Err(format!(
                        "Add-on references missing asset '{value}' in {filename}"
                    ));
                }
            }
        }
    }
    Ok(())
}

fn import_addon_from_archive(root: &Path, archive_path: &Path) -> Result<DatasetAddonInfo, String> {
    let file = std::fs::File::open(archive_path)
        .map_err(|error| format!("Cannot open add-on archive: {error}"))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| format!("Cannot read add-on archive: {error}"))?;
    let mut manifest_text = String::new();
    let mut manifest_file = archive
        .by_name("addon.json")
        .map_err(|_| "Add-on archive must contain addon.json at its root".to_string())?;
    manifest_file
        .read_to_string(&mut manifest_text)
        .map_err(|error| format!("Cannot read add-on manifest: {error}"))?;
    drop(manifest_file);
    let mut manifest: DatasetAddonManifest = serde_json::from_str(&manifest_text)
        .map_err(|error| format!("Cannot parse add-on manifest: {error}"))?;
    manifest.id = normalize_addon_id(&manifest.id)?;
    if manifest.name.trim().is_empty() {
        return Err("Add-on manifest must provide a name".into());
    }
    let catalog = GameCatalog::load_from_directory(root);
    let dataset_id = dataset_identity(&root.to_string_lossy(), &catalog);
    if !manifest.base_dataset_id.trim().is_empty() && manifest.base_dataset_id.trim() != dataset_id
    {
        return Err(format!(
            "Add-on targets dataset '{}', but the selected dataset is '{}'",
            manifest.base_dataset_id, dataset_id
        ));
    }
    let current_revision = config_u32(&catalog, "dataset_revision", 1);
    if manifest.base_dataset_revision != 0 && manifest.base_dataset_revision != current_revision {
        return Err(format!(
            "Add-on targets dataset revision {}, but the current revision is {}",
            manifest.base_dataset_revision, current_revision
        ));
    }
    let mut registry = read_addon_registry(root)?;
    if registry.addons.iter().any(|addon| addon.id == manifest.id) {
        return Err(format!("Add-on '{}' is already installed", manifest.id));
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let staging = std::env::temp_dir().join(format!("ttrpg-addon-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&staging)
        .map_err(|error| format!("Cannot create add-on staging folder: {error}"))?;

    let mut extracted = HashSet::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Cannot read add-on entry: {error}"))?;
        if entry.is_dir() {
            continue;
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err("Add-on archives must not contain symbolic links".into());
        }
        let Some(enclosed) = entry.enclosed_name() else {
            return Err(format!(
                "Add-on entry '{}' contains path traversal",
                entry.name()
            ));
        };
        let enclosed_text = enclosed.to_string_lossy();
        let relative = safe_addon_path(enclosed_text.as_ref())?;
        if relative == Path::new("addon.json") {
            continue;
        }
        if !addon_entry_is_allowed(&relative) {
            return Err(format!(
                "Add-on entry '{}' is not allowed. Content packs may add CSV tables and html, img, or fonts assets.",
                relative.display()
            ));
        }
        if !extracted.insert(relative.clone()) {
            return Err(format!(
                "Add-on archive contains duplicate entry '{}'",
                relative.display()
            ));
        }
        let destination = staging.join(&relative);
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Cannot create add-on folder: {error}"))?;
        }
        let mut output = std::fs::File::create(&destination)
            .map_err(|error| format!("Cannot extract add-on entry: {error}"))?;
        std::io::copy(&mut entry, &mut output)
            .map_err(|error| format!("Cannot extract add-on entry: {error}"))?;
    }

    let mut backups: HashMap<PathBuf, Vec<u8>> = HashMap::new();
    for filename in ADDON_CSV_FILES {
        let base_path = root.join(filename);
        if staging.join(filename).is_file() && base_path.is_file() {
            let bytes = std::fs::read(&base_path)
                .map_err(|error| format!("Cannot back up {filename}: {error}"))?;
            backups.insert(base_path, bytes);
        }
    }
    let mut added_assets: Vec<PathBuf> = Vec::new();
    let result = (|| -> Result<(), String> {
        merge_addon_tables(&staging, root)?;
        copy_addon_assets(&staging, root, &mut added_assets)?;
        validate_addon_asset_references(&staging, root)?;
        let report = validate_dataset_directory(root);
        if !report.is_valid() {
            return Err(format!(
                "Add-on validation failed: {}",
                report.errors.join("; ")
            ));
        }
        Ok(())
    })();
    if let Err(error) = result {
        for (path, bytes) in backups {
            let _ = std::fs::write(&path, bytes);
        }
        for path in added_assets.iter().rev() {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }

    registry.addons.push(manifest.clone());
    registry
        .addons
        .sort_by(|left, right| left.id.cmp(&right.id));
    if let Err(error) = write_addon_registry(root, &registry) {
        for (path, bytes) in backups {
            let _ = std::fs::write(&path, bytes);
        }
        for path in added_assets.iter().rev() {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }
    GameCatalog::clear_cached_directory(root);
    let _ = std::fs::remove_dir_all(&staging);
    Ok(DatasetAddonInfo {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        description: manifest.description,
    })
}

#[tauri::command]
fn import_dataset_addon(
    dataset_path: String,
    archive_path: String,
) -> Result<DatasetAddonInfo, String> {
    let root = dataset_editor_root(&dataset_path)?;
    import_addon_from_archive(&root, Path::new(&archive_path))
}

#[tauri::command]
fn list_dataset_addons(dataset_path: String) -> Result<Vec<DatasetAddonInfo>, String> {
    let root = dataset_editor_root(&dataset_path)?;
    let registry = read_addon_registry(&root)?;
    Ok(registry
        .addons
        .into_iter()
        .map(|addon| DatasetAddonInfo {
            id: addon.id,
            name: addon.name,
            version: addon.version,
            description: addon.description,
        })
        .collect())
}

#[tauri::command]
fn save_dataset_car(request: DatasetCarRequest) -> Result<DatasetEditorCar, String> {
    if request.name.trim().is_empty()
        || request.price < 0
        || request.weight_kg <= 0
        || request.max_power_hp <= 0
    {
        return Err("Car name, price, weight, and power are required".into());
    }
    for key in [
        "tires", "oil", "engine", "gearbox", "brakes", "cosmetic", "bolt_on", "factory",
    ] {
        if request
            .maintenance_costs
            .get(key)
            .is_some_and(|amount| *amount < 0)
        {
            return Err(format!("Maintenance cost '{key}' cannot be negative"));
        }
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let objects_path = root.join("objects.csv");
    let costs_path = root.join("costs.csv");
    let rules_path = root.join("cost_rules.csv");
    let conditions_path = root.join("cost_rule_conditions.csv");
    let (object_headers, mut objects) = read_dataset_table(&objects_path)?;
    let (cost_headers, mut costs) = read_dataset_table(&costs_path)?;
    let (rule_headers, mut rules) = read_dataset_table(&rules_path)?;
    let (condition_headers, mut conditions) = read_dataset_table(&conditions_path)?;
    let id = dataset_car_id(&request.name)?;
    let old_id = request.edit_id.clone().unwrap_or_else(|| id.clone());
    let existing = objects
        .iter()
        .find(|row| row_value(row, "id") == old_id)
        .cloned();
    if request.edit_id.is_some() && existing.is_none() {
        return Err(format!("Car not found: {old_id}"));
    }
    if objects
        .iter()
        .any(|row| row_value(row, "id") == id && row_value(row, "id") != old_id)
    {
        return Err(format!("Car ID already exists: {id}"));
    }
    if existing
        .as_ref()
        .is_some_and(|row| row_value(row, "type") != "vehicle")
    {
        return Err(format!("Object is not a vehicle: {old_id}"));
    }
    let old_image_path = existing.as_ref().map(|row| {
        row_value(row, "image_path")
            .trim_start_matches("./")
            .to_owned()
    });
    objects.retain(|row| row_value(row, "id") != old_id);
    let old_prefix = format!("{old_id}_");
    costs.retain(|row| !row_value(row, "id").starts_with(&old_prefix));
    rules.retain(|row| {
        !row_value(row, "id").starts_with(&old_prefix)
            && !row_value(row, "cost_id").starts_with(&old_prefix)
    });
    conditions.retain(|row| !row_value(row, "rule_id").starts_with(&old_prefix));

    let mut car = existing
        .clone()
        .unwrap_or_else(|| empty_dataset_row(&object_headers));
    set_row_value(&mut car, "id", &id);
    set_row_value(&mut car, "type", "vehicle");
    set_row_value(&mut car, "name", request.name.trim());
    set_row_value(&mut car, "price", request.price.to_string());
    set_row_value(&mut car, "weight_kg", request.weight_kg.to_string());
    set_row_value(&mut car, "max_power_hp", request.max_power_hp.to_string());
    set_row_value(&mut car, "description_html", format!("./html/{id}.html"));
    set_row_value(&mut car, "requires_object_ids", request.trailer_id.trim());
    set_row_value(&mut car, "image_path", format!("./img/{id}.jpeg"));
    set_row_value(&mut car, "resale_initial_percent", "0.75");
    set_row_value(&mut car, "resale_annual_percent", "0.9");
    set_row_value(&mut car, "resale_min_percent", "0.1");
    set_row_value(&mut car, "availability_days", "5");

    let maintenance = [
        (1, "tires", "Tire set", 0.025),
        (2, "oil", "Oil change", 0.0075),
        (3, "engine", "Engine rebuild", 0.12),
        (4, "gearbox", "Gearbox rebuild", 0.08),
        (6, "brakes", "Brake service", 0.03),
        (7, "cosmetic", "Cosmetic repair", 0.01),
        (8, "bolt_on", "Bolt-on repair", 0.06),
        (9, "factory", "Factory rebuild", 0.2),
    ];
    let mut maintenance_ids = Vec::new();
    let mut cost_map = HashMap::new();
    for (slot, key, label, rate) in maintenance {
        let cost_id = format!("{id}_{key}");
        let mut cost = empty_dataset_row(&cost_headers);
        set_row_value(&mut cost, "id", &cost_id);
        set_row_value(&mut cost, "name", label);
        let amount = request
            .maintenance_costs
            .get(key)
            .copied()
            .unwrap_or_else(|| rounded_cost(request.price, rate));
        set_row_value(&mut cost, "amount", amount.to_string());
        set_row_value(
            &mut cost,
            "cosmetic",
            if key == "cosmetic" { "true" } else { "false" },
        );
        costs.push(cost.clone());
        cost_map.insert(cost_id.clone(), cost);
        maintenance_ids.push(cost_id.clone());
        set_row_value(&mut car, &format!("cost_{slot}"), cost_id);
        set_row_value(&mut car, &format!("service_{slot}_interval_days"), "0");
    }
    for slot in [5, 10, 11, 12, 13, 14, 15] {
        set_row_value(&mut car, &format!("cost_{slot}"), "");
        set_row_value(&mut car, &format!("service_{slot}_interval_days"), "0");
    }
    objects.push(car.clone());

    for (key, mode, trigger, interval) in [
        ("tires", "object_service", "event_completed", "0"),
        ("oil", "object_service", "event_completed", "0"),
        ("engine", "charge", "day_elapsed", "365"),
        ("gearbox", "charge", "day_elapsed", "365"),
    ] {
        let cost_id = format!("{id}_{key}");
        let mut rule = empty_dataset_row(&rule_headers);
        let rule_id = format!(
            "{id}_{key}_{}",
            if trigger == "event_completed" {
                "race"
            } else {
                "annual"
            }
        );
        set_row_value(&mut rule, "id", &rule_id);
        set_row_value(&mut rule, "cost_id", &cost_id);
        set_row_value(&mut rule, "trigger_type", trigger);
        set_row_value(&mut rule, "amount_multiplier", "1.0");
        set_row_value(&mut rule, "probability", "1.0");
        set_row_value(&mut rule, "interval_days", interval);
        set_row_value(&mut rule, "charge_mode", "immediate");
        set_row_value(&mut rule, "resolution_mode", mode);
        rules.push(rule);
        let mut condition = empty_dataset_row(&condition_headers);
        set_row_value(&mut condition, "rule_id", rule_id);
        set_row_value(&mut condition, "subject_type", "object");
        set_row_value(&mut condition, "subject_ref", "id");
        set_row_value(&mut condition, "operator", "contains");
        set_row_value(&mut condition, "value", &id);
        conditions.push(condition);
    }

    write_dataset_table(&objects_path, &object_headers, &objects)?;
    write_dataset_table(&costs_path, &cost_headers, &costs)?;
    write_dataset_table(&rules_path, &rule_headers, &rules)?;
    write_dataset_table(&conditions_path, &condition_headers, &conditions)?;
    update_dataset_references(&root, &old_id, &id)?;

    let image_dir = root.join("img");
    let html_dir = root.join("html");
    std::fs::create_dir_all(&image_dir).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&html_dir).map_err(|error| error.to_string())?;
    let image_path = image_dir.join(format!("{id}.jpeg"));
    let thumbnail_path = image_dir.join(format!("thumb_{id}.jpeg"));
    if let Some(image) = request.image_base64 {
        std::fs::write(
            &image_path,
            BASE64.decode(image).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("Cannot save car image: {error}"))?;
        let thumbnail = request
            .thumbnail_base64
            .ok_or_else(|| "Car thumbnail is missing".to_string())?;
        std::fs::write(
            &thumbnail_path,
            BASE64
                .decode(thumbnail)
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("Cannot save car thumbnail: {error}"))?;
    } else if let Some(old) = &existing {
        let old_image = root.join(row_value(old, "image_path").trim_start_matches("./"));
        let old_thumbnail = old_image.with_file_name(format!(
            "thumb_{}.jpeg",
            old_image
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
        ));
        std::fs::copy(old_image, &image_path).map_err(|error| error.to_string())?;
        if old_thumbnail.is_file() {
            std::fs::copy(old_thumbnail, &thumbnail_path).map_err(|error| error.to_string())?;
        }
    } else {
        return Err("A picture is required for a new car".into());
    }
    if old_id != id {
        if let Some(old_image) = old_image_path {
            remove_dataset_file_if_unreferenced(&root, &format!("./{old_image}"));
        }
        remove_dataset_file_if_unreferenced(&root, &format!("./html/{old_id}.html"));
        remove_dataset_file_if_unreferenced(&root, &format!("./img/thumb_{old_id}.jpeg"));
    }
    let maintenance_refs = maintenance_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let car_template = load_editor_html_template(&root, "car.html", DEFAULT_CAR_HTML_TEMPLATE)?;
    std::fs::write(
        html_dir.join(format!("{id}.html")),
        vehicle_html(&car_template, &car, &cost_map, &maintenance_refs),
    )
    .map_err(|error| format!("Cannot save car HTML: {error}"))?;
    let config_path = root.join("config.csv");
    let (config_headers, mut config_rows) = read_dataset_table(&config_path)?;
    if let Some(row) = config_rows
        .iter_mut()
        .find(|row| row_value(row, "variable") == "dataset_revision")
    {
        let revision = row_value(row, "value").parse::<u32>().unwrap_or(0) + 1;
        set_row_value(row, "value", revision.to_string());
        write_dataset_table(&config_path, &config_headers, &config_rows)?;
    }
    Ok(DatasetEditorCar {
        id: id.clone(),
        name: request.name.trim().into(),
        price: request.price,
        weight_kg: request.weight_kg,
        max_power_hp: request.max_power_hp,
        trailer_id: request.trailer_id.trim().into(),
        image_path: format!("./img/{id}.jpeg"),
        maintenance_costs: request.maintenance_costs,
    })
}

fn write_optional_editor_image(
    root: &Path,
    image_path: &Path,
    old_image_path: Option<&str>,
    image_base64: Option<String>,
    placeholder: &str,
) -> Result<(), String> {
    if let Some(image) = image_base64 {
        std::fs::write(
            image_path,
            BASE64.decode(image).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("Cannot save editor image: {error}"))?;
    } else if let Some(old_path) = old_image_path {
        let old_path = root.join(old_path.trim_start_matches("./"));
        if old_path.is_file() {
            std::fs::copy(old_path, image_path).map_err(|error| error.to_string())?;
        }
    } else if !image_path.is_file() {
        let placeholder_path = root.join(placeholder.trim_start_matches("./"));
        if placeholder_path.is_file() {
            std::fs::copy(placeholder_path, image_path).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn generate_editor_thumbnail(source: &Path, target: &Path) -> Result<(), String> {
    let image = image::open(source)
        .map_err(|error| format!("Cannot read job image {}: {error}", source.display()))?;
    image
        .resize_to_fill(400, 300, FilterType::Lanczos3)
        .save_with_format(target, ImageFormat::Jpeg)
        .map_err(|error| {
            format!(
                "Cannot generate job thumbnail {}: {error}",
                target.display()
            )
        })
}

const DEFAULT_RACE_HTML_TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{{name}}</title>
    <link rel="stylesheet" href="./gtr-theme.css">
    <link rel="stylesheet" href="./gtr-card.css">
  </head>
  <body class="catalog-page">
    <div class="catalog-container">
      <main class="catalog-card red">
        <div class="catalog-card-inner">
          <div class="catalog-image">
            <img src="../img/{{image}}" alt="{{name}}">
          </div>
          <section class="catalog-details">
            <h2>EVENT DETAILS</h2>
            <ul>
              <li>
                <span class="catalog-label">DATE</span>
                <span class="catalog-value">DAY {{day}}</span>
              </li>
              <li>
                <span class="catalog-label">ENTRY FEE</span>
                <span class="catalog-value">£{{fee}}</span>
              </li>
              <li>
                <span class="catalog-label">REWARD POOL</span>
                <span class="catalog-value">£{{reward}}</span>
              </li>
              <li>
                <span class="catalog-label">POSITION REWARDS</span>
                <span class="catalog-value">
                  <ul>{{position_rewards}}</ul>
                </span>
              </li>
            </ul>
          </section>
        </div>
      </main>
      <aside class="catalog-side red">
        <div class="catalog-logo-row">
          <img class="catalog-logo" src="../img/{{organizer_image}}" alt="{{organizer_name}} logo">
          <div>
            <h2>{{organizer_name}}</h2>
            <p>Organizer</p>
          </div>
          {{championship_logo}}
        </div>
        <h1>{{name}}</h1>
        <p>{{description}}</p>
      </aside>
    </div>
  </body>
</html>"#;

const DEFAULT_RACE_GTR2_TEMPLATE: &str = r#"<p>GTR2 instructions for most fidelity:</p>
<p>Enter 'Race Weekend'</p>
<ul>
  <li>Circuit: {track}</li>
  <li>Class: {class}</li>
  <li>Car: {car}</li>
  <li>Qualifying: {qualifying}</li>
  <li>Distance: {distance}</li>
  <li>Race Start Time: {race_time}</li>
  <li>Start Grid: {start_grid}</li>
  <li>Opponents: {opponents}</li>
</ul>
<p>... and adapt the rest to your skills.</p>
"#;

const DEFAULT_JOB_HTML_TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{{name}}</title>
    <link rel="stylesheet" href="./gtr-theme.css">
    <link rel="stylesheet" href="./gtr-card.css">
  </head>
  <body class="catalog-page">
    <div class="catalog-container">
      <main class="catalog-card silver">
        <div class="catalog-card-inner">
          <div class="catalog-image">
            <img src="../img/{{image}}" alt="{{name}}">
          </div>
          <section class="catalog-details">
            <h2>JOB DETAILS</h2>
            <ul>
              <li>
                <span class="catalog-label">TYPE</span>
                <span class="catalog-value">work</span>
              </li>
              <li>
                <span class="catalog-label">STAMINA TO APPLY</span>
                <span class="catalog-value">{{attempt_stamina}}</span>
              </li>
              <li>
                <span class="catalog-label">SUCCESS RATE</span>
                <span class="catalog-value">{{success_rate}}%</span>
              </li>
              <li>
                <span class="catalog-label">STAMINA PER WORKDAY</span>
                <span class="catalog-value">{{workday_stamina}}</span>
              </li>
              <li>
                <span class="catalog-label">PAYOUT</span>
                <span class="catalog-value">£{{payout}} / {{payout_frequency}}</span>
              </li>
            </ul>
          </section>
        </div>
      </main>
      <aside class="catalog-side silver">
        <div class="catalog-logo-row">
          <img class="catalog-logo" src="../img/{{logo_image}}" alt="Employer logo">
          <div>
            <h2>Employer</h2>
          </div>
        </div>
        <h1>{{name}}</h1>
        <p>{{description}}</p>
      </aside>
    </div>
  </body>
</html>"#;

fn load_job_description(root: &Path, description_path: &str) -> String {
    let path = root.join(description_path.trim_start_matches("./"));
    let Ok(html) = std::fs::read_to_string(path) else {
        return description_path.into();
    };
    let Some(start) = html.find("<p>") else {
        return description_path.into();
    };
    let content_start = start + "<p>".len();
    let Some(end) = html[content_start..].find("</p>") else {
        return description_path.into();
    };
    html[content_start..content_start + end].into()
}

fn job_html(
    template: &str,
    row: &DatasetCsvRow,
    workday_stamina: f64,
    description: &str,
) -> String {
    let image = row_value(row, "image_path")
        .trim_start_matches("./img/")
        .trim_start_matches("./");
    let logo_image = row_value(row, "logo_image_path")
        .trim_start_matches("./img/")
        .trim_start_matches("./");
    let frequency = if row_value(row, "payout_freq_type").eq_ignore_ascii_case("once")
        || row_value(row, "payout_freq")
            .parse::<i64>()
            .unwrap_or_default()
            <= 0
    {
        "once".to_string()
    } else {
        format!(
            "every {} {}",
            row_value(row, "payout_freq"),
            row_value(row, "payout_freq_unit")
        )
    };
    render_editor_html_template(
        template,
        &[
            ("name", &escape_dataset_html(row_value(row, "name"))),
            ("image", &escape_dataset_html(image)),
            ("logo_image", &escape_dataset_html(logo_image)),
            (
                "attempt_stamina",
                &escape_dataset_html(row_value(row, "stamina_cost")),
            ),
            (
                "success_rate",
                &escape_dataset_html(
                    &(row_value(row, "success_rate")
                        .parse::<f64>()
                        .unwrap_or_default()
                        * 100.0)
                        .round()
                        .to_string(),
                ),
            ),
            (
                "workday_stamina",
                &escape_dataset_html(&workday_stamina.to_string()),
            ),
            ("payout", &escape_dataset_html(row_value(row, "payout"))),
            ("payout_frequency", &escape_dataset_html(&frequency)),
            ("description", &escape_dataset_html(description)),
        ],
    )
}

const DEFAULT_VENTURE_HTML_TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{{name}}</title>
    <link rel="stylesheet" href="./gtr-theme.css">
    <link rel="stylesheet" href="./gtr-card.css">
  </head>
  <body class="catalog-page">
    <div class="catalog-container">
      <main class="catalog-card silver">
        <div class="catalog-card-inner">
          <div class="catalog-image">
            <img src="../img/{{image}}" alt="{{name}}">
          </div>
          <section class="catalog-details">
            <h2>VENTURE DETAILS</h2>
            <ul>
              <li>
                <span class="catalog-label">TYPE</span>
                <span class="catalog-value">{{activity_type}}</span>
              </li>
              <li>
                <span class="catalog-label">STAMINA TO APPLY</span>
                <span class="catalog-value">{{attempt_stamina}}</span>
              </li>
              <li>
                <span class="catalog-label">SUCCESS RATE</span>
                <span class="catalog-value">{{success_rate}}%</span>
              </li>
              <li>
                <span class="catalog-label">PAYOUT</span>
                <span class="catalog-value">£{{payout}} / {{payout_frequency}}</span>
              </li>
            </ul>
          </section>
        </div>
      </main>
      <aside class="catalog-side silver">
        <h1>{{name}}</h1>
        <p>{{description}}</p>
      </aside>
    </div>
  </body>
</html>"#;

fn venture_html(template: &str, row: &DatasetCsvRow, description: &str) -> String {
    let image = row_value(row, "image_path")
        .trim_start_matches("./img/")
        .trim_start_matches("./");
    let frequency = if row_value(row, "payout_freq_type").eq_ignore_ascii_case("once")
        || row_value(row, "payout_freq")
            .parse::<i64>()
            .unwrap_or_default()
            <= 0
    {
        "once".to_string()
    } else {
        format!(
            "every {} {}",
            row_value(row, "payout_freq"),
            row_value(row, "payout_freq_unit")
        )
    };
    render_editor_html_template(
        template,
        &[
            ("name", &escape_dataset_html(row_value(row, "name"))),
            (
                "activity_type",
                &escape_dataset_html(row_value(row, "type")),
            ),
            ("image", &escape_dataset_html(image)),
            (
                "attempt_stamina",
                &escape_dataset_html(row_value(row, "stamina_cost")),
            ),
            (
                "success_rate",
                &escape_dataset_html(
                    &(row_value(row, "success_rate")
                        .parse::<f64>()
                        .unwrap_or_default()
                        * 100.0)
                        .round()
                        .to_string(),
                ),
            ),
            ("payout", &escape_dataset_html(row_value(row, "payout"))),
            ("payout_frequency", &escape_dataset_html(&frequency)),
            ("description", &escape_dataset_html(description)),
        ],
    )
}

#[tauri::command]
fn save_dataset_job(request: DatasetJobRequest) -> Result<DatasetEditorJob, String> {
    if request.name.trim().is_empty()
        || !(0.0..=1.0).contains(&request.success_rate)
        || request.attempt_stamina < 0.0
        || request.workday_stamina < 0.0
        || request.payout < 0.0
        || request.payout_freq < 0
    {
        return Err("Job name, rates, stamina costs, payout, and frequency must be valid".into());
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let events_path = root.join("events.csv");
    let obligations_path = root.join("obligations.csv");
    let (event_headers, mut events) = read_dataset_table(&events_path)?;
    let (obligation_headers, mut obligations) = read_dataset_table(&obligations_path)?;
    let id = dataset_car_id(&request.name)?;
    let old_id = request.edit_id.clone().unwrap_or_else(|| id.clone());
    let existing = events
        .iter()
        .find(|row| row_value(row, "id") == old_id)
        .cloned();
    if request.edit_id.is_some() && existing.is_none() {
        return Err(format!("Job not found: {old_id}"));
    }
    if events
        .iter()
        .any(|row| row_value(row, "id") == id && row_value(row, "id") != old_id)
    {
        return Err(format!("Job ID already exists: {id}"));
    }
    if existing
        .as_ref()
        .is_some_and(|row| row_value(row, "type") != "work")
    {
        return Err(format!("Event is not a work job: {old_id}"));
    }
    let old_image_path = existing
        .as_ref()
        .map(|row| row_value(row, "image_path").to_owned());
    let old_logo_path = existing
        .as_ref()
        .map(|row| row_value(row, "logo_image_path").to_owned());
    let image_path = if request.image_base64.is_some() {
        format!("./img/{id}.jpeg")
    } else {
        old_image_path
            .clone()
            .unwrap_or_else(|| "./img/event_placeholder.svg".into())
    };
    let logo_image_path = if request.logo_image_base64.is_some() {
        format!("./img/{id}_logo.jpeg")
    } else {
        old_logo_path
            .clone()
            .unwrap_or_else(|| "./img/organizer_180_motor_club.svg".into())
    };
    let mut job = existing.unwrap_or_else(|| empty_dataset_row(&event_headers));
    events.retain(|row| row_value(row, "id") != old_id);
    set_row_value(&mut job, "id", &id);
    set_row_value(&mut job, "name", request.name.trim());
    set_row_value(&mut job, "type", "work");
    set_row_value(&mut job, "resolution_method", "random");
    set_row_value(&mut job, "success_rate", request.success_rate.to_string());
    set_row_value(
        &mut job,
        "stamina_cost",
        request.attempt_stamina.to_string(),
    );
    set_row_value(&mut job, "payout", request.payout.to_string());
    set_row_value(
        &mut job,
        "payout_freq_type",
        request.payout_freq_type.trim(),
    );
    set_row_value(&mut job, "payout_freq", request.payout_freq.to_string());
    set_row_value(
        &mut job,
        "payout_freq_unit",
        request.payout_freq_unit.trim(),
    );
    set_row_value(&mut job, "tags", request.tags.trim());
    set_row_value(&mut job, "description_html", format!("./html/{id}.html"));
    set_row_value(&mut job, "image_path", &image_path);
    set_row_value(&mut job, "logo_image_path", &logo_image_path);
    events.push(job.clone());

    let obligation_id = format!("work_{id}");
    let mut obligation = obligations
        .iter()
        .find(|row| row_value(row, "event_id") == old_id)
        .cloned()
        .unwrap_or_else(|| empty_dataset_row(&obligation_headers));
    obligations.retain(|row| row_value(row, "event_id") != old_id);
    set_row_value(&mut obligation, "id", &obligation_id);
    set_row_value(&mut obligation, "event_id", &id);
    set_row_value(&mut obligation, "resource", "stamina");
    set_row_value(
        &mut obligation,
        "amount",
        request.workday_stamina.to_string(),
    );
    set_row_value(&mut obligation, "interval", "1");
    set_row_value(&mut obligation, "interval_unit", "day");
    set_row_value(&mut obligation, "due_days", "1;2;3;4;5");
    set_row_value(&mut obligation, "fault_limit", "3");
    set_row_value(&mut obligation, "fault_consequence", "end_event");
    set_row_value(&mut obligation, "skip_when_sick", "true");
    set_row_value(&mut obligation, "fault_blocks_payout", "true");
    set_row_value(&mut obligation, "fault_title", "Workday fault");
    set_row_value(
        &mut obligation,
        "fault_message",
        "You did not have enough stamina to work today. This is fault {faults} of {fault_limit}.",
    );
    set_row_value(
        &mut obligation,
        "fault_log",
        "Workday fault recorded ({faults})",
    );
    set_row_value(&mut obligation, "limit_title", "Job lost");
    set_row_value(
        &mut obligation,
        "limit_message",
        "You accumulated {fault_limit} workday faults and were fired.",
    );
    set_row_value(
        &mut obligation,
        "limit_log",
        "Job lost after reaching the workday fault limit",
    );
    obligations.push(obligation);
    write_dataset_table(&events_path, &event_headers, &events)?;
    write_dataset_table(&obligations_path, &obligation_headers, &obligations)?;
    update_dataset_references(&root, &old_id, &id)?;

    let image_dir = root.join("img");
    let html_dir = root.join("html");
    std::fs::create_dir_all(&image_dir).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&html_dir).map_err(|error| error.to_string())?;
    let image_target = image_dir.join(format!("{id}.jpeg"));
    let thumbnail_target = image_dir.join(format!("thumb_{id}.jpeg"));
    if let Some(image) = request.image_base64 {
        std::fs::write(
            &image_target,
            BASE64.decode(image).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("Cannot save job image: {error}"))?;
    } else if old_id != id {
        if let Some(old) = old_image_path.as_deref() {
            let source = root.join(old.trim_start_matches("./"));
            if source.is_file() {
                std::fs::copy(source, &image_target).map_err(|error| error.to_string())?;
            }
        }
        let old_thumbnail = image_dir.join(format!("thumb_{old_id}.jpeg"));
        if old_thumbnail.is_file() {
            std::fs::copy(old_thumbnail, &thumbnail_target).map_err(|error| error.to_string())?;
        }
    }
    generate_editor_thumbnail(&image_target, &thumbnail_target)?;
    let logo_target = image_dir.join(format!("{id}_logo.jpeg"));
    if let Some(logo) = request.logo_image_base64 {
        std::fs::write(
            &logo_target,
            BASE64.decode(logo).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("Cannot save job logo: {error}"))?;
    } else if old_id != id {
        if let Some(old) = old_logo_path.as_deref() {
            let source = root.join(old.trim_start_matches("./"));
            if source.is_file() {
                std::fs::copy(source, &logo_target).map_err(|error| error.to_string())?;
            }
        }
    }
    if old_id != id {
        remove_dataset_file_if_unreferenced(&root, &format!("./html/{old_id}.html"));
        for path in [
            format!("./img/{old_id}.jpeg"),
            format!("./img/thumb_{old_id}.jpeg"),
            format!("./img/{old_id}_logo.jpeg"),
        ] {
            remove_dataset_file_if_unreferenced(&root, &path);
        }
    }
    let template =
        load_editor_html_template(&root, "job_template.html", DEFAULT_JOB_HTML_TEMPLATE)?;
    std::fs::write(
        html_dir.join(format!("{id}.html")),
        job_html(
            &template,
            &job,
            request.workday_stamina,
            &request.description,
        ),
    )
    .map_err(|error| format!("Cannot save job HTML: {error}"))?;
    Ok(DatasetEditorJob {
        id,
        name: request.name.trim().into(),
        success_rate: request.success_rate,
        attempt_stamina: request.attempt_stamina,
        workday_stamina: request.workday_stamina,
        payout: request.payout,
        payout_freq_type: request.payout_freq_type,
        payout_freq: request.payout_freq,
        payout_freq_unit: request.payout_freq_unit,
        tags: request.tags,
        description: request.description,
        image_path,
        logo_image_path,
    })
}

#[tauri::command]
fn save_dataset_venture(request: DatasetVentureRequest) -> Result<DatasetEditorVenture, String> {
    if !matches!(request.activity_type.as_str(), "trade" | "finance")
        || (request.edit_id.is_none() && request.activity_type == "finance")
        || request.name.trim().is_empty()
        || !(0.0..=1.0).contains(&request.success_rate)
        || request.attempt_stamina < 0.0
        || request.payout < 0.0
        || request.payout_freq < 0
        || !request.repayment_amount.is_finite()
        || request.repayment_amount < 0.0
        || (request.activity_type == "finance"
            && (request.repayment_amount <= 0.0
                || request.repayment_interval == 0
                || request.repayment_interval_unit.trim().is_empty()
                || request.repayment_max_payments == 0))
    {
        return Err("Venture type, name, rates, stamina, payout, and frequency must be valid; finance ventures can only be edited".into());
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let events_path = root.join("events.csv");
    let obligations_path = root.join("obligations.csv");
    let (event_headers, mut events) = read_dataset_table(&events_path)?;
    let (obligation_headers, mut obligations) = read_dataset_table(&obligations_path)?;
    let id = if request.activity_type == "finance" {
        request
            .edit_id
            .clone()
            .unwrap_or(dataset_car_id(&request.name)?)
    } else {
        dataset_car_id(&request.name)?
    };
    let old_id = request.edit_id.clone().unwrap_or_else(|| id.clone());
    let existing = events
        .iter()
        .find(|row| row_value(row, "id") == old_id)
        .cloned();
    if request.edit_id.is_some() && existing.is_none() {
        return Err(format!("Venture not found: {old_id}"));
    }
    if events
        .iter()
        .any(|row| row_value(row, "id") == id && row_value(row, "id") != old_id)
    {
        return Err(format!("Venture ID already exists: {id}"));
    }
    if existing
        .as_ref()
        .is_some_and(|row| row_value(row, "type") != request.activity_type)
    {
        return Err(format!("Event is not a trade venture: {old_id}"));
    }
    let obligation_index = obligations
        .iter()
        .position(|row| row_value(row, "event_id") == old_id);
    if request.activity_type == "finance" && obligation_index.is_none() {
        return Err(format!(
            "Loan venture has no repayment obligation: {old_id}"
        ));
    }
    let old_image_path = existing
        .as_ref()
        .map(|row| row_value(row, "image_path").to_owned());
    let image_path = if request.image_base64.is_some() {
        format!("./img/{id}.jpeg")
    } else {
        old_image_path
            .clone()
            .unwrap_or_else(|| "./img/event_placeholder.svg".into())
    };
    let mut venture = existing.unwrap_or_else(|| empty_dataset_row(&event_headers));
    events.retain(|row| row_value(row, "id") != old_id);
    set_row_value(&mut venture, "id", &id);
    set_row_value(&mut venture, "name", request.name.trim());
    set_row_value(&mut venture, "type", &request.activity_type);
    set_row_value(&mut venture, "resolution_method", "random");
    set_row_value(
        &mut venture,
        "success_rate",
        request.success_rate.to_string(),
    );
    set_row_value(
        &mut venture,
        "stamina_cost",
        request.attempt_stamina.to_string(),
    );
    set_row_value(&mut venture, "payout", request.payout.to_string());
    set_row_value(
        &mut venture,
        "payout_freq_type",
        request.payout_freq_type.trim(),
    );
    set_row_value(&mut venture, "payout_freq", request.payout_freq.to_string());
    set_row_value(
        &mut venture,
        "payout_freq_unit",
        request.payout_freq_unit.trim(),
    );
    set_row_value(&mut venture, "tags", request.tags.trim());
    set_row_value(
        &mut venture,
        "description_html",
        format!("./html/{id}.html"),
    );
    set_row_value(&mut venture, "image_path", &image_path);
    set_row_value(&mut venture, "logo_image_path", "");
    events.push(venture.clone());
    write_dataset_table(&events_path, &event_headers, &events)?;
    update_dataset_references(&root, &old_id, &id)?;
    if let Some(index) = obligation_index {
        set_row_value(&mut obligations[index], "event_id", &id);
        set_row_value(
            &mut obligations[index],
            "amount",
            request.repayment_amount.to_string(),
        );
        set_row_value(
            &mut obligations[index],
            "interval",
            request.repayment_interval.to_string(),
        );
        set_row_value(
            &mut obligations[index],
            "interval_unit",
            request.repayment_interval_unit.trim(),
        );
        set_row_value(
            &mut obligations[index],
            "max_payments",
            request.repayment_max_payments.to_string(),
        );
        write_dataset_table(&obligations_path, &obligation_headers, &obligations)?;
    }
    let image_dir = root.join("img");
    let html_dir = root.join("html");
    std::fs::create_dir_all(&image_dir).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&html_dir).map_err(|error| error.to_string())?;
    let image_target = image_dir.join(format!("{id}.jpeg"));
    let thumbnail_target = image_dir.join(format!("thumb_{id}.jpeg"));
    if let Some(image) = request.image_base64 {
        std::fs::write(
            &image_target,
            BASE64.decode(image).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("Cannot save venture image: {error}"))?;
        generate_editor_thumbnail(&image_target, &thumbnail_target)?;
    } else if old_id != id {
        if let Some(old) = old_image_path.as_deref() {
            let source = root.join(old.trim_start_matches("./"));
            if source.is_file() && source.extension().and_then(|ext| ext.to_str()) != Some("svg") {
                std::fs::copy(source, &image_target).map_err(|error| error.to_string())?;
                generate_editor_thumbnail(&image_target, &thumbnail_target)?;
            }
        }
    }
    if old_id != id {
        remove_dataset_file_if_unreferenced(&root, &format!("./html/{old_id}.html"));
        if let Some(old) = old_image_path {
            remove_dataset_file_if_unreferenced(&root, &old);
        }
        remove_dataset_file_if_unreferenced(&root, &format!("./img/thumb_{old_id}.jpeg"));
    }
    let template = load_editor_html_template(
        &root,
        "venture_template.html",
        DEFAULT_VENTURE_HTML_TEMPLATE,
    )?;
    std::fs::write(
        html_dir.join(format!("{id}.html")),
        venture_html(&template, &venture, &request.description),
    )
    .map_err(|error| format!("Cannot save venture HTML: {error}"))?;
    Ok(DatasetEditorVenture {
        id,
        activity_type: request.activity_type,
        name: request.name.trim().into(),
        success_rate: request.success_rate,
        attempt_stamina: request.attempt_stamina,
        payout: request.payout,
        payout_freq_type: request.payout_freq_type,
        payout_freq: request.payout_freq,
        payout_freq_unit: request.payout_freq_unit,
        tags: request.tags,
        description: request.description,
        image_path,
        repayment_amount: request.repayment_amount,
        repayment_interval: request.repayment_interval,
        repayment_interval_unit: request.repayment_interval_unit,
        repayment_max_payments: request.repayment_max_payments,
    })
}
fn organizer_display_name(image_path: &str) -> String {
    let normalized = image_path.to_ascii_lowercase();
    if normalized.contains("royal_club") {
        return "Royal Automobile Club".into();
    }
    if normalized.contains("westuk_club") {
        return "West UK Race Club".into();
    }
    if normalized.contains("fia_")
        || normalized.contains("fia_gt")
        || normalized.contains("fia_n_gt")
    {
        return "FIA".into();
    }
    if normalized.contains("britcar") {
        return "Britcar".into();
    }
    if normalized.contains("goodwood") {
        return "Goodwood Festival of Speed".into();
    }
    if normalized.contains("180_motor_club")
        || normalized.contains("organizer_180")
        || normalized.ends_with("_organizer.jpeg")
        || normalized.ends_with("_organizer.jpg")
        || normalized.ends_with("_organizer.png")
    {
        return "180 Motor Club".into();
    }
    let stem = Path::new(image_path)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Organizer");
    let stem = stem
        .trim_start_matches("organizer_")
        .trim_end_matches("_organizer")
        .replace('_', " ");
    let pretty = stem
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    if pretty.trim().is_empty() {
        "Organizer".into()
    } else {
        pretty
    }
}

fn event_html(
    template: &str,
    row: &DatasetCsvRow,
    description: &str,
    championship: Option<&DatasetCsvRow>,
) -> String {
    let name = escape_dataset_html(row_value(row, "name"));
    let image = escape_dataset_html(
        row_value(row, "image_path")
            .trim_start_matches("./img/")
            .trim_start_matches("./"),
    );
    let day = escape_dataset_html(row_value(row, "day_of_year"));
    let fee = escape_dataset_html(row_value(row, "entry_fee"));
    let reward = escape_dataset_html(row_value(row, "reward_pool"));
    let position_rewards = rewards_html(row_value(row, "position_rewards"));
    let organizer_path = championship
        .map(|champ| row_value(champ, "organizer_image_path").to_string())
        .filter(|path| !path.trim().is_empty())
        .unwrap_or_else(|| row_value(row, "organizer_image_path").to_string());
    let organizer_name = organizer_display_name(&organizer_path);
    let organizer_image = escape_dataset_html(
        organizer_path
            .trim_start_matches("./img/")
            .trim_start_matches("./"),
    );
    let championship_logo = championship
        .map(|champ| {
            let championship_image = row_value(champ, "image_path").trim();
            if championship_image.is_empty() {
                String::new()
            } else {
                format!(
                    r#"<img class="catalog-logo championship" src="../{}" alt="{} logo">"#,
                    escape_dataset_html(
                        championship_image
                            .trim_start_matches("./img/")
                            .trim_start_matches("./"),
                    ),
                    escape_dataset_html(row_value(champ, "name")),
                )
            }
        })
        .unwrap_or_default();
    let description = escape_dataset_html(description);
    render_editor_html_template(
        template,
        &[
            ("name", &name),
            ("image", &image),
            ("day", &day),
            ("fee", &fee),
            ("reward", &reward),
            ("position_rewards", &position_rewards),
            ("organizer_image", &organizer_image),
            ("organizer_name", &organizer_name),
            ("championship_logo", &championship_logo),
            ("description", &description),
        ],
    )
}

const DEFAULT_CHAMPIONSHIP_HTML_TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{{name}}</title>
    <link rel="stylesheet" href="./gtr-theme.css">
    <link rel="stylesheet" href="./gtr-card.css">
  </head>
  <body class="catalog-page">
    <div class="catalog-container">
      <main class="catalog-card gold">
        <div class="catalog-card-inner">
          <div class="catalog-image">
            <img src="../img/{{image}}" alt="{{name}}">
          </div>
          <section class="catalog-details">
            <h2>ENTRY AND REWARDS</h2>
            <ul>
              <li>
                <span class="catalog-label">ENTRY FEE</span>
                <span class="catalog-value">£{{fee}}</span>
              </li>
              <li>
                <span class="catalog-label">REWARDS</span>
                <ul class="catalog-reward-list">{{championship_rewards}}</ul>
              </li>
              <li>
                <span class="catalog-label">LEVEL</span>
                <span class="catalog-value">{{level}}</span>
              </li>
            </ul>
          </section>
        </div>
      </main>
      <aside class="catalog-side gold">
        <div class="catalog-logo-row">
          <img class="catalog-logo" src="../img/{{organizer_image}}" alt="Organizer logo">
          <img class="catalog-logo championship" src="../img/{{image}}" alt="{{name}} logo">
        </div>
        <h1>{{name}}</h1>
        <p>{{description}}</p>
      </aside>
    </div>
  </body>
</html>"#;

fn championship_html(template: &str, row: &DatasetCsvRow, description: &str) -> String {
    let name = escape_dataset_html(row_value(row, "name"));
    let image = escape_dataset_html(
        row_value(row, "image_path")
            .trim_start_matches("./img/")
            .trim_start_matches("./"),
    );
    let fee = escape_dataset_html(row_value(row, "join_fee"));
    let level = escape_dataset_html(row_value(row, "level"));
    let description = escape_dataset_html(description);
    let championship_rewards = championship_rewards_html(row_value(row, "championship_rewards"));
    let organizer_image = escape_dataset_html(
        row_value(row, "organizer_image_path")
            .trim_start_matches("./img/")
            .trim_start_matches("./"),
    );
    render_editor_html_template(
        template,
        &[
            ("name", &name),
            ("image", &image),
            ("fee", &fee),
            ("level", &level),
            ("description", &description),
            ("championship_rewards", &championship_rewards),
            ("organizer_image", &organizer_image),
        ],
    )
}

#[tauri::command]
fn save_dataset_race(request: DatasetRaceRequest) -> Result<DatasetEditorRace, String> {
    if request.name.trim().is_empty()
        || request.day_of_year < 0
        || request.entry_fee < 0
        || request.reward_pool < 0
    {
        return Err("Race name, non-negative day, entry fee, and reward pool are required".into());
    }
    if request.qualifying_sessions.is_some_and(|value| value < 1)
        || request.race_distance_laps.is_some_and(|value| value < 1)
        || request.opponent_count.is_some_and(|value| value < 1)
    {
        return Err(
            "Qualifying sessions, race distance, and opponent count must be positive".into(),
        );
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let path = root.join("events.csv");
    let (headers, mut rows) = read_dataset_table(&path)?;
    let (_, quests) = read_dataset_table(&root.join("quests.csv"))?;
    let championship = quests
        .iter()
        .find(|row| {
            row_value(row, "id") == request.quest_id.trim()
                && row_value(row, "type").eq_ignore_ascii_case("championship")
        })
        .cloned();
    let id = dataset_car_id(&request.name)?;
    let old_id = request.edit_id.clone().unwrap_or_else(|| id.clone());
    let existing = rows
        .iter()
        .find(|row| row_value(row, "id") == old_id)
        .cloned();
    if request.edit_id.is_some() && existing.is_none() {
        return Err(format!("Race not found: {old_id}"));
    }
    if rows
        .iter()
        .any(|row| row_value(row, "id") == id && row_value(row, "id") != old_id)
    {
        return Err(format!("Race ID already exists: {id}"));
    }
    let old_image_path = existing
        .as_ref()
        .map(|row| row_value(row, "image_path").to_owned());
    let old_organizer_image_path = existing
        .as_ref()
        .map(|row| row_value(row, "organizer_image_path").to_owned());
    let image_path = if request.image_base64.is_some() {
        format!("./img/{id}.jpeg")
    } else {
        existing
            .as_ref()
            .map(|row| row_value(row, "image_path").to_owned())
            .unwrap_or_else(|| "./img/event_placeholder.svg".into())
    };
    let mut organizer_image_path = if request.organizer_image_base64.is_some() {
        format!("./img/{id}_organizer.jpeg")
    } else {
        existing
            .as_ref()
            .map(|row| row_value(row, "organizer_image_path").to_owned())
            .filter(|path| !path.trim().is_empty())
            .unwrap_or_else(|| "./img/organizer_180_motor_club.svg".into())
    };
    if let Some(champ) = &championship {
        let championship_organizer = row_value(champ, "organizer_image_path");
        if !championship_organizer.trim().is_empty() {
            organizer_image_path = championship_organizer.to_string();
        }
    }
    rows.retain(|row| row_value(row, "id") != old_id);
    let mut race = existing.unwrap_or_else(|| empty_dataset_row(&headers));
    set_row_value(&mut race, "id", &id);
    set_row_value(&mut race, "name", request.name.trim());
    set_row_value(
        &mut race,
        "type",
        request.event_type.as_deref().unwrap_or("race").trim(),
    );
    set_row_value(&mut race, "day_of_year", request.day_of_year.to_string());
    set_row_value(&mut race, "entry_fee", request.entry_fee.to_string());
    set_row_value(&mut race, "reward_pool", request.reward_pool.to_string());
    set_row_value(&mut race, "tags", request.tags.trim());
    set_row_value(
        &mut race,
        "required_license_id",
        request.required_license_id.trim(),
    );
    set_row_value(
        &mut race,
        "required_object_ids",
        request.required_object_ids.trim(),
    );
    set_row_value(&mut race, "quest_id", request.quest_id.trim());
    set_row_value(
        &mut race,
        "position_rewards",
        request.position_rewards.trim(),
    );
    set_row_value(&mut race, "description_html", format!("./html/{id}.html"));
    set_row_value(&mut race, "image_path", &image_path);
    set_row_value(&mut race, "organizer_image_path", &organizer_image_path);
    set_row_value(&mut race, "resolution_method", "manual");
    set_row_value(&mut race, "success_rate", "1");
    let is_race = request
        .tags
        .split(';')
        .any(|tag| tag.trim().eq_ignore_ascii_case("race"));
    if is_race {
        let venue_name = request
            .venue_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                let existing = row_value(&race, "venue_name").trim();
                if existing.is_empty() {
                    infer_race_venue(&request.name)
                } else {
                    existing.to_string()
                }
            });
        set_row_value(&mut race, "venue_name", venue_name);
        let race_class = request
            .race_class
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                let existing = row_value(&race, "race_class").trim();
                if existing.is_empty() {
                    editor_race_class(&root, request.quest_id.trim())
                } else {
                    existing.to_string()
                }
            });
        set_row_value(&mut race, "race_class", race_class);
        let qualifying_sessions = request
            .qualifying_sessions
            .filter(|value| *value > 0)
            .map(|value| value.to_string())
            .or_else(|| {
                let existing = row_value(&race, "qualifying_sessions").trim();
                (!existing.is_empty()).then(|| existing.to_string())
            })
            .unwrap_or_else(|| "1".to_string());
        set_row_value(&mut race, "qualifying_sessions", qualifying_sessions);
        let race_distance_laps = request
            .race_distance_laps
            .filter(|value| *value > 0)
            .map(|value| value.to_string())
            .or_else(|| {
                let existing = row_value(&race, "race_distance_laps").trim();
                (!existing.is_empty()).then(|| existing.to_string())
            })
            .unwrap_or_else(|| "10".to_string());
        set_row_value(&mut race, "race_distance_laps", race_distance_laps);
        let start_grid = request
            .start_grid
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| {
                let existing = row_value(&race, "start_grid").trim();
                (!existing.is_empty()).then(|| existing.to_string())
            })
            .unwrap_or_else(|| "Rolling".to_string());
        set_row_value(&mut race, "start_grid", start_grid);
        let opponent_count = request
            .opponent_count
            .filter(|value| *value > 0)
            .map(|value| value.to_string())
            .or_else(|| {
                let existing = row_value(&race, "opponent_count").trim();
                (!existing.is_empty()).then(|| existing.to_string())
            })
            .unwrap_or_else(|| "19".to_string());
        set_row_value(&mut race, "opponent_count", opponent_count);
    }
    rows.push(race.clone());
    write_dataset_table(&path, &headers, &rows)?;
    update_dataset_references(&root, &old_id, &id)?;
    let image_dir = root.join("img");
    std::fs::create_dir_all(&image_dir).map_err(|error| error.to_string())?;
    if request.image_base64.is_some() {
        write_optional_editor_image(
            &root,
            &image_dir.join(format!("{id}.jpeg")),
            None,
            request.image_base64,
            "./img/event_placeholder.svg",
        )?;
    }
    if request.organizer_image_base64.is_some() {
        write_optional_editor_image(
            &root,
            &image_dir.join(format!("{id}_organizer.jpeg")),
            None,
            request.organizer_image_base64,
            "./img/organizer_180_motor_club.svg",
        )?;
    }
    let html_dir = root.join("html");
    std::fs::create_dir_all(&html_dir).map_err(|error| error.to_string())?;
    let race_template = load_editor_html_template(&root, "race.html", DEFAULT_RACE_HTML_TEMPLATE)?;
    std::fs::write(
        html_dir.join(format!("{id}.html")),
        event_html(
            &race_template,
            &race,
            &request.description,
            championship.as_ref(),
        ),
    )
    .map_err(|error| error.to_string())?;
    if is_race {
        std::fs::write(
            html_dir.join(format!("{id}_gtr2.html")),
            render_race_gtr2_instructions(&root, &race)?,
        )
        .map_err(|error| error.to_string())?;
    }
    if old_id != id {
        remove_dataset_file_if_unreferenced(&root, &format!("./html/{old_id}.html"));
        remove_dataset_file_if_unreferenced(&root, &format!("./html/{old_id}_gtr2.html"));
        if old_image_path.as_deref() != Some(image_path.as_str()) {
            if let Some(old_image_path) = old_image_path {
                remove_dataset_file_if_unreferenced(&root, &old_image_path);
            }
            if old_organizer_image_path.as_deref() != Some(organizer_image_path.as_str()) {
                if let Some(old_organizer_image_path) = old_organizer_image_path {
                    remove_dataset_file_if_unreferenced(&root, &old_organizer_image_path);
                }
            }
        }
    }
    Ok(DatasetEditorRace {
        id: id.clone(),
        event_type: request.event_type.unwrap_or_else(|| "race".into()),
        name: request.name.trim().into(),
        day_of_year: request.day_of_year,
        entry_fee: request.entry_fee,
        reward_pool: request.reward_pool,
        tags: request.tags,
        required_license_id: request.required_license_id,
        required_object_ids: request.required_object_ids,
        quest_id: request.quest_id,
        position_rewards: request.position_rewards,
        organizer_image_path,
        description_html: format!("./html/{id}.html"),
        image_path,
        venue_name: row_value(&race, "venue_name").into(),
        race_class: row_value(&race, "race_class").into(),
        qualifying_sessions: row_value(&race, "qualifying_sessions")
            .parse()
            .unwrap_or_default(),
        race_distance_laps: row_value(&race, "race_distance_laps")
            .parse()
            .unwrap_or_default(),
        start_grid: row_value(&race, "start_grid").into(),
        opponent_count: row_value(&race, "opponent_count")
            .parse()
            .unwrap_or_default(),
    })
}

#[tauri::command]
fn save_dataset_championship(
    request: DatasetChampionshipRequest,
) -> Result<DatasetEditorChampionship, String> {
    if request.name.trim().is_empty() || request.join_fee < 0 || request.level < 0 {
        return Err("Championship name, non-negative join fee, and level are required".into());
    }
    let root = dataset_editor_root(&request.dataset_path)?;
    let path = root.join("quests.csv");
    let (headers, mut rows) = read_dataset_table(&path)?;
    let championships_path = root.join("championships.csv");
    let (championship_headers, mut championship_rows) = read_dataset_table(&championships_path)?;
    let id = dataset_car_id(&request.name)?;
    let old_id = request.edit_id.clone().unwrap_or_else(|| id.clone());
    let existing = rows
        .iter()
        .find(|row| row_value(row, "id") == old_id)
        .cloned();
    if request.edit_id.is_some() && existing.is_none() {
        return Err(format!("Championship not found: {old_id}"));
    }
    if rows
        .iter()
        .any(|row| row_value(row, "id") == id && row_value(row, "id") != old_id)
    {
        return Err(format!("Championship ID already exists: {id}"));
    }
    let old_image_path = existing
        .as_ref()
        .map(|row| row_value(row, "image_path").to_owned());
    let old_organizer_image_path = existing
        .as_ref()
        .map(|row| row_value(row, "organizer_image_path").to_owned());
    let image_path = if request.image_base64.is_some() {
        format!("./img/{id}.jpeg")
    } else {
        existing
            .as_ref()
            .map(|row| row_value(row, "image_path").to_owned())
            .unwrap_or_else(|| "./img/championship_placeholder.svg".into())
    };
    let organizer_image_path = if request.organizer_image_base64.is_some() {
        format!("./img/{id}_organizer.jpeg")
    } else {
        existing
            .as_ref()
            .map(|row| row_value(row, "organizer_image_path").to_owned())
            .filter(|path| !path.trim().is_empty())
            .unwrap_or_else(|| "./img/organizer_180_motor_club.svg".into())
    };
    let mut championship = existing.unwrap_or_else(|| empty_dataset_row(&headers));
    rows.retain(|row| row_value(row, "id") != old_id);
    set_row_value(&mut championship, "id", &id);
    set_row_value(&mut championship, "type", "championship");
    set_row_value(&mut championship, "name", request.name.trim());
    set_row_value(&mut championship, "join_fee", request.join_fee.to_string());
    set_row_value(
        &mut championship,
        "required_license_id",
        request.required_license_id.trim(),
    );
    set_row_value(
        &mut championship,
        "championship_rewards",
        request.championship_rewards.trim(),
    );
    set_row_value(&mut championship, "level", request.level.to_string());
    set_row_value(
        &mut championship,
        "description_html",
        format!("./html/{id}.html"),
    );
    set_row_value(&mut championship, "image_path", &image_path);
    set_row_value(
        &mut championship,
        "organizer_image_path",
        &organizer_image_path,
    );
    rows.push(championship.clone());
    for round in &mut championship_rows {
        if row_value(round, "championship_id") == old_id {
            set_row_value(round, "championship_id", &id);
            set_row_value(round, "championship_name", request.name.trim());
        }
    }
    championship_rows.retain(|round| row_value(round, "championship_id") != id);
    for (index, round) in request.rounds.iter().enumerate() {
        let mut row = empty_dataset_row(&championship_headers);
        set_row_value(&mut row, "championship_id", &id);
        set_row_value(&mut row, "championship_name", request.name.trim());
        set_row_value(&mut row, "round", (index as i64 + 1).to_string());
        set_row_value(&mut row, "event_id", round.event_id.trim());
        set_row_value(&mut row, "event_name", round.event_name.trim());
        set_row_value(&mut row, "day_of_year", round.day_of_year.to_string());
        set_row_value(&mut row, "entry_fee", round.entry_fee.to_string());
        set_row_value(&mut row, "reward_pool", round.reward_pool.to_string());
        set_row_value(&mut row, "cars", round.cars.trim());
        set_row_value(&mut row, "points_awarded", round.points_awarded.trim());
        championship_rows.push(row);
    }
    write_dataset_table(&path, &headers, &rows)?;
    write_dataset_table(
        &championships_path,
        &championship_headers,
        &championship_rows,
    )?;
    update_dataset_references(&root, &old_id, &id)?;
    let image_dir = root.join("img");
    std::fs::create_dir_all(&image_dir).map_err(|error| error.to_string())?;
    if request.image_base64.is_some() {
        write_optional_editor_image(
            &root,
            &image_dir.join(format!("{id}.jpeg")),
            None,
            request.image_base64,
            "./img/championship_placeholder.svg",
        )?;
    }
    if request.organizer_image_base64.is_some() {
        write_optional_editor_image(
            &root,
            &image_dir.join(format!("{id}_organizer.jpeg")),
            None,
            request.organizer_image_base64,
            "./img/organizer_180_motor_club.svg",
        )?;
    }
    let html_dir = root.join("html");
    std::fs::create_dir_all(&html_dir).map_err(|error| error.to_string())?;
    let championship_template = load_editor_html_template(
        &root,
        "championship.html",
        DEFAULT_CHAMPIONSHIP_HTML_TEMPLATE,
    )?;
    std::fs::write(
        html_dir.join(format!("{id}.html")),
        championship_html(&championship_template, &championship, &request.description),
    )
    .map_err(|error| error.to_string())?;
    if old_id != id {
        remove_dataset_file_if_unreferenced(&root, &format!("./html/{old_id}.html"));
        if old_image_path.as_deref() != Some(image_path.as_str()) {
            if let Some(old_image_path) = old_image_path {
                remove_dataset_file_if_unreferenced(&root, &old_image_path);
            }
            if old_organizer_image_path.as_deref() != Some(organizer_image_path.as_str()) {
                if let Some(old_organizer_image_path) = old_organizer_image_path {
                    remove_dataset_file_if_unreferenced(&root, &old_organizer_image_path);
                }
            }
        }
    }
    Ok(DatasetEditorChampionship {
        id: id.clone(),
        name: request.name.trim().into(),
        join_fee: request.join_fee,
        required_license_id: request.required_license_id,
        championship_rewards: request.championship_rewards,
        organizer_image_path,
        level: request.level,
        description_html: format!("./html/{id}.html"),
        image_path,
        round_count: championship_rows
            .iter()
            .filter(|round| row_value(round, "championship_id") == id)
            .count(),
        rounds: request.rounds,
    })
}

fn embed_description_assets(
    html: &str,
    description_file: &std::path::Path,
    dataset_base: &std::path::Path,
    thumbnails: bool,
) -> Result<String, String> {
    let html = embed_description_stylesheets(html, description_file, dataset_base)?;
    let html = html.as_str();
    let mut output = String::with_capacity(html.len());
    let mut cursor = 0;

    while let Some(relative_start) = html[cursor..].find("src=") {
        let start = cursor + relative_start;
        output.push_str(&html[cursor..start + 4]);

        let quote = html.as_bytes().get(start + 4).copied().unwrap_or_default() as char;
        if quote != '"' && quote != '\'' {
            cursor = start + 4;
            continue;
        }

        let value_start = start + 5;
        let Some(relative_end) = html[value_start..].find(quote) else {
            output.push_str(&html[start + 4..]);
            return Ok(output);
        };
        let value_end = value_start + relative_end;
        let source = &html[value_start..value_end];

        if source.starts_with("data:")
            || source.starts_with("http://")
            || source.starts_with("https://")
            || source.starts_with("//")
            || source.starts_with('#')
        {
            output.push(quote);
            output.push_str(source);
            output.push(quote);
            cursor = value_end + 1;
            continue;
        }

        let source = if thumbnails {
            thumbnail_source_path(source)
        } else {
            source.to_owned()
        };
        let description_relative = description_file
            .parent()
            .unwrap_or(dataset_base)
            .join(&source);
        let asset_path = if source.starts_with("gtr2career/") {
            dataset_base.join(source.trim_start_matches("gtr2career/"))
        } else {
            description_relative
        };
        let canonical_asset = asset_path
            .canonicalize()
            .map_err(|error| format!("Description asset cannot be read ({}): {}", source, error))?;
        if !canonical_asset.starts_with(dataset_base) {
            return Err("Description asset path must remain inside the dataset folder".into());
        }

        let bytes = std::fs::read(&canonical_asset)
            .map_err(|error| format!("Description asset cannot be read ({}): {}", source, error))?;
        let mime = match canonical_asset
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "webp" => "image/webp",
            _ => "application/octet-stream",
        };
        let data_url = format!("data:{mime};base64,{}", BASE64.encode(bytes));
        output.push(quote);
        output.push_str(&data_url);
        output.push(quote);
        cursor = value_end + 1;
    }

    output.push_str(&html[cursor..]);
    Ok(output)
}

fn thumbnail_source_path(source: &str) -> String {
    let path = Path::new(source);
    let filename = path.file_name().and_then(|name| name.to_str());
    let extension = path.extension().and_then(|extension| extension.to_str());
    let Some(filename) = filename else {
        return source.to_owned();
    };
    if filename.to_ascii_lowercase().starts_with("thumb_") {
        return source.to_owned();
    }
    let Some(extension) = extension else {
        return source.to_owned();
    };
    if !matches!(
        extension.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp"
    ) {
        return source.to_owned();
    }
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return source.to_owned();
    };
    let mut thumbnail = path.to_path_buf();
    thumbnail.set_file_name(format!("thumb_{stem}.jpeg"));
    thumbnail.to_string_lossy().into_owned()
}

fn embed_description_stylesheets(
    html: &str,
    description_file: &Path,
    dataset_base: &Path,
) -> Result<String, String> {
    let mut output = String::with_capacity(html.len());
    let mut cursor = 0;
    while let Some(relative_start) = html[cursor..].find("<link ") {
        let start = cursor + relative_start;
        let Some(relative_end) = html[start..].find('>') else {
            break;
        };
        let end = start + relative_end + 1;
        let tag = &html[start..end];
        output.push_str(&html[cursor..start]);
        let href = quoted_html_attribute(tag, "href");
        if quoted_html_attribute(tag, "rel") == Some("stylesheet")
            && href.is_some_and(|path| {
                !path.starts_with("data:")
                    && !path.starts_with("http://")
                    && !path.starts_with("https://")
                    && !path.starts_with("//")
            })
        {
            let source = href.expect("stylesheet href was checked");
            let path = description_file
                .parent()
                .unwrap_or(dataset_base)
                .join(source)
                .canonicalize()
                .map_err(|error| {
                    format!("Description stylesheet cannot be read ({source}): {error}")
                })?;
            if !path.starts_with(dataset_base) {
                return Err(
                    "Description stylesheet path must remain inside the dataset folder".into(),
                );
            }
            let css = std::fs::read_to_string(path).map_err(|error| {
                format!("Description stylesheet cannot be read ({source}): {error}")
            })?;
            output.push_str("<style>");
            output.push_str(&css);
            output.push_str("</style>");
        } else {
            output.push_str(tag);
        }
        cursor = end;
    }
    output.push_str(&html[cursor..]);
    Ok(output)
}

fn quoted_html_attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}="))? + name.len() + 2;
    let quote = tag.as_bytes().get(start).copied()? as char;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = &tag[start + 1..];
    Some(&value[..value.find(quote)?])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config = read_app_config_file();
            if let Some(window) = app.get_webview_window("main") {
                window
                    .set_size(tauri::Size::Logical(tauri::LogicalSize::new(
                        config.window_width as f64,
                        config.window_height as f64,
                    )))
                    .map_err(|error| format!("Cannot apply window size: {error}"))?;
                #[cfg(not(target_os = "android"))]
                window
                    .set_fullscreen(config.fullscreen)
                    .map_err(|error| format!("Cannot apply fullscreen setting: {error}"))?;
            }
            Ok(())
        })
        .manage(AppState(
            Mutex::new(create_initial_state()),
            Mutex::new(replay::Recorder::default()),
        ))
        .manage(SponsorNegotiationProcessState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            get_app_config,
            save_app_config,
            switch_insurance,
            terminate_insurance,
            open_race_results_plugin,
            autodetect_race_results_plugin,
            open_sponsor_negotiation,
            sponsor_negotiation_action,
            close_sponsor_negotiation,
            run_quiz_plugin,
            run_corner_timing_page,
            corner_timing_scenario,
            list_sponsors,
            get_manager_view,
            get_manager_advice,
            open_external_url,
            check_gtr2_requirement_paths,
            get_game_state,
            start_trajectory_recording,
            stop_trajectory_recording,
            export_trajectory,
            get_resource_forecast,
            get_commitment_preview,
            get_quest_entry_plan,
            get_quest_join_eligibility,
            get_manager_sponsor_offer_metrics,
            get_catalog,
            get_theme_colors,
            default_dataset_dialog_path,
            is_dataset_path,
            save_game,
            load_game,
            list_save_slots,
            latest_save_slot,
            start_new_game,
            update_player_profile,
            save_game_as,
            load_game_from,
            load_save_game_at_own_risk,
            migrate_save_game_from,
            delete_save_slot,
            export_save_game,
            import_save_game,
            set_time_speed,
            tick_game_day,
            pay_cost,
            buy_object,
            submit_licence_exam,
            service_object,
            sell_object,
            perform_event,
            quit_event,
            enter_event,
            get_event_eligibility,
            rent_event,
            join_quest,
            submit_event_result,
            edit_championship_result,
            load_description,
            load_dataset_asset,
            load_dataset_text,
            get_dataset_editor_catalog,
            delete_dataset_entry,
            import_dataset_addon,
            list_dataset_addons,
            save_dataset_car,
            save_dataset_race,
            save_dataset_championship,
            save_dataset_job,
            save_dataset_venture,
            save_dataset_sponsor,
            save_dataset_progression_edge,
            save_dataset_progression_layout,
            save_dataset_progression_edges_draft,
            apply_dataset_progression_draft,
            dismiss_alert,
            toggle_alarm,
            set_popup_categories,
            reload_dataset,
            start_encounter,
            resolve_encounter_turn,
            retreat_encounter,
            get_object_transaction_eligibility
        ])
        .run(tauri::generate_context!())
        .expect("error while running application");
}

#[cfg(test)]
mod tests {
    use super::{
        adjust_characteristic, advance_day, advance_one_day, apply_bound_effects,
        apply_event_effects, apply_numeric_modifier_target, backfill_achievement_history,
        build_owned_object, buy_object_for_sim, calculate_championship_standings,
        capture_frozen_definitions, championship_round_awards_points, characteristic_value,
        compact_overlay_payload, complete_championship_season, configured_position_reward,
        consume_manager_sponsor_offer, dataset_car_id, dynamic_cost_amount,
        event_allows_any_vehicle, event_entry_eligibility, event_reward,
        event_stamina_cost_and_minimum, grant_championship_completion_objects,
        grant_test_invitations, hydrate_overlay_payload, is_exhausted, legal_event_ids,
        mark_event_services_needed, mark_object_service_needed, missing_object_prerequisites,
        new_game_seeded, normalized, object_requirement_error, owned_matches_definition,
        perform_event_for_sim_with_policy, process_obligations, queue_progression_alert,
        refresh_manager_sponsor_offers, resolve_encounter_for_sim_with_policy, rounded_cost,
        run_status, sell_object_for_sim, submit_licence_exam_for_sim, validate_event_entry,
        validate_player_started_event, validate_requirement_binding, ActiveEvent,
        ChampionshipCompetitor, ChampionshipResult, EventHistory, GameState, QuestMembership,
        RunStatus,
    };
    use crate::engine::loader::{
        ConditionData, ConditionGroupData, EffectBindingData, EffectData, NumericModifierData,
        RequirementBindingData,
    };
    use crate::engine::quest_runs::{QuestDefinition, RewardReceipt};
    use std::collections::{BTreeMap, HashMap};
    use std::path::Path;

    #[test]
    fn maintenance_labels_strip_the_vehicle_name() {
        assert_eq!(
            super::concise_maintenance_label(
                "Hot Hatch 300 – Mazda 3 Mazdaspeed",
                "Hot Hatch 300 – Mazda 3 Mazdaspeed Engine rebuild",
            ),
            "ENGINE REBUILD"
        );
    }

    #[test]
    fn dataset_car_ids_are_stable_and_normalized() {
        assert_eq!(
            dataset_car_id("Ford Fiesta ST-150").expect("valid car name"),
            "ford_fiesta_st_150"
        );
        assert_eq!(
            dataset_car_id("  Alpine  A110! ").expect("valid car name"),
            "alpine_a110"
        );
        assert!(dataset_car_id("---").is_err());
    }

    #[test]
    fn progression_alerts_use_stable_ids_and_deduplicate_pending_entries() {
        let mut game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        queue_progression_alert(
            &mut game,
            "achievement_test",
            "Test achievement",
            "Next scenario".into(),
        );
        queue_progression_alert(
            &mut game,
            "achievement_test",
            "Test achievement",
            "Changed text must not duplicate".into(),
        );

        assert_eq!(game.pending_alerts.len(), 1);
        assert_eq!(game.pending_alerts[0].id, "achievement_test");
        assert_eq!(game.pending_alerts[0].message, "Next scenario");
    }

    #[test]
    fn regional_manager_does_not_receive_professional_sponsor_offers() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "manager_regional").expect("manager should be affordable");

        refresh_manager_sponsor_offers(&mut game);

        assert!(!game
            .manager_sponsor_offer_ids
            .iter()
            .any(|id| matches!(id.as_str(), "act_sponsor_fia_gt" | "act_sponsor_fia_ngt")));
    }

    #[test]
    fn licence_exam_charges_the_fee_on_fail_and_pass() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        for id in ["helmet", "tracksuit", "gloves", "shoes"] {
            buy_object_for_sim(&mut game, id)
                .expect("licence prerequisite gear should be affordable");
        }
        let budget_before = characteristic_value(&game, "budget");

        let had_licence = |game: &GameState| {
            game.player
                .inventory
                .iter()
                .filter(|owned| owned_matches_definition(owned, "license_national_b"))
                .count()
        };

        submit_licence_exam_for_sim(&mut game, "license_national_b", false)
            .expect("a failed attempt still charges the fee");
        let after_fail = characteristic_value(&game, "budget");
        assert!(
            after_fail < budget_before,
            "fee must be charged on a failed attempt"
        );
        assert_eq!(
            had_licence(&game),
            0,
            "no licence is issued on a failed attempt"
        );

        submit_licence_exam_for_sim(&mut game, "license_national_b", true)
            .expect("a passed attempt should grant the licence");
        let after_pass = characteristic_value(&game, "budget");
        assert!(
            after_pass < after_fail,
            "a second attempt costs another fee"
        );
        assert_eq!(
            had_licence(&game),
            1,
            "licence is issued on a passed attempt"
        );

        // once held, the exam can no longer be sat
        assert!(submit_licence_exam_for_sim(&mut game, "license_national_b", false).is_err());
    }

    #[test]
    fn licence_exam_requires_budget_for_the_fee() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        for id in ["helmet", "tracksuit", "gloves", "shoes"] {
            buy_object_for_sim(&mut game, id)
                .expect("licence prerequisite gear should be affordable");
        }
        game.player.characteristics.insert("budget".into(), 10.0);
        let error = submit_licence_exam_for_sim(&mut game, "license_national_b", true)
            .expect_err("no budget means the exam cannot be sat");
        assert!(error.contains("theory exam"), "{error}");
    }

    #[test]
    fn hot_hatch_car_requires_its_trailer_prerequisite() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "open_trailer").expect("trailer should be affordable");
        buy_object_for_sim(&mut game, "hot_hatch_200_alfa_romeo_mito")
            .expect("car should be affordable");
        let car = game
            .catalog
            .object("hot_hatch_200_alfa_romeo_mito")
            .expect("car definition should exist");
        assert!(missing_object_prerequisites(&game, car).is_empty());

        game.player
            .inventory
            .retain(|object| object.definition_id != "open_trailer");

        assert_eq!(
            missing_object_prerequisites(&game, car),
            vec!["open_trailer".to_string()]
        );
    }

    #[test]
    fn frozen_owned_definition_satisfies_legacy_requirement_id() {
        let mut game = new_game_seeded(dataset_path(), 1);
        let mut definition = game
            .catalog
            .object("hot_hatch_300_renault_megane_rs")
            .cloned()
            .expect("megane definition should exist");
        definition.id = "legacy_megane".into();
        let mut owned = build_owned_object(&definition, &mut game, true, 0);
        owned.definition_id = "legacy_megane".into();
        owned.id = "legacy_megane_1".into();
        owned.instance_id = owned.id.clone();
        game.player.inventory.push(owned);
        game.frozen_definitions.objects.push(definition);

        let owned = game
            .player
            .inventory
            .iter()
            .find(|object| object.definition_id == "legacy_megane")
            .expect("legacy owned car should exist");
        assert!(!super::player_object_does_not_match_requirement(
            &game,
            owned,
            "legacy_megane;helmet"
        ));
    }

    #[test]
    fn sponsored_vehicle_grants_required_trailer() {
        let mut game = new_game_seeded(dataset_path(), 1);
        assert!(!game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "enclosed_trailer"));

        super::grant_sponsored_vehicle_prerequisites(
            &mut game,
            "hot_hatch_300_renault_megane_rs",
            10,
        );

        let trailer = game
            .player
            .inventory
            .iter()
            .find(|object| object.definition_id == "enclosed_trailer")
            .expect("sponsored car should grant its required trailer");
        assert_eq!(trailer.unavailable_until_day, 10);
    }

    #[test]
    fn larger_trailer_satisfies_smaller_trailer_requirements() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 200_000.0);
        buy_object_for_sim(&mut game, "motorhome").expect("motorhome should be affordable");

        let caterham = game
            .catalog
            .object("caterham_320")
            .expect("caterham definition should exist");
        let giulietta = game
            .catalog
            .object("hot_hatch_300_alfa_romeo_giulietta")
            .expect("giulietta definition should exist");
        assert!(missing_object_prerequisites(&game, caterham).is_empty());
        assert!(missing_object_prerequisites(&game, giulietta).is_empty());
    }

    #[test]
    fn smaller_trailer_does_not_satisfy_larger_trailer_requirement() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 200_000.0);
        buy_object_for_sim(&mut game, "open_trailer").expect("trailer should be affordable");

        let giulietta = game
            .catalog
            .object("hot_hatch_300_alfa_romeo_giulietta")
            .expect("giulietta definition should exist");
        assert_eq!(
            missing_object_prerequisites(&game, giulietta),
            vec!["enclosed_trailer".to_string()]
        );
    }

    #[test]
    fn test_days_and_preludes_do_not_award_championship_points() {
        let mut game = new_game_seeded(dataset_path(), 1);
        assert!(!championship_round_awards_points(
            &game,
            "hot_hatch_300_championship",
            "hh300_championship_test_day"
        ));
        assert!(!championship_round_awards_points(
            &game,
            "hot_hatch_300_championship",
            "hh300_championship_prelude"
        ));
        assert!(championship_round_awards_points(
            &game,
            "hot_hatch_300_championship",
            "hh300_championship_round_1"
        ));

        game.championship_results = vec![ChampionshipResult {
            event_id: "hh300_championship_test_day".into(),
            race_day: 90,
            player_position: 1,
            competitors: vec![ChampionshipCompetitor {
                name: "Rival".into(),
                position: 2,
            }],
            pole_position: true,
        }];
        let standings = calculate_championship_standings(
            &game,
            "hot_hatch_300_championship",
            "hh300_championship_prelude",
            Some(1),
            &[],
            true,
        );
        assert!(standings.is_empty());
    }

    #[test]
    fn expired_manager_sponsor_offers_are_cleared_before_refresh() {
        let mut game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        buy_object_for_sim(&mut game, "manager_regional").expect("manager should be affordable");
        game.current_day = 30;
        game.manager_sponsor_offer_ids = vec!["act_sponsor_fia_gt".into()];
        game.manager_sponsor_offer_expires_day = 30;
        game.manager_sponsor_offer_cooldown_until_day = 45;

        refresh_manager_sponsor_offers(&mut game);

        assert!(game.manager_sponsor_offer_ids.is_empty());
        assert_eq!(game.manager_sponsor_offer_expires_day, 0);
    }

    #[test]
    fn blocked_purchase_reports_insufficient_money() {
        let mut game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        game.player.characteristics.insert("budget".into(), 1.0);

        let error = buy_object_for_sim(&mut game, "manager_regional")
            .expect_err("manager purchase should be blocked by budget");

        assert_eq!(
            error,
            "Cannot acquire 'Regional Manager': you don't have enough money"
        );
    }

    #[test]
    fn accepting_the_last_manager_sponsor_offer_starts_a_thirty_day_cooldown() {
        let mut game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        game.current_day = 20;
        game.manager_sponsor_offer_ids = vec!["act_sponsor_fia_gt".into()];
        game.manager_sponsor_offer_expires_day = 50;

        consume_manager_sponsor_offer(&mut game, "act_sponsor_fia_gt");

        assert!(game.manager_sponsor_offer_ids.is_empty());
        assert_eq!(game.manager_sponsor_offer_expires_day, 0);
        assert_eq!(game.manager_sponsor_offer_cooldown_until_day, 50);
    }

    #[test]
    fn championship_test_days_require_their_configured_vehicle() {
        let game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        let event = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == "fiesta_st_cup_test_day")
            .expect("Fiesta test day should exist");

        assert!(event
            .tags
            .split(';')
            .any(|tag| normalized(tag) == "track_day"));
        assert_eq!(event.required_object_ids, "ford_fiesta_st150;helmet");
        assert!(!event_allows_any_vehicle(&game, event));
    }

    #[test]
    fn fiesta_sponsor_activity_is_legal_after_enrollment() {
        let mut game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        game.quest_memberships.push(QuestMembership {
            quest_id: "fiesta_st_cup".into(),
            joined_day: game.current_day,
        });
        let manager = game
            .catalog
            .object("manager_regional")
            .cloned()
            .expect("Regional Manager should exist");
        let owned_manager = build_owned_object(&manager, &mut game, false, 0);
        game.player.inventory.push(owned_manager);
        let sponsor = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == "act_sponsor_ford_fiesta_club")
            .expect("Fiesta sponsor should exist");
        assert!(
            validate_player_started_event(&game, sponsor).is_ok(),
            "sponsor validation failed: {:?}",
            validate_player_started_event(&game, sponsor)
        );
        assert!(
            legal_event_ids(&game).contains(&"act_sponsor_ford_fiesta_club".to_string()),
            "Fiesta sponsor should be available after enrollment"
        );
    }

    #[test]
    fn deterministic_fiesta_sponsor_resolution_grants_loaned_car() {
        let mut game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        game.quest_memberships.push(QuestMembership {
            quest_id: "fiesta_st_cup".into(),
            joined_day: game.current_day,
        });
        let manager = game
            .catalog
            .object("manager_regional")
            .cloned()
            .expect("Regional Manager should exist");
        let owned_manager = build_owned_object(&manager, &mut game, false, 0);
        game.player.inventory.push(owned_manager);
        let license = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "license_national_b")
            .cloned()
            .expect("National B licence should exist");
        let owned_license = build_owned_object(&license, &mut game, false, 0);
        game.player.inventory.push(owned_license);

        perform_event_for_sim_with_policy(&mut game, "act_sponsor_ford_fiesta_club", true)
            .expect("sponsor activity should start");
        assert_eq!(
            game.player.characteristics.get("budget").copied(),
            Some(16_000.0)
        );
        for _ in 0..10 {
            if game.active_encounter.is_none() {
                break;
            }
            resolve_encounter_for_sim_with_policy(&mut game, Some("charisma"), true)
                .expect("deterministic sponsor encounter should resolve");
        }

        assert!(game.active_encounter.is_none());
        assert!(game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "ford_fiesta_st150" && object.loaned));
        assert!(game.pending_sponsor_event_id.is_none());
    }

    #[test]
    fn dataset_car_maintenance_costs_round_up() {
        assert_eq!(rounded_cost(100_000, 0.025), 2_500);
        assert_eq!(rounded_cost(101, 0.0075), 1);
        assert_eq!(rounded_cost(0, 0.2), 0);
    }

    #[test]
    fn layered_save_restores_owned_definition_and_purchase_price() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        let mut game = new_game_seeded(dataset_path, 1);
        let definition = game.catalog.objects[0].clone();
        let owned = build_owned_object(&definition, &mut game, false, 0);
        game.player.inventory.push(owned);
        game.frozen_definitions.objects.push(definition.clone());

        let mut payload = serde_json::to_value(&game).expect("game should serialize");
        compact_overlay_payload(&mut payload, &game.catalog).expect("overlay should compact");
        payload
            .as_object_mut()
            .expect("payload should be an object")
            .remove("catalog");

        let mut current_catalog = game.catalog.clone();
        current_catalog
            .objects
            .iter_mut()
            .find(|object| object.id == definition.id)
            .expect("object should exist")
            .price = definition.price + 12345.0;
        current_catalog
            .objects
            .retain(|object| object.id != definition.id);
        hydrate_overlay_payload(&mut payload, &current_catalog).expect("overlay should hydrate");
        payload
            .as_object_mut()
            .expect("payload should be an object")
            .insert(
                "catalog".into(),
                serde_json::to_value(&current_catalog).expect("catalog should serialize"),
            );
        let restored: crate::GameState =
            serde_json::from_value(payload).expect("hydrated save should decode");

        assert_eq!(restored.player.inventory[0].price, definition.price);
        assert_eq!(
            restored.player.inventory[0].object_type,
            definition.object_type
        );
        assert_eq!(
            restored.player.inventory[0].purchase_price,
            definition.price
        );
    }

    #[test]
    fn layered_save_repairs_dynamic_trophy_definition() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        let mut game = new_game_seeded(dataset_path, 3);
        let mut trophy = game
            .catalog
            .objects
            .iter()
            .find(|object| object.object_type == "achievements")
            .cloned()
            .expect("dataset should contain an achievement object");
        trophy.id = "trophy_amateur_championship_1_level_1".into();
        trophy.name = "Amateur Championship - 1 place Trophy (Level 1)".into();
        trophy.trophy_championship = "Amateur Championship".into();
        trophy.trophy_position = 1;
        trophy.trophy_level = 1;
        let owned_trophy = build_owned_object(&trophy, &mut game, false, 0);
        game.player.inventory.push(owned_trophy);
        capture_frozen_definitions(&mut game);
        assert!(game
            .frozen_definitions
            .objects
            .iter()
            .any(|object| object.id == "trophy_amateur_championship_1_level_1"));

        let mut payload = serde_json::to_value(&game).expect("game should serialize");
        compact_overlay_payload(&mut payload, &game.catalog).expect("overlay should compact");
        payload
            .as_object_mut()
            .expect("payload should be an object")
            .remove("catalog");
        payload["frozen_definitions"]["objects"] = serde_json::json!([]);

        let mut current_catalog = game.catalog.clone();
        current_catalog
            .objects
            .retain(|object| object.id != "trophy_amateur_championship_1_level_1");
        hydrate_overlay_payload(&mut payload, &current_catalog).expect("trophy should hydrate");
        payload
            .as_object_mut()
            .expect("payload should be an object")
            .insert(
                "catalog".into(),
                serde_json::to_value(&current_catalog).expect("catalog should serialize"),
            );
        let restored: crate::GameState =
            serde_json::from_value(payload).expect("hydrated save should decode");

        let restored_trophy = &restored.player.inventory[0];
        assert_eq!(
            restored_trophy.definition_id,
            "trophy_amateur_championship_1_level_1"
        );
        assert_eq!(restored_trophy.object_type, "achievements");
        assert_eq!(restored_trophy.trophy_championship, "Amateur Championship");
        assert_eq!(restored_trophy.trophy_position, 1);
        assert_eq!(restored_trophy.trophy_level, 1);
    }

    #[test]
    fn one_time_work_jobs_complete_without_active_quit_state_and_are_stamina_limited() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        for event_id in [
            "event_staffing_shift",
            "temporary_job",
            "small_repair_service",
        ] {
            let mut game = new_game_seeded(dataset_path, 4);
            game.player.characteristics.insert("stamina".into(), 100.0);

            for _ in 0..3 {
                perform_event_for_sim_with_policy(&mut game, event_id, true)
                    .expect("one-time work job should start");
            }

            assert_eq!(game.player.characteristics["stamina"], 10.0);
            assert!(!game
                .player
                .active_events
                .iter()
                .any(|active| active.event_id == event_id));
            assert!(
                perform_event_for_sim_with_policy(&mut game, event_id, true).is_err(),
                "a fourth one-time job should exceed the daily stamina budget"
            );
        }
    }

    #[test]
    fn loading_removes_stale_one_time_work_job_active_entries() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        let mut game = new_game_seeded(dataset_path, 5);
        game.player.active_events.push(ActiveEvent {
            event_id: "small_repair_service".into(),
            start_day: game.current_day,
            obligation_payments: 0,
            obligation_faults: 0,
            obligation_states: HashMap::new(),
        });

        let payload = serde_json::to_string(&game).expect("game should serialize");
        let decoded = super::decode_save_payload(&payload).expect("save should load");
        assert!(decoded.needs_upgrade);
        assert!(decoded.state.player.active_events.is_empty());
    }

    #[test]
    fn saved_insurance_remains_active_after_overlay_hydration() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        let mut game = new_game_seeded(dataset_path, 2);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        buy_object_for_sim(&mut game, "insurance_basic").expect("insurance should be acquirable");

        let mut payload = serde_json::to_value(&game).expect("game should serialize");
        compact_overlay_payload(&mut payload, &game.catalog).expect("overlay should compact");
        payload
            .as_object_mut()
            .expect("payload should be an object")
            .remove("catalog");
        hydrate_overlay_payload(&mut payload, &game.catalog).expect("overlay should hydrate");
        payload
            .as_object_mut()
            .expect("payload should be an object")
            .insert(
                "catalog".into(),
                serde_json::to_value(&game.catalog).expect("catalog should serialize"),
            );
        let restored: crate::GameState =
            serde_json::from_value(payload).expect("hydrated save should decode");

        let insurance = restored
            .player
            .inventory
            .iter()
            .find(|object| object.definition_id == "insurance_basic")
            .expect("insurance should remain owned");
        assert_eq!(insurance.object_type, "insurance");
        assert!(restored
            .player
            .inventory
            .iter()
            .any(|object| object.object_type.eq_ignore_ascii_case("insurance")));
    }

    #[test]
    fn cost_transactions_round_fractional_values_up_to_whole_currency() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        let mut game = new_game_seeded(dataset_path, 3);
        game.player.characteristics.insert("budget".into(), 1_000.0);
        buy_object_for_sim(&mut game, "gloves").expect("gloves should be acquirable");
        let object_id = game.player.inventory[0].id.clone();
        sell_object_for_sim(&mut game, &object_id).expect("gloves should be sellable");
        assert_eq!(game.player.characteristics["budget"], 982.0);

        buy_object_for_sim(&mut game, "insurance_basic").expect("insurance should be acquirable");
        assert_eq!(
            dynamic_cost_amount(&game, "insurance_basic_monthly", 500.0, ""),
            42.0
        );
    }

    #[test]
    fn honda_enthusiasts_meet_accepts_only_honda_civic() {
        let dataset_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");
        let mut game = new_game_seeded(dataset_path, 4);
        game.current_day = 110;
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        let honda = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "honda_civic_cup_eg9")
            .cloned()
            .expect("Honda Civic should exist");
        let other = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "vw_scirocco_1981")
            .cloned()
            .expect("other vehicle should exist");
        let honda_owned = build_owned_object(&honda, &mut game, false, 0);
        let honda_id = honda_owned.id.clone();
        let mut honda_owned = honda_owned;
        honda_owned.unavailable_until_day = 0;
        game.player.inventory.push(honda_owned);
        let other_owned = build_owned_object(&other, &mut game, false, 0);
        let other_id = other_owned.id.clone();
        game.player.inventory.push(other_owned);

        let error = validate_event_entry(
            &game,
            game.catalog
                .events
                .iter()
                .find(|event| event.id == "honda_civic_enthusiasts_meet")
                .expect("Honda meet should exist"),
            &other_id,
        )
        .expect_err("a non-Honda should not satisfy the Honda meet");
        assert!(error.contains("eligible"));
        assert!(validate_event_entry(
            &game,
            game.catalog
                .events
                .iter()
                .find(|event| event.id == "honda_civic_enthusiasts_meet")
                .expect("Honda meet should exist"),
            &honda_id,
        )
        .is_ok());
    }

    #[test]
    fn position_rewards_pay_the_configured_finish_and_not_unlisted_positions() {
        assert_eq!(
            configured_position_reward("1:1000;2:700;5:200", 2),
            Some(700.0)
        );
        assert_eq!(configured_position_reward("1:1000;2:700;5:200", 4), None);
    }

    #[test]
    fn snetterton_third_place_uses_the_third_place_purse() {
        let game = new_game_seeded(concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career"), 1);
        let event = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == "race_snetterton_open_january")
            .expect("Snetterton January race should be configured");

        assert_eq!(event_reward(event, 1), 2100.0);
        assert_eq!(event_reward(event, 2), 1475.0);
        assert_eq!(event_reward(event, 3), 1050.0);
        assert_eq!(event_reward(event, 5), 525.0);
    }

    #[test]
    fn shared_insurance_is_charged_monthly_with_tier_caps() {
        let mut game = new_game_seeded(dataset_path(), 1);
        let vehicle = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "chrysler_viper_gts_r")
            .cloned()
            .expect("dataset should contain the Viper");
        let mut owned_vehicle = build_owned_object(&vehicle, &mut game, false, 0);
        owned_vehicle.price = 1_000_000.0;
        game.player.inventory.push(owned_vehicle);
        buy_object_for_sim(&mut game, "insurance_basic")
            .expect("insurance should be free to activate");

        assert_eq!(
            dynamic_cost_amount(&game, "living_cost", 950.0, ""),
            950.0 + 10_000.0 + 7_500.0 / 12.0
        );
        assert_eq!(
            dynamic_cost_amount(&game, "insurance_basic_monthly", 500.0, ""),
            7_500.0 / 12.0
        );
    }

    #[test]
    fn living_costs_include_manager_retainer_instalment() {
        let mut game = new_game_seeded(dataset_path(), 1);
        assert_eq!(dynamic_cost_amount(&game, "living_cost", 950.0, ""), 950.0);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "manager_national_uk").expect("national manager");
        assert_eq!(
            dynamic_cost_amount(&game, "living_cost", 950.0, ""),
            950.0 + 1_500.0
        );
    }

    #[test]
    fn race_stamina_requirements_scale_by_championship_level() {
        let game = new_game_seeded(dataset_path(), 1);
        let event = |id: &str| {
            game.catalog
                .events
                .iter()
                .find(|event| event.id == id)
                .unwrap_or_else(|| panic!("missing event {id}"))
        };
        for (id, cost, minimum) in [
            ("amateur_championship_round_1", 15.0, 30.0),
            ("hh300_championship_round_1", 25.0, 40.0),
            ("porsche_cup_championship_round_1", 40.0, 60.0),
            ("fia_ngt_championship_round_1", 60.0, 90.0),
            ("fia_gt_championship_round_1", 75.0, 100.0),
        ] {
            assert_eq!(
                event_stamina_cost_and_minimum(&game, event(id)),
                (cost, minimum),
                "{id}"
            );
        }
    }

    #[test]
    fn a_worked_driver_is_below_the_top_level_race_minimum() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player.characteristics.insert("stamina".into(), 85.0);
        let event = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == "fia_gt_championship_round_1")
            .expect("FIA GT race");
        let (cost, minimum) = event_stamina_cost_and_minimum(&game, event);
        assert_eq!(cost, 75.0);
        assert_eq!(minimum, 100.0);
        assert!(characteristic_value(&game, "stamina") < minimum);
    }

    #[test]
    fn zero_stamina_exhausts_the_driver_without_killing_the_run() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.catalog
            .labels
            .values
            .insert("sickness_daily_probability".into(), "0".into());
        game.player.characteristics.insert("stamina".into(), 0.0);
        adjust_characteristic(&mut game, "stamina", 0.0);

        assert!(is_exhausted(&game));
        assert_eq!(game.player.exhaustion_until_day, 3);
        assert_eq!(run_status(&game, "xp", 1_000.0, 9_999), RunStatus::Ongoing);

        let event = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == "race_thruxton_open")
            .expect("open race");
        let error = validate_event_entry(&game, event, "")
            .expect_err("exhausted drivers should not enter events");
        assert!(error.contains("exhausted"), "{error}");

        advance_one_day(&mut game).expect("day should advance");

        assert_eq!(game.player.characteristics["stamina"], 12.5);
    }

    #[test]
    fn fia_gt_completion_grants_position_scaled_invitations_and_skips_the_raced_marque() {
        let mut game = new_game_seeded(dataset_path(), 1);
        let quest = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == "fia_gt_championship")
            .cloned()
            .expect("FIA GT quest");
        // The player raced the privateer Lister all season.
        game.event_history.push(EventHistory {
            id: "history_test_lister".into(),
            event_id: "fia_gt_championship_round_1".into(),
            object_id: "lister_storm_gt".into(),
            entered_day: 300,
            result: "1".into(),
            outcome: "Success".into(),
            player_position: 1,
            pole_position: false,
            reward_awarded: 0.0,
            charisma_reward_awarded: 0.0,
            damage_type: String::new(),
        });
        // Fifth place: two invitations, never from the raced marque.
        grant_test_invitations(&mut game, &quest, Some(5));
        let owned = |id: &str| {
            game.player
                .inventory
                .iter()
                .any(|object| object.definition_id == id)
        };
        assert!(owned("maserati_invitation"), "Maserati should invite");
        assert!(owned("lamborghini_invitation"), "Lamborghini should invite");
        assert!(!owned("lister_invitation"), "the raced marque stays quiet");
        assert!(
            !owned("saleen_invitation")
                && !owned("prodrive_invitation")
                && !owned("viper_invitation"),
            "the position caps the invitation count"
        );
        // Each invitation pins its test race to the calendar.
        assert!(game
            .alarm_event_ids
            .contains(&"maserati_gt_test".to_string()));
        assert!(game
            .alarm_event_ids
            .contains(&"lamborghini_gt_test".to_string()));

        // A top-3 finish takes the direct promotion path: no tests, no invitations.
        let mut champion = new_game_seeded(dataset_path(), 2);
        let quest = champion
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == "fia_gt_championship")
            .cloned()
            .expect("FIA GT quest");
        grant_test_invitations(&mut champion, &quest, Some(2));
        assert!(champion
            .player
            .inventory
            .iter()
            .all(|object| { object.object_type != "invitation" }));

        // Outside the configured position window nothing is granted either.
        let mut outsider = new_game_seeded(dataset_path(), 3);
        let quest = outsider
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == "fia_gt_championship")
            .cloned()
            .expect("FIA GT quest");
        grant_test_invitations(&mut outsider, &quest, Some(11));
        assert!(outsider
            .player
            .inventory
            .iter()
            .all(|object| { object.object_type != "invitation" }));
    }

    #[test]
    fn invitation_test_car_rental_requires_invitation_and_grants_seat_on_win() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.current_day = 326;
        game.quest_memberships.push(QuestMembership {
            quest_id: "maserati_gt_test_championship".into(),
            joined_day: 326,
        });
        for id in ["license_international_b", "helmet", "maserati_invitation"] {
            let definition = game
                .catalog
                .objects
                .iter()
                .find(|object| object.id == id)
                .unwrap_or_else(|| panic!("missing object {id}"))
                .clone();
            let owned = build_owned_object(&definition, &mut game, false, 0);
            game.player.inventory.push(owned);
        }
        let options = event_entry_eligibility(&game, "maserati_gt_test");
        assert!(options.iter().any(|option| {
            option.rented && option.available && option.selection_id == "maserati_mc12_gt1_test_car"
        }));

        let quest = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == "maserati_gt_test_championship")
            .cloned()
            .expect("test quest");
        grant_championship_completion_objects(&mut game, &quest, Some(2), false);
        assert!(!game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "maserati_fia_gt_seat_entitlement"));
        grant_championship_completion_objects(&mut game, &quest, Some(1), false);
        assert!(game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "maserati_fia_gt_seat_entitlement"));
    }

    #[test]
    fn track_days_and_amateur_races_require_helmets_without_requiring_licences() {
        let game = new_game_seeded(dataset_path(), 1);
        let target_events = game.catalog.events.iter().filter(|event| {
            let tags = event
                .tags
                .split(';')
                .map(|tag| tag.trim().to_ascii_lowercase())
                .collect::<Vec<_>>();
            tags.iter()
                .any(|tag| tag == "track_day" || tag == "trackday")
                || (tags.iter().any(|tag| tag == "amateur")
                    && event.event_type.eq_ignore_ascii_case("race"))
        });

        let mut count = 0;
        for event in target_events {
            count += 1;
            assert!(
                event
                    .required_object_ids
                    .split(';')
                    .any(|object_id| object_id.trim().eq_ignore_ascii_case("helmet")),
                "{} must require a helmet",
                event.id
            );
            assert!(
                event.required_license_id.trim().is_empty(),
                "{} must not require a licence",
                event.id
            );
        }
        assert!(count > 0, "dataset should contain target events");
    }

    #[test]
    fn any_object_in_the_helmet_requirement_group_satisfies_track_day_entry() {
        let mut game = new_game_seeded(dataset_path(), 1);
        let event = game
            .catalog
            .events
            .iter_mut()
            .find(|event| event.id == "trackday_anglesey_autumn")
            .expect("Anglesey track day should exist");
        event.day_of_year = 1;
        event.required_license_id.clear();
        event.tags = "track_day".into();
        let event = event.clone();
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        game.player.characteristics.insert("stamina".into(), 100.0);

        let premium_helmet = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "arai_gp6_carbon")
            .cloned()
            .expect("premium helmet should exist");
        let owned = build_owned_object(&premium_helmet, &mut game, false, 0);
        game.player.inventory.push(owned);

        let error = validate_event_entry(&game, &event, "")
            .expect_err("a vehicle is still required for entry");
        assert!(
            error.contains("vehicle") || error.contains("car"),
            "the premium helmet should satisfy the helmet requirement before vehicle validation: {error}"
        );
    }

    #[test]
    fn save_payload_is_an_overlay_of_dataset_defaults() {
        let mut game = new_game_seeded(dataset_path(), 2);
        let base_characteristic = game
            .catalog
            .player_characteristics
            .iter()
            .find(|entry| entry.id == "charisma")
            .expect("dataset should define charisma")
            .value;
        game.player
            .characteristics
            .insert("charisma".into(), base_characteristic);
        game.player.characteristics.insert("xp".into(), 12.0);

        let mut payload = serde_json::to_value(&game).expect("game should serialize");
        super::compact_overlay_payload(&mut payload, &game.catalog)
            .expect("overlay compaction should succeed");

        assert!(payload.get("catalog").is_none());
        assert!(payload["player"]["characteristics"]
            .get("charisma")
            .is_none());
        assert_eq!(payload["player"]["characteristics"]["xp"], 12.0);
        assert!(payload["player"]["inventory"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn icon_labels_are_stripped_and_refreshed_from_current_dataset() {
        let mut game = new_game_seeded(dataset_path(), 2);
        game.catalog
            .labels
            .values
            .insert("speed_icon_paused".into(), "/old/pause.svg".into());
        game.catalog
            .labels
            .values
            .insert("settings_icon".into(), "/old/settings.svg".into());
        game.catalog
            .labels
            .values
            .insert("application_name".into(), "Saved name".into());

        super::strip_icon_labels(&mut game.catalog);
        assert!(!game.catalog.labels.values.contains_key("speed_icon_paused"));
        assert!(!game.catalog.labels.values.contains_key("settings_icon"));
        assert_eq!(
            game.catalog
                .labels
                .values
                .get("application_name")
                .map(String::as_str),
            Some("Saved name")
        );

        let mut current = crate::engine::loader::GameCatalog::default();
        current
            .labels
            .values
            .insert("speed_icon_paused".into(), "./img/new-pause.png".into());
        current
            .labels
            .values
            .insert("settings_icon".into(), "./img/new-settings.png".into());
        current
            .labels
            .values
            .insert("application_name".into(), "Current name".into());
        super::apply_current_icon_labels(&mut game.catalog, &current);
        assert_eq!(
            game.catalog
                .labels
                .values
                .get("speed_icon_paused")
                .map(String::as_str),
            Some("./img/new-pause.png")
        );
        assert_eq!(
            game.catalog
                .labels
                .values
                .get("settings_icon")
                .map(String::as_str),
            Some("./img/new-settings.png")
        );
        assert_eq!(
            game.catalog
                .labels
                .values
                .get("application_name")
                .map(String::as_str),
            Some("Saved name")
        );
    }

    fn dataset_path() -> &'static str {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career")
    }

    #[test]
    fn catalogue_descriptions_embed_shared_stylesheets_and_images() {
        let base = std::path::Path::new(dataset_path()).canonicalize().unwrap();
        let catalog = crate::engine::loader::GameCatalog::load_from_directory(&base);
        let paths = catalog
            .objects
            .iter()
            .map(|object| &object.description_html)
            .chain(catalog.events.iter().map(|event| &event.description_html))
            .chain(catalog.quests.iter().map(|quest| &quest.description_html))
            .filter(|path| !path.is_empty())
            .collect::<std::collections::BTreeSet<_>>();
        for path in paths {
            let file = base.join(path);
            let html = std::fs::read_to_string(&file).unwrap();
            let embedded = super::embed_description_assets(&html, &file, &base, false)
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            assert!(!embedded.contains("src=\"../img/"), "{path}");
            if html.contains("catalog-page") {
                assert!(embedded.contains(".catalog-card.silver"), "{path}");
                assert!(!embedded.contains("href=\"./gtr-card.css\""), "{path}");
                assert!(embedded.contains("data:image/"), "{path}");
            }
        }
    }

    #[test]
    fn description_stylesheets_report_missing_and_outside_dataset_assets() {
        let base = std::path::Path::new(dataset_path()).canonicalize().unwrap();
        let file = base.join("html/quest.html");
        for (source, expected) in [
            ("./missing.css", "cannot be read"),
            ("../../README.md", "must remain inside the dataset folder"),
        ] {
            let html = format!("<link rel='stylesheet' href='{source}'>");
            let error = super::embed_description_assets(&html, &file, &base, false).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
        let html = "<link rel='stylesheet' href='https://example.com/theme.css'>";
        assert_eq!(
            super::embed_description_assets(html, &file, &base, false).unwrap(),
            html
        );
    }

    #[test]
    fn recurring_obligations_keep_independent_counters_and_write_legacy_fields_only_on_read() {
        let mut game = new_game_seeded(dataset_path(), 24);
        let mut first = game
            .catalog
            .obligations
            .iter()
            .find(|obligation| obligation.id == "formation_stamina")
            .cloned()
            .expect("dataset should contain formation stamina obligation");
        let mut second = first.clone();
        first.max_payments = 1;
        first.amount = 1.0;
        second.id = "formation_stamina_delivery".into();
        second.max_payments = 3;
        second.amount = 1.0;
        second.due_days = "2;3".into();
        game.catalog.obligations = vec![first, second];
        game.player.characteristics.insert("stamina".into(), 10.0);
        game.player.active_events.push(ActiveEvent {
            event_id: "formation".into(),
            start_day: 1,
            obligation_payments: 0,
            obligation_faults: 0,
            obligation_states: HashMap::new(),
        });

        process_obligations(&mut game, 2);
        process_obligations(&mut game, 3);

        let states = &game.player.active_events[0].obligation_states;
        assert_eq!(states["formation_stamina"].payments, 1);
        assert_eq!(states["formation_stamina_delivery"].payments, 2);

        let serialized = serde_json::to_value(&game.player.active_events[0])
            .expect("active event should serialize");
        assert!(serialized.get("obligation_payments").is_none());
        assert!(serialized.get("obligation_faults").is_none());

        let legacy: ActiveEvent = serde_json::from_value(serde_json::json!({
            "event_id": "formation",
            "start_day": 1,
            "obligation_payments": 4,
            "obligation_faults": 2
        }))
        .expect("legacy active event should remain readable");
        assert_eq!(
            legacy,
            ActiveEvent {
                event_id: "formation".into(),
                start_day: 1,
                obligation_payments: 4,
                obligation_faults: 2,
                obligation_states: HashMap::new(),
            }
        );
    }

    #[test]
    fn recurring_obligations_preserve_paid_and_faulted_status_across_save_replay() {
        let mut game = new_game_seeded(dataset_path(), 25);
        let mut paid = game
            .catalog
            .obligations
            .iter()
            .find(|obligation| obligation.id == "formation_stamina")
            .cloned()
            .expect("dataset should contain formation stamina obligation");
        paid.id = "paid_delivery".into();
        paid.amount = 2.0;
        paid.max_payments = 2;
        let mut faulted = paid.clone();
        faulted.id = "faulted_delivery".into();
        faulted.amount = 20.0;
        faulted.fault_limit = 0;
        game.catalog.obligations = vec![paid, faulted];
        game.player.characteristics.insert("stamina".into(), 5.0);
        game.player.active_events.push(ActiveEvent {
            event_id: "formation".into(),
            start_day: 1,
            obligation_payments: 0,
            obligation_faults: 0,
            obligation_states: HashMap::new(),
        });

        process_obligations(&mut game, 2);
        let saved = serde_json::to_string(&game).expect("state should serialize");
        let mut replayed = super::decode_save_payload(&saved)
            .expect("save should load")
            .state;
        process_obligations(&mut game, 3);
        process_obligations(&mut replayed, 3);

        let left = &game.player.active_events[0].obligation_states;
        let right = &replayed.player.active_events[0].obligation_states;
        assert_eq!(left, right);
        assert_eq!(left["paid_delivery"].payments, 2);
        assert_eq!(left["paid_delivery"].faults, 0);
        assert_eq!(left["faulted_delivery"].payments, 0);
        assert_eq!(left["faulted_delivery"].faults, 2);
    }

    #[test]
    fn quest_runs_and_reward_receipts_round_trip_through_save_payloads() {
        let mut game = new_game_seeded(dataset_path(), 21);
        let definition = QuestDefinition {
            quest_id: "seasonal-circuit".into(),
            enrollment_policy: crate::engine::quest_runs::EnrollmentPolicy::Manual,
            repeat_policy: crate::engine::quest_runs::RepeatPolicy::Periodic,
            completion: crate::engine::quest_runs::CompletionRule::AllRequired,
            required_event_ids: vec!["finale".into()],
            optional_event_ids: vec![],
        };
        game.quest_runs.push(
            crate::engine::quest_runs::QuestRun::new(
                &definition,
                "seasonal-circuit::2026",
                1,
                Some("2026".into()),
            )
            .expect("quest run should be valid"),
        );
        game.record_reward_receipt(RewardReceipt::new(
            "seasonal-circuit::2026",
            "gold-trophy",
            Some(1),
            Some("gold".into()),
            BTreeMap::from([("source".into(), "quest-finalization".into())]),
            game.current_day,
        ))
        .expect("first receipt should be recorded");

        let payload = serde_json::to_string(&game).expect("game should serialize");
        let restored = super::decode_save_payload(&payload)
            .expect("save should load")
            .state;
        assert_eq!(restored.quest_runs, game.quest_runs);
        assert_eq!(restored.reward_receipts, game.reward_receipts);
    }

    #[test]
    fn old_saves_without_quest_state_load_with_empty_collections() {
        let game = new_game_seeded(dataset_path(), 22);
        let mut payload = serde_json::to_value(&game).expect("game should serialize");
        let root = payload.as_object_mut().expect("state should be an object");
        root.remove("quest_runs");
        root.remove("reward_receipts");

        let restored = super::decode_save_payload(
            &serde_json::to_string(&payload).expect("payload should serialize"),
        )
        .expect("old save should load")
        .state;
        assert!(restored.quest_runs.is_empty());
        assert!(restored.reward_receipts.is_empty());
    }

    #[test]
    fn saves_do_not_persist_dataset_path_and_loading_uses_selected_dataset() {
        let game = new_game_seeded(dataset_path(), 22);
        let mut payload = serde_json::to_value(&game).expect("game should serialize");
        assert!(payload.get("dataset_path").is_some());
        payload
            .as_object_mut()
            .expect("game should serialize as an object")
            .remove("dataset_path");

        let restored = super::decode_save_payload_for_dataset(
            &serde_json::to_string(&payload).expect("payload should serialize"),
            Some("/selected/dataset"),
        )
        .expect("save should load with selected dataset")
        .state;
        assert_eq!(restored.dataset_path, "/selected/dataset");
    }

    #[test]
    fn reward_receipt_recording_is_idempotency_guarded() {
        let mut game = new_game_seeded(dataset_path(), 23);
        let receipt = RewardReceipt::new("run-1", "reward-1", None, None, BTreeMap::new(), 1);
        game.record_reward_receipt(receipt.clone())
            .expect("first receipt should be accepted");
        let error = game
            .record_reward_receipt(receipt)
            .expect_err("duplicate receipt should be rejected");
        assert!(error.contains("already been recorded"));
        assert_eq!(game.reward_receipts.len(), 1);
    }

    #[test]
    fn event_effects_consume_and_grant_ordered_instances() {
        let mut game = new_game_seeded(dataset_path(), 4);
        game.player.characteristics.insert("budget".into(), 1_000.0);
        super::buy_object_for_sim(&mut game, "gloves").expect("first gloves purchase");
        super::buy_object_for_sim(&mut game, "gloves").expect("second gloves purchase");

        apply_event_effects(&mut game, "consume_object:gloves:2;grant_object:helmet")
            .expect("valid effect group should apply");

        assert_eq!(
            game.player
                .inventory
                .iter()
                .filter(|object| object.definition_id == "gloves")
                .count(),
            0
        );
        assert_eq!(
            game.player
                .inventory
                .iter()
                .filter(|object| object.definition_id == "helmet")
                .count(),
            1
        );
    }

    #[test]
    fn object_transaction_eligibility_reports_policy_and_reason() {
        let mut game = new_game_seeded(dataset_path(), 16);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        let eligibility = super::object_transaction_eligibility(&game);
        let gloves = eligibility
            .iter()
            .find(|entry| entry.object_id == "gloves")
            .expect("gloves should have transaction metadata");
        assert!(gloves.can_acquire);
        assert!(!gloves.can_sell);
        assert!(gloves.sell_reason.contains("No owned instance"));

        super::buy_object_for_sim(&mut game, "gloves").expect("gloves should be acquirable");
        let updated = super::object_transaction_eligibility(&game);
        let gloves = updated
            .iter()
            .find(|entry| entry.object_id == "gloves")
            .expect("gloves should have updated transaction metadata");
        assert_eq!(gloves.owned_count, 1);
        assert!(gloves.can_sell);
    }

    #[test]
    fn insurance_is_unique_across_policy_types() {
        let mut game = new_game_seeded(dataset_path(), 17);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);

        super::buy_object_for_sim(&mut game, "insurance_basic")
            .expect("first insurance policy should be acquirable");
        let error = super::buy_object_for_sim(&mut game, "insurance_full")
            .expect_err("a second insurance policy should be rejected");

        assert!(error.contains("Only one insurance policy"));
    }

    #[test]
    fn insurance_upgrades_are_immediate_but_downgrades_wait_for_year_end() {
        let mut game = new_game_seeded(dataset_path(), 18);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        super::buy_object_for_sim(&mut game, "insurance_basic")
            .expect("basic insurance should be acquirable");

        super::switch_insurance_for_sim(&mut game, "insurance_full")
            .expect("upgrades should be immediate");
        assert!(game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "insurance_full"));

        let error = super::switch_insurance_for_sim(&mut game, "insurance_third_party")
            .expect_err("downgrades should wait for year end");
        assert!(error.contains("end of the year"));

        game.current_day = game.days_per_year;
        super::switch_insurance_for_sim(&mut game, "insurance_third_party")
            .expect("downgrades should work at year end");
        assert!(game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "insurance_third_party"));
    }

    #[test]
    fn event_effects_reject_invalid_quantities_and_targets() {
        let mut game = new_game_seeded(dataset_path(), 5);
        let before = game.clone();
        assert!(apply_event_effects(&mut game, "grant_object:helmet:-1").is_err());
        assert!(apply_event_effects(&mut game, "consume_object:missing:1").is_err());
        assert!(apply_event_effects(&mut game, "unknown_operation:helmet:1").is_err());
        assert!(
            apply_event_effects(&mut game, "grant_object:helmet;consume_object:missing:1").is_err()
        );
        assert_eq!(
            game.player
                .inventory
                .iter()
                .map(|object| object.instance_id.as_str())
                .collect::<Vec<_>>(),
            before
                .player
                .inventory
                .iter()
                .map(|object| object.instance_id.as_str())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn characteristic_set_and_multiply_effects_validate_bounds_atomically() {
        let mut game = new_game_seeded(dataset_path(), 6);
        game.catalog
            .player_characteristics
            .iter_mut()
            .find(|entry| entry.id == "charisma")
            .expect("dataset should define paddock cred")
            .max_value = 5.0;
        let before = game.player.characteristics["charisma"];

        assert!(apply_event_effects(&mut game, "set_characteristic:charisma:6").is_err());
        assert_eq!(game.player.characteristics["charisma"], before);

        assert!(apply_event_effects(&mut game, "multiply_characteristic:charisma:6").is_err());
        assert_eq!(game.player.characteristics["charisma"], before);
    }

    #[test]
    fn numeric_modifier_facts_and_probability_targets_are_applied() {
        let mut game = new_game_seeded(dataset_path(), 8);
        game.player.characteristics.insert("charisma".into(), 10.0);
        game.catalog.numeric_modifiers.push(NumericModifierData {
            id: "charisma_probability_bonus".into(),
            target: "event_success_probability".into(),
            operation: "add".into(),
            value: "characteristic(\"charisma\") * 0.01".into(),
            priority: 5,
            condition_group: String::new(),
            minimum: None,
            maximum: Some(0.9),
        });

        let probability = apply_numeric_modifier_target(&game, "event_success_probability", 0.3)
            .expect("configured modifier should evaluate");
        assert_eq!(probability, 0.4);
    }

    #[test]
    fn requirement_binding_gates_its_declared_operation_target() {
        let mut game = new_game_seeded(dataset_path(), 9);
        game.catalog.condition_groups.push(ConditionGroupData {
            id: "budget_available".into(),
            operator: "all".into(),
            children: "condition:has_budget".into(),
            source_row: 2,
        });
        game.catalog.conditions.push(ConditionData {
            id: "has_budget".into(),
            group_id: "budget_available".into(),
            subject_type: "characteristic".into(),
            subject_ref: "budget".into(),
            operator: "greater_or_equal".into(),
            value: "0".into(),
            source_row: 2,
        });
        game.catalog
            .requirement_bindings
            .push(RequirementBindingData {
                id: "gloves_affordable".into(),
                operation: "acquire".into(),
                requirement_group: "budget_available".into(),
                target_ref: "gloves".into(),
            });
        validate_requirement_binding(&game, "acquire", "gloves")
            .expect("satisfied requirement should allow acquisition");
        game.player.characteristics.insert("budget".into(), -1.0);
        assert!(validate_requirement_binding(&game, "acquire", "gloves").is_err());
    }

    #[test]
    fn typed_bound_object_service_effect_applies_atomically() {
        let mut game = new_game_seeded(dataset_path(), 10);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        buy_object_for_sim(&mut game, "gloves").expect("gloves should be acquirable");
        let object_id = game
            .player
            .inventory
            .iter()
            .find(|object| object.definition_id == "gloves")
            .expect("gloves should be owned")
            .definition_id
            .clone();
        game.catalog.effects.push(EffectData {
            id: "service_gloves".into(),
            operation: "set_object_service".into(),
            target: object_id,
            value: "service_1".into(),
            quantity: String::new(),
        });
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "service_gloves_on_event".into(),
            effect_id: "service_gloves".into(),
            trigger_type: "event_completed".into(),
            trigger_ref: "bake_pie".into(),
            reported_result: "success".into(),
            probability: 1.0,
        });

        apply_bound_effects(&mut game, "event_completed", "bake_pie", "success")
            .expect("typed service effect should apply");
        assert!(
            game.player
                .inventory
                .iter()
                .find(|object| object.definition_id == "gloves")
                .expect("gloves should remain owned")
                .service_1_needed
        );
    }

    #[test]
    fn explicit_cost_rule_service_slot_15_does_not_use_first_free_slot() {
        let mut game = new_game_seeded(dataset_path(), 20);
        let definition = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "gloves")
            .cloned()
            .expect("dataset should contain gloves");
        let mut object = build_owned_object(&definition, &mut game, false, 0);
        object.cost_15 = "slot_15_service".into();
        game.player.inventory.push(object);

        mark_object_service_needed(&mut game, "gloves_1", "slot_15_service", Some(15))
            .expect("explicit slot 15 should be accepted");

        let object = game
            .player
            .inventory
            .iter()
            .find(|object| object.id == "gloves_1")
            .expect("configured object should remain owned");
        assert!(object.service_15_needed);
        assert!(!object.service_1_needed);
    }

    #[test]
    fn explicit_cost_rule_service_slot_rejects_mismatched_object_cost() {
        let mut game = new_game_seeded(dataset_path(), 25);
        let definition = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "gloves")
            .cloned()
            .expect("dataset should contain gloves");
        let mut object = build_owned_object(&definition, &mut game, false, 0);
        object.cost_15 = "configured_cost".into();
        let object_id = object.id.clone();
        game.player.inventory.push(object);

        let error = mark_object_service_needed(&mut game, &object_id, "different_cost", Some(15))
            .expect_err("explicit slot must agree with its configured cost");
        assert!(error.contains("service slot 15"));
        assert!(
            !game
                .player
                .inventory
                .iter()
                .find(|object| object.id == object_id)
                .expect("object should remain owned")
                .service_15_needed
        );
    }

    #[test]
    fn empty_service_slot_flags_do_not_block_event_entry() {
        let mut game = new_game_seeded(dataset_path(), 26);
        let definition = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "ford_fiesta_st150")
            .cloned()
            .expect("dataset should contain the Ford Fiesta");
        let mut object = build_owned_object(&definition, &mut game, false, 0);
        object.unavailable_until_day = 0;
        object.service_1_needed = false;
        object.service_2_needed = false;
        object.service_3_needed = false;
        object.service_4_needed = false;
        object.service_5_needed = false;
        object.service_6_needed = false;
        object.service_7_needed = false;
        object.service_8_needed = false;
        object.service_9_needed = false;
        object.service_10_needed = false;
        object.service_11_needed = false;
        object.service_12_needed = false;
        object.service_13_needed = false;
        object.service_14_needed = false;
        object.service_15_needed = false;
        object.cost_15.clear();
        object.service_15_needed = true;
        assert!(object.cost_15.is_empty());

        let stale_error = object_requirement_error(&game, &object);
        assert_eq!(
            stale_error, None,
            "a stale flag for an empty service slot must not create a blocker: {stale_error:?}"
        );

        object.service_1_needed = true;
        let error = object_requirement_error(&game, &object)
            .expect("a configured non-cosmetic service must still block entry");
        assert!(error.contains("service required:"));
    }

    #[test]
    fn typed_object_effect_quantity_uses_numeric_modifier_breakdown() {
        let mut game = new_game_seeded(dataset_path(), 14);
        game.catalog.effects.push(EffectData {
            id: "grant_gloves".into(),
            operation: "grant_object".into(),
            target: "gloves".into(),
            value: String::new(),
            quantity: "1".into(),
        });
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "grant_gloves_on_event".into(),
            effect_id: "grant_gloves".into(),
            trigger_type: "event_completed".into(),
            trigger_ref: "bake_pie".into(),
            reported_result: "success".into(),
            probability: 1.0,
        });
        game.catalog.numeric_modifiers.push(NumericModifierData {
            id: "extra_gloves".into(),
            target: "effect_quantity:grant_gloves".into(),
            operation: "add".into(),
            value: "2".into(),
            priority: 1,
            condition_group: String::new(),
            minimum: None,
            maximum: None,
        });

        apply_bound_effects(&mut game, "event_completed", "bake_pie", "success")
            .expect("typed grant effect should apply");
        assert_eq!(
            game.player
                .inventory
                .iter()
                .filter(|object| object.definition_id == "gloves")
                .count(),
            3
        );
    }

    #[test]
    fn typed_characteristic_effect_evaluates_shared_facts() {
        let mut game = new_game_seeded(dataset_path(), 15);
        game.player.characteristics.insert("budget".into(), 2_000.0);
        let initial_charisma = game.player.characteristics["charisma"];
        game.catalog.effects.push(EffectData {
            id: "scaled_charisma".into(),
            operation: "add_characteristic".into(),
            target: "charisma".into(),
            value: "characteristic(budget) / 100".into(),
            quantity: String::new(),
        });
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "scaled_charisma_on_event".into(),
            effect_id: "scaled_charisma".into(),
            trigger_type: "event_completed".into(),
            trigger_ref: "bake_pie".into(),
            reported_result: "success".into(),
            probability: 1.0,
        });

        apply_bound_effects(&mut game, "event_completed", "bake_pie", "success")
            .expect("expression-based characteristic effect should apply");
        assert_eq!(
            game.player.characteristics["charisma"],
            initial_charisma + 20.0
        );
    }

    #[test]
    fn lifecycle_bindings_apply_on_acquisition_and_sale() {
        let mut game = new_game_seeded(dataset_path(), 11);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        game.catalog.effects.extend([
            EffectData {
                id: "acquisition_bonus".into(),
                operation: "add_characteristic".into(),
                target: "budget".into(),
                value: "7".into(),
                quantity: String::new(),
            },
            EffectData {
                id: "sale_bonus".into(),
                operation: "add_characteristic".into(),
                target: "budget".into(),
                value: "11".into(),
                quantity: String::new(),
            },
        ]);
        game.catalog.effect_bindings.extend([
            EffectBindingData {
                id: "on_acquisition".into(),
                effect_id: "acquisition_bonus".into(),
                trigger_type: "object_acquired".into(),
                trigger_ref: "gloves".into(),
                reported_result: String::new(),
                probability: 1.0,
            },
            EffectBindingData {
                id: "on_sale".into(),
                effect_id: "sale_bonus".into(),
                trigger_type: "object_sold".into(),
                trigger_ref: "gloves".into(),
                reported_result: String::new(),
                probability: 1.0,
            },
        ]);

        let before_buy = game.player.characteristics["budget"];
        buy_object_for_sim(&mut game, "gloves").expect("gloves should be acquirable");
        let after_buy = game.player.characteristics["budget"];
        assert!((after_buy - (before_buy - 75.0 + 7.0)).abs() < f64::EPSILON);

        let object_id = game
            .player
            .inventory
            .iter()
            .find(|object| object.definition_id == "gloves")
            .expect("gloves should remain owned")
            .id
            .clone();
        sell_object_for_sim(&mut game, &object_id).expect("gloves should be sellable");
        assert!(game.player.characteristics["budget"] > after_buy + 11.0);
    }

    #[test]
    fn failed_lifecycle_effect_rolls_back_acquisition() {
        let mut game = new_game_seeded(dataset_path(), 13);
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        game.catalog.effects.push(EffectData {
            id: "invalid_acquisition_effect".into(),
            operation: "add_characteristic".into(),
            target: "missing_characteristic".into(),
            value: "1".into(),
            quantity: String::new(),
        });
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "invalid_acquisition_binding".into(),
            effect_id: "invalid_acquisition_effect".into(),
            trigger_type: "object_acquired".into(),
            trigger_ref: "gloves".into(),
            reported_result: String::new(),
            probability: 1.0,
        });
        let before = serde_json::to_value(&game).expect("game should serialize");

        assert!(buy_object_for_sim(&mut game, "gloves").is_err());

        let after = serde_json::to_value(&game).expect("game should serialize");
        assert_eq!(after, before);
    }

    #[test]
    fn daily_lifecycle_binding_applies_after_day_advance() {
        let mut game = new_game_seeded(dataset_path(), 12);
        let initial_charisma = game.player.characteristics["charisma"];
        game.catalog.effects.push(EffectData {
            id: "daily_age_bonus".into(),
            operation: "add_characteristic".into(),
            target: "charisma".into(),
            value: "3".into(),
            quantity: String::new(),
        });
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "on_day".into(),
            effect_id: "daily_age_bonus".into(),
            trigger_type: "day_elapsed".into(),
            trigger_ref: String::new(),
            reported_result: String::new(),
            probability: 1.0,
        });

        advance_one_day(&mut game).expect("day advance should succeed");
        assert_eq!(
            game.player.characteristics["charisma"],
            initial_charisma + 3.0
        );
    }

    #[test]
    fn day_advance_rolls_back_late_effect_validation_failure() {
        let mut game = new_game_seeded(dataset_path(), 18);
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "missing_daily_effect_binding".into(),
            effect_id: "missing_daily_effect".into(),
            trigger_type: "day_elapsed".into(),
            trigger_ref: String::new(),
            reported_result: String::new(),
            probability: 1.0,
        });
        let before = serde_json::to_value(&game).expect("game state should serialize");

        let error = advance_day(&mut game).expect_err("missing effect should fail late");

        assert!(error.contains("references unknown effect"));
        assert_eq!(
            serde_json::to_value(&game).expect("game state should serialize"),
            before
        );
    }

    #[test]
    fn day_advance_rolls_back_late_effect_application_failure() {
        let mut game = new_game_seeded(dataset_path(), 19);
        let initial_charisma = game.player.characteristics["charisma"];
        game.catalog.effects.push(EffectData {
            id: "invalid_daily_effect".into(),
            operation: "add_characteristic".into(),
            target: "missing_characteristic".into(),
            value: "1".into(),
            quantity: String::new(),
        });
        game.catalog.effect_bindings.push(EffectBindingData {
            id: "invalid_daily_effect_binding".into(),
            effect_id: "invalid_daily_effect".into(),
            trigger_type: "day_elapsed".into(),
            trigger_ref: String::new(),
            reported_result: String::new(),
            probability: 1.0,
        });
        let before = serde_json::to_value(&game).expect("game state should serialize");

        let error = advance_day(&mut game).expect_err("invalid effect should fail late");

        assert!(error.contains("unknown characteristic"));
        assert_eq!(game.player.characteristics["charisma"], initial_charisma);
        assert_eq!(
            serde_json::to_value(&game).expect("game state should serialize"),
            before
        );
    }

    #[test]
    fn daily_processing_does_not_create_recovery_state_without_role() {
        let mut game = new_game_seeded(dataset_path(), 17);
        game.catalog.resource_roles.recovery = None;
        game.player.sickness_start_day = None;
        let stamina_before = game.player.characteristics.get("stamina").copied();

        advance_one_day(&mut game).expect("day advance should succeed");

        assert_eq!(game.player.sickness_start_day, None);
        assert_eq!(
            game.player.characteristics.get("stamina").copied(),
            stamina_before
        );
    }

    #[test]
    fn configured_recovery_status_replays_with_custom_resource_and_expiry() {
        let mut game = new_game_seeded(dataset_path(), 26);
        game.catalog.resource_roles.recovery = Some("energy".into());
        game.catalog
            .player_characteristics
            .push(crate::engine::loader::PlayerCharacteristicData {
                id: "energy".into(),
                name: "Energy".into(),
                value: 100.0,
                min_value: 0.0,
                max_value: 100.0,
            });
        game.player.characteristics.remove("stamina");
        game.player.characteristics.insert("energy".into(), 70.0);
        game.catalog
            .labels
            .values
            .insert("daily_stamina_recovery".into(), "0".into());
        game.catalog
            .labels
            .values
            .insert("sickness_daily_probability".into(), "1".into());
        game.catalog
            .labels
            .values
            .insert("sickness_initial_stamina".into(), "10".into());
        game.catalog
            .labels
            .values
            .insert("sickness_recovery_stamina".into(), "50".into());
        game.catalog
            .labels
            .values
            .insert("sickness_final_recovery".into(), "50".into());

        advance_one_day(&mut game).expect("configured status should start");
        assert_eq!(game.player.sickness_start_day, Some(2));
        assert_eq!(game.player.characteristics["energy"], 10.0);

        let saved = serde_json::to_string(&game).expect("state should serialize");
        let mut replayed = super::decode_save_payload(&saved)
            .expect("save should load")
            .state;
        advance_one_day(&mut game).expect("status should progress");
        advance_one_day(&mut replayed).expect("restored status should progress");
        assert_eq!(
            game.player.sickness_start_day,
            replayed.player.sickness_start_day
        );
        assert_eq!(
            game.player.characteristics["energy"],
            replayed.player.characteristics["energy"]
        );
    }

    #[test]
    fn recovery_role_without_recovery_rules_is_inert() {
        let mut game = new_game_seeded(dataset_path(), 27);
        game.catalog.resource_roles.recovery = Some("energy".into());
        game.catalog
            .player_characteristics
            .push(crate::engine::loader::PlayerCharacteristicData {
                id: "energy".into(),
                name: "Energy".into(),
                value: 100.0,
                min_value: 0.0,
                max_value: 100.0,
            });
        game.player.characteristics.remove("stamina");
        game.player.characteristics.insert("energy".into(), 70.0);
        for key in [
            "nightly_stamina_recovery",
            "daily_stamina_recovery",
            "weekend_stamina_recovery",
            "sickness_daily_probability",
        ] {
            game.catalog.labels.values.remove(key);
        }

        advance_one_day(&mut game).expect("day advance should succeed");

        assert_eq!(game.player.sickness_start_day, None);
        assert_eq!(game.player.characteristics["energy"], 70.0);
    }

    #[test]
    fn race_services_only_use_costs_configured_on_the_entered_vehicle() {
        let mut game = new_game_seeded(dataset_path(), 6);
        let fiesta_definition = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == "hot_hatch_200_ford_fiesta")
            .cloned()
            .expect("dataset should contain the Ford Fiesta");
        let fiesta = build_owned_object(&fiesta_definition, &mut game, true, 0);
        let fiesta_id = fiesta.id.clone();
        let configured_costs = [
            fiesta.cost_1.clone(),
            fiesta.cost_2.clone(),
            fiesta.cost_3.clone(),
            fiesta.cost_4.clone(),
            fiesta.cost_5.clone(),
            fiesta.cost_6.clone(),
            fiesta.cost_7.clone(),
            fiesta.cost_8.clone(),
            fiesta.cost_9.clone(),
            fiesta.cost_10.clone(),
            fiesta.cost_11.clone(),
            fiesta.cost_12.clone(),
            fiesta.cost_13.clone(),
            fiesta.cost_14.clone(),
            fiesta.cost_15.clone(),
        ];
        game.player.inventory.push(fiesta);
        let race = game
            .catalog
            .events
            .iter()
            .find(|event| {
                !event.quest_id.trim().is_empty()
                    && event
                        .tags
                        .split(';')
                        .any(|tag| tag.trim().eq_ignore_ascii_case("race"))
            })
            .cloned()
            .expect("dataset should contain a race event");

        mark_event_services_needed(&mut game, &fiesta_id, &race);

        let fiesta = game
            .player
            .inventory
            .iter()
            .find(|object| object.id == fiesta_id)
            .expect("loaned Ford Fiesta should remain in inventory");
        let needed_costs = [
            (fiesta.service_1_needed, &fiesta.cost_1),
            (fiesta.service_2_needed, &fiesta.cost_2),
            (fiesta.service_3_needed, &fiesta.cost_3),
            (fiesta.service_4_needed, &fiesta.cost_4),
            (fiesta.service_5_needed, &fiesta.cost_5),
            (fiesta.service_6_needed, &fiesta.cost_6),
            (fiesta.service_7_needed, &fiesta.cost_7),
            (fiesta.service_8_needed, &fiesta.cost_8),
            (fiesta.service_9_needed, &fiesta.cost_9),
            (fiesta.service_10_needed, &fiesta.cost_10),
            (fiesta.service_11_needed, &fiesta.cost_11),
            (fiesta.service_12_needed, &fiesta.cost_12),
            (fiesta.service_13_needed, &fiesta.cost_13),
            (fiesta.service_14_needed, &fiesta.cost_14),
            (fiesta.service_15_needed, &fiesta.cost_15),
        ];
        assert!(needed_costs
            .iter()
            .filter(|(needed, _)| *needed)
            .all(|(_, cost_id)| configured_costs
                .iter()
                .any(|configured| configured == *cost_id)));
        assert!(needed_costs
            .iter()
            .filter(|(needed, _)| *needed)
            .all(|(_, cost_id)| !cost_id.starts_with("car_caterham_")));
    }

    #[test]
    fn unentered_races_are_recorded_as_dnf_when_the_day_ends() {
        let mut game = new_game_seeded(dataset_path(), 12);
        let race = game
            .catalog
            .events
            .iter()
            .find(|event| {
                !event.quest_id.trim().is_empty()
                    && event
                        .tags
                        .split(';')
                        .any(|tag| tag.trim().eq_ignore_ascii_case("race"))
            })
            .cloned()
            .expect("dataset should contain a race");
        let quest_id = race.quest_id.clone();
        game.quest_memberships.push(super::QuestMembership {
            quest_id,
            joined_day: race.day_of_year.saturating_sub(1),
        });
        game.current_day = race.day_of_year;
        game.pending_alerts.clear();

        advance_one_day(&mut game).expect("day advance should succeed");

        let history = game
            .event_history
            .iter()
            .find(|entry| entry.event_id == race.id && entry.entered_day == race.day_of_year)
            .expect("missed race should be recorded");
        assert_eq!(history.result, "DNF");
        assert!(game
            .pending_alerts
            .iter()
            .any(|alert| { alert.title == "Race missed" && alert.message.contains(&race.name) }));
    }

    #[test]
    fn missed_championship_round_is_a_zero_point_non_finish() {
        let mut game = new_game_seeded(dataset_path(), 21);
        game.player.name = "Angel".into();
        game.current_day = 139;
        game.quest_memberships.push(QuestMembership {
            quest_id: "hot_hatch_200_championship".into(),
            joined_day: 1,
        });
        game.championship_results.push(ChampionshipResult {
            event_id: "hh200_championship_round_1".into(),
            race_day: 111,
            player_position: 2,
            competitors: vec![ChampionshipCompetitor {
                name: "Rival".into(),
                position: 1,
            }],
            pole_position: false,
        });

        super::record_missed_races(&mut game, 139);

        let missed = game
            .championship_results
            .iter()
            .find(|result| {
                result.event_id == "hh200_championship_round_2" && result.race_day == 139
            })
            .expect("missed round should be persisted as a championship result");
        assert_eq!(missed.player_position, 0);
        let standings =
            super::championship_standings_for_season(&game, "hot_hatch_200_championship", 139);
        assert_eq!(
            standings
                .iter()
                .find(|standing| standing.name == "Rival")
                .map(|standing| standing.points),
            Some(10)
        );
        assert_eq!(
            standings
                .iter()
                .find(|standing| standing.name == "Angel")
                .map(|standing| standing.points),
            Some(9)
        );
        assert_eq!(standings[0].name, "Rival");
    }

    #[test]
    fn missing_every_round_lists_the_player_with_zero_points_without_a_trophy() {
        let mut game = new_game_seeded(dataset_path(), 22);
        game.player.name = "Angel".into();
        game.current_day = 279;
        game.quest_memberships.push(QuestMembership {
            quest_id: "hot_hatch_200_championship".into(),
            joined_day: 1,
        });

        super::record_missed_races(&mut game, 279);

        let standings =
            super::championship_standings_for_season(&game, "hot_hatch_200_championship", 279);
        assert!(standings
            .iter()
            .any(|standing| standing.name == "Angel" && standing.points == 0));
        assert!(game
            .pending_alerts
            .iter()
            .any(|alert| alert.title == "Championship complete"));
        assert!(!game
            .achievement_history
            .iter()
            .any(|record| record.championship_id == "hot_hatch_200_championship"));
        assert!(!game
            .player
            .inventory
            .iter()
            .any(|object| object.object_type == "achievements"));
    }

    #[test]
    fn missed_final_round_applies_sponsor_penalty_and_keeps_final_position() {
        let mut game = new_game_seeded(dataset_path(), 23);
        game.player.name = "Angel".into();
        game.player
            .characteristics
            .insert("budget".into(), 10_000.0);
        game.current_day = 279;
        game.quest_memberships.push(QuestMembership {
            quest_id: "hot_hatch_200_championship".into(),
            joined_day: 1,
        });
        game.championship_results.push(ChampionshipResult {
            event_id: "hh200_championship_round_1".into(),
            race_day: 111,
            player_position: 2,
            competitors: vec![ChampionshipCompetitor {
                name: "Rival".into(),
                position: 1,
            }],
            pole_position: false,
        });
        game.sponsor_contracts.push(super::SponsorContract {
            id: "contract_test".into(),
            sponsor_id: "sponsor_test".into(),
            sponsor_name: "Test Sponsor".into(),
            sponsor_tier: "National".into(),
            scope: "championship".into(),
            race_tier: "".into(),
            target_id: "hot_hatch_200_championship".into(),
            target_name: "Hot Hatch 200 Championship".into(),
            signed_day: 1,
            starts_day: 1,
            expires_day: 365,
            initial_money: 0.0,
            monthly_payment: 0.0,
            entry_fees: false,
            maintenance: false,
            repair_coverage: 0.0,
            car: false,
            car_object_id: String::new(),
            gear: false,
            result_bonus: 0.0,
            dnf_penalty: 500.0,
            last_payment_day: 1,
            evaluation_races: 0,
            renewal_top_position: 5,
            last_review_day: 0,
            progression_edge_id: String::new(),
            manager_promise_id: String::new(),
            evaluation_races_completed: 0,
        });

        super::record_missed_races(&mut game, 279);

        assert_eq!(game.player.characteristics["budget"], 9_500.0);
        let standings =
            super::championship_standings_for_season(&game, "hot_hatch_200_championship", 279);
        assert_eq!(standings[0].name, "Rival");
        assert_eq!(standings[1].name, "Angel");
        assert!(!game
            .achievement_history
            .iter()
            .any(
                |record| record.championship_id == "hot_hatch_200_championship"
                    && record.position == 1
            ));
        assert!(game
            .pending_alerts
            .iter()
            .any(|alert| alert.title == "Sponsor partnership renewed"));
    }

    #[test]
    fn unentered_races_outside_joined_championships_are_not_recorded() {
        let mut game = new_game_seeded(dataset_path(), 13);
        let race = game
            .catalog
            .events
            .iter()
            .find(|event| {
                event.quest_id.is_empty()
                    && event
                        .tags
                        .split(';')
                        .any(|tag| tag.trim().eq_ignore_ascii_case("race"))
            })
            .cloned();
        let Some(race) = race else {
            return;
        };
        game.current_day = race.day_of_year;
        game.pending_alerts.clear();

        advance_one_day(&mut game).expect("day advance should succeed");

        assert!(!game
            .event_history
            .iter()
            .any(|entry| entry.event_id == race.id && entry.entered_day == race.day_of_year));
    }

    #[test]
    fn achievement_backfill_uses_final_standings_not_last_race_position() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player.name = "Angel".into();
        game.championship_results = (1..=7)
            .map(|round| ChampionshipResult {
                event_id: format!("hh200_championship_round_{round}"),
                race_day: if round == 7 { 1009 } else { 800 + round * 20 },
                player_position: if round == 7 { 4 } else { 1 },
                competitors: vec![ChampionshipCompetitor {
                    name: "Rival".into(),
                    position: 2,
                }],
                pole_position: false,
            })
            .collect();
        game.championship_results.push(ChampionshipResult {
            event_id: "hh200_championship_test_day".into(),
            race_day: 820,
            player_position: 20,
            competitors: vec![],
            pole_position: false,
        });

        assert!(backfill_achievement_history(&mut game));

        let record = game
            .achievement_history
            .iter()
            .find(|record| record.championship_id == "hot_hatch_200_championship")
            .expect("completed championship should be backfilled");
        assert_eq!(record.position, 1);
        assert_eq!(record.achieved_day, 1009);
        assert!(game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "trophy_hot_hatch_200_championship_1_level_1"));

        let duplicate = game
            .player
            .inventory
            .iter()
            .find(|object| object.definition_id == "trophy_hot_hatch_200_championship_1_level_1")
            .cloned()
            .expect("trophy should exist");
        game.player.inventory.push(duplicate);
        assert!(backfill_achievement_history(&mut game));
        assert_eq!(
            game.player
                .inventory
                .iter()
                .filter(
                    |object| object.definition_id == "trophy_hot_hatch_200_championship_1_level_1"
                )
                .count(),
            1
        );
    }

    #[test]
    fn completed_championship_clears_its_event_alarms() {
        let mut game = new_game_seeded(dataset_path(), 1);
        let quest = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == "hot_hatch_200_championship")
            .cloned()
            .expect("hh200 championship should exist in the dataset");
        // joining a championship marks every event of the season as an alarm
        let quest_event_ids: Vec<String> = game
            .catalog
            .events
            .iter()
            .filter(|event| event.quest_id == quest.id)
            .map(|event| event.id.clone())
            .collect();
        assert!(!quest_event_ids.is_empty());
        game.alarm_event_ids = quest_event_ids.clone();

        complete_championship_season(&mut game, &quest, 1009, &[], Some(1));

        let stale: Vec<String> = game
            .alarm_event_ids
            .iter()
            .filter(|id| quest_event_ids.contains(id))
            .cloned()
            .collect();
        assert!(
            stale.is_empty(),
            "alarms for a completed championship should be cleared, left: {stale:?}"
        );
    }

    #[test]
    fn copied_angel_save_repairs_hh200_achievement_when_available() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../gtr2career/saves/Angel.db");
        if !path.exists() {
            return;
        }
        let payload = super::read_save_payload(&path).expect("save payload should be readable");
        let decoded = super::decode_save_payload_for_dataset(&payload, Some(dataset_path()))
            .expect("save should decode");
        let record = decoded
            .state
            .achievement_history
            .iter()
            .find(|record| record.championship_id == "hot_hatch_200_championship")
            .expect("HH200 achievement should be repaired");
        assert_eq!(record.position, 1);
        assert_eq!(
            decoded
                .state
                .catalog
                .events
                .iter()
                .find(|event| event.id == "act_bank_loan")
                .map(|event| event.image_path.as_str()),
            Some("./img/act_bank_loan.jpeg")
        );
        assert_eq!(
            decoded
                .state
                .catalog
                .events
                .iter()
                .find(|event| event.id == "act_personal_loan")
                .map(|event| event.image_path.as_str()),
            Some("./img/act_personal_loan.jpeg")
        );
        assert_eq!(
            decoded
                .state
                .player
                .inventory
                .iter()
                .filter(|object| object.definition_id == "trophy_amateur_championship_1_level_1")
                .count(),
            1
        );
        assert_eq!(
            decoded
                .state
                .player
                .inventory
                .iter()
                .filter(
                    |object| object.definition_id == "trophy_hot_hatch_200_championship_1_level_1"
                )
                .count(),
            1
        );
    }

    #[test]
    fn future_event_eligibility_reports_schedule_only_blockers() {
        let mut game = new_game_seeded(dataset_path(), 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        game.player.characteristics.insert("stamina".into(), 100.0);
        buy_object_for_sim(&mut game, "helmet").expect("helmet should be affordable");
        buy_object_for_sim(&mut game, "insurance_basic").expect("insurance should be available");
        buy_object_for_sim(&mut game, "vw_scirocco_1981").expect("car should be affordable");

        let options = super::event_entry_eligibility(&game, "trackday_brands_hatch");
        assert!(
            options
                .iter()
                .any(|option| option.ready_apart_from_schedule),
            "a future track day should be ready apart from its schedule: {options:?}"
        );
        assert!(
            !options.iter().any(|option| option.available),
            "the date should still block immediate entry"
        );
    }

    #[test]
    fn addon_paths_are_confined_to_the_dataset_pack_layout() {
        assert!(super::safe_addon_path("../objects.csv").is_err());
        assert!(super::safe_addon_path("/tmp/objects.csv").is_err());
        assert!(super::safe_addon_path("objects.csv").is_ok());
        assert!(super::addon_entry_is_allowed(Path::new("objects.csv")));
        assert!(super::addon_entry_is_allowed(Path::new("html/track.html")));
        assert!(super::addon_entry_is_allowed(Path::new("img/track.jpeg")));
        assert!(!super::addon_entry_is_allowed(Path::new(
            "plugins/track.py"
        )));
        assert!(!super::addon_entry_is_allowed(Path::new("html/track.js")));
        assert!(!super::addon_entry_is_allowed(Path::new("saves/Angel.db")));
    }

    #[test]
    fn addon_mismatch_reports_missing_and_new_packs() {
        let message = super::addon_mismatch_message(&["japanese".into()], &["openwheel".into()])
            .expect("missing add-on packs should mismatch");
        assert!(message.contains("japanese"));
        assert!(!message.contains("openwheel"));
        assert!(super::addon_mismatch_message(
            &["b".into(), "a".into()],
            &["a".into(), "b".into()]
        )
        .is_none());
        assert!(
            super::addon_mismatch_message(&[], &["new_pack".into()]).is_none(),
            "newly installed additive packs should remain loadable"
        );
    }

    #[test]
    fn addon_import_merges_additive_rows_and_registers_the_pack() {
        use std::io::Write as _;

        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/cooking");
        let root =
            std::env::temp_dir().join(format!("ttrpg-addon-import-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for entry in std::fs::read_dir(&source).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_file() {
                std::fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
            }
        }
        let archive_path = root.with_extension("zip");
        let file = std::fs::File::create(&archive_path).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        archive.start_file("addon.json", options).unwrap();
        archive
            .write_all(
                br#"{"id":"cooking_extra","name":"Cooking extra","version":"1.0","base_dataset_revision":1}"#,
            )
            .unwrap();
        archive.start_file("objects.csv", options).unwrap();
        archive
            .write_all(
                b"id,type,name,price,requirement_group,transfer_policy,rental_duration_days,rental_cost,return_required,consume_policy\nnew_pan,equipment,New pan,5,,rental,2,5,false,never\n",
            )
            .unwrap();
        archive.finish().unwrap();

        let info = super::import_addon_from_archive(&root, &archive_path).unwrap();
        assert_eq!(info.id, "cooking_extra");
        let catalog = crate::engine::loader::GameCatalog::load_from_directory(&root);
        assert!(catalog.objects.iter().any(|object| object.id == "new_pan"));
        let registry = super::read_addon_registry(&root).unwrap();
        assert_eq!(registry.addons.len(), 1);
        assert_eq!(registry.addons[0].id, "cooking_extra");

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(&archive_path);
    }
}

#[cfg(test)]
mod artificial_saves {
    use super::*;

    const DATASET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");

    fn base_game(seed: u64) -> GameState {
        let mut game = new_game_seeded(DATASET, seed);
        game.player
            .characteristics
            .insert("budget".into(), 10_000_000.0);
        game
    }

    fn add_object(game: &mut GameState, id: &str, day: u32) {
        let object = game
            .catalog
            .objects
            .iter()
            .find(|object| object.id == id)
            .unwrap_or_else(|| panic!("missing object {id}"))
            .clone();
        game.current_day = day;
        let mut owned = build_owned_object(&object, game, false, 0);
        owned.purchase_day = day;
        game.player.inventory.push(owned);
    }

    fn award(game: &mut GameState, quest_id: &str, day: u32) {
        let quest = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == quest_id)
            .unwrap_or_else(|| panic!("missing quest {quest_id}"))
            .clone();
        game.current_day = day;
        assert!(
            award_championship_achievement(game, &quest, 1, day, false),
            "achievement should be created for {quest_id}"
        );
    }

    fn xp_for(level: u32, position: u32, pole: bool) -> f64 {
        let multiplier = (level + 1) as f64;
        multiplier
            + if position == 1 { 5.0 * multiplier } else { 0.0 }
            + if (1..=3).contains(&position) {
                2.0 * multiplier
            } else {
                0.0
            }
            + if pole { 2.0 * multiplier } else { 0.0 }
    }

    fn record_season(
        game: &mut GameState,
        quest_id: &str,
        year: u32,
        car: &str,
        plan: &[(u32, bool)],
    ) -> (f64, u32) {
        let quest = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == quest_id)
            .unwrap_or_else(|| panic!("missing quest {quest_id}"))
            .clone();
        let mut events: Vec<EventData> = game
            .catalog
            .events
            .iter()
            .filter(|event| event.quest_id == quest_id)
            .filter(|event| event.tags.split(';').any(|tag| normalized(tag) == "race"))
            .cloned()
            .collect();
        events.sort_by_key(|event| (event.day_of_year, event.id.clone()));
        assert_eq!(events.len(), plan.len(), "{quest_id} race plan length");
        let mut xp = 0.0;
        let mut last_day = 0;
        for (event, (position, pole)) in events.iter().zip(plan) {
            let race_day = (year - 1) * game.days_per_year + event.day_of_year;
            last_day = last_day.max(race_day);
            game.championship_results.push(ChampionshipResult {
                event_id: event.id.clone(),
                race_day,
                player_position: *position,
                competitors: Vec::new(),
                pole_position: *pole,
            });
            game.event_history.push(EventHistory {
                id: format!("event_entry_{}_{}", event.id, race_day),
                event_id: event.id.clone(),
                object_id: car.to_string(),
                entered_day: race_day,
                result: "success".into(),
                outcome: "Success".into(),
                reward_awarded: event_reward(event, *position),
                charisma_reward_awarded: event.charisma_reward,
                damage_type: "none".into(),
                player_position: *position,
                pole_position: *pole,
            });
            xp += xp_for(quest.level, *position, *pole);
        }
        (xp, last_day)
    }

    fn record_track_day(game: &mut GameState, event_id: &str, year: u32, car: &str) -> f64 {
        let event = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == event_id)
            .unwrap_or_else(|| panic!("missing event {event_id}"))
            .clone();
        let day = (year - 1) * game.days_per_year + event.day_of_year;
        game.event_history.push(EventHistory {
            id: format!("event_entry_{}_{}", event.id, day),
            event_id: event.id.clone(),
            object_id: car.to_string(),
            entered_day: day,
            result: "success".into(),
            outcome: "Success".into(),
            reward_awarded: 0.0,
            charisma_reward_awarded: event.charisma_reward,
            damage_type: "none".into(),
            player_position: 2,
            pole_position: false,
        });
        2.0
    }

    fn add_sponsor(
        game: &mut GameState,
        id: &str,
        name: &str,
        tier: &str,
        race_tier: &str,
        target_id: &str,
        target_name: &str,
        signed_day: u32,
        expires_day: u32,
        initial_money: f64,
        monthly_payment: f64,
        repair_coverage: f64,
        result_bonus: f64,
        dnf_penalty: f64,
    ) {
        game.sponsor_contracts.push(SponsorContract {
            id: format!("sponsor_contract_{signed_day}_{id}"),
            sponsor_id: id.to_string(),
            sponsor_name: name.to_string(),
            sponsor_tier: tier.to_string(),
            scope: "championship".into(),
            race_tier: race_tier.to_string(),
            target_id: target_id.to_string(),
            target_name: target_name.to_string(),
            signed_day,
            starts_day: signed_day,
            expires_day,
            initial_money,
            monthly_payment,
            entry_fees: false,
            maintenance: true,
            repair_coverage,
            car: false,
            car_object_id: String::new(),
            gear: true,
            result_bonus,
            dnf_penalty,
            last_payment_day: signed_day,
            evaluation_races: 3,
            renewal_top_position: 5,
            last_review_day: 0,
            progression_edge_id: String::new(),
            manager_promise_id: String::new(),
            evaluation_races_completed: 0,
        });
    }

    fn join(game: &mut GameState, quest_id: &str, day: u32) {
        game.current_day = day;
        join_quest_in_place(game, quest_id).unwrap_or_else(|error| panic!("{quest_id}: {error}"));
    }

    fn finish(
        mut game: GameState,
        file: &str,
        name: &str,
        current_day: u32,
        budget: f64,
        xp: f64,
        charisma: f64,
        expected_achievements: usize,
    ) {
        game.player.name = name.to_string();
        game.current_day = current_day;
        game.player.age_days = 18 * game.days_per_year + current_day;
        game.player.characteristics.insert("budget".into(), budget);
        game.player.characteristics.insert("xp".into(), xp);
        game.player
            .characteristics
            .insert("charisma".into(), charisma);
        game.player.characteristics.insert("stamina".into(), 100.0);
        game.player.last_event_day = game
            .event_history
            .iter()
            .map(|history| history.entered_day)
            .max();
        game.last_race_day = game
            .championship_results
            .iter()
            .map(|result| result.race_day)
            .max();
        assert_eq!(game.achievement_history.len(), expected_achievements);
        let path = Path::new(DATASET).join("saves").join(file);
        write_save(&game, &path).expect("save should be written");
        let connection = Connection::open(&path).expect("save database opens");
        let integrity: String = connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .expect("integrity check");
        assert_eq!(integrity, "ok");
        let payload: String = connection
            .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                row.get(0)
            })
            .expect("payload row");
        let loaded = migrate_save_payload_to_state(&payload, DATASET).expect("save should load");
        assert_eq!(loaded.player.name, name);
        assert_eq!(loaded.current_day, current_day);
        assert_eq!(loaded.achievement_history.len(), expected_achievements);
        assert_eq!(loaded.quest_memberships.len(), 1);
        assert!(!loaded.player.inventory.is_empty());
        println!(
            "wrote {} (day {}, {} achievements, {} inventory items)",
            path.display(),
            loaded.current_day,
            loaded.achievement_history.len(),
            loaded.player.inventory.len()
        );
    }

    #[test]
    #[ignore = "writes the artificial career saves"]
    fn generate_artificial_saves() {
        let amateur_plan = [
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, false),
            (1, false),
            (2, false),
            (2, false),
            (2, false),
        ];
        let hh200_plan = [
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, false),
            (1, false),
            (2, false),
            (2, false),
            (2, false),
        ];
        let hh300_plan = [
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, false),
            (1, false),
            (1, false),
        ];
        let radical_plan = [
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, true),
            (1, false),
            (1, false),
            (2, false),
            (2, false),
        ];
        let porsche_plan = [(1, true); 8];
        let ngt_plan = [(1, true); 13];

        // 01 - lower-tier championship wins, currently in Hot Hatch 300.
        {
            let mut game = base_game(101);
            add_object(&mut game, "insurance_third_party", 35);
            add_object(&mut game, "vw_scirocco_1981", 60);
            add_object(&mut game, "bell_rs7_pro", 180);
            add_object(&mut game, "sponsored_track_suit", 600);
            add_object(&mut game, "sponsored_gloves", 600);
            add_object(&mut game, "omp_first_s", 180);
            add_object(&mut game, "license_national_b", 180);
            add_object(&mut game, "license_national_a", 600);
            add_object(&mut game, "license_international_c", 700);
            add_object(&mut game, "enclosed_trailer", 780);
            add_object(&mut game, "hot_hatch_300_renault_megane_rs", 780);

            let (xp_a, day_a) = record_season(
                &mut game,
                "amateur_championship",
                1,
                "vw_scirocco_1981",
                &amateur_plan,
            );
            award(&mut game, "amateur_championship", day_a);
            let (xp_b, day_b) = record_season(
                &mut game,
                "hot_hatch_200_championship",
                2,
                "hot_hatch_200_renault_clio",
                &hh200_plan,
            );
            award(&mut game, "hot_hatch_200_championship", day_b);
            assert_eq!(xp_a + xp_b, 300.0);

            join(&mut game, "hot_hatch_300_championship", 780);
            add_sponsor(
                &mut game,
                "regional_roadstone",
                "Roadstone Logistics",
                "regional",
                "regional",
                "hot_hatch_300_championship",
                "Hot Hatch 300 Championship",
                780,
                1145,
                4_000.0,
                400.0,
                0.15,
                3_300.0,
                1_200.0,
            );
            finish(
                game,
                "career_01_lower_tiers.db",
                "Alex Carter",
                900,
                48_000.0,
                300.0,
                145.0,
                2,
            );
        }

        // 02 - Radical Cup won, currently in Porsche Cup.
        {
            let mut game = base_game(102);
            add_object(&mut game, "insurance_third_party", 35);
            add_object(&mut game, "license_national_b", 180);
            add_object(&mut game, "license_national_a", 600);
            add_object(&mut game, "license_international_c", 700);
            add_object(&mut game, "enclosed_trailer", 780);
            add_object(&mut game, "hot_hatch_300_renault_megane_rs", 780);
            add_object(&mut game, "open_trailer", 1_100);
            add_object(&mut game, "radical_sr3_rs", 1_100);
            add_object(&mut game, "arai_gp6_carbon", 1_520);
            add_object(&mut game, "sparco_prime_r", 1_520);
            add_object(&mut game, "alpinestars_tech1_race_v3", 1_520);
            add_object(&mut game, "sparco_rg7", 1_520);
            add_object(&mut game, "manager_national_uk", 1_520);
            add_object(&mut game, "porsche_cup_996", 1_520);

            let (xp_a, day_a) = record_season(
                &mut game,
                "amateur_championship",
                1,
                "vw_scirocco_1981",
                &amateur_plan,
            );
            award(&mut game, "amateur_championship", day_a);
            let (xp_b, day_b) = record_season(
                &mut game,
                "hot_hatch_200_championship",
                2,
                "hot_hatch_200_renault_clio",
                &hh200_plan,
            );
            award(&mut game, "hot_hatch_200_championship", day_b);
            let (xp_c, day_c) = record_season(
                &mut game,
                "hot_hatch_300_championship",
                3,
                "hot_hatch_300_renault_megane_rs",
                &hh300_plan,
            );
            award(&mut game, "hot_hatch_300_championship", day_c);
            let (xp_d, day_d) = record_season(
                &mut game,
                "radical_sr3_championship",
                4,
                "radical_sr3_rs",
                &radical_plan,
            );
            award(&mut game, "radical_sr3_championship", day_d);
            let xp_track = record_track_day(
                &mut game,
                "trackday_monthly_06",
                3,
                "hot_hatch_300_renault_megane_rs",
            );
            assert_eq!(xp_a + xp_b + xp_c + xp_d + xp_track, 860.0);

            join(&mut game, "porsche_cup_championship", 1_520);
            add_sponsor(
                &mut game,
                "european_meridian",
                "Meridian Mobile",
                "continental",
                "continental",
                "porsche_cup_championship",
                "Porsche Cup Championship",
                1_520,
                1_885,
                18_000.0,
                1_800.0,
                0.25,
                6_000.0,
                2_500.0,
            );
            finish(
                game,
                "career_02_radical.db",
                "Jordan Blake",
                1_600,
                92_000.0,
                860.0,
                260.0,
                4,
            );
        }

        // 03 - Porsche Cup won, currently in FIA N-GT.
        {
            let mut game = base_game(103);
            add_object(&mut game, "insurance_full", 35);
            add_object(&mut game, "license_national_b", 180);
            add_object(&mut game, "license_national_a", 600);
            add_object(&mut game, "license_international_c", 700);
            add_object(&mut game, "enclosed_trailer", 780);
            add_object(&mut game, "hot_hatch_300_renault_megane_rs", 780);
            add_object(&mut game, "open_trailer", 1_100);
            add_object(&mut game, "radical_sr3_rs", 1_100);
            add_object(&mut game, "porsche_cup_996", 1_520);
            add_object(&mut game, "arai_gp6_carbon", 1_894);
            add_object(&mut game, "sparco_prime_r", 1_894);
            add_object(&mut game, "alpinestars_tech1_race_v3", 1_894);
            add_object(&mut game, "sparco_rg7", 1_894);
            add_object(&mut game, "manager_international", 1_894);
            add_object(&mut game, "motorhome", 1_894);
            add_object(&mut game, "porsche_911_rsr", 1_894);

            let (xp_a, day_a) = record_season(
                &mut game,
                "amateur_championship",
                1,
                "vw_scirocco_1981",
                &amateur_plan,
            );
            award(&mut game, "amateur_championship", day_a);
            let (xp_b, day_b) = record_season(
                &mut game,
                "hot_hatch_200_championship",
                2,
                "hot_hatch_200_renault_clio",
                &hh200_plan,
            );
            award(&mut game, "hot_hatch_200_championship", day_b);
            let (xp_c, day_c) = record_season(
                &mut game,
                "hot_hatch_300_championship",
                3,
                "hot_hatch_300_renault_megane_rs",
                &hh300_plan,
            );
            award(&mut game, "hot_hatch_300_championship", day_c);
            let (xp_d, day_d) = record_season(
                &mut game,
                "radical_sr3_championship",
                4,
                "radical_sr3_rs",
                &radical_plan,
            );
            award(&mut game, "radical_sr3_championship", day_d);
            let (xp_e, day_e) = record_season(
                &mut game,
                "porsche_cup_championship",
                5,
                "porsche_cup_996",
                &porsche_plan,
            );
            award(&mut game, "porsche_cup_championship", day_e);
            let xp_track = record_track_day(
                &mut game,
                "trackday_monthly_06",
                3,
                "hot_hatch_300_renault_megane_rs",
            );
            assert_eq!(xp_a + xp_b + xp_c + xp_d + xp_e + xp_track, 1_180.0);

            join(&mut game, "fia_n_gt_championship", 1_860);
            add_sponsor(
                &mut game,
                "european_meridian",
                "Meridian Mobile",
                "continental",
                "continental",
                "fia_n_gt_championship",
                "FIA N-GT Championship",
                1_894,
                2_259,
                18_000.0,
                1_800.0,
                0.25,
                6_000.0,
                2_500.0,
            );
            finish(
                game,
                "career_03_porsche_cup.db",
                "Sam Reyes",
                1_920,
                165_000.0,
                1_180.0,
                400.0,
                5,
            );
        }

        // 04 - FIA N-GT won with a Porsche, currently in FIA GT.
        {
            let mut game = base_game(104);
            add_object(&mut game, "insurance_full", 35);
            add_object(&mut game, "license_national_b", 180);
            add_object(&mut game, "license_national_a", 600);
            add_object(&mut game, "license_international_c", 700);
            add_object(&mut game, "license_international_b", 2_259);
            add_object(&mut game, "enclosed_trailer", 780);
            add_object(&mut game, "hot_hatch_300_renault_megane_rs", 780);
            add_object(&mut game, "porsche_cup_996", 1_520);
            add_object(&mut game, "motorhome", 1_894);
            add_object(&mut game, "porsche_911_rsr", 1_894);
            add_object(&mut game, "arai_gp6_carbon", 2_259);
            add_object(&mut game, "sparco_prime_r", 2_259);
            add_object(&mut game, "alpinestars_tech1_race_v3", 2_259);
            add_object(&mut game, "sparco_rg7", 2_259);
            add_object(&mut game, "manager_international", 2_259);
            add_object(&mut game, "porsche_911_gt2_993", 2_259);

            let (xp_a, day_a) = record_season(
                &mut game,
                "amateur_championship",
                1,
                "vw_scirocco_1981",
                &amateur_plan,
            );
            award(&mut game, "amateur_championship", day_a);
            let (xp_b, day_b) = record_season(
                &mut game,
                "hot_hatch_200_championship",
                2,
                "hot_hatch_200_renault_clio",
                &hh200_plan,
            );
            award(&mut game, "hot_hatch_200_championship", day_b);
            let (xp_c, day_c) = record_season(
                &mut game,
                "hot_hatch_300_championship",
                3,
                "hot_hatch_300_renault_megane_rs",
                &hh300_plan,
            );
            award(&mut game, "hot_hatch_300_championship", day_c);
            let (xp_d, day_d) = record_season(
                &mut game,
                "radical_sr3_championship",
                4,
                "radical_sr3_rs",
                &radical_plan,
            );
            award(&mut game, "radical_sr3_championship", day_d);
            let (xp_e, day_e) = record_season(
                &mut game,
                "porsche_cup_championship",
                5,
                "porsche_cup_996",
                &porsche_plan,
            );
            award(&mut game, "porsche_cup_championship", day_e);
            let (xp_f, day_f) = record_season(
                &mut game,
                "fia_n_gt_championship",
                6,
                "porsche_911_rsr",
                &ngt_plan,
            );
            award(&mut game, "fia_n_gt_championship", day_f);
            let xp_track = record_track_day(
                &mut game,
                "trackday_monthly_06",
                3,
                "hot_hatch_300_renault_megane_rs",
            );
            assert_eq!(xp_a + xp_b + xp_c + xp_d + xp_e + xp_f + xp_track, 1_830.0);

            join(&mut game, "fia_gt_championship", 2_225);
            add_sponsor(
                &mut game,
                "world_apex",
                "World Apex Lubricants",
                "world",
                "world",
                "fia_gt_championship",
                "FIA GT Championship",
                2_259,
                2_624,
                30_000.0,
                3_000.0,
                0.50,
                14_000.0,
                5_000.0,
            );
            finish(
                game,
                "career_04_ngt.db",
                "Morgan Ellis",
                2_280,
                340_000.0,
                1_830.0,
                560.0,
                6,
            );
        }
    }
}

#[cfg(test)]
mod manager_view_plugin_tests {
    use super::*;

    const DATASET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");

    #[test]
    fn manager_view_plugin_renders_every_artificial_save() {
        for file in [
            "career_02_radical.db",
            "career_03_porsche_cup.db",
            "career_04_ngt.db",
        ] {
            let path = Path::new(DATASET).join("saves").join(file);
            let connection = Connection::open(&path).expect("save opens");
            let raw: String = connection
                .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                    row.get(0)
                })
                .expect("payload");
            let state = migrate_save_payload_to_state(&raw, DATASET).expect("save loads");
            let companion = state
                .player
                .inventory
                .iter()
                .find(|object| {
                    object.object_type.eq_ignore_ascii_case("companion")
                        && object.definition_id.starts_with("manager")
                })
                .unwrap_or_else(|| panic!("{file} has no manager"));
            let plugin_id = label(&state.catalog, "manager_view_plugin_id", "")
                .trim()
                .to_string();
            assert!(!plugin_id.is_empty());
            let manifest = state
                .catalog
                .plugin_manifest(&plugin_id)
                .expect("plugin manifest parses")
                .expect("plugin manifest exists");
            assert!(
                manifest.supports(&engine::plugin::PluginCapability::ProvideCompanionDetail),
                "{file}: capability missing"
            );
            for debug_mode in [true, false] {
                let payload = manager_view_payload(&state, companion, debug_mode);
                assert_eq!(
                    payload
                        .get("debug_mode")
                        .and_then(serde_json::Value::as_bool),
                    Some(debug_mode)
                );
                let response = manifest
                    .execute_operation(
                        Path::new(&state.dataset_path),
                        engine::plugin::PluginOperation::ProvideCompanionDetail,
                        payload.clone(),
                        engine::plugin::PluginExecutionLimits::default(),
                    )
                    .unwrap_or_else(|error| panic!("{file}: {error}"));
                let html = response
                    .results
                    .iter()
                    .find(|result| result.id == "manager_path")
                    .and_then(|result| result.value.get("html"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_else(|| panic!("{file}: no manager_path html"));
                if debug_mode {
                    assert!(html.contains("Manager progression"));
                    assert!(
                        html.contains("manager-coverage"),
                        "{file}: no coverage section"
                    );
                    assert!(
                        html.contains("class=\"node"),
                        "{file}: no progression nodes"
                    );
                    assert!(
                        html.contains("class=\"edge"),
                        "{file}: no progression edges"
                    );
                } else {
                    assert!(html.contains("Next step"), "{file}: no next step panel");
                    assert!(
                        html.contains("If it does not succeed"),
                        "{file}: no side moves panel"
                    );
                    assert!(
                        !html.contains("class=\"node"),
                        "{file}: debug graph leaked into focus view"
                    );
                    assert!(
                        html.contains("manager-coverage"),
                        "{file}: no coverage section"
                    );
                    if file == "career_02_radical.db" {
                        assert!(
                            html.contains("Formula Ford Championship"),
                            "{file}: missing level 2 championship"
                        );
                        assert!(
                            html.contains("Porsche Cup Championship"),
                            "{file}: missing level 3 championship"
                        );
                        assert!(
                            html.contains("Apex Dynamics Motorsport"),
                            "{file}: missing national sponsor"
                        );
                        assert!(
                            html.contains("British Racing Fuels"),
                            "{file}: missing national fuel sponsor"
                        );
                        assert!(
                            !html.contains("World Apex Lubricants"),
                            "{file}: world sponsor leaked into national coverage"
                        );
                        assert!(
                            !html.contains("Porsche Motorsport — N-GT"),
                            "{file}: factory deal leaked before feeder win"
                        );
                    } else {
                        assert!(
                            html.contains("FIA GT Championship"),
                            "{file}: missing level 5 championship"
                        );
                        assert!(
                            html.contains("World Apex Lubricants"),
                            "{file}: missing world sponsor"
                        );
                        assert!(
                            !html.contains("Local Repairmen Group"),
                            "{file}: local sponsor leaked into international coverage"
                        );
                        if file == "career_03_porsche_cup.db" {
                            assert!(
                                html.contains("Meridian Mobile"),
                                "{file}: missing continental sponsor"
                            );
                            assert!(
                                html.contains("Porsche Motorsport — N-GT"),
                                "{file}: missing Porsche N-GT factory deal"
                            );
                            assert!(
                                html.contains("supplies Porsche 911 RSR"),
                                "{file}: missing supplied N-GT car"
                            );
                        }
                        if file == "career_04_ngt.db" {
                            assert!(
                                html.contains("World Apex Lubricants"),
                                "{file}: missing world sponsor"
                            );
                            assert!(
                                html.contains("Porsche Motorsport — GT"),
                                "{file}: missing Porsche GT factory deal"
                            );
                            assert!(
                                html.contains("supplies Porsche 911 GT2 (993)"),
                                "{file}: missing supplied GT car"
                            );
                        }
                    }
                    if file == "career_02_radical.db" {
                        let mut regional_payload = payload.clone();
                        regional_payload["player"]["manager_level"] = serde_json::json!(1);
                        regional_payload["companion"]["level"] = serde_json::json!(1);
                        regional_payload["manager_type"] = serde_json::json!({
                            "id": "regional",
                            "name": "Regional Manager",
                            "min_level": 1,
                            "max_level": 1,
                            "sponsor_tier": "regional",
                            "reach_above": 1,
                            "penalty_per_level": 0.20,
                            "factory_access": false
                        });
                        let regional_response = manifest
                            .execute_operation(
                                Path::new(&state.dataset_path),
                                engine::plugin::PluginOperation::ProvideCompanionDetail,
                                regional_payload,
                                engine::plugin::PluginExecutionLimits::default(),
                            )
                            .unwrap_or_else(|error| panic!("{file}: regional: {error}"));
                        let regional_html = regional_response
                            .results
                            .iter()
                            .find(|result| result.id == "manager_path")
                            .and_then(|result| result.value.get("html"))
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default();
                        assert!(regional_html.contains("Amateur Championship"));
                        assert!(regional_html.contains("Formula Ford Championship"));
                        assert!(regional_html.contains("Local Repairmen Group"));
                        assert!(!regional_html.contains("BTCC 1997"));
                        assert!(!regional_html.contains("Apex Dynamics Motorsport"));
                    }
                }
            }
        }
    }

    #[test]
    fn manager_view_porsche_ngt_uses_second_to_fifth_placed_car() {
        let path = Path::new(DATASET)
            .join("saves")
            .join("career_03_porsche_cup.db");
        let connection = Connection::open(&path).expect("save opens");
        let raw: String = connection
            .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                row.get(0)
            })
            .expect("payload");
        let mut state = migrate_save_payload_to_state(&raw, DATASET).expect("save loads");
        for record in &mut state.achievement_history {
            if record.championship_id == "porsche_cup_championship" {
                record.position = 3;
                record.win = false;
            }
        }
        let companion = state
            .player
            .inventory
            .iter()
            .find(|object| {
                object.object_type.eq_ignore_ascii_case("companion")
                    && object.definition_id.starts_with("manager")
            })
            .expect("manager companion");
        let payload = manager_view_payload(&state, companion, false);
        let plugin_id = label(&state.catalog, "manager_view_plugin_id", "")
            .trim()
            .to_string();
        let manifest = state
            .catalog
            .plugin_manifest(&plugin_id)
            .expect("plugin manifest parses")
            .expect("plugin manifest exists");
        let response = manifest
            .execute_operation(
                Path::new(&state.dataset_path),
                engine::plugin::PluginOperation::ProvideCompanionDetail,
                payload,
                engine::plugin::PluginExecutionLimits::default(),
            )
            .expect("plugin run");
        let html = response
            .results
            .iter()
            .find(|result| result.id == "manager_path")
            .and_then(|result| result.value.get("html"))
            .and_then(serde_json::Value::as_str)
            .expect("manager html");
        assert!(html.contains("Porsche Motorsport — N-GT"));
        assert!(
            html.contains("supplies Porsche 911 RS<"),
            "third place should supply the RS"
        );
        assert!(
            !html.contains("supplies Porsche 911 RSR"),
            "third place should not supply the RSR"
        );
    }
}

#[cfg(test)]
mod manager_band_tests {
    use super::*;

    const DATASET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");

    #[test]
    fn national_manager_offers_prioritize_configured_next_steps() {
        let path = Path::new(DATASET).join("saves").join("Angel.db");
        let connection = Connection::open(&path).expect("save opens");
        let raw: String = connection
            .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                row.get(0)
            })
            .expect("payload");
        let mut game = migrate_save_payload_to_state(&raw, DATASET).expect("save loads");
        game.player
            .characteristics
            .insert("budget".into(), 1_000_000.0);
        if !game
            .player
            .inventory
            .iter()
            .any(|object| object.definition_id == "manager_national_uk")
        {
            buy_object_for_sim(&mut game, "manager_national_uk").expect("national manager");
        }
        game.manager_sponsor_offer_ids.clear();
        game.manager_sponsor_offer_expires_day = 0;
        game.manager_sponsor_offer_cooldown_until_day = 0;

        refresh_manager_sponsor_offers(&mut game);

        // The route's configured next steps (progression edges) rank first and
        // the list is capped at two; distant championships never qualify. The
        // exact pair follows the dataset's coverage tuning, so derive it from
        // the catalog instead of pinning sponsor ids.
        let route_id = latest_route_id(&game).expect("current route").to_string();
        let next_step_targets: Vec<&str> = game
            .catalog
            .progression_edges
            .iter()
            .filter(|edge| edge.source_id == route_id)
            .map(|edge| edge.target_id.as_str())
            .collect();
        assert!(
            !next_step_targets.is_empty(),
            "route has configured next steps"
        );
        assert!(game.manager_sponsor_offer_ids.len() <= 2);
        assert!(game
            .manager_sponsor_offer_ids
            .iter()
            .any(|id| id == "act_sponsor_btcc"));
        for offer_id in &game.manager_sponsor_offer_ids {
            let event = game
                .catalog
                .events
                .iter()
                .find(|event| event.id == *offer_id)
                .expect("offer resolves to an activity");
            let target = event.sponsor_quest_id.trim();
            assert!(
                target == route_id || next_step_targets.contains(&target),
                "offer {offer_id} must target the route or a configured next step, not {target}"
            );
        }
        assert!(!game.manager_sponsor_offer_ids.iter().any(|id| {
            matches!(
                id.as_str(),
                "act_sponsor_fia_ngt" | "act_sponsor_british_gto" | "act_sponsor_hot_hatch_300"
            )
        }));
    }

    #[test]
    fn manager_offers_without_a_route_rank_by_season_cost_coverage() {
        let mut game = new_game_seeded(DATASET, 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "manager_regional").expect("regional manager");
        game.manager_sponsor_offer_ids.clear();
        game.manager_sponsor_offer_cooldown_until_day = 0;

        refresh_manager_sponsor_offers(&mut game);

        assert_eq!(
            game.manager_sponsor_offer_ids,
            vec![
                "act_sponsor_ford_fiesta_national",
                "act_sponsor_honda_civic_national"
            ],
            "without a baseline route the best-covered eligible offers are selected first"
        );
    }

    #[test]
    fn manager_advice_identifies_missing_or_insufficient_manager() {
        // built from the dataset, not a live savegame: dataset tuning (prices,
        // priorities, layout) must not silently invalidate the expectations
        let mut game = new_game_seeded(DATASET, 1);
        game.player.name = "Angel".into();
        game.player
            .characteristics
            .insert("budget".into(), 1_000_000.0);
        game.player
            .inventory
            .retain(|object| object.definition_id != "manager_national_uk");
        game.quest_memberships.push(super::QuestMembership {
            joined_day: 100,
            quest_id: "hot_hatch_300_championship".into(),
        });

        // the advice targets the highest-priority promotion edge of the
        // current route; derived here so content tuning cannot break the test
        let mut edges: Vec<_> = game
            .catalog
            .progression_edges
            .iter()
            .filter(|edge| edge.source_id == "hot_hatch_300_championship")
            .collect();
        edges.sort_by(|left, right| {
            right
                .priority
                .cmp(&left.priority)
                .then(left.target_id.cmp(&right.target_id))
        });
        let expected_target = edges
            .first()
            .expect("hh300 must have outgoing progression edges")
            .target_id
            .clone();
        let expected_name = game
            .catalog
            .quests
            .iter()
            .find(|quest| quest.id == expected_target)
            .map(|quest| quest.name.clone())
            .unwrap_or_else(|| expected_target.clone());

        let without_manager = manager_advice(&game);
        assert!(without_manager.show);
        assert_eq!(without_manager.reason, "missing_manager");
        assert_eq!(without_manager.target_id, expected_target);
        assert_eq!(without_manager.title, "You should get a Manager asap");
        assert!(without_manager.message.contains(&expected_name));
        assert!(without_manager
            .message
            .contains("most of its estimated season costs"));
        assert!(without_manager.best_coverage >= 0.6);

        buy_object_for_sim(&mut game, "manager_national_uk").expect("national manager");
        let with_manager = manager_advice(&game);
        assert!(!with_manager.show);
        assert_eq!(with_manager.target_id, expected_target);
    }

    #[test]
    fn manager_advice_recommends_a_better_manager_for_out_of_scope_steps() {
        let mut game = new_game_seeded(DATASET, 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "manager_regional").expect("regional manager");
        game.quest_memberships.push(QuestMembership {
            quest_id: "porsche_cup_championship".into(),
            joined_day: 1,
        });

        let advice = manager_advice(&game);

        assert!(advice.show);
        assert_eq!(advice.reason, "better_manager");
        assert_eq!(advice.target_id, "fia_n_gt_championship");
        assert_eq!(advice.title, "You should get a better Manager asap");
        assert!(advice.message.contains("FIA N-GT Championship"));
        assert!(advice.best_coverage >= 0.6);
    }

    #[test]
    fn manager_monthly_fee_scales_with_manager_rank() {
        let mut game = new_game_seeded(DATASET, 1);
        assert_eq!(manager_monthly_fee_amount(&game), 750.0);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "manager_national_uk").expect("national manager");
        assert_eq!(manager_monthly_fee_amount(&game), 1_500.0);
        assert_eq!(manager_annual_fee_for_rank(&game, 2), 18_000.0);
        buy_object_for_sim(&mut game, "manager_international").expect("international manager");
        assert_eq!(manager_monthly_fee_amount(&game), 2_250.0);
        assert_eq!(manager_annual_fee_for_rank(&game, 3), 27_000.0);
    }

    #[test]
    fn manager_offers_fall_back_to_the_current_championship() {
        let mut game = new_game_seeded(DATASET, 1);
        game.player
            .characteristics
            .insert("budget".into(), 100_000.0);
        buy_object_for_sim(&mut game, "manager_regional").expect("regional manager");
        game.quest_memberships.push(QuestMembership {
            quest_id: "fiesta_st_cup".into(),
            joined_day: 1,
        });
        game.manager_sponsor_offer_ids.clear();
        game.manager_sponsor_offer_cooldown_until_day = 0;

        refresh_manager_sponsor_offers(&mut game);

        assert_eq!(
            game.manager_sponsor_offer_ids,
            vec![
                "act_sponsor_ford_fiesta_national",
                "act_sponsor_ford_fiesta_club"
            ]
        );
    }

    #[test]
    fn manager_offer_metrics_match_the_shared_season_cost_model() {
        let game = new_game_seeded(DATASET, 1);
        let porsche_cup = game
            .catalog
            .events
            .iter()
            .find(|event| event.id == "act_sponsor_porsche_cup")
            .expect("Porsche Cup sponsor event");
        let metrics = manager_offer_metrics(&game, porsche_cup);
        assert_eq!(metrics.season_cost, 46_620.0);
        assert_eq!(metrics.support_value, 45_535.0);
        assert!((metrics.coverage - (45_535.0 / 46_620.0)).abs() < 1e-9);
        assert_eq!(
            championship_season_cost(&game, "fia_n_gt_championship", Some("porsche_911_rs")),
            113_580.0
        );
        assert_eq!(
            championship_season_cost(&game, "fia_n_gt_championship", Some("porsche_911_rsr")),
            114_830.0
        );
    }

    #[test]
    fn manager_offers_stay_inside_the_manager_band() {
        for (file, min_level, max_level) in [
            ("career_02_radical.db", 2, 4),
            ("career_03_porsche_cup.db", 4, 5),
            ("career_04_ngt.db", 4, 5),
        ] {
            let path = Path::new(DATASET).join("saves").join(file);
            let connection = Connection::open(&path).expect("save opens");
            let raw: String = connection
                .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                    row.get(0)
                })
                .expect("payload");
            let mut game = migrate_save_payload_to_state(&raw, DATASET).expect("save loads");
            refresh_manager_sponsor_offers(&mut game);
            assert!(
                !game.manager_sponsor_offer_ids.is_empty(),
                "{file}: no manager offers"
            );
            for offer_id in &game.manager_sponsor_offer_ids {
                let target_id = game
                    .catalog
                    .events
                    .iter()
                    .find(|event| &event.id == offer_id)
                    .map(|event| event.sponsor_quest_id.trim())
                    .expect("offer event exists");
                let level = game
                    .catalog
                    .quests
                    .iter()
                    .find(|quest| quest.id == target_id)
                    .map(|quest| quest.progression_step.unwrap_or(quest.level))
                    .expect("target quest exists");
                assert!(
                    (min_level..=max_level).contains(&level),
                    "{file}: offer {offer_id} targets level {level}"
                );
            }
        }
    }
}

#[cfg(test)]
mod manager_preview_tests {
    use super::*;

    const DATASET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");

    #[test]
    fn unowned_manager_preview_uses_its_own_coverage() {
        let path = Path::new(DATASET)
            .join("saves")
            .join("career_01_lower_tiers.db");
        let connection = Connection::open(&path).expect("save opens");
        let raw: String = connection
            .query_row("SELECT payload FROM game_state WHERE id = 1", [], |row| {
                row.get(0)
            })
            .expect("payload");
        let state = migrate_save_payload_to_state(&raw, DATASET).expect("save loads");
        let (preview, is_preview) = manager_view_companion(&state, "manager_national_uk")
            .expect("catalog manager preview resolves");
        assert!(is_preview);
        let mut payload = manager_view_payload(&state, &preview, false);
        payload["preview"] = serde_json::json!(true);
        let plugin_id = label(&state.catalog, "manager_view_plugin_id", "")
            .trim()
            .to_string();
        let manifest = state
            .catalog
            .plugin_manifest(&plugin_id)
            .expect("plugin manifest parses")
            .expect("plugin manifest exists");
        let response = manifest
            .execute_operation(
                Path::new(&state.dataset_path),
                engine::plugin::PluginOperation::ProvideCompanionDetail,
                payload,
                engine::plugin::PluginExecutionLimits::default(),
            )
            .expect("preview plugin run");
        let html = response
            .results
            .iter()
            .find(|result| result.id == "manager_path")
            .and_then(|result| result.value.get("html"))
            .and_then(serde_json::Value::as_str)
            .expect("manager html");
        assert!(html.contains("Manager preview"));
        assert!(html.contains("Championships"));
        assert!(html.contains("Signing fee £15,000"));
        assert!(html.contains("Annual retainer £18,000 per year, charged monthly"));
        assert!(html.contains("Formula Ford Championship"));
        assert!(html.contains("FIA N-GT Championship"));
        assert!(html.contains("extended reach"));
        // The coverage table lists the save route's configured next steps;
        // derive them from the dataset rather than pinning one edge.
        let route_edges: Vec<String> = state
            .catalog
            .progression_edges
            .iter()
            .filter(|edge| {
                edge.source_id
                    == state
                        .quest_memberships
                        .iter()
                        .max_by_key(|membership| membership.joined_day)
                        .map(|membership| membership.quest_id.clone())
                        .unwrap_or_default()
            })
            .map(|edge| {
                let source = state
                    .catalog
                    .quests
                    .iter()
                    .find(|quest| quest.id == edge.source_id)
                    .map(|quest| quest.name.clone())
                    .unwrap_or_else(|| edge.source_id.clone());
                let target = state
                    .catalog
                    .quests
                    .iter()
                    .find(|quest| quest.id == edge.target_id)
                    .map(|quest| quest.name.clone())
                    .unwrap_or_else(|| edge.target_id.clone());
                format!("{source} → {target}")
            })
            .collect();
        assert!(
            !route_edges.is_empty(),
            "the save route has configured next steps"
        );
        for edge_line in &route_edges {
            assert!(
                html.contains(edge_line.as_str()),
                "coverage table should list {edge_line}"
            );
        }
        assert!(!html.contains("Apex Dynamics Motorsport"));
        assert!(!html.contains("Manager coverage"));
    }
}

#[cfg(test)]
mod manager_scope_tests {
    use super::*;

    const DATASET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../gtr2career");

    #[test]
    fn manager_out_of_band_reach_comes_from_dataset() {
        let mut regional = new_game_seeded(DATASET, 1);
        regional
            .player
            .characteristics
            .insert("budget".into(), 10_000.0);
        buy_object_for_sim(&mut regional, "manager_regional").expect("regional manager");
        assert_eq!(
            manager_scope_penalty_for_target(
                &regional,
                "championship",
                "hot_hatch_300_championship"
            ),
            Some(0.2)
        );
        assert_eq!(
            manager_scope_penalty_for_target(&regional, "championship", "porsche_cup_championship"),
            None
        );

        let mut national = new_game_seeded(DATASET, 1);
        national
            .player
            .characteristics
            .insert("budget".into(), 20_000.0);
        buy_object_for_sim(&mut national, "manager_national_uk").expect("national manager");
        assert_eq!(
            manager_scope_penalty_for_target(&national, "championship", "fia_n_gt_championship"),
            Some(0.2)
        );
        assert_eq!(
            manager_scope_penalty_for_target(&national, "championship", "fia_gt_championship"),
            None
        );
    }
}
