//! The app's side of the Device Config (firmware settings) and Device Manager pages and the
//! Device Info panel: the machine events handed to them, drawing them, the Save / Load file
//! dialogs Firmware Settings asks for ([`crate::windows::FirmwareSettingsWindow::save_to`],
//! [`crate::windows::FirmwareSettingsWindow::load_from`]), and what passes between Firmware
//! Settings and the device profiles (the active profile's controller, a retrieved dump kept
//! in it, Sync from Device), the active device given to the CAM tools, and the startup
//! "Choose a device profile" prompt.
//!
//! Dependencies: `gcodekit6-devicedb` (profiles), and the app's dialogs, machine and
//! windows.

use super::GcodeKitApp;
use crate::dialogs::{Asked, DialogAnswer, FilePurpose};
use crate::machine::lock;
use crate::windows::firmware_settings::{EXPORT_FILE_NAME, FileRequest};
use crate::windows::{DeviceInfoPanel, DeviceManagerWindow, FirmwareSettingsWindow};
use crate::workspace::Page;
use gcodekit6_app::UnsavedChangesChoice;
use gcodekit6_app::machine::MachineEvent;
use gcodekit6_devicedb::DeviceProfile;

/// Width of the Device Config page's Device Info panel (320 px).
const DEVICE_INFO_WIDTH: f32 = 320.0;

/// A button of the startup "Choose a device profile" prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptChoice {
    SetActive,
    OpenDeviceManager,
    NotNow,
}

impl GcodeKitApp {
    /// The Device Config page's firmware settings.
    pub fn firmware_settings(&self) -> &FirmwareSettingsWindow {
        &self.managers.firmware_settings
    }

    /// The Device Config page's firmware settings, to feed them events directly (tests).
    pub fn firmware_settings_mut(&mut self) -> &mut FirmwareSettingsWindow {
        &mut self.managers.firmware_settings
    }

    /// The Device Info panel (the left column of the Device Config page).
    pub fn device_info(&self) -> &DeviceInfoPanel {
        &self.managers.device_info
    }

    /// The Device Manager page.
    pub fn device_manager(&self) -> &DeviceManagerWindow {
        &self.managers.device_manager
    }

    /// The active device profile, if one is set.
    pub fn active_device(&self) -> Option<DeviceProfile> {
        self.managers.device_manager.active_profile()
    }

    /// Hands the machine events no observer has seen yet to the pages and windows, shown or
    /// not, and
    /// keeps a retrieved dump in the profile of the machine it came from.
    pub(super) fn machine_windows_events(&mut self, events: &[MachineEvent]) {
        let tr = &self.state.translator;
        self.managers.firmware_settings.machine_events(events, tr);
        self.managers.device_info.machine_events(events, tr);
        if let Some(dump) = self.managers.firmware_settings.take_dump_for_profile() {
            let connection = lock(self.state.machine.controller())
                .last_connection()
                .cloned();
            let tr = &self.state.translator;
            match self
                .managers
                .device_manager
                .store_dump(&dump, connection.as_ref())
            {
                Some(name) => {
                    let title = tr.tr(n_!("Settings stored in device profile:"));
                    self.managers
                        .firmware_settings
                        .note(&format!("{title} {name}"), false);
                }
                None => {
                    let text = n_!(
                        "Settings not stored in a device profile: no profile matches the connected port."
                    );
                    self.managers.firmware_settings.note(&tr.tr(text), true);
                }
            }
            self.sync_active_device();
        }
    }

    /// Acts on the quit flow's question about an unsaved device profile: Save saves it and
    /// goes on quitting (a refused save stops the quit and shows the page with the reason),
    /// Discard goes on without it, Cancel stops the quit and shows the page.
    pub(super) fn device_quit_answer(&mut self, choice: UnsavedChangesChoice) {
        let tr = &self.state.translator;
        match choice {
            UnsavedChangesChoice::Save => {
                let job_running = self.state.job_running();
                let saved = self.managers.device_manager.save_for_quit(job_running, tr);
                self.sync_active_device();
                if saved {
                    self.continue_quit();
                } else {
                    self.show_page(Page::DeviceManager);
                    self.cancel_quit();
                }
            }
            UnsavedChangesChoice::Discard => {
                self.flows.quit.discarded_device = true;
                self.continue_quit();
            }
            UnsavedChangesChoice::Cancel => {
                self.show_page(Page::DeviceManager);
                self.cancel_quit();
            }
        }
    }

