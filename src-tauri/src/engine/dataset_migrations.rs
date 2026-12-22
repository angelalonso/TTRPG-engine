use serde_json::Value;

pub fn migration_steps(from: u32, to: u32) -> Result<Vec<u32>, String> {
    if from > to {
        return Err(format!(
            "Save uses newer dataset revision {from}; current revision is {to}"
        ));
    }
    if from == to {
        return Ok(Vec::new());
    }
    if from == 0 && to == 1 {
        return Ok(vec![0]);
    }
    if from == 0 && to == 2 {
        return Ok(vec![0, 1]);
    }
    if from == 1 && to == 2 {
        return Ok(vec![1]);
    }
    Err(format!(
        "No dataset migration is defined from revision {from} to {to}"
    ))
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

fn migrate_step(payload: Value, from: u32, to: u32) -> Result<Value, String> {
    match (from, to) {
        (0, 1) => migrate_legacy_dataset_baseline(payload),
        (1, 2) => migrate_manager_types(payload),
        _ => Err(format!(
            "No dataset migration is defined from revision {from} to {to}"
        )),
    }
}

/// Legacy saves without a revision number are adopted by the current baseline.
/// The save payload is otherwise untouched; the selected dataset supplies the
/// current catalog after loading.
fn migrate_legacy_dataset_baseline(payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Save payload must be a JSON object".to_string());
    }
    Ok(payload)
}

/// Revision 2 replaces the five numeric manager levels with three manager
/// types. Existing inventories keep the closest matching type, and duplicate
/// managers of the same type are collapsed to the highest old level.
fn migrate_manager_types(mut payload: Value) -> Result<Value, String> {
    let root = payload
        .as_object_mut()
        .ok_or_else(|| "Save payload must be a JSON object".to_string())?;
    if let Some(inventory) = root
        .get_mut("player")
        .and_then(Value::as_object_mut)
        .and_then(|player| player.get_mut("inventory"))
        .and_then(Value::as_array_mut)
    {
        let mut entries = std::mem::take(inventory);
        let mut output = Vec::with_capacity(entries.len());
        let mut best: std::collections::HashMap<String, (u32, usize)> =
            std::collections::HashMap::new();
        for mut entry in entries.drain(..) {
            let definition_id = entry
                .get("definition_id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some((new_id, rank)) = migrated_manager_definition(definition_id) else {
                output.push(entry);
                continue;
            };
            entry["definition_id"] = Value::String(new_id.to_string());
            if let Some((best_rank, index)) = best.get(new_id) {
                if rank > *best_rank {
                    output[*index] = entry;
                    best.insert(new_id.to_string(), (rank, *index));
                }
                continue;
            }
            best.insert(new_id.to_string(), (rank, output.len()));
            output.push(entry);
        }
        *inventory = output;
    }
    for (container, key) in [("frozen_definitions", "objects"), ("catalog", "objects")] {
        if let Some(objects) = root
            .get_mut(container)
            .and_then(Value::as_object_mut)
            .and_then(|section| section.get_mut(key))
            .and_then(Value::as_array_mut)
        {
            objects.retain(|object| {
                object
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(legacy_manager_rank)
                    .is_none()
            });
        }
    }
    Ok(payload)
}

fn migrated_manager_definition(definition_id: &str) -> Option<(&'static str, u32)> {
    match definition_id {
        "manager" => Some(("manager_regional", 1)),
        "manager_level_2" => Some(("manager_national_uk", 2)),
        "manager_level_3" => Some(("manager_national_uk", 3)),
        "manager_level_4" => Some(("manager_international", 4)),
        "manager_level_5" => Some(("manager_international", 5)),
        _ => None,
    }
}

fn legacy_manager_rank(definition_id: &str) -> Option<u32> {
    match definition_id {
        "manager" => Some(1),
        "manager_level_2" => Some(2),
        "manager_level_3" => Some(3),
        "manager_level_4" => Some(4),
        "manager_level_5" => Some(5),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{migrate_payload, migration_steps};

    #[test]
    fn legacy_revision_zero_migrates_to_the_baseline() {
        let fixture = serde_json::json!({
            "player": {"name": "Legacy"},
            "dataset_revision_number": 0
        });

        let migrated = migrate_payload(fixture, 0, 1).unwrap();
        assert_eq!(migrated["dataset_revision_number"], 1);
        assert_eq!(migrated["player"]["name"], "Legacy");
    }

    #[test]
    fn current_revision_needs_no_steps() {
        assert!(migration_steps(2, 2).unwrap().is_empty());
    }

    #[test]
    fn manager_types_replace_numeric_levels() {
        let fixture = serde_json::json!({
            "player": {
                "inventory": [
                    {"definition_id": "manager", "id": "manager_1"},
                    {"definition_id": "manager_level_2", "id": "manager_level_2_2"},
                    {"definition_id": "manager_level_3", "id": "manager_level_3_3"},
                    {"definition_id": "manager_level_4", "id": "manager_level_4_4"},
                    {"definition_id": "helmet", "id": "helmet_5"}
                ]
            },
            "frozen_definitions": {
                "objects": [
                    {"id": "manager_level_2"},
                    {"id": "helmet"}
                ]
            },
            "dataset_revision_number": 1
        });

        let migrated = migrate_payload(fixture, 1, 2).unwrap();
        let inventory = migrated["player"]["inventory"].as_array().unwrap();
        let definitions = inventory
            .iter()
            .filter_map(|entry| entry["definition_id"].as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            definitions,
            vec![
                "manager_regional",
                "manager_national_uk",
                "manager_international",
                "helmet"
            ]
        );
        assert_eq!(inventory[1]["id"], "manager_level_3_3");
        let frozen = migrated["frozen_definitions"]["objects"]
            .as_array()
            .unwrap();
        assert_eq!(frozen.len(), 1);
        assert_eq!(frozen[0]["id"], "helmet");
    }

    #[test]
    fn rejects_newer_dataset_revisions() {
        let error = migration_steps(3, 2).expect_err("newer saves must not be downgraded");
        assert!(error.contains("newer dataset revision"));
    }

    #[test]
    fn rejects_unknown_older_revisions() {
        assert!(migration_steps(1, 3).is_err());
    }
}
