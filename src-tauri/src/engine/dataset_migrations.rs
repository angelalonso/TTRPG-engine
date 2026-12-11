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
        assert!(migration_steps(1, 1).unwrap().is_empty());
    }

    #[test]
    fn rejects_newer_dataset_revisions() {
        let error = migration_steps(2, 1).expect_err("newer saves must not be downgraded");
        assert!(error.contains("newer dataset revision"));
    }

    #[test]
    fn rejects_unknown_older_revisions() {
        assert!(migration_steps(1, 2).is_err());
    }
}
