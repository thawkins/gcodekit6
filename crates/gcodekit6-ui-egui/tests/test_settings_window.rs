//! The Preferences window edits a copy of the settings: Apply saves it through
//! `SettingsManager` (to a `target/temp` folder here), Cancel drops it, and a language or
//! title-bar change asks for a restart. Replaces the GTK crate's
//! `test_i18n_language_restart.rs` for this front end.

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gcodekit6_app::i18n::{Translator, needs_restart};
use gcodekit6_settings::SettingsManager;
use gcodekit6_settings::config::{FeedRateUnits, MeasurementSystem, StartupTab, Theme};
use gcodekit6_settings::migrate::ConfigDirs;
use gcodekit6_ui_egui::windows::settings::{SettingsOutcome, SettingsWindow};

/// Fresh settings folders under `target/temp/egui_settings_window/<test>-<pid>`.
fn scratch(test: &str) -> ConfigDirs {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/egui_settings_window")
        .join(format!("{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create scratch dir");
    ConfigDirs::new(root.join("legacy"), root.join("config"))
}

struct State {
    window: SettingsWindow,
    settings: SettingsManager,
    tr: Translator,
    /// Every outcome other than `Open` and `Closed`, in order.
    outcomes: Vec<SettingsOutcome>,
}

/// A harness showing the Preferences window over `dirs`, already open.
fn harness(dirs: ConfigDirs, title_bar_row: bool) -> Harness<'static, State> {
    let (settings, problem) = SettingsManager::open(dirs);
    assert!(problem.is_none(), "{problem:?}");
    let mut window = SettingsWindow::new(title_bar_row, &settings.config().ui);
    window.open(&settings, &gcodekit6_ui_egui::commands::keymap());
    let state = State {
        window,
        settings,
        tr: Translator::new("en"),
        outcomes: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(
            |ui, state: &mut State| {
                let outcome = state.window.show(ui.ctx(), &mut state.settings, &state.tr);
                if !matches!(outcome, SettingsOutcome::Open | SettingsOutcome::Closed) {
                    state.outcomes.push(outcome);
                }
            },
            state,
        );
    harness.run();
    harness
}

/// Opens the combo box labelled `field` and picks `option`.
fn choose(harness: &mut Harness<'_, State>, field: &str, option: &str) {
    harness.get_by_label(field).click();
    harness.run();
    harness.get_by_label(option).click();
    harness.run();
}

fn click(harness: &mut Harness<'_, State>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

#[test]
fn test_units_toggle_persists() {
    let dirs = scratch("test_units_toggle_persists");
    let mut harness = harness(dirs.clone(), true);
    choose(&mut harness, "Measurement System", "Imperial");
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().outcomes,
        [SettingsOutcome::Applied { restart: false }]
    );
    assert!(!harness.state().window.is_open());
    assert_eq!(
        harness.state().settings.config().ui.measurement_system,
        MeasurementSystem::Imperial
    );

    let (reloaded, problem) = SettingsManager::open(dirs);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(
        reloaded.config().ui.measurement_system,
        MeasurementSystem::Imperial
    );
}

#[test]
fn test_startup_tab_choice_persists() {
    let dirs = scratch("test_startup_tab_choice_persists");
    let mut harness = harness(dirs.clone(), true);
    click(&mut harness, "User Interface");
    choose(&mut harness, "Startup Tab", "Designer");
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().settings.config().ui.startup_tab,
        StartupTab::Designer
    );

    let (reloaded, problem) = SettingsManager::open(dirs);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(reloaded.config().ui.startup_tab, StartupTab::Designer);
}

