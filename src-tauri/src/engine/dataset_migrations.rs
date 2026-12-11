use serde_json::Value;

pub fn migration_steps(from: u32, to: u32) -> Result<Vec<u32>, String> {
    if from > to {
        return Err(format!(
            "Save uses newer dataset revision {from}; current revision is {to}"
        ));
    }

    let mut revision = from;
    let mut steps = Vec::new();
    while revision < to {
        if !has_migration(revision, revision + 1) {
            return Err(format!(
                "No dataset migration is defined from revision {revision} to {}",
                revision + 1
            ));
        }
        steps.push(revision);
        revision += 1;
    }
    Ok(steps)
}

pub fn migrate_payload(mut payload: Value, from: u32, to: u32) -> Result<Value, String> {
    let steps = migration_steps(from, to)?;
    for revision in steps {
        payload = migrate_step(payload, revision, revision + 1)?;
    }
    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;
    root.insert(
        "dataset_revision_number".to_string(),
        Value::Number(to.into()),
    );
    Ok(payload)
}

fn has_migration(from: u32, to: u32) -> bool {
    matches!(
        (from, to),
        (0, 1)
            | (1, 2)
            | (2, 3)
            | (3, 4)
            | (4, 5)
            | (5, 6)
            | (6, 7)
            | (7, 8)
            | (8, 9)
            | (9, 10)
            | (10, 11)
            | (11, 12)
            | (12, 13)
            | (13, 14)
            | (14, 15)
            | (15, 16)
            | (16, 17)
            | (17, 18)
            | (18, 19)
            | (19, 20)
            | (20, 21)
            | (21, 22)
            | (22, 23)
            | (23, 24)
            | (24, 25)
            | (25, 26)
            | (26, 27)
            | (27, 28)
            | (28, 29)
            | (29, 30)
            | (30, 31)
            | (31, 32)
            | (32, 33)
            | (33, 34)
            | (34, 35)
            | (35, 36)
            | (36, 37)
            | (37, 38)
            | (38, 39)
            | (39, 40)
            | (40, 41)
            | (41, 42)
            | (42, 43)
            | (43, 44)
            | (44, 45)
            | (45, 46)
            | (46, 47)
            | (47, 48)
            | (48, 49)
            | (49, 50)
            | (50, 51)
            | (51, 52)
            | (52, 53)
            | (53, 54)
            | (54, 55)
            | (55, 56)
            | (56, 57)
            | (57, 58)
            | (58, 59)
            | (59, 60)
            | (60, 61)
            | (61, 62)
            | (62, 63)
            | (63, 64)
            | (64, 65)
            | (65, 66)
            | (66, 67)
            | (67, 68)
            | (68, 69)
            | (69, 70)
            | (70, 71)
            | (71, 72)
            | (72, 73)
            | (73, 74)
            | (74, 75)
            | (75, 76)
            | (76, 77)
            | (77, 78)
            | (101, 102)
            | (102, 103)
            | (103, 104)
            | (108, 109)
            | (114, 115)
            | (138, 139)
            | (147, 148)
            | (148, 149)
            | (149, 150)
            | (150, 151)
            | (151, 152)
            | (152, 153)
            | (153, 154)
            | (154, 155)
            | (155, 156)
            | (156, 157)
    )
}

