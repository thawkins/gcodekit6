//! Single integration-test binary for `gcodekit6-settings`.
//!
//! Each test file is included as a child module, so the crate links one test
//! binary instead of one per file. Run one file with
//! `cargo nextest run -p gcodekit6-settings -E 'test({module}::)'`.

/// Binary-wide lock for tests that touch process-global state.
pub fn global_env_mutex() -> &'static std::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
}

/// Takes [`global_env_mutex`], recovering it if a previous holder panicked.
pub fn global_env_lock() -> std::sync::MutexGuard<'static, ()> {
    global_env_mutex()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[path = "config_regression_tests.rs"]
mod config_regression_tests;
#[path = "test_settings_dropped_keys.rs"]
mod test_settings_dropped_keys;
#[path = "test_settings_keyboard_shortcuts.rs"]
mod test_settings_keyboard_shortcuts;
#[path = "test_settings_legacy_jog.rs"]
mod test_settings_legacy_jog;
#[path = "test_settings_manager_store.rs"]
mod test_settings_manager_store;
#[path = "test_settings_migrate.rs"]
mod test_settings_migrate;
#[path = "test_settings_rename.rs"]
mod test_settings_rename;
#[path = "test_settings_startup_tab.rs"]
mod test_settings_startup_tab;
