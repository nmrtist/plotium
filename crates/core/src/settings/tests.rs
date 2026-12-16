use super::*;
use std::path::{Path, PathBuf};

fn temp_settings(name: &str) -> PathBuf {
    let base = std::env::var_os("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(format!(
        "plotium-settings-{name}-{}.json",
        std::process::id()
    ))
}

#[test]
fn missing_fields_take_defaults() {
    let settings: Settings = serde_json::from_str(r#"{"general":{}}"#).unwrap();
    assert!(settings.general.snap_enabled);
    assert!(settings.general.paused_result_reminders);
    assert!(settings.general.equal_scale_homonuclear_2d_imports);
    assert_eq!(settings.general.project_backup_generations, 1);
    assert_eq!(settings.export.dpi, crate::export::DEFAULT_BITMAP_DPI);
    assert!(!settings.export.trim_to_visible_content);
    assert_eq!(
        settings.appearance.graphics_power,
        GraphicsPowerPreference::LowPower
    );
    assert_eq!(settings.window.task_cards.craft.width, 520.0);
    assert_eq!(settings.window.task_cards.processing.width, 340.0);
}

#[test]
fn unversioned_nested_settings_keep_their_fields() {
    let path = temp_settings("unversioned-nested");
    let _ = std::fs::remove_file(&path);
    std::fs::write(
        &path,
        r#"{"general":{"snap_enabled":false},"appearance":{"theme":"dark"},"export":{"include_view_snapshots":true,"dpi":450}}"#,
    )
    .unwrap();

    let settings = io::load_from_path(&path);
    let _ = std::fs::remove_file(&path);

    assert!(!settings.general.snap_enabled);
    assert_eq!(settings.appearance.theme, ThemeMode::Dark);
    assert!(settings.export.include_view_snapshots);
    assert_eq!(settings.export.dpi, 450);
    assert_eq!(settings.schema_version, SETTINGS_SCHEMA_VERSION);
}

#[test]
fn unknown_or_missing_theme_falls_back_to_system() {
    let unknown: Settings =
        serde_json::from_str(r#"{"appearance":{"theme":"solarized"}}"#).unwrap();
    assert_eq!(unknown.appearance.theme, ThemeMode::System);

    let missing: Settings = serde_json::from_str(r#"{"appearance":{}}"#).unwrap();
    assert_eq!(missing.appearance.theme, ThemeMode::System);

    let dark: Settings = serde_json::from_str(r#"{"appearance":{"theme":"dark"}}"#).unwrap();
    assert_eq!(dark.appearance.theme, ThemeMode::Dark);
}

#[test]
fn backup_generation_count_is_bounded_on_load() {
    let path = temp_settings("backup-bound");
    let _ = std::fs::remove_file(&path);
    std::fs::write(&path, r#"{"general":{"project_backup_generations":255}}"#).unwrap();

    let settings = io::load_from_path(&path);
    let _ = std::fs::remove_file(&path);

    assert_eq!(
        settings.general.project_backup_generations,
        MAX_PROJECT_BACKUP_GENERATIONS
    );
}

#[test]
fn recent_files_are_bounded_on_load() {
    let path = temp_settings("recent-bound");
    let _ = std::fs::remove_file(&path);
    let files: Vec<String> = (0..(MAX_RECENT_FILES + 4))
        .map(|index| format!("C:/data/run-{index}.abf"))
        .collect();
    std::fs::write(
        &path,
        serde_json::json!({ "recent": { "files": files } }).to_string(),
    )
    .unwrap();

    let settings = io::load_from_path(&path);
    let _ = std::fs::remove_file(&path);

    // The loaded list is what the Preferences panel shows, so the documented
    // cap has to hold here and not only on `note`.
    assert_eq!(settings.recent.files.len(), MAX_RECENT_FILES);
}

#[test]
fn save_and_load_roundtrip() {
    let path = temp_settings("roundtrip");
    let _ = std::fs::remove_file(&path);
    let mut settings = Settings::default();
    settings.general.snap_enabled = false;
    settings.general.equal_scale_homonuclear_2d_imports = false;
    settings.general.project_backup_generations = 3;
    settings.export.include_view_snapshots = true;
    settings.export.trim_to_visible_content = true;
    settings.window.task_cards.craft = TaskCardSize::new(612.0, 688.0);

    io::save_to_path(&path, &settings).unwrap();
    let loaded = io::load_from_path(&path);
    let _ = std::fs::remove_file(&path);

    assert!(!loaded.general.snap_enabled);
    assert!(!loaded.general.equal_scale_homonuclear_2d_imports);
    assert_eq!(loaded.general.project_backup_generations, 3);
    assert!(loaded.export.include_view_snapshots);
    assert!(loaded.export.trim_to_visible_content);
    assert_eq!(
        loaded.window.task_cards.craft,
        TaskCardSize::new(612.0, 688.0)
    );
}

#[test]
fn invalid_task_card_sizes_are_repaired_at_the_load_boundary() {
    let path = temp_settings("task-card-bound");
    let _ = std::fs::remove_file(&path);
    std::fs::write(
        &path,
        r#"{"schema_version":1,"window":{"task_cards":{"craft":{"width":-1.0,"body_height":0.0}}}}"#,
    )
    .unwrap();

    let settings = io::load_from_path(&path);
    let _ = std::fs::remove_file(&path);

    assert_eq!(
        settings.window.task_cards.craft,
        TaskCardSize::new(520.0, 500.0)
    );
}

#[test]
fn missing_task_card_size_fields_only_use_that_card_defaults() {
    let path = temp_settings("task-card-missing-field");
    let _ = std::fs::remove_file(&path);
    std::fs::write(
        &path,
        r#"{
            "general":{"snap_enabled":false},
            "window":{"task_cards":{
                "processing":{"width":352.0},
                "craft":{"body_height":712.0}
            }}
        }"#,
    )
    .unwrap();

    let settings = io::load_from_path(&path);
    let _ = std::fs::remove_file(&path);

    assert!(!settings.general.snap_enabled);
    assert_eq!(
        settings.window.task_cards.craft,
        TaskCardSize::new(520.0, 712.0)
    );
    assert_eq!(
        settings.window.task_cards.processing,
        TaskCardSize::new(352.0, 430.0)
    );
}

#[test]
fn corrupt_file_quarantines_and_defaults() {
    let path = temp_settings("corrupt");
    let _ = std::fs::remove_file(&path);
    std::fs::write(&path, b"{").unwrap();

    let settings = io::load_from_path(&path);
    let quarantined = (1..1000)
        .map(|i| {
            path.parent()
                .unwrap()
                .join(format!("settings.corrupt-{i}.json"))
        })
        .find(|path| path.exists());
    if let Some(path) = &quarantined {
        let _ = std::fs::remove_file(path);
    }

    assert_eq!(settings, Settings::default());
    assert!(quarantined.is_some());
}

#[test]
fn recent_files_note_dedupes_fronts_and_truncates() {
    let mut recent = RecentFiles::default();
    for index in 0..(MAX_RECENT_FILES + 3) {
        recent.note(PathBuf::from(format!("C:/data/run-{index}.abf")));
    }
    assert_eq!(recent.files.len(), MAX_RECENT_FILES);
    assert_eq!(recent.files[0], PathBuf::from("C:/data/run-12.abf"));

    // Re-noting an existing entry moves it to the front without growing.
    recent.note(PathBuf::from("C:/data/run-5.abf"));
    assert_eq!(recent.files.len(), MAX_RECENT_FILES);
    assert_eq!(recent.files[0], PathBuf::from("C:/data/run-5.abf"));
    assert_eq!(
        recent
            .files
            .iter()
            .filter(|path| path.as_path() == Path::new("C:/data/run-5.abf"))
            .count(),
        1
    );
}

#[test]
fn mcp_preferences_default_off_and_persist_read_only_in_v1() {
    let defaults: super::Settings = serde_json::from_str("{}").unwrap();
    assert!(!defaults.agent.enabled);
    assert_eq!(defaults.agent.access, super::AgentAccess::ReadAndModify);
    let mut saved = defaults;
    saved.agent.enabled = true;
    saved.agent.access = super::AgentAccess::ReadOnly;
    let restored: super::Settings =
        serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert_eq!(restored.schema_version, 1);
    assert!(restored.agent.enabled);
    assert_eq!(restored.agent.access, super::AgentAccess::ReadOnly);
}

#[test]
fn disabled_paused_result_reminders_round_trip() {
    let mut settings = Settings::default();
    settings.general.paused_result_reminders = false;
    let serialized = serde_json::to_string(&settings).unwrap();
    let restored: Settings = serde_json::from_str(&serialized).unwrap();
    assert!(!restored.general.paused_result_reminders);
    assert_eq!(restored.schema_version, SETTINGS_SCHEMA_VERSION);
}

#[test]
fn only_new_or_interrupted_profiles_need_agent_setup() {
    let path = temp_settings("agent-setup");
    let mut settings = io::load_from_path(&path);
    assert!(settings.agent_setup_pending);
    assert!(!settings.agent.enabled);
    io::save_to_path(&path, &settings).unwrap();
    assert!(io::load_from_path(&path).agent_setup_pending);
    settings.agent_setup_pending = false;
    io::save_to_path(&path, &settings).unwrap();
    assert!(!io::load_from_path(&path).agent_setup_pending);
    std::fs::write(&path, r#"{"agent":{"enabled":true,"access":"read_only"}}"#).unwrap();
    let existing = io::load_from_path(&path);
    assert!(!existing.agent_setup_pending);
    assert!(existing.agent.enabled);
    assert_eq!(existing.agent.access, AgentAccess::ReadOnly);
    std::fs::remove_file(path).unwrap();
}