fn migrate_step(payload: Value, from: u32, to: u32) -> Result<Value, String> {
    match (from, to) {
        (0, 1) => migrate_legacy_dataset_revision(payload),
        (1, 2) => migrate_position_rewards_dataset_revision(payload),
        (2, 3) => migrate_economy_rebalance_dataset_revision(payload),
        (3, 4) => migrate_living_cost_dataset_revision(payload),
        (4, 5) => migrate_value_based_living_cost_dataset_revision(payload),
        (5, 6) => migrate_job_attempt_cost_dataset_revision(payload),
        (6, 7) => migrate_gtr2career_balance_dataset_revision(payload),
        (7, 8) => migrate_gtr2career_amateur_naming_dataset_revision(payload),
        (8, 9) => migrate_gtr2career_vehicle_costs_dataset_revision(payload),
        (9, 10) => migrate_gtr2career_race_costs_dataset_revision(payload),
        (10, 11) => migrate_gtr2career_insurance_readiness_dataset_revision(payload),
        (11, 12) => migrate_gtr2career_jobs_living_costs_dataset_revision(payload),
        (12, 13) => migrate_gtr2career_calendar_championship_dataset_revision(payload),
        (13, 14) => migrate_gtr2career_remove_hot_hatch_national_dataset_revision(payload),
        (14, 15) => migrate_gtr2career_xp_and_debt_dataset_revision(payload),
        (15, 16) => migrate_gtr2career_race_gear_descriptions_dataset_revision(payload),
        (16, 17) => migrate_gtr2career_race_gear_layout_dataset_revision(payload),
        (17, 18) => migrate_gtr2career_explanation_text_color_dataset_revision(payload),
        (18, 19) => migrate_gtr2career_disclaimer_dataset_revision(payload),
        (19, 20) => migrate_gtr2career_race_championship_descriptions_dataset_revision(payload),
        (20, 21) => migrate_gtr2career_license_insurance_descriptions_dataset_revision(payload),
        (21, 22) => migrate_gtr2career_championship_licence_requirements_dataset_revision(payload),
        (22, 23) => migrate_gtr2career_amateur_race_licence_requirements_dataset_revision(payload),
        (23, 24) => migrate_gtr2career_licence_progression_dataset_revision(payload),
        (24, 25) => migrate_gtr2career_helmet_requirements_dataset_revision(payload),
        (25, 26) => migrate_gtr2career_transport_finance_championship_dataset_revision(payload),
        (26, 27) => migrate_gtr2career_hot_hatch_200_dataset_revision(payload),
        (27, 28) => migrate_gtr2career_formula_ford_specification_dataset_revision(payload),
        (28, 29) => migrate_gtr2career_goodwood_festival_dataset_revision(payload),
        (29, 30) => migrate_gtr2career_trailer_catalog_dataset_revision(payload),
        (30, 31) => migrate_gtr2career_race_trailer_category_dataset_revision(payload),
        (31, 32) => migrate_gtr2career_trailer_image_assets_dataset_revision(payload),
        (32, 33) => migrate_gtr2career_remove_race_trailer_dataset_revision(payload),
        (33, 34) => migrate_gtr2career_formation_xp_dataset_revision(payload),
        (34, 35) => migrate_gtr2career_remove_orphaned_work_obligations_dataset_revision(payload),
        (35, 36) => migrate_gtr2career_catalog_visual_assets_dataset_revision(payload),
        (36, 37) => migrate_planning_guidance_dataset_revision(payload),
        (37, 38) => migrate_gtr2career_vehicle_cost_naming_dataset_revision(payload),
        (38, 39) => migrate_gtr2career_vehicle_metadata_dataset_revision(payload),
        (39, 40) => migrate_gtr2career_championship_calendar_dataset_revision(payload),
        (40, 41) => migrate_gtr2career_trailer_id_dataset_revision(payload),
        (41, 42) => migrate_gtr2career_vehicle_cost_export_dataset_revision(payload),
        (42, 43) => migrate_gtr2career_vehicle_html_dataset_revision(payload),
        (43, 44) => migrate_gtr2career_vehicle_html_cleanup_dataset_revision(payload),
        (44, 45) => migrate_gtr2career_vehicle_html_red_border_dataset_revision(payload),
        (45, 46) => migrate_gtr2career_vehicle_html_border_override_dataset_revision(payload),
        (46, 47) => migrate_gtr2career_icon_and_requirements_dataset_revision(payload),
        (47, 48) => migrate_gtr2career_remove_vehicle_insurance_cost_dataset_revision(payload),
        (48, 49) => migrate_gtr2career_vehicle_price_dataset_revision(payload),
        (49, 50) => migrate_gtr2career_vehicle_price_tier_dataset_revision(payload),
        (50, 51) => migrate_gtr2career_catalog_exports_dataset_revision(payload),
        (51, 52) => migrate_gtr2career_unique_championship_html_dataset_revision(payload),
        (52, 53) => migrate_gtr2career_unique_event_html_dataset_revision(payload),
        (53, 54) => migrate_gtr2career_sponsor_charisma_dataset_revision(payload),
        (54, 55) => migrate_gtr2career_license_catalog_dataset_revision(payload),
        (55, 56) => migrate_gtr2career_insurance_caps_dataset_revision(payload),
        (56, 57) => migrate_gtr2career_monthly_insurance_dataset_revision(payload),
        (57, 58) => migrate_gtr2career_vehicle_html_layout_dataset_revision(payload),
        (58, 59) => migrate_gtr2career_vehicle_html_details_dataset_revision(payload),
        (59, 60) => migrate_gtr2career_object_html_layout_dataset_revision(payload),
        (60, 61) => migrate_gtr2career_license_html_layout_dataset_revision(payload),
        (61, 62) => migrate_gtr2career_event_html_thumbnail_assets_dataset_revision(payload),
        (62, 63) => migrate_gtr2career_commitment_popup_dataset_revision(payload),
        (63, 64) => migrate_gtr2career_britcar_24h_silverstone_dataset_revision(payload),
        (64, 65) => migrate_gtr2career_event_catalog_rewards_dataset_revision(payload),
        (65, 66) => migrate_gtr2career_car_authoring_dataset_revision(payload),
        (66, 67) => migrate_gtr2career_race_championship_authoring_dataset_revision(payload),
        (67, 68) => migrate_gtr2career_organizer_rewards_authoring_dataset_revision(payload),
        (68, 69) => migrate_gtr2career_social_event_rules_dataset_revision(payload),
        (69, 70) => {
            migrate_gtr2career_honda_enthusiasts_vehicle_requirement_dataset_revision(payload)
        }
        (70, 71) => migrate_gtr2career_sponsor_championship_target_dataset_revision(payload),
        (71, 72) => migrate_gtr2career_sponsor_encounter_binding_dataset_revision(payload),
        (72, 73) => migrate_gtr2career_sponsor_equipment_catalog_dataset_revision(payload),
        (73, 74) => migrate_gtr2career_sponsor_finance_dataset_revision(payload),
        (74, 75) => migrate_gtr2career_sponsor_license_reference_dataset_revision(payload),
        (75, 76) => migrate_gtr2career_professional_sponsorship_dataset_revision(payload),
        (76, 77) => migrate_gtr2career_market_flipping_balance_dataset_revision(payload),
        (77, 78) => migrate_gtr2career_job_id_rename_dataset_revision(payload),
        (101, 102) => migrate_gtr2career_runway_balance_dataset_revision(payload),
        (102, 103) => migrate_gtr2career_sponsor_offer_expiry_dataset_revision(payload),
        (103, 104) => migrate_gtr2career_national_sponsor_retainer_dataset_revision(payload),
        (108, 109) => migrate_gtr2career_one_time_job_rules_dataset_revision(payload),
        (114, 115) => migrate_gtr2career_btcc_1997_dataset_revision(payload),
        (138, 139) => migrate_gtr2career_championship_levels_dataset_revision(payload),
        (147, 148) => migrate_gtr2career_visual_theme_dataset_revision(payload),
        (from, to) if (148..=155).contains(&from) && to == from + 1 => {
            migrate_gtr2career_state_preserving_dataset_revision(payload)
        }
        (156, 157) => migrate_gtr2career_renault_megane_id_dataset_revision(payload),
        _ => Err(format!(
            "No dataset migration is defined from revision {from} to {to}"
        )),
    }
}

fn migrate_gtr2career_btcc_1997_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_championship_levels_dataset_revision(
    mut payload: Value,
) -> Result<Value, String> {
    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;
    let level_by_championship = [
        ("formula_ford_championship", 2),
        ("porsche_cup_championship", 3),
        ("british_gto_championship", 3),
        ("fia_ngt_championship", 4),
        ("fia_gt_championship", 5),
        ("btcc_1997", 3),
    ];

    if let Some(inventory) = root
        .get_mut("player")
        .and_then(Value::as_object_mut)
        .and_then(|player| player.get_mut("inventory"))
        .and_then(Value::as_array_mut)
    {
        for object in inventory {
            let Some(object) = object.as_object_mut() else {
                continue;
            };
            let Some(id) = object.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Some((_, level)) = level_by_championship
                .iter()
                .find(|(championship_id, _)| id.starts_with(&format!("trophy_{championship_id}_")))
            else {
                continue;
            };
            object.insert("trophy_level".into(), (*level).into());
        }
    }

    if let Some(records) = root
        .get_mut("achievement_history")
        .and_then(Value::as_array_mut)
    {
        for record in records {
            let Some(record) = record.as_object_mut() else {
                continue;
            };
            let Some(championship_id) = record.get("championship_id").and_then(Value::as_str)
            else {
                continue;
            };
            let Some((_, level)) = level_by_championship
                .iter()
                .find(|(candidate, _)| *candidate == championship_id)
            else {
                continue;
            };
            record.insert("level".into(), (*level).into());
        }
    }

    Ok(payload)
}