#[test]
fn test_cancel_discards() {
    let dirs = scratch("test_cancel_discards");
    let mut harness = harness(dirs.clone(), true);
    choose(&mut harness, "Measurement System", "Imperial");
    click(&mut harness, "Cancel");
    assert_eq!(harness.state().outcomes, [SettingsOutcome::Cancelled]);
    assert!(!harness.state().window.is_open());
    assert_eq!(
        harness.state().settings.config().ui.measurement_system,
        MeasurementSystem::Metric
    );

    let (reloaded, _) = SettingsManager::open(dirs);
    assert_eq!(
        reloaded.config().ui.measurement_system,
        MeasurementSystem::Metric
    );
}

#[test]
fn test_language_change_requests_restart() {
    // When a restart is needed: only when the effective language changes.
    assert!(needs_restart("en", "de"));
    assert!(needs_restart("de", "system"));
    assert!(needs_restart("system", "fr"));
    assert!(!needs_restart("de", "de"));
    assert!(!needs_restart("system", "system"));
    // An empty preference is the system language.
    assert!(!needs_restart("system", ""));
    assert!(!needs_restart("", "system"));

    let dirs = scratch("test_language_change_requests_restart");
    let mut harness = harness(dirs.clone(), true);
    click(&mut harness, "User Interface");
    choose(&mut harness, "Language", "Deutsch");
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().outcomes,
        [SettingsOutcome::Applied { restart: true }]
    );
    let (reloaded, _) = SettingsManager::open(dirs);
    assert_eq!(reloaded.config().ui.language, "de");
}

#[test]
fn test_title_bar_row_follows_decision() {
    // Hidden where the setting changes nothing.
    let mut harness_hidden = harness(scratch("test_title_bar_row_hidden"), false);
    click(&mut harness_hidden, "User Interface");
    assert!(
        harness_hidden
            .query_by_label("Use system title bar")
            .is_none(),
        "row shown although the setting does nothing here"
    );
    drop(harness_hidden);

    // Shown elsewhere; changing it asks for a restart.
    let dirs = scratch("test_title_bar_row_follows_decision");
    let mut harness = harness(dirs.clone(), true);
    click(&mut harness, "User Interface");
    click(&mut harness, "Use system title bar");
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().outcomes,
        [SettingsOutcome::Applied { restart: true }]
    );
    let (reloaded, _) = SettingsManager::open(dirs);
    assert!(reloaded.config().ui.use_system_title_bar);
}

#[test]
fn test_apply_keeps_changes_made_while_open() {
    let dirs = scratch("test_apply_keeps_changes_made_while_open");
    let mut harness = harness(dirs.clone(), true);

    // Settings the window does not edit change elsewhere while it is open.
    let mut config = harness.state().settings.config().clone();
    config.ui.tools_manager_search = "endmill".to_string();
    config.connection.port = "/dev/ttyUSB3".to_string();
    harness
        .state_mut()
        .settings
        .apply(config)
        .expect("save unedited fields");

    choose(&mut harness, "Measurement System", "Imperial");
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().outcomes,
        [SettingsOutcome::Applied { restart: false }]
    );

    let (reloaded, problem) = SettingsManager::open(dirs);
    assert!(problem.is_none(), "{problem:?}");
    let config = reloaded.config();
    assert_eq!(config.ui.tools_manager_search, "endmill");
    assert_eq!(config.connection.port, "/dev/ttyUSB3");
    assert_eq!(config.ui.measurement_system, MeasurementSystem::Imperial);
}

#[test]
fn test_clearing_default_directory_saves_none() {
    let dirs = scratch("test_clearing_default_directory_saves_none");
    let mut harness = harness(dirs.clone(), true);
    assert_ne!(
        harness
            .state()
            .settings
            .config()
            .file_processing
            .output_directory,
        PathBuf::new(),
        "starts with a default directory"
    );
    harness.get_by_label("Default Directory").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.key_press(egui::Key::Backspace);
    harness.run();
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().outcomes,
        [SettingsOutcome::Applied { restart: false }]
    );

    let (reloaded, _) = SettingsManager::open(dirs);
    assert_eq!(
        reloaded.config().file_processing.output_directory,
        PathBuf::new()
    );
}