    /// Closes the startup "Choose a device profile" prompt without an answer, as Not now
    /// does (tests whose page it would cover).
    #[doc(hidden)]
    pub fn dismiss_profile_prompt(&mut self) {
        self.profile_prompt = None;
    }

    /// The startup "Choose a device profile" prompt, while it is up: Set Active makes the
    /// chosen profile active (as the Device Manager's Set Active does), Open Device Manager
    /// shows that page, and Not now (or Escape, or a click outside) closes it for this run.
    pub(super) fn show_profile_prompt(&mut self, ctx: &egui::Context) {
        let Some(selected) = self.profile_prompt.as_mut() else {
            return;
        };
        let tr = &self.state.translator;
        let profiles = self.managers.device_manager.profiles();
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::unique("gcodekit6-profile-prompt")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            crate::theme::section_heading(ui, &tr.tr(n_!("Choose a device profile")));
            let text = n_!(
                "No device profile was active, so the first one was made active. Choose the profile for your machine, or open the Device Manager to create or edit one."
            );
            ui.add(egui::Label::new(tr.tr(text)).wrap());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = ui.label(tr.tr(n_!("Device:")));
                let shown = profiles
                    .iter()
                    .find(|p| &p.id == selected)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("gcodekit6-profile-prompt-device")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for profile in &profiles {
                            ui.selectable_value(selected, profile.id.clone(), &profile.name);
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: Set Active ends up rightmost.
                if ui.button(tr.tr(n_!("Set Active"))).clicked() {
                    choice = Some(PromptChoice::SetActive);
                }
                if ui.button(tr.tr(n_!("Open Device Manager"))).clicked() {
                    choice = Some(PromptChoice::OpenDeviceManager);
                }
                if ui.button(tr.tr(n_!("Not now"))).clicked() {
                    choice = Some(PromptChoice::NotNow);
                }
            });
        });
        let dismissed = modal.should_close();
        match choice {
            Some(PromptChoice::SetActive) => {
                let id = selected.clone();
                let job_running = self.state.job_running();
                let tr = &self.state.translator;
                self.managers
                    .device_manager
                    .set_active_profile(&id, job_running, tr);
                self.sync_active_device();
                self.profile_prompt = None;
            }
            Some(PromptChoice::OpenDeviceManager) => {
                self.profile_prompt = None;
                self.show_page(Page::DeviceManager);
            }
            Some(PromptChoice::NotNow) => self.profile_prompt = None,
            None if dismissed => self.profile_prompt = None,
            None => {}
        }
    }

    /// Copies an older settings file's jog step, jog feed and X/Y/Z travel into the active
    /// profile, into the fields that still hold the defaults, then records the move in the
    /// settings so it happens once. Waits for the startup profile prompt to be answered; runs
    /// at most once per run.
    pub(super) fn move_legacy_jog(&mut self) {
        if self.legacy_jog_checked || self.profile_prompt.is_some() {
            return;
        }
        self.legacy_jog_checked = true;
        let machine = &self.state.settings.config().machine;
        if machine.legacy_jog_moved || machine.legacy.is_empty() {
            return;
        }
        let Some(mut profile) = self.managers.device_manager.active_profile() else {
            return;
        };
        let old = machine.legacy.clone();
        let travel = [old.x_limit, old.y_limit, old.z_limit];
        if profile.adopt_legacy_jog(old.jog_increment, old.jog_feed_rate, travel) {
            let tr = &self.state.translator;
            self.managers.device_manager.save_changed(profile, tr);
        }
        let mut config = self.state.settings.config().clone();
        config.machine.legacy_jog_moved = true;
        if let Err(error) = self.state.settings.apply(config) {
            tracing::warn!(%error, "old jog values moved, but the settings were not saved");
        }
    }

    /// Gives the CAM tools the active device again once it changed.
    fn sync_active_device(&mut self) {
        if self.managers.device_manager.take_changed() {
            let profile = self.managers.device_manager.active_profile();
            self.workspace.set_device(profile.as_ref());
            self.cam_tools.borrow_mut().speeds_feeds_mut().device = profile;
        }
    }

    /// The active device profile's controller type, if a profile is active.
    fn profile_controller(&self) -> Option<gcodekit6_devicedb::ControllerType> {
        self.managers
            .device_manager
            .active_profile()
            .map(|p| p.controller_type)
    }

    /// Runs the firmware settings' reads and writes; called once every frame, before the
    /// page is drawn, whatever page is shown.
    pub(super) fn update_firmware_settings(&mut self, ctx: &egui::Context) {
        let controller = self.profile_controller();
        self.managers.firmware_settings.update(
            ctx,
            self.managers.device_info.identity(),
            controller,
            &self.state.translator,
        );
    }

    /// Draws the Device Config page into `ui`: the Device Info panel
    /// on the left, the firmware settings on the right.
    pub(super) fn show_firmware_settings(&mut self, ui: &mut egui::Ui) {
        let controller = self.profile_controller();
        let tr = &self.state.translator;
        ui.horizontal_top(|ui| {
            let size = egui::vec2(DEVICE_INFO_WIDTH, ui.available_height());
            ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                self.managers.device_info.show(ui, &self.state.machine, tr);
            });
            ui.separator();
            ui.add_space(6.0);
            ui.vertical(|ui| {
                self.managers.firmware_settings.show(
                    ui,
                    &self.state.machine,
                    self.managers.device_info.identity(),
                    controller,
                    tr,
                );
            });
        });
    }

    /// Runs the Device Info panel's writes, takes Sync from Device and shows the file dialog
    /// Firmware Settings asked for.
    pub(super) fn show_machine_windows(&mut self, ctx: &egui::Context) {
        let tr = &self.state.translator;
        self.managers.device_info.update(ctx, tr);
        if self.managers.device_manager.take_sync_request() {
            let reported = self.managers.firmware_settings.reported_values();
            let connected = self.state.machine.status().connected;
            self.managers
                .device_manager
                .sync_from(&reported, connected, tr);
        }
        self.move_legacy_jog();
        self.sync_active_device();
        match self.managers.firmware_settings.take_file_request() {
            Some(FileRequest::Save) => self.dialogs.save_file_named(
                FilePurpose::ExportFirmwareSettings,
                &FilePurpose::ExportFirmwareSettings.filters(),
                EXPORT_FILE_NAME,
            ),
            Some(FileRequest::Load) => self.dialogs.open_file(
                FilePurpose::ImportFirmwareSettings,
                &FilePurpose::ImportFirmwareSettings.filters(),
            ),
            None => {}
        }
    }

    /// Hands a Firmware Settings file dialog's answer to the window.
    ///
    /// # Returns
    /// Whether the answer was one of its dialogs'.
    pub(super) fn handle_firmware_settings_answer(&mut self, answer: &DialogAnswer) -> bool {
        let tr = &self.state.translator;
        match answer {
            DialogAnswer::File {
                purpose: FilePurpose::ExportFirmwareSettings,
                path,
            } => self.managers.firmware_settings.save_to(path, tr),
            DialogAnswer::File {
                purpose: FilePurpose::ImportFirmwareSettings,
                path,
            } => self.managers.firmware_settings.load_from(path, tr),
            DialogAnswer::Cancelled {
                purpose: FilePurpose::ExportFirmwareSettings | FilePurpose::ImportFirmwareSettings,
            } => {}
            DialogAnswer::Unavailable {
                asked:
                    Asked::File(
                        FilePurpose::ExportFirmwareSettings | FilePurpose::ImportFirmwareSettings,
                    ),
                reason,
            } => tracing::warn!(%reason, "firmware settings file dialog unavailable"),
            _ => return false,
        }
        true
    }
}