fn migrate_gtr2career_social_event_rules_dataset_revision(payload: Value) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_visual_theme_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_state_preserving_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_renault_megane_id_dataset_revision(
    mut payload: Value,
) -> Result<Value, String> {
    const OLD_ID: &str = "megane";
    const NEW_ID: &str = "hot_hatch_300_renault_megane_rs";
    const OLD_DESCRIPTION: &str = "./html/hhcup300_megane.html";
    const NEW_DESCRIPTION: &str = "./html/hot_hatch_300_renault_megane_rs.html";
    const OLD_IMAGE: &str = "./img/hhcup300_megane.jpeg";
    const NEW_IMAGE: &str = "./img/hot_hatch_300_renault_megane_rs.jpeg";

    fn rename_cost_reference(value: &mut Value) {
        let Some(text) = value.as_str() else {
            return;
        };
        if let Some(suffix) = text.strip_prefix(&format!("{OLD_ID}_")) {
            *value = Value::String(format!("{NEW_ID}_{suffix}"));
        }
    }

    fn rename_object(object: &mut Value) {
        let Some(object) = object.as_object_mut() else {
            return;
        };
        if object.get("id").and_then(Value::as_str) != Some(OLD_ID) {
            return;
        }
        object.insert("id".into(), Value::String(NEW_ID.into()));
        for index in 1..=15 {
            if let Some(value) = object.get_mut(&format!("cost_{index}")) {
                rename_cost_reference(value);
            }
        }
        if object.get("description_html").and_then(Value::as_str) == Some(OLD_DESCRIPTION) {
            object.insert(
                "description_html".into(),
                Value::String(NEW_DESCRIPTION.into()),
            );
        }
        if object.get("image_path").and_then(Value::as_str) == Some(OLD_IMAGE) {
            object.insert("image_path".into(), Value::String(NEW_IMAGE.into()));
        }
    }

    fn rename_event(event: &mut Value) {
        let Some(event) = event.as_object_mut() else {
            return;
        };
        if let Some(required) = event.get_mut("required_object_ids") {
            if let Some(text) = required.as_str() {
                let renamed = text
                    .split(';')
                    .map(|id| {
                        if id.trim() == OLD_ID {
                            NEW_ID
                        } else {
                            id.trim()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(";");
                *required = Value::String(renamed);
            }
        }
        for key in ["sponsor_object_id", "car_object_id"] {
            if event.get(key).and_then(Value::as_str) == Some(OLD_ID) {
                event.insert(key.into(), Value::String(NEW_ID.into()));
            }
        }
    }

    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;

    if let Some(inventory) = root
        .get_mut("player")
        .and_then(Value::as_object_mut)
        .and_then(|player| player.get_mut("inventory"))
        .and_then(Value::as_array_mut)
    {
        for object in inventory {
            let Some(entry) = object.as_object_mut() else {
                continue;
            };
            if entry.get("definition_id").and_then(Value::as_str) != Some(OLD_ID) {
                continue;
            }
            entry.insert("definition_id".into(), Value::String(NEW_ID.into()));
            for index in 1..=15 {
                if let Some(value) = entry.get_mut(&format!("cost_{index}")) {
                    rename_cost_reference(value);
                }
            }
            if entry.get("description_html").and_then(Value::as_str) == Some(OLD_DESCRIPTION) {
                entry.insert(
                    "description_html".into(),
                    Value::String(NEW_DESCRIPTION.into()),
                );
            }
        }
    }

    if let Some(contracts) = root
        .get_mut("sponsor_contracts")
        .and_then(Value::as_array_mut)
    {
        for contract in contracts {
            let Some(contract) = contract.as_object_mut() else {
                continue;
            };
            if contract.get("car_object_id").and_then(Value::as_str) == Some(OLD_ID) {
                contract.insert("car_object_id".into(), Value::String(NEW_ID.into()));
            }
        }
    }

    if let Some(ledger) = root.get_mut("cost_ledger").and_then(Value::as_array_mut) {
        for entry in ledger {
            let Some(entry) = entry.as_object_mut() else {
                continue;
            };
            if let Some(value) = entry.get_mut("cost_id") {
                rename_cost_reference(value);
            }
        }
    }

    if let Some(catalog) = root.get_mut("catalog").and_then(Value::as_object_mut) {
        for key in ["objects", "events"] {
            if let Some(entries) = catalog.get_mut(key).and_then(Value::as_array_mut) {
                for entry in entries {
                    if key == "objects" {
                        rename_object(entry);
                    } else {
                        rename_event(entry);
                    }
                }
            }
        }
    }

    if let Some(definitions) = root
        .get_mut("frozen_definitions")
        .and_then(Value::as_object_mut)
    {
        for key in ["objects", "events"] {
            if let Some(entries) = definitions.get_mut(key).and_then(Value::as_array_mut) {
                for entry in entries {
                    if key == "objects" {
                        rename_object(entry);
                    } else {
                        rename_event(entry);
                    }
                }
            }
        }
    }

    Ok(payload)
}

fn migrate_gtr2career_market_flipping_balance_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_job_id_rename_dataset_revision(mut payload: Value) -> Result<Value, String> {
    fn rename_text(mut text: String) -> String {
        const RENAMES: &[(&str, &str)] = &[
            ("work_act_event_staffing", "work_work_event_staff"),
            ("work_act_delivery_courier", "work_work_delivery"),
            ("work_act_repair_service", "work_work_repair_service"),
            ("work_act_work_temp", "work_work_temporary"),
            ("work_act_part_time", "work_work_part_time"),
            ("work_act_work_b", "work_work_9_9"),
            ("work_act_work", "work_work_9_5"),
            ("act_event_staffing", "work_event_staff"),
            ("act_delivery_courier", "work_delivery"),
            ("act_repair_service", "work_repair_service"),
            ("act_work_temp", "work_temporary"),
            ("act_part_time", "work_part_time"),
            ("act_work_b", "work_9_9"),
            ("act_work", "work_9_5"),
        ];
        for (old, new) in RENAMES {
            text = text.replace(old, new);
        }

        text
    }

    fn rename(value: &mut Value) {
        match value {
            Value::String(text) => *text = rename_text(std::mem::take(text)),
            Value::Array(values) => values.iter_mut().for_each(rename),
            Value::Object(values) => {
                let old = std::mem::take(values);
                for (key, mut child) in old {
                    values.insert(rename_text(key), {
                        rename(&mut child);
                        child
                    });
                }
            }
            _ => {}
        }
    }

    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    rename(&mut payload);
    Ok(payload)
}

fn migrate_gtr2career_runway_balance_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_sponsor_offer_expiry_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_national_sponsor_retainer_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_one_time_job_rules_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_honda_enthusiasts_vehicle_requirement_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_sponsor_championship_target_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_sponsor_encounter_binding_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_sponsor_equipment_catalog_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_sponsor_finance_dataset_revision(payload: Value) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_sponsor_license_reference_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_professional_sponsorship_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_commitment_popup_dataset_revision(payload: Value) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_britcar_24h_silverstone_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_gtr2career_event_catalog_rewards_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }

    Ok(payload)
}

fn migrate_gtr2career_car_authoring_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_race_championship_authoring_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_organizer_rewards_authoring_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_remove_orphaned_work_obligations_dataset_revision(
    mut payload: Value,
) -> Result<Value, String> {
    const REMOVED_IDS: &[&str] = &[
        "act_freelance_writing",
        "act_tutoring",
        "act_pet_sitting",
        "act_photo_sessions",
        "act_gig_musician",
        "act_research_assistant",
        "act_virtual_assistant",
        "act_garden_maintenance",
        "act_translation",
        "act_consulting",
        "act_fitness_coaching",
        "work_act_freelance_writing",
        "work_act_tutoring",
        "work_act_pet_sitting",
        "work_act_photo_sessions",
        "work_act_gig_musician",
        "work_act_research_assistant",
        "work_act_virtual_assistant",
        "work_act_garden_maintenance",
        "work_act_translation",
        "work_act_consulting",
        "work_act_fitness_coaching",
    ];

    let Some(catalog) = payload
        .as_object_mut()
        .and_then(|root| root.get_mut("catalog"))
        .and_then(Value::as_object_mut)
    else {
        return Ok(payload);
    };

    for key in ["events", "activities", "obligations"] {
        if let Some(entries) = catalog.get_mut(key).and_then(Value::as_array_mut) {
            entries.retain(|entry| {
                entry
                    .get("id")
                    .and_then(Value::as_str)
                    .map(|id| !REMOVED_IDS.contains(&id))
                    .unwrap_or(true)
            });
        }
    }
    Ok(payload)
}

fn migrate_gtr2career_insurance_caps_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_monthly_insurance_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_html_layout_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_html_details_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_object_html_layout_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_license_html_layout_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_event_html_thumbnail_assets_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_catalog_visual_assets_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    Ok(payload)
}