/// Every field the window edits survives Apply and a reload. A widget added without a
/// matching line in `copy_edited` fails here once its field is added below.
#[test]
fn test_every_edited_field_persists() {
    let dirs = scratch("test_every_edited_field_persists");
    let mut harness = harness(dirs.clone(), true);
    {
        let draft = harness
            .state_mut()
            .window
            .draft_mut()
            .expect("window is open");
        let ui = &mut draft.config.ui;
        ui.measurement_system = MeasurementSystem::Imperial;
        ui.feed_rate_units = FeedRateUnits::InPerSec;
        ui.theme = Theme::Dark;
        ui.language = "it".to_string();
        ui.startup_tab = StartupTab::Materials;
        ui.show_about_on_startup = !ui.show_about_on_startup;
        ui.grid_major_line_width = 3.25;
        ui.grid_minor_line_width = 0.75;
        ui.enable_stock_removal_3d = !ui.enable_stock_removal_3d;
        ui.enable_stl_import = !ui.enable_stl_import;
        ui.use_system_title_bar = !ui.use_system_title_bar;
        let machine = &mut draft.config.machine;
        machine.jog_increment = 2.5;
        machine.jog_feed_rate = 1234.0;
        machine.x_limit = 111.0;
        machine.y_limit = 222.0;
        machine.z_limit = 33.0;
        let file = &mut draft.config.file_processing;
        file.preserve_comments = !file.preserve_comments;
        file.arc_segment_length = 0.25;
        file.max_line_length = 77;
        draft.directory = "/work/gcode".to_string();
    }
    let expected = {
        let draft = harness.state_mut().window.draft_mut().expect("open");
        (draft.config.clone(), draft.directory.clone())
    };
    click(&mut harness, "Apply");
    assert_eq!(
        harness.state().outcomes,
        [SettingsOutcome::Applied { restart: true }]
    );

    let (reloaded, problem) = SettingsManager::open(dirs);
    assert!(problem.is_none(), "{problem:?}");
    let (config, (want, directory)) = (reloaded.config(), expected);
    assert_eq!(config.ui.measurement_system, want.ui.measurement_system);
    assert_eq!(config.ui.feed_rate_units, want.ui.feed_rate_units);
    assert_eq!(config.ui.theme, want.ui.theme);
    assert_eq!(config.ui.language, want.ui.language);
    assert_eq!(config.ui.startup_tab, want.ui.startup_tab);
    assert_eq!(
        config.ui.show_about_on_startup,
        want.ui.show_about_on_startup
    );
    assert_eq!(
        config.ui.grid_major_line_width,
        want.ui.grid_major_line_width
    );
    assert_eq!(
        config.ui.grid_minor_line_width,
        want.ui.grid_minor_line_width
    );
    assert_eq!(
        config.ui.enable_stock_removal_3d,
        want.ui.enable_stock_removal_3d
    );
    assert_eq!(config.ui.enable_stl_import, want.ui.enable_stl_import);
    assert_eq!(config.ui.use_system_title_bar, want.ui.use_system_title_bar);
    assert_eq!(config.machine.jog_increment, want.machine.jog_increment);
    assert_eq!(config.machine.jog_feed_rate, want.machine.jog_feed_rate);
    assert_eq!(config.machine.x_limit, want.machine.x_limit);
    assert_eq!(config.machine.y_limit, want.machine.y_limit);
    assert_eq!(config.machine.z_limit, want.machine.z_limit);
    assert_eq!(
        config.file_processing.preserve_comments,
        want.file_processing.preserve_comments
    );
    assert_eq!(
        config.file_processing.arc_segment_length,
        want.file_processing.arc_segment_length
    );
    assert_eq!(
        config.file_processing.max_line_length,
        want.file_processing.max_line_length
    );
    assert_eq!(
        config.file_processing.output_directory,
        PathBuf::from(directory)
    );
}