fn migrate_planning_guidance_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_cost_naming_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }

    Ok(payload)
}

fn migrate_gtr2career_vehicle_metadata_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }

    Ok(payload)
}

fn migrate_gtr2career_championship_calendar_dataset_revision(
    mut payload: Value,
) -> Result<Value, String> {
    fn rename(value: &mut Value) {
        const RENAMES: &[(&str, &str)] = &[
            ("honda_civic_fm_national", "honda_civic_championship"),
            ("honda_civic_fm_club", "honda_civic_championship"),
            ("ford_fiesta_st150_national", "fiesta_st_cup"),
            ("ford_fiesta_st150_club", "fiesta_st_cup"),
            ("uk_hot_hatch_club", "hh200_championship"),
            ("amateur_south_wales_series", "amateur_championship"),
            ("amateur_uk_circuit_series", "amateur_championship"),
            ("uk_club_multiclass_series", "caterham_championship"),
            ("uk_hhcup200_championship", "hh200_championship"),
            ("uk_formula_ford_championship", "formula_ford_championship"),
            ("uk_hhcup300_championship", "hh300_championship"),
        ];
        match value {
            Value::String(text) => {
                for (from, to) in RENAMES {
                    if text == from {
                        *text = (*to).to_string();
                        break;
                    }
                }
            }
            Value::Array(values) => values.iter_mut().for_each(rename),
            Value::Object(values) => values.values_mut().for_each(rename),
            _ => {}
        }
    }

    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    rename(&mut payload);
    Ok(payload)
}

fn migrate_gtr2career_trailer_id_dataset_revision(mut payload: Value) -> Result<Value, String> {
    fn rename(value: &mut Value) {
        match value {
            Value::String(text) => {
                if text == "enclosed_race_trailer" {
                    *text = "enclosed_trailer".to_string();
                } else if text == "heavy_duty_transporter" {
                    *text = "motorhome".to_string();
                }
            }
            Value::Array(values) => values.iter_mut().for_each(rename),
            Value::Object(values) => values.values_mut().for_each(rename),
            _ => {}
        }
    }

    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    rename(&mut payload);
    Ok(payload)
}

fn migrate_gtr2career_vehicle_cost_export_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_html_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_html_cleanup_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_html_red_border_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_html_border_override_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_icon_and_requirements_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_remove_vehicle_insurance_cost_dataset_revision(
    mut payload: Value,
) -> Result<Value, String> {
    let Some(inventory) = payload
        .as_object_mut()
        .and_then(|root| root.get_mut("player"))
        .and_then(Value::as_object_mut)
        .and_then(|player| player.get_mut("inventory"))
        .and_then(Value::as_array_mut)
    else {
        return Ok(payload);
    };

    for object in inventory {
        if object
            .get("object_type")
            .and_then(Value::as_str)
            .is_some_and(|object_type| object_type.eq_ignore_ascii_case("vehicle"))
        {
            if let Some(object) = object.as_object_mut() {
                object.insert("cost_5".into(), Value::String(String::new()));
                object.insert("service_5_needed".into(), Value::Bool(false));
                object.insert("service_5_interval_days".into(), Value::Number(0.into()));
            }
        }
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_price_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_vehicle_price_tier_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_catalog_exports_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_unique_championship_html_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_unique_event_html_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_sponsor_charisma_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_gtr2career_license_catalog_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".into());
    }
    Ok(payload)
}

fn migrate_legacy_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_position_rewards_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_economy_rebalance_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_living_cost_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_value_based_living_cost_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_job_attempt_cost_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_balance_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_amateur_naming_dataset_revision(mut payload: Value) -> Result<Value, String> {
    fn rename(value: &mut Value) {
        match value {
            Value::String(text) => {
                *text = text
                    .replace("uk_amateur_hot_hatch_", "uk_hot_hatch_")
                    .replace("UK Amateur Hot Hatch", "UK Hot Hatch")
                    .replace("Amateur - Volkswagen Scirocco (1981)", "VW Scirocco 1981")
                    .replace("Amateur - Fiat 500 Abarth (2010)", "Fiat 500 Abarth")
                    .replace("amateur_scirocco_", "scirocco_")
                    .replace("amateur_abarth_", "abarth_");
            }
            Value::Array(values) => values.iter_mut().for_each(rename),
            Value::Object(values) => values.values_mut().for_each(rename),
            _ => {}
        }
    }

    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    rename(&mut payload);
    Ok(payload)
}

fn migrate_gtr2career_vehicle_costs_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_race_costs_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_insurance_readiness_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_jobs_living_costs_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_calendar_championship_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_remove_hot_hatch_national_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }

    Ok(payload)
}

fn migrate_gtr2career_xp_and_debt_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_race_gear_descriptions_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_race_gear_layout_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_explanation_text_color_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_disclaimer_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_race_championship_descriptions_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_license_insurance_descriptions_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_championship_licence_requirements_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_amateur_race_licence_requirements_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_licence_progression_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_helmet_requirements_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_transport_finance_championship_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_hot_hatch_200_dataset_revision(mut payload: Value) -> Result<Value, String> {
    fn rename(value: &mut Value) {
        match value {
            Value::String(text) if text == "hh200" => *text = "caterham_320".to_string(),
            Value::Array(values) => values.iter_mut().for_each(rename),
            Value::Object(values) => values.values_mut().for_each(rename),
            _ => {}
        }
    }

    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    rename(&mut payload);
    Ok(payload)
}

fn migrate_gtr2career_formula_ford_specification_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_goodwood_festival_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_trailer_catalog_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_race_trailer_category_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_trailer_image_assets_dataset_revision(
    payload: Value,
) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

fn migrate_gtr2career_remove_race_trailer_dataset_revision(
    mut payload: Value,
) -> Result<Value, String> {
    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;

    if let Some(player) = root.get_mut("player").and_then(Value::as_object_mut) {
        if let Some(inventory) = player.get_mut("inventory").and_then(Value::as_array_mut) {
            inventory.retain(|entry| {
                entry.get("definition_id").and_then(Value::as_str) != Some("race_trailer")
                    && entry.get("id").and_then(Value::as_str) != Some("race_trailer")
            });
        }
    }
    if let Some(objects) = root.get_mut("catalog").and_then(Value::as_object_mut) {
        if let Some(objects) = objects.get_mut("objects").and_then(Value::as_array_mut) {
            objects
                .retain(|object| object.get("id").and_then(Value::as_str) != Some("race_trailer"));
        }
    }
    Ok(payload)
}

fn migrate_gtr2career_formation_xp_dataset_revision(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::{migrate_payload, migration_steps};

    #[test]
    fn migrates_serialized_legacy_dataset_fixture_one_step_at_a_time() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_0.json"))
                .expect("dataset revision fixture should be valid JSON");

        assert_eq!(migration_steps(0, 1).unwrap(), vec![0]);
        let migrated = migrate_payload(fixture, 0, 1).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 1);
        assert_eq!(migrated["dataset_revision"], "sha256:legacy");
    }

    #[test]
    fn chains_each_supported_intermediate_migration() {
        assert_eq!(migration_steps(0, 2).unwrap(), vec![0, 1]);
    }

    #[test]
    fn migrates_revision_one_fixture_to_the_position_rewards_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_1.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 1, 2).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 2);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-1");
    }

    #[test]
    fn migrates_championship_level_fixture_without_renaming_trophies() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_138.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 138, 139).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 139);
        assert_eq!(
            migrated["player"]["inventory"][0]["id"],
            "trophy_formula_ford_championship_1_level_1"
        );
        assert_eq!(migrated["player"]["inventory"][0]["trophy_level"], 2);
        assert_eq!(migrated["player"]["inventory"][1]["trophy_level"], 5);
        assert_eq!(migrated["achievement_history"][0]["level"], 3);
    }

    #[test]
    fn rejects_newer_dataset_revisions() {
        let error = migration_steps(3, 2).expect_err("newer saves must not be downgraded");
        assert!(error.contains("newer dataset revision"));
    }

    #[test]
    fn migrates_revision_two_fixture_to_the_economy_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_2.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 2, 3).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 3);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-2");
    }

    #[test]
    fn migrates_revision_three_fixture_to_the_living_cost_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_3.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 3, 4).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 4);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-3");
    }

    #[test]
    fn migrates_revision_four_fixture_to_value_based_living_cost_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_4.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 4, 5).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 5);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-4");
    }

    #[test]
    fn migrates_revision_five_fixture_to_the_job_attempt_cost_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_5.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 5, 6).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 6);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-5");
    }

    #[test]
    fn migrates_revision_seventy_seven_fixture_to_the_job_id_rename_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_78.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 77, 78).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 78);
        assert_eq!(
            migrated["player"]["active_events"][0]["event_id"],
            "work_9_5"
        );
        assert_eq!(
            migrated["player"]["active_events"][0]["obligation_states"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .unwrap(),
            "work_work_9_5"
        );
    }

    #[test]
    fn migrates_revision_one_hundred_one_fixture_to_the_runway_balance_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_101.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 101, 102).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 102);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-101");
        assert_eq!(migrated["player"]["budget"], 20000);
    }

    #[test]
    fn migrates_revision_one_hundred_two_fixture_to_sponsor_offer_expiry_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_102.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 102, 103).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 103);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-102");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_one_hundred_three_fixture_to_national_sponsor_retainer_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_103.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 103, 104).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 104);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-103");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_one_hundred_eight_fixture_to_one_time_job_rules_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_108.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 108, 109).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 109);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-108");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_one_hundred_fourteen_fixture_to_btcc_1997_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_114.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 114, 115).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 115);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-114");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_one_hundred_forty_seven_fixture_to_visual_theme_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_147.json"))
                .expect("dataset revision fixture should be valid JSON");
        let mut expected = fixture.clone();
        expected["dataset_revision_number"] = serde_json::json!(148);
        assert_eq!(
            migrate_payload(fixture.clone(), 147, 148).unwrap(),
            expected
        );
        assert_eq!(migration_steps(147, 148).unwrap(), vec![147]);
        assert!(migrate_payload(fixture.clone(), 149, 148).is_err());
        assert_eq!(fixture["dataset_revision_number"], 147);
    }

    #[test]
    fn migrates_revision_one_hundred_fifty_six_fixture_to_renault_megane_id_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_156.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 156, 157).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 157);
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "hot_hatch_300_renault_megane_rs"
        );
        assert_eq!(
            migrated["player"]["inventory"][0]["cost_1"],
            "hot_hatch_300_renault_megane_rs_tires"
        );
        assert_eq!(
            migrated["sponsor_contracts"][0]["car_object_id"],
            "hot_hatch_300_renault_megane_rs"
        );
        assert_eq!(
            migrated["frozen_definitions"]["objects"][0]["id"],
            "hot_hatch_300_renault_megane_rs"
        );
        assert_eq!(
            migrated["frozen_definitions"]["objects"][0]["description_html"],
            "./html/hot_hatch_300_renault_megane_rs.html"
        );
        assert_eq!(
            migrated["frozen_definitions"]["events"][0]["required_object_ids"],
            "giulietta;punto;focus;mazda3;hot_hatch_300_renault_megane_rs;vwgolf;helmet"
        );
        assert_eq!(
            migrated["cost_ledger"][0]["cost_id"],
            "hot_hatch_300_renault_megane_rs_tires"
        );
        assert_eq!(
            migrated["player"]["inventory"][0]["id"], "megane_16",
            "instance identity must be preserved"
        );
        assert_eq!(
            migrated["player"]["inventory"][0]["instance_id"], "megane_16",
            "instance identity must be preserved"
        );
    }

    #[test]
    fn revisions_one_hundred_forty_eight_to_one_hundred_fifty_seven_are_one_step() {
        assert_eq!(
            migration_steps(148, 157).unwrap(),
            vec![148, 149, 150, 151, 152, 153, 154, 155, 156]
        );
    }

    #[test]
    fn migrates_revision_six_fixture_to_the_gtr2career_balance_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_6.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 6, 7).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 7);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-6");
    }

    #[test]
    fn migrates_revision_seven_fixture_to_the_gtr2career_naming_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_7.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 7, 8).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 8);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-7");
        assert_eq!(
            migrated["player"]["active_events"][0]["event_id"],
            "uk_hot_hatch_national_round_1"
        );
        assert_eq!(
            migrated["catalog"]["objects"][0]["cost_1"],
            "scirocco_tires"
        );
        assert_eq!(
            migrated["catalog"]["quests"][0]["name"],
            "UK Hot Hatch Championship - National All-Comers Series"
        );
    }

    #[test]
    fn migrates_revision_eight_fixture_to_the_gtr2career_vehicle_cost_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_8.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 8, 9).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 9);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-8");
        assert_eq!(
            migrated["catalog"]["objects"][0]["cost_1"],
            "scirocco_tires"
        );
        assert_eq!(migrated["catalog"]["objects"][1]["cost_1"], "abarth_tires");
    }

    #[test]
    fn migrates_revision_nine_fixture_to_the_gtr2career_race_cost_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_9.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 9, 10).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 10);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-9");
        assert_eq!(
            migrated["catalog"]["objects"][0]["cost_1"],
            "scirocco_tires"
        );
        assert_eq!(migrated["catalog"]["objects"][1]["cost_1"], "hhcup_tires");
    }

    #[test]
    fn migrates_revision_ten_fixture_to_the_insurance_readiness_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_10.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 10, 11).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 11);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-10");
        assert_eq!(
            migrated["catalog"]["objects"][0]["requirement_group"],
            "insurance"
        );
    }

    #[test]
    fn migrates_revision_eleven_fixture_to_the_jobs_living_costs_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_11.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 11, 12).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 12);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-11");
        assert_eq!(migrated["catalog"]["costs"][0]["id"], "living_cost");
        assert_eq!(
            migrated["catalog"]["events"][0]["id"],
            "act_delivery_courier"
        );
    }

    #[test]
    fn migrates_revision_twelve_fixture_to_the_calendar_championship_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_12.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 12, 13).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 13);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-12");
    }

    #[test]
    fn migrates_revision_thirteen_fixture_to_the_removed_hot_hatch_national_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_13.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 13, 14).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 14);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-13");
    }

    #[test]
    fn migrates_revision_fourteen_fixture_to_the_xp_and_debt_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_14.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 14, 15).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 15);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-14");
        assert_eq!(
            migrated["player"]["budget_negative_since_day"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn migrates_revision_fifteen_fixture_to_the_race_gear_descriptions_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_15.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 15, 16).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 16);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-15");
        assert_eq!(
            migrated["player"]["budget_negative_since_day"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn migrates_revision_sixteen_fixture_to_the_race_gear_layout_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_16.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 16, 17).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 17);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-16");
    }

    #[test]
    fn migrates_revision_seventeen_fixture_to_the_explanation_text_color_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_17.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 17, 18).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 18);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-17");
    }

    #[test]
    fn migrates_revision_eighteen_fixture_to_the_disclaimer_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_18.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 18, 19).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 19);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-18");
    }

    #[test]
    fn migrates_revision_nineteen_fixture_to_the_race_championship_descriptions_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_19.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 19, 20).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 20);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-19");
    }

    #[test]
    fn migrates_revision_twenty_fixture_to_the_license_insurance_descriptions_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_20.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 20, 21).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 21);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-20");
    }

    #[test]
    fn migrates_revision_twenty_one_fixture_to_the_championship_licence_requirements_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_21.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 21, 22).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 22);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-21");
    }

    #[test]
    fn migrates_revision_twenty_two_fixture_to_the_amateur_race_licence_requirements_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_22.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 22, 23).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 23);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-22");
    }

    #[test]
    fn migrates_revision_twenty_three_fixture_to_the_licence_progression_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_23.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 23, 24).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 24);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-23");
    }

    #[test]
    fn migrates_revision_twenty_four_fixture_to_the_helmet_requirements_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_24.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 24, 25).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 25);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-24");
        assert_eq!(migrated["player"]["name"], "Driver");
        assert_eq!(migrated["catalog"]["objects"][0]["id"], "license_basic");
    }

    #[test]
    fn migrates_revision_twenty_five_fixture_to_the_transport_finance_championship_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_25.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 25, 26).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 26);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-25");
        assert_eq!(migrated["player"]["name"], "Driver");
        assert_eq!(migrated["catalog"]["objects"][0]["id"], "caterham_320");
    }

    #[test]
    fn migrates_revision_twenty_six_fixture_to_the_hot_hatch_200_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_26.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 26, 27).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 27);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-26");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "caterham_320"
        );
        assert_eq!(
            migrated["catalog"]["events"][0]["required_object_ids"],
            "caterham_320"
        );
    }

    #[test]
    fn migrates_revision_twenty_seven_fixture_to_the_formula_ford_specification_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_27.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 27, 28).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 28);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-27");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_twenty_eight_fixture_to_the_goodwood_festival_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_28.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 28, 29).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 29);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-28");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_twenty_nine_fixture_to_the_trailer_catalog_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_29.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 29, 30).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 30);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-29");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_thirty_fixture_to_the_race_trailer_category_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_30.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 30, 31).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 31);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-30");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_thirty_one_fixture_to_the_trailer_image_assets_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_31.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 31, 32).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 32);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-31");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_thirty_two_fixture_without_the_removed_race_trailer() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_32.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 32, 33).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 33);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-32");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "open_trailer"
        );
        assert_eq!(migrated["player"]["inventory"].as_array().unwrap().len(), 1);
        assert!(migrated["catalog"]["objects"]
            .as_array()
            .unwrap()
            .iter()
            .all(|object| object["id"] != "race_trailer"));
    }

    #[test]
    fn migrates_revision_thirty_three_fixture_to_the_formation_xp_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_33.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 33, 34).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 34);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-33");
        assert_eq!(migrated["player"]["name"], "Driver");
    }

    #[test]
    fn migrates_revision_thirty_four_fixture_without_removed_work_entries() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_34.json"))
                .expect("dataset revision fixture should be valid JSON");

        let migrated = migrate_payload(fixture, 34, 35).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 35);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-34");
        assert!(migrated["catalog"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|event| event["id"] != "act_freelance_writing"));
        assert!(migrated["catalog"]["activities"]
            .as_array()
            .unwrap()
            .iter()
            .all(|activity| activity["id"] != "act_freelance_writing"));
        assert!(migrated["catalog"]["obligations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|obligation| obligation["id"] != "work_act_freelance_writing"));
        assert_eq!(migrated["catalog"]["events"][0]["id"], "act_work");
        assert_eq!(migrated["catalog"]["obligations"][0]["id"], "work_act_work");
    }

    #[test]
    fn migrates_revision_thirty_five_fixture_to_catalog_visual_assets_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_35.json"))
                .expect("dataset revision fixture should be valid JSON");

        let mut expected = fixture.clone();
        expected["dataset_revision_number"] = serde_json::json!(36);
        let migrated = migrate_payload(fixture, 35, 36).unwrap();
        assert_eq!(migrated, expected);
        assert_eq!(migrated["dataset_revision_number"], 36);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-35");
        assert_eq!(migrated["player"]["name"], "Driver");
        assert!(migrated["catalog"]["events"].is_array());
        assert!(migrated["catalog"]["quests"].is_array());
        assert_eq!(migration_steps(0, 36).unwrap(), (0..36).collect::<Vec<_>>());
        assert!(migration_steps(37, 36).is_err());
    }

    #[test]
    fn migrates_revision_thirty_six_fixture_without_changing_campaign_state() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_36.json")).unwrap();
        let mut expected = fixture.clone();
        expected["dataset_revision_number"] = serde_json::json!(37);
        assert_eq!(migrate_payload(fixture.clone(), 36, 37).unwrap(), expected);
        assert_eq!(migration_steps(0, 37).unwrap(), (0..37).collect::<Vec<_>>());
        assert!(migrate_payload(fixture.clone(), 38, 37).is_err());
        assert_eq!(fixture["dataset_revision_number"], 36);
    }

    #[test]
    fn migrates_revision_thirty_seven_fixture_without_changing_campaign_state() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_37.json")).unwrap();
        let mut expected = fixture.clone();
        expected["dataset_revision_number"] = serde_json::json!(38);
        assert_eq!(migrate_payload(fixture.clone(), 37, 38).unwrap(), expected);
        assert_eq!(migration_steps(0, 38).unwrap(), (0..38).collect::<Vec<_>>());
        assert!(migrate_payload(fixture.clone(), 39, 38).is_err());
        assert_eq!(fixture["dataset_revision_number"], 37);
    }

    #[test]
    fn migrates_revision_thirty_eight_fixture_without_changing_campaign_state() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_38.json")).unwrap();
        let mut expected = fixture.clone();
        expected["dataset_revision_number"] = serde_json::json!(39);
        assert_eq!(migrate_payload(fixture.clone(), 38, 39).unwrap(), expected);
        assert_eq!(migration_steps(0, 39).unwrap(), (0..39).collect::<Vec<_>>());
        assert!(migrate_payload(fixture.clone(), 40, 39).is_err());
        assert_eq!(fixture["dataset_revision_number"], 38);
    }

    #[test]
    fn migrates_revision_thirty_nine_fixture_to_the_requested_calendar() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_39.json")).unwrap();
        let migrated = migrate_payload(fixture, 39, 40).unwrap();
        assert_eq!(
            migrated["quest_memberships"][0]["quest_id"],
            "amateur_championship"
        );
        assert_eq!(migrated["dataset_revision_number"], 40);
    }

    #[test]
    fn migrates_revision_forty_fixture_to_the_renamed_trailer_ids() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_40.json")).unwrap();
        let migrated = migrate_payload(fixture, 40, 41).unwrap();
        let inventory = migrated["player"]["inventory"].as_array().unwrap();
        assert_eq!(inventory[1]["definition_id"], "enclosed_trailer");
        assert_eq!(inventory[2]["definition_id"], "motorhome");
        assert_eq!(migrated["dataset_revision_number"], 41);
    }

    #[test]
    fn migrates_revision_forty_one_fixture_to_vehicle_specific_costs() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_41.json")).unwrap();
        let migrated = migrate_payload(fixture.clone(), 41, 42).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 42);
        assert_eq!(
            migrated["player"]["inventory"],
            fixture["player"]["inventory"]
        );
    }

    #[test]
    fn migrates_revision_forty_two_fixture_to_vehicle_html_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_42.json")).unwrap();
        let migrated = migrate_payload(fixture, 42, 43).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 43);
    }

    #[test]
    fn migrates_revision_forty_three_fixture_to_vehicle_html_cleanup_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_43.json")).unwrap();
        let migrated = migrate_payload(fixture, 43, 44).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 44);
    }

    #[test]
    fn migrates_revision_forty_four_fixture_to_vehicle_html_red_border_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_44.json")).unwrap();
        let migrated = migrate_payload(fixture, 44, 45).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 45);
    }

    #[test]
    fn migrates_revision_forty_five_fixture_to_vehicle_html_border_override_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_45.json")).unwrap();
        let migrated = migrate_payload(fixture, 45, 46).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 46);
    }

    #[test]
    fn migrates_revision_forty_six_fixture_to_icon_and_requirements_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_46.json")).unwrap();
        let migrated = migrate_payload(fixture, 46, 47).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 47);
    }

    #[test]
    fn migrates_revision_forty_seven_fixture_to_shared_insurance_costs() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_47.json")).unwrap();
        let migrated = migrate_payload(fixture, 47, 48).unwrap();
        let vehicle = &migrated["player"]["inventory"][0];
        assert_eq!(vehicle["cost_5"], "");
        assert_eq!(vehicle["service_5_needed"], false);
        assert_eq!(vehicle["service_5_interval_days"], 0);
        assert_eq!(migrated["dataset_revision_number"], 48);
    }

    #[test]
    fn migrates_revision_forty_eight_fixture_to_vehicle_price_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_48.json")).unwrap();
        let migrated = migrate_payload(fixture, 48, 49).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 49);
    }

    #[test]
    fn migrates_revision_forty_nine_fixture_to_vehicle_price_tier_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_49.json")).unwrap();
        let migrated = migrate_payload(fixture, 49, 50).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 50);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-49");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_fixture_to_catalog_exports_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_50.json")).unwrap();
        let migrated = migrate_payload(fixture, 50, 51).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 51);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-50");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_one_fixture_to_unique_championship_html_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_51.json")).unwrap();
        let migrated = migrate_payload(fixture, 51, 52).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 52);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-51");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_two_fixture_to_unique_event_html_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_52.json")).unwrap();
        let migrated = migrate_payload(fixture, 52, 53).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 53);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-52");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_three_fixture_to_sponsor_charisma_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_53.json")).unwrap();
        let migrated = migrate_payload(fixture, 53, 54).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 54);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-53");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_four_fixture_to_license_catalog_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_54.json")).unwrap();
        let migrated = migrate_payload(fixture, 54, 55).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 55);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-54");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_five_fixture_to_insurance_caps_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_55.json")).unwrap();
        let migrated = migrate_payload(fixture, 55, 56).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 56);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-55");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_six_fixture_to_monthly_insurance_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_56.json")).unwrap();
        let migrated = migrate_payload(fixture, 56, 57).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 57);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-56");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_seven_fixture_to_vehicle_html_layout_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_57.json")).unwrap();
        let migrated = migrate_payload(fixture, 57, 58).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 58);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-57");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_eight_fixture_to_vehicle_html_details_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_58.json")).unwrap();
        let migrated = migrate_payload(fixture, 58, 59).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 59);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-58");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_fifty_nine_fixture_to_object_html_layout_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_59.json")).unwrap();
        let migrated = migrate_payload(fixture, 59, 60).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 60);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-59");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_fixture_to_license_html_layout_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_60.json")).unwrap();
        let migrated = migrate_payload(fixture, 60, 61).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 61);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-60");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_one_fixture_to_event_html_thumbnail_assets_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_61.json")).unwrap();
        let migrated = migrate_payload(fixture, 61, 62).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 62);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-61");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_two_fixture_to_commitment_popup_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_62.json")).unwrap();
        let migrated = migrate_payload(fixture, 62, 63).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 63);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-62");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_three_fixture_to_britcar_event_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_63.json")).unwrap();
        let migrated = migrate_payload(fixture, 63, 64).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 64);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-62");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_four_fixture_to_event_catalog_rewards_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_64.json")).unwrap();
        let migrated = migrate_payload(fixture, 64, 65).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 65);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-64");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_five_fixture_to_car_authoring_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_65.json")).unwrap();
        let migrated = migrate_payload(fixture, 65, 66).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 66);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-65");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_six_fixture_to_race_championship_authoring_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_66.json")).unwrap();
        let migrated = migrate_payload(fixture, 66, 67).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 67);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-66");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_seven_fixture_to_organizer_rewards_authoring_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_67.json")).unwrap();
        let migrated = migrate_payload(fixture, 67, 68).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 68);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-67");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_sixty_eight_fixture_to_social_event_rules_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_68.json")).unwrap();
        let migrated = migrate_payload(fixture, 68, 69).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 69);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-68");
    }

    #[test]
    fn migrates_revision_sixty_nine_fixture_to_honda_vehicle_requirement_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_69.json")).unwrap();
        let migrated = migrate_payload(fixture, 69, 70).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 70);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-69");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_fixture_to_sponsor_target_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_70.json")).unwrap();
        let migrated = migrate_payload(fixture, 70, 71).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 71);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-70");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_one_fixture_to_sponsor_encounter_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_71.json")).unwrap();
        let migrated = migrate_payload(fixture, 71, 72).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 72);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-71");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_two_fixture_to_sponsor_equipment_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_72.json")).unwrap();
        let migrated = migrate_payload(fixture, 72, 73).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 73);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-72");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_three_fixture_to_sponsor_finance_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_73.json")).unwrap();
        let migrated = migrate_payload(fixture, 73, 74).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 74);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-73");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_four_fixture_to_sponsor_license_reference_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_75.json")).unwrap();
        let migrated = migrate_payload(fixture, 74, 75).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 75);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-74");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_five_fixture_to_professional_sponsorship_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_76.json")).unwrap();
        let migrated = migrate_payload(fixture, 75, 76).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 76);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-75");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }

    #[test]
    fn migrates_revision_seventy_six_fixture_to_market_flipping_balance_revision() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("fixtures/dataset_revision_77.json")).unwrap();
        let migrated = migrate_payload(fixture, 76, 77).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 77);
        assert_eq!(migrated["dataset_revision"], "sha256:revision-76");
        assert_eq!(
            migrated["player"]["inventory"][0]["definition_id"],
            "scirocco"
        );
    }
}
