use crate::audio_mac::{AudioBackend, MonitorDspParams};
use crate::dsp::{EQ_BAND_LABELS, FACTORY_EQ_PRESETS};
use crate::model::{
    AppBadgeKind, AppModel, AudioSourceChannel, BalanceConfig, DeviceIconKind, EffectItem,
    HeadphoneEqConfig, MonitorToneKind, OutputGroup, TenBandEqConfig, TimedMuteState,
    VolumeOverdriveConfig,
};
use crate::theme::{apply_egui_style, Palette};
use crate::widgets::{
    a11y_button, a11y_toggle, remove_button,
    balance_slider, capsule_switch, compact_options_button, compact_timed_mute_button,
    draw_app_badge, draw_chevron_circle, draw_device_icon, draw_eq_sparkline, draw_gear_icon,
    draw_level_meter, draw_monitor_icon, draw_pin_icon, draw_resize_toggle_icon, draw_star,
    draw_system_channel_icon, fx_disclosure_button, magic_boost_button, mute_button,
    pill_badge_button, pill_button, pill_dropdown_button, vertical_eq_fader, volume_slider,
};
#[path = "devices_window.rs"]
mod devices_window;
#[path = "settings_window.rs"]
pub(crate) mod settings_window;
#[path = "permissions_window.rs"]
mod permissions_window;
pub(crate) use settings_window::SettingsPage;
use devices_window::DevicesPage;
use crate::widgets::a11y;
use std::collections::HashMap;

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText,
    Sense, Stroke, Ui, Vec2,
};

pub struct SoundControlApp {
    pub model: AppModel,
    devices_page: DevicesPage,
    devices_input_tab: bool,
    devices_window_focused: bool,
    pub settings_page: SettingsPage,
    settings_window_focused: bool,
    permissions_window_focused: bool,
    /// Last time the Output device menu was open; it lists nearby devices too.
    nearby_wanted_at: Option<std::time::Instant>,
    nearby: permissions_window::Nearby,
    nearby_slot: std::sync::Arc<std::sync::Mutex<Option<permissions_window::Nearby>>>,
    nearby_busy: bool,
    nearby_at: Option<std::time::Instant>,
    connect_slot: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    /// `--screenshot … --permissions`: draw the Permissions window's content instead of the panel.
    pub permissions_screenshot: bool,
    update_checking: bool,
    update_manual: bool,
    update_slot: std::sync::Arc<std::sync::Mutex<Option<crate::updates::UpdateResult>>>,
    update_result: Option<crate::updates::UpdateResult>,
    #[cfg(target_os = "macos")]
    icon_textures: std::collections::HashMap<crate::model::MenuIcon, egui::TextureHandle>,
    /// `--screenshot … --settings`: draw the Settings window's content instead of the panel.
    pub settings_screenshot: bool,
    /// `--screenshot … --devices`: draw the Audio Devices window's content instead of the panel.
    pub devices_screenshot: bool,
    pub backend: AudioBackend,
    pub frame_count: u32,
    pub screenshot_path: Option<String>,
    pub screenshot_requested: bool,
    pub elapsed: f32,
    last_style: Option<(bool, crate::model::AccentChoice)>,
    initial_sized: bool,
    /// Runs as a borderless panel under a menu bar icon instead of a normal window.
    pub menubar_mode: bool,
    #[cfg(target_os = "macos")]
    pub menubar: Option<crate::menubar::MenuBar>,
    panel_visible: bool,
    panel_hidden_at: Option<std::time::Instant>,
    panel_had_focus: bool,
    panel_shown_at: Option<std::time::Instant>,
    /// Where the user dragged the menu bar panel; it reopens there instead of under the icon.
    panel_moved_to: Option<egui::Pos2>,
    frames: u32,
    /// Apps CoreAudio reports as playing right now, refreshed while the window is on screen.
    playing_apps: Vec<String>,
    playing_checked: Option<std::time::Instant>,
    /// Mute state macOS last confirmed or was sent, per system channel.
    applied_mute: [bool; 3],
    /// Alert volume read off the UI thread (osascript is slow); applied on the next sync.
    /// Finished background read of the system (devices, volumes, playing apps); applied on the UI thread.
    system_read: std::sync::Arc<std::sync::Mutex<Option<SystemRead>>>,
    system_read_busy: bool,
    /// Set by CoreAudio listeners when a volume, mute or default device changes elsewhere.
    system_dirty: std::sync::Arc<std::sync::atomic::AtomicBool>,
    watching_system: bool,
    /// Last time this app changed a volume, mute or device; older system reads are dropped.
    local_change_at: std::time::Instant,
    #[cfg(target_os = "macos")]
    tap: Option<crate::audio_tap::SystemTap>,
    #[cfg(target_os = "macos")]
    tap_shared: std::sync::Arc<std::sync::Mutex<crate::audio_tap::TapShared>>,
    #[cfg(target_os = "macos")]
    tap_heard_at: std::time::Instant,
    /// Another app that routes Mac audio: two of them mute each other, so the tap waits.
    other_router: Option<String>,
    /// Open Audio Unit effects by `AudioUnitConfig::id`; `au_failed` holds why one couldn't open.
    au_live: HashMap<u64, crate::audio_units::AuHandle>,
    au_failed: HashMap<u64, String>,
    /// Removed units wait here before closing, so the audio thread drops its copy first.
    au_closing: Vec<(std::time::Instant, crate::audio_units::AuHandle)>,
    /// Installed effects for the Add Effect menu, read on first use.
    au_list: Option<Vec<crate::audio_units::AuInfo>>,
    /// The window gradient as a 1×3 texture, rebuilt when the palette's colors change.
    bg_tex: Option<((Color32, Color32), egui::TextureHandle)>,
    /// Plugin windows that were opened, by effect id; dropped (closed) with their unit.
    au_windows: HashMap<u64, crate::audio_units::AuWindow>,
    /// A tap being built on a worker thread: macOS can stall the start for as long as its
    /// permission dialog is open, and the UI must not freeze meanwhile.
    #[cfg(target_os = "macos")]
    tap_starting: Option<(std::sync::mpsc::Receiver<Result<crate::audio_tap::SystemTap, String>>, std::time::Instant)>,
    tap_start_slow_told: bool,
    /// Quit was asked while app rows are turned down: the panel asks first.
    quit_warning: bool,
    #[cfg(target_os = "macos")]
    volume_keys: Option<std::sync::mpsc::Receiver<crate::volume_keys::VolumeKey>>,
    /// Show the volume HUD until then (Super Volume Keys).
    hud_until: Option<std::time::Instant>,
    /// Input mute as last seen, to play the mic sound on a change from any source.
    mic_was_muted: Option<bool>,
    quit_confirmed: bool,
    other_router_checked: Option<std::time::Instant>,
    /// Max levels since the last status write (`write_status`).
    status_peaks: (f32, f32),
    status_written: Option<std::time::Instant>,
    /// Apps with CoreAudio process objects, from the last system read.
    audio_apps: Vec<crate::audio_mac::AudioApp>,
    /// Apps whose row the user changed: they keep their own tap until they quit, so moving a
    /// slider back to 100 % doesn't rebuild the taps again.
    tapped_apps: Vec<String>,
    last_size: Option<Vec2>,
    measured_h: Option<f32>,
    /// App icons by app name; None when macOS had none (the generic badge is drawn instead).
    app_icons: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    /// state.json as last written, and when it was last compared: saved at most once a second.
    last_saved: String,
    persist_checked: std::time::Instant,
}

impl SoundControlApp {
    pub fn new(screenshot_path: Option<String>) -> Self {
        let dry_run = screenshot_path.is_some();
        Self::build(screenshot_path, dry_run)
    }

    /// No audio thread and no CoreAudio writes: for headless UI tests.
    #[cfg(test)]
    pub fn for_tests() -> Self {
        Self::build(None, true)
    }

    fn build(screenshot_path: Option<String>, dry_run: bool) -> Self {
        let backend = AudioBackend::new(!dry_run);
        let devices = backend.enumerate_devices();
        let running_apps = backend.discover_running_apps();

        let model = AppModel::new(devices, running_apps, dry_run);

        let mut app = Self {
            model,
            backend,
            frame_count: 0,
            screenshot_path,
            screenshot_requested: false,
            elapsed: 0.0,
            last_style: None,
            initial_sized: false,
            menubar_mode: false,
            #[cfg(target_os = "macos")]
            menubar: None,
            panel_visible: false,
            panel_hidden_at: None,
            panel_had_focus: false,
            panel_shown_at: None,
            panel_moved_to: None,
            frames: 0,
            playing_apps: Vec::new(),
            playing_checked: None,
            applied_mute: [false; 3],
            system_read: Default::default(),
            system_read_busy: false,
            system_dirty: Default::default(),
            watching_system: false,
            local_change_at: std::time::Instant::now(),
            #[cfg(target_os = "macos")]
            tap: None,
            #[cfg(target_os = "macos")]
            tap_shared: Default::default(),
            #[cfg(target_os = "macos")]
            tap_heard_at: std::time::Instant::now(),
            other_router: None,
            au_live: HashMap::new(),
            au_failed: HashMap::new(),
            au_closing: Vec::new(),
            au_list: None,
            bg_tex: None,
            au_windows: HashMap::new(),
            #[cfg(target_os = "macos")]
            tap_starting: None,
            tap_start_slow_told: false,
            quit_warning: false,
            #[cfg(target_os = "macos")]
            volume_keys: None,
            hud_until: None,
            mic_was_muted: None,
            quit_confirmed: false,
            other_router_checked: None,
            status_peaks: (0.0, 0.0),
            status_written: None,
            audio_apps: Vec::new(),
            tapped_apps: Vec::new(),
            last_size: None,
            measured_h: None,
            app_icons: Default::default(),
            last_saved: String::new(),
            persist_checked: std::time::Instant::now(),
            devices_page: DevicesPage::default(),
            devices_input_tab: false,
            devices_window_focused: false,
            settings_page: SettingsPage::default(),
            settings_window_focused: false,
            permissions_window_focused: false,
            nearby_wanted_at: None,
            nearby: Default::default(),
            nearby_slot: Default::default(),
            nearby_busy: false,
            nearby_at: None,
            connect_slot: Default::default(),
            permissions_screenshot: false,
            update_checking: false,
            update_manual: false,
            update_slot: Default::default(),
            update_result: None,
            #[cfg(target_os = "macos")]
            icon_textures: Default::default(),
            settings_screenshot: false,
            devices_screenshot: false,
        };
        // Reading changes nothing, so screenshots show the real values too.
        app.sync_from_system(SystemRead::now(true));
        app.applied_mute = std::array::from_fn(|i| app.model.system_channels[i].muted);
        app
    }

    /// Re-read devices, defaults, volume and mute from macOS, so changes made elsewhere
    /// (keyboard volume keys, Control Center, plugging headphones) show up in the panel.
    fn sync_from_system(&mut self, r: SystemRead) {
        let mut over_cap = None;
        let before: Vec<String> = self.model.devices.iter().map(|d| d.uid.clone()).collect();
        self.model.devices = r.devices;
        self.playing_apps = r.apps.iter().filter(|a| a.playing).map(|a| a.name.clone()).collect();
        self.sync_app_rows(&r.apps);
        self.audio_apps = r.apps;
        let (def_out, def_in, def_sfx) = r.defaults;
        for (i, name) in [def_out, def_in, def_sfx].into_iter().enumerate() {
            let Some(dev) = name.and_then(|n| self.model.devices.iter().find(|d| d.name == n)) else { continue };
            let ch = &mut self.model.system_channels[i];
            ch.device_name = dev.name.clone();
            ch.device_icon = dev.icon;
            if i < 2 {
                // Sound Effects has its own alert volume, not the device's.
                ch.volume = dev.volume;
                let cap = self.model.device_prefs.max_volume(&dev.uid);
                if i == 0 && dev.volume > cap + 0.005 {
                    // Raised past its Max Volume elsewhere (volume keys, another app): bring it back down.
                    ch.volume = cap;
                    over_cap = Some((dev.id, cap));
                }
                if ch.timed_mute.is_none() {
                    ch.muted = dev.muted;
                    self.applied_mute[i] = dev.muted;
                }
            }
        }
        if let Some(v) = r.alert {
            self.model.system_channels[2].volume = v;
        }
        if let Some((id, cap)) = over_cap {
            self.model.toast(format!("Maximum Volume Enforced: {}% (Audio Devices)", (cap * 100.0).round()));
            self.local_change_at = std::time::Instant::now();
            self.backend.set_device_volume(id, false, cap, self.model.screenshot_mode);
        }
        if !before.is_empty() {
            self.switch_to_preferred(&before);
        }
    }

    /// A device that just connected and ranks above the current one in Preferred Device Order becomes the default.
    fn switch_to_preferred(&mut self, before: &[String]) {
        for (idx, input) in [(0usize, false), (1, true)] {
            let order = if input { &self.model.device_prefs.preferred_inputs } else { &self.model.device_prefs.preferred_outputs };
            let devs = &self.model.devices;
            let appeared: Vec<&str> = devs
                .iter()
                .filter(|d| (if input { d.is_input } else { d.is_output }) && !before.contains(&d.uid))
                .map(|d| d.uid.as_str())
                .collect();
            let current = devs.iter().find(|d| d.name == self.model.system_channels[idx].device_name).map_or("", |d| d.uid.as_str());
            let Some(uid) = crate::model::DevicePrefs::pick_on_connect(order, &appeared, current) else { continue };
            let Some(dev) = devs.iter().find(|d| d.uid == uid).cloned() else { continue };
            let ch = &mut self.model.system_channels[idx];
            self.local_change_at = std::time::Instant::now();
            self.backend.set_default_device(&ch.id, dev.id, self.model.screenshot_mode);
            ch.device_name = dev.name.clone();
            ch.device_icon = dev.icon;
            let label = self.model.device_prefs.label(&dev).to_string();
            self.model.toast(format!("Switched to {label}"));
        }
    }

    /// Send mute changes from any source (mute button, Timed Mute, its expiry) to macOS once.
    fn push_mute_changes(&mut self) {
        let dry_run = self.model.screenshot_mode;
        for i in 0..3 {
            let ch = &self.model.system_channels[i];
            if ch.muted == self.applied_mute[i] {
                continue;
            }
            self.applied_mute[i] = ch.muted;
            self.local_change_at = std::time::Instant::now();
            if i == 2 {
                // macOS has no Sound Effects mute: silence alerts by setting their volume to 0.
                self.backend.set_alert_volume(if ch.muted { 0.0 } else { ch.volume }, dry_run);
            } else if let Some(d) = self.model.devices.iter().find(|d| d.name == ch.device_name) {
                self.backend.set_system_mute(&ch.id, d.id, ch.muted, dry_run);
            }
        }
    }

    fn tick_meters_and_timers(&mut self, dt: f32) {
        self.elapsed += dt;

        // Tick timed mutes
        for ch in self
            .model
            .system_channels
            .iter_mut()
            .chain(self.model.app_channels.iter_mut())
        {
            if let Some(tm) = &mut ch.timed_mute {
                tm.remaining_secs -= dt;
                if tm.remaining_secs <= 0.0 {
                    ch.timed_mute = None;
                    ch.muted = false;
                }
            }
        }

        // Tick toast
        if let Some((_, ttl)) = &mut self.model.status_toast {
            *ttl -= dt;
            if *ttl <= 0.0 {
                self.model.status_toast = None;
            }
        }

        // Pull live audio monitor levels if active
        let (mut live_l, mut live_r) = if let Ok(g) = self.backend.monitor.lock() {
            (g.live_peak_l, g.live_peak_r)
        } else {
            (0.0, 0.0)
        };
        #[cfg(target_os = "macos")]
        if self.tap.is_some() {
            if let Ok(g) = self.tap_shared.lock() {
                (live_l, live_r) = (live_l.max(g.peak_l), live_r.max(g.peak_r));
            }
        }

        // Update meters smoothly: perceptual curve + 20 dB/s falloff
        // Only the test-tone monitor gives a real level; everything else reads silent instead of a simulated wave.
        #[cfg(target_os = "macos")]
        let app_levels: Vec<(String, (f32, f32))> = match (&self.tap, self.tap_shared.lock()) {
            (Some(t), Ok(g)) => t.apps.iter().map(|a| a.name.clone()).zip(g.app_peaks.iter().copied()).collect(),
            _ => vec![],
        };
        #[cfg(not(target_os = "macos"))]
        let app_levels: Vec<(String, (f32, f32))> = vec![];
        for ch in self.model.app_channels.iter_mut() {
            let (l, r) = app_levels.iter().find(|(n, _)| *n == ch.name).map_or((0.0, 0.0), |x| x.1);
            ch.meter.update(l, r, dt);
        }
        if self.output_level_is_real() && !self.model.system_channels[0].muted {
            self.model.system_channels[0].meter.update(live_l, live_r, dt);
        } else {
            self.model.system_channels[0].meter.update(0.0, 0.0, dt);
        }
        self.model.system_channels[1].meter.update(0.0, 0.0, dt);
        self.model.system_channels[2].meter.update(0.0, 0.0, dt);

        // Push current DSP chain to live audio monitor if enabled
        self.sync_audio_units();
        self.sync_live_monitor_params();
        #[cfg(target_os = "macos")]
        {
            self.manage_tap();
            // Peaks are max-held by the audio thread; clear them once this frame has used them.
            if let Ok(mut g) = self.tap_shared.lock() {
                self.status_peaks = (self.status_peaks.0.max(g.peak_in), self.status_peaks.1.max(g.peak_l.max(g.peak_r)));
                (g.peak_in, g.peak_l, g.peak_r) = (0.0, 0.0, 0.0);
                g.app_peaks.iter_mut().for_each(|p| *p = (0.0, 0.0));
            }
            self.write_status();
        }
    }

    /// Quit: drop the system tap first so it fades out (70 ms) and quitting never clicks. State is saved on every change.
    fn quit(&mut self) {
        if !self.quit_confirmed && !self.quit_jumps().is_empty() {
            self.quit_warning = true; // the panel shows "Quit Anyway"
            return;
        }
        self.tap = None;
        std::process::exit(0);
    }

    /// App rows turned down or muted that will play at full volume once SoundControl quits.
    fn quit_jumps(&self) -> Vec<String> {
        if self.tap.is_none() {
            return vec![];
        }
        self.model.app_channels.iter().filter(|c| c.muted || c.volume < 0.7).map(|c| c.name.clone()).collect()
    }

    /// Drop a .app on the panel: it becomes a favorite row (shown even before it plays).
    fn add_dropped_apps(&mut self, ctx: &egui::Context) {
        let names: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| dropped_app_name(f.path.as_deref()?)).collect());
        for name in names {
            if let Some(c) = self.model.app_channels.iter_mut().find(|c| c.name == name) {
                c.favorite = true;
            } else {
                let mut row = new_app_row(&name, false);
                row.favorite = true;
                self.model.app_channels.push(row);
            }
            self.model.toast(format!("{name} added to Applications"));
        }
    }

    /// Show one of the panel's own pages (Settings or Output Groups) in place of the rows.
    fn open_panel_page(&mut self, page: Page) {
        // Settings is its own window; the panel keeps showing the rows.
        if page == Page::Settings {
            self.model.show_settings = true;
            return;
        }
        self.model.show_output_groups_modal = page == Page::OutputGroups;
        self.model.open_hpeq_browser = None;
    }

    fn open_audio_devices(&mut self, ctx: &egui::Context) {
        self.model.show_audio_devices = true;
        ctx.request_repaint();
    }

    /// Create the output group's multi-output device and make it the row's device (Output or Sound Effects).
    fn use_output_group(&mut self, channel_id: &str, name: &str) {
        let Some(group) = self.model.output_groups.iter().find(|g| g.name == name).cloned() else { return };
        let members: Vec<u32> = group
            .device_names
            .iter()
            .filter_map(|n| self.model.devices.iter().find(|d| d.is_output && &d.name == n).map(|d| d.id))
            .collect();
        #[cfg(target_os = "macos")]
        let made = if self.model.screenshot_mode { Ok(0) } else { crate::audio_tap::create_output_group(name, &members) };
        #[cfg(not(target_os = "macos"))]
        let made: Result<u32, String> = { let _ = members; Err("Output groups need macOS".into()) };
        match made {
            Ok(id) => {
                self.local_change_at = std::time::Instant::now();
                self.backend.set_default_device(channel_id, id, self.model.screenshot_mode);
                if let Some(ch) = self.model.system_channels.iter_mut().find(|c| c.id == channel_id) {
                    ch.device_name = name.to_string();
                    ch.device_icon = DeviceIconKind::Group;
                }
            }
            Err(e) => self.model.toast(e),
        }
    }

    /// Send the system rows' devices and volumes to macOS (after loading a Quick Config). Mute goes
    /// out on its own in `push_mute_changes`; effects reach the tap through the params sync.
    fn push_system_rows(&mut self) {
        let dry = self.model.screenshot_mode;
        self.local_change_at = std::time::Instant::now();
        let mut missing = Vec::new();
        for ch in self.model.system_channels.clone() {
            let input = ch.id == "sys_input";
            let Some(dev) = self.model.devices.iter().find(|d| d.name == ch.device_name && if input { d.is_input } else { d.is_output }) else {
                missing.push(ch.device_name.clone());
                continue;
            };
            self.backend.set_default_device(&ch.id, dev.id, dry);
            if ch.id == "sys_effects" {
                self.backend.set_alert_volume(ch.volume, dry);
            } else {
                self.backend.set_system_volume(&ch.id, dev.id, ch.volume, dry);
            }
        }
        if !missing.is_empty() {
            missing.dedup();
            self.model.toast(format!("Not connected: {}", missing.join(", ")));
        }
    }

    /// Send one system row's volume to macOS, leaving its device and the other rows alone.
    fn push_row_volume(&mut self, i: usize) {
        let dry = self.model.screenshot_mode;
        self.local_change_at = std::time::Instant::now();
        let ch = &self.model.system_channels[i];
        if ch.id == "sys_effects" {
            // Muted means alert volume 0; push_mute_changes sends the new volume on unmute.
            if !ch.muted {
                self.backend.set_alert_volume(ch.volume, dry);
            }
        } else if let Some(d) = self.model.devices.iter().find(|d| d.name == ch.device_name) {
            self.backend.set_system_volume(&ch.id, d.id, ch.volume, dry);
        }
    }

    /// Write state.json when any saved setting changed, checked at most once a second.
    fn persist_if_changed(&mut self, ctx: &egui::Context) {
        if self.model.screenshot_mode {
            return;
        }
        let since = self.persist_checked.elapsed();
        if since < std::time::Duration::from_secs(1) {
            // Come back once more, so the last change of a burst is saved even if nothing else repaints.
            ctx.request_repaint_after(std::time::Duration::from_secs(1) - since);
            return;
        }
        self.persist_checked = std::time::Instant::now();
        let json = self.model.persisted_json();
        if json != self.last_saved {
            if self.last_saved.is_empty() {
                self.last_saved = json; // first check after launch: nothing changed yet
                return;
            }
            self.model.save_persisted();
            self.last_saved = json;
        }
    }

    /// The Output meter is backed by real audio: the Monitor tone or the system tap.
    fn output_level_is_real(&self) -> bool {
        #[cfg(target_os = "macos")]
        if self.tap.is_some() {
            return true;
        }
        self.model.monitor_enabled
    }

    /// Open every row's Audio Units at the rate the tap runs (or will run) at, restore their saved
    /// values, and close the ones that were removed. Cheap when nothing changed.
    fn sync_audio_units(&mut self) {
        // Runs in screenshots and tests too: a unit only processes our own buffers, never the Mac's audio.
        #[cfg(target_os = "macos")]
        let tap_rate = self.tap.as_ref().map(|t| t.sample_rate);
        #[cfg(not(target_os = "macos"))]
        let tap_rate: Option<f64> = None;
        // shortcut: every unit opens at the main output's rate, also in a row sent to another device; open per-route rates if a redirected app's delay or filter sounds off.
        let rate = tap_rate
            .or_else(|| self.model.devices.iter().find(|d| d.name == self.model.system_channels[0].device_name).map(|d| d.sample_rate))
            .filter(|&r| r > 0.0)
            .unwrap_or(48000.0);
        let mut seen = Vec::new();
        let rows = self.model.system_channels.iter_mut().chain(self.model.app_channels.iter_mut());
        for fx in rows.flat_map(|c| c.effects.iter_mut()) {
            let EffectItem::AudioUnit(cfg) = fx else { continue };
            seen.push(cfg.id);
            if self.au_live.get(&cfg.id).is_some_and(|h| h.0.rate == rate) || self.au_failed.contains_key(&cfg.id) {
                continue;
            }
            match crate::audio_units::AuInstance::new(&cfg.info(), rate) {
                Ok(au) => {
                    if cfg.params.is_empty() {
                        cfg.params = au.params.iter().map(|p| (p.id, au.get(p.id))).collect();
                    } else {
                        for &(id, v) in &cfg.params {
                            au.set(id, v);
                        }
                    }
                    if let Some(old) = self.au_live.insert(cfg.id, crate::audio_units::AuHandle(std::sync::Arc::new(au))) {
                        self.au_windows.remove(&cfg.id); // it showed the old instance
                        self.au_closing.push((std::time::Instant::now(), old));
                    }
                }
                Err(e) => {
                    eprintln!("audio unit: {e}");
                    self.au_failed.insert(cfg.id, e);
                }
            }
        }
        let gone: Vec<u64> = self.au_live.keys().filter(|id| !seen.contains(id)).copied().collect();
        for id in gone {
            self.au_windows.remove(&id); // close before the unit goes
            if let Some(h) = self.au_live.remove(&id) {
                self.au_closing.push((std::time::Instant::now(), h));
            }
        }
        // shortcut: a removed unit closes after a fixed 2 s, trusting the audio thread has swapped params by then; track the tap's applied version if a unit ever closes while rendering.
        self.au_closing.retain(|(t, _)| t.elapsed().as_secs() < 2);
    }

    /// The Output-chain settings of one channel (effects, Magic Boost, balance, volume).
    fn channel_params(&self, ch: &AudioSourceChannel) -> MonitorDspParams {
        let mut p = MonitorDspParams {
            volume: ch.volume,
            muted: ch.muted,
            magic_boost: ch.magic_boost,
            balance: ch.balance_value(),
            ..Default::default()
        };
        for fx in &ch.effects {
            match fx {
                EffectItem::TenBandEq(cfg) if cfg.enabled => {
                    p.eq_enabled = true;
                    // Headroom: lower the input by the highest boost, so a full-scale song never
                    // clips (or hits the limiter) when bands go up. Cuts need none.
                    p.eq_preamp_db = cfg.preamp_db - eq_headroom_db(&cfg.bands_db);
                    p.eq_bands_db = cfg.bands_db;
                }
                EffectItem::HeadphoneEq(cfg) if cfg.enabled => {
                    p.hpeq_enabled = true;
                    p.hpeq_profile = self.model.headphone_profiles.iter().find(|h| h.name == cfg.profile_name).cloned();
                }
                EffectItem::AudioUnit(cfg) if cfg.enabled => p.aus.extend(self.au_live.get(&cfg.id).cloned()),
                _ => {}
            }
        }
        p
    }

    fn sync_live_monitor_params(&self) {
        // Route either the currently open EQ channel or System Output through live monitor
        let target = match self.model.open_eq_editor {
            Some((true, idx, _)) => self.model.system_channels.get(idx),
            Some((false, idx, _)) => self.model.app_channels.get(idx),
            None => self.model.system_channels.first(),
        };
        if let (Some(ch), Ok(mut guard)) = (target, self.backend.monitor.lock()) {
            guard.params = MonitorDspParams {
                enabled: self.model.monitor_enabled,
                tone_kind: self.model.monitor_tone_kind,
                ..self.channel_params(ch)
            };
        }

        #[cfg(target_os = "macos")]
        if let Some(t) = &self.tap {
            let (p, app_params) = self.tap_params(&t.apps);
            if let Ok(mut g) = self.tap_shared.lock() {
                if g.params != p || g.app_params != app_params {
                    g.params = p;
                    g.app_params = app_params;
                    g.version += 1;
                }
            }
        }
    }

    /// What the tap's chains run: the Output row (volume above 100 % only) and each tapped app's row.
    #[cfg(target_os = "macos")]
    fn tap_params(&self, apps: &[crate::audio_tap::TapApp]) -> (MonitorDspParams, Vec<MonitorDspParams>) {
        let mut p = self.channel_params(&self.model.system_channels[0]);
        // The device volume stays in hardware; the tap only adds the overdrive part above 100 %.
        p.volume = p.volume.max(1.0);
        p.muted = false; // hardware mute already silences the device
        let app_params = apps
            .iter()
            .map(|a| match self.model.app_channels.iter().find(|c| c.name == a.name) {
                Some(ch) => self.channel_params(ch),
                None => MonitorDspParams { volume: 1.0, ..Default::default() },
            })
            .collect();
        (p, app_params)
    }

    /// The app's real icon, loaded once from macOS. AppKit draws only on the main thread, so
    /// headless tests (other threads) get the generic badge.
    fn app_icon(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureId> {
        if let Some(t) = self.app_icons.get(name) {
            return t.as_ref().map(|t| t.id());
        }
        #[cfg(target_os = "macos")]
        if std::thread::current().name() == Some("main") {
            let path = self.audio_apps.iter().find(|a| a.name == name)?.path.clone();
            const PX: usize = 64; // 2× the drawn size, sharp on Retina
            let tex = crate::app_icons::icon_rgba(&path, PX).map(|px| {
                ctx.load_texture(format!("app-icon-{name}"), egui::ColorImage::from_rgba_premultiplied([PX, PX], &px), Default::default())
            });
            let id = tex.as_ref().map(|t| t.id());
            self.app_icons.insert(name.to_string(), tex);
            return id;
        }
        let _ = ctx;
        None
    }

    /// Per-app rows work through the system tap; they are live unless macOS refused it.
    fn apps_controllable(&self) -> bool {
        cfg!(target_os = "macos") && self.model.capture_works != Some(false) && !self.model.screenshot_mode
    }

    /// The Mac's audio only goes through SoundControl while something needs it: an Output effect,
    /// Magic Boost or volume above 100 %, or a changed app. Otherwise it plays directly, with no delay.
    fn needs_processing(&self, apps_tapped: bool) -> bool {
        let out = &self.model.system_channels[0];
        if self.model.settings.processing_off {
            return false;
        }
        apps_tapped || out.magic_boost || out.volume > 1.0 || out.has_audible_fx()
    }

    fn app_is_tapped(&self, name: &str) -> bool {
        #[cfg(target_os = "macos")]
        return self.tap.as_ref().is_some_and(|t| t.apps.iter().any(|a| a.name == name));
        #[cfg(not(target_os = "macos"))]
        return { let _ = name; false };
    }

    /// The apps that need their own tap: every row the user changed, while the app runs.
    fn wanted_app_taps(&mut self) -> Vec<crate::audio_tap::TapApp> {
        for ch in &self.model.app_channels {
            let changed = ch.volume != 1.0 || ch.muted || ch.magic_boost || ch.has_audible_fx() || ch.timed_mute.is_some() || ch.device_name != "No Redirect";
            if changed && !self.tapped_apps.contains(&ch.name) {
                self.tapped_apps.push(ch.name.clone());
            }
        }
        self.tapped_apps
            .iter()
            .filter(|n| !self.model.settings.excluded_apps.contains(n))
            .filter_map(|n| self.audio_apps.iter().find(|a| &a.name == n))
            .map(|a| crate::audio_tap::TapApp {
                name: a.name.clone(),
                objects: a.objects.clone(),
                // The row's device by name; a device that went away plays with the rest again.
                output: self.model.app_channels.iter().find(|c| c.name == a.name).and_then(|c| {
                    self.model.devices.iter().find(|d| d.is_output && d.name == c.device_name).map(|d| d.id)
                }),
            })
            .take(crate::audio_tap::MAX_APP_TAPS)
            .collect()
    }

    /// Rows follow the apps that play sound: a playing app gets a row; a row goes away when its
    /// app quits, unless it is a favorite.
    fn sync_app_rows(&mut self, apps: &[crate::audio_mac::AudioApp]) {
        // Excluded apps (Settings › Audio) play directly and get no row.
        let excluded = self.model.settings.excluded_apps.clone();
        self.model.app_channels.retain(|c| !excluded.contains(&c.name));
        for a in apps.iter().filter(|a| a.playing && !excluded.contains(&a.name)) {
            if !self.model.app_channels.iter().any(|c| c.name == a.name) {
                if let Some(saved) = self.model.saved_apps.iter().find(|s| s.name == a.name) {
                    self.model.app_channels.push(AudioSourceChannel { active_audio: true, meter: Default::default(), ..saved.clone() });
                    continue;
                }
                self.model.app_channels.push(new_app_row(&a.name, true));
            }
        }
        let before = self.model.app_channels.len();
        // A row that goes away keeps its settings for the next time the app plays.
        for c in self.model.app_channels.iter().filter(|c| !c.favorite && !apps.iter().any(|a| a.name == c.name) && c.is_customized()) {
            self.model.saved_apps.retain(|s| s.name != c.name);
            self.model.saved_apps.push(AudioSourceChannel { timed_mute: None, ..c.clone() });
        }
        self.model.app_channels.retain(|c| c.favorite || apps.iter().any(|a| a.name == c.name));
        self.tapped_apps.retain(|n| apps.iter().any(|a| &a.name == n));
        if self.model.app_channels.len() != before {
            // Row indices moved: close editors that point at app rows.
            if matches!(self.model.open_eq_editor, Some((false, ..))) {
                self.model.open_eq_editor = None;
            }
            if matches!(self.model.open_hpeq_browser, Some((false, ..))) {
                self.model.open_hpeq_browser = None;
            }
        }
    }

    /// Start, stop or rebuild the system tap to match what needs processing and the current output device.
    #[cfg(target_os = "macos")]
    fn manage_tap(&mut self) {
        let apps = self.wanted_app_taps();
        // After a refusal, wait for Try Again in Audio Devices › Permissions instead of muting the Mac every few seconds.
        let mut want = self.needs_processing(!apps.is_empty()) && self.model.capture_works != Some(false) && !self.model.screenshot_mode;
        if want && self.other_router_checked.is_none_or(|t| t.elapsed().as_secs() >= 3) {
            self.other_router_checked = Some(std::time::Instant::now());
            let found = other_audio_router();
            if found.is_some() && found != self.other_router {
                let n = found.clone().unwrap_or_default();
                self.model.toast(format!("{n} is also processing Mac audio, so SoundControl's effects are paused. Quit {n} to use them."));
            }
            self.other_router = found;
        }
        want &= self.other_router.is_none();
        let moved = self.tap.as_ref().is_some_and(|t| crate::audio_tap::default_output() != Some(t.output));
        // shortcut: any change in the tapped apps (a newly changed row, an app opening a new audio helper) rebuilds every tap with a 70 ms fade; update the tap descriptions in place if that dip bothers.
        let apps_changed = self.tap.as_ref().is_some_and(|t| t.apps != apps);
        let opts = crate::audio_tap::TapOptions {
            excluded: self
                .audio_apps
                .iter()
                .filter(|a| self.model.settings.excluded_apps.contains(&a.name))
                .flat_map(|a| a.objects.iter().copied())
                .collect(),
            buffer_frames: self.model.settings.buffer_frames(),
        };
        let opts_changed = self.tap.as_ref().is_some_and(|t| t.opts != opts);
        // From the background device read (every 2 s), so no CoreAudio query on the UI thread.
        let rate_changed = self.tap.as_ref().is_some_and(|t| {
            // output_rate 0 means the read failed at start: don't rebuild in a loop.
            t.output_rate > 0.0 && self.model.devices.iter().find(|d| d.id == t.output).is_some_and(|d| (d.sample_rate - t.output_rate).abs() > 0.5)
        });
        if self.tap.is_some() && (!want || moved || apps_changed || rate_changed || opts_changed) {
            self.tap = None; // Drop tears it down; the Mac's audio plays directly again
        }
        if let Some((rx, since)) = &self.tap_starting {
            match rx.try_recv() {
                Ok(Ok(tap)) => {
                    self.tap_starting = None;
                    self.tap_start_slow_told = false;
                    if want {
                        eprintln!("system tap on: {} Hz, ~{} frames added latency", tap.sample_rate, tap.latency_frames);
                        self.tap = Some(tap);
                        self.tap_heard_at = std::time::Instant::now();
                    } // else dropped here: it was no longer needed
                }
                Ok(Err(e)) => {
                    self.tap_starting = None;
                    self.tap_start_slow_told = false;
                    eprintln!("system tap failed: {e}");
                    self.model.capture_works = Some(false);
                    self.model.toast(format!("Effects can't reach Mac audio: {e}"));
                }
                Err(_) => {
                    if since.elapsed().as_secs() >= 5 && !self.tap_start_slow_told {
                        self.tap_start_slow_told = true;
                        self.model.toast("macOS is holding the audio start: answer its System Audio Recording dialog if one is open.");
                    }
                }
            }
            return; // one start at a time; the Mac's audio plays as usual meanwhile
        }
        if want && self.tap.is_none() {
            // Start with the real settings: the defaults (Monitor volume 0.35) made the Mac's audio quiet
            // until the next UI frame, which never comes while the panel is hidden.
            let (p, app_params) = self.tap_params(&apps);
            if let Ok(mut g) = self.tap_shared.lock() {
                g.app_peaks = vec![(0.0, 0.0); apps.len()];
                g.params = p;
                g.app_params = app_params;
                g.version += 1;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let shared = self.tap_shared.clone();
            std::thread::spawn(move || {
                let _ = tx.send(crate::audio_tap::SystemTap::start(shared, apps, opts));
            });
            self.tap_starting = Some((rx, std::time::Instant::now()));
            return;
        }
        // Without the System Audio Recording permission the tap delivers silence while still
        // muting the Mac. If apps are playing but nothing arrives for 3 s, give the audio back.
        if self.tap.is_some() {
            let heard = self.tap_shared.lock().map(|g| g.peak_in > 0.0).unwrap_or(false);
            if heard {
                self.model.capture_works = Some(true);
            }
            if heard || self.playing_apps.is_empty() {
                self.tap_heard_at = std::time::Instant::now();
            } else if self.tap_heard_at.elapsed().as_secs_f32() > 3.0 {
                self.tap = None;
                self.model.capture_works = Some(false);
                self.model.toast("No audio reached SoundControl. Allow it in System Settings › Privacy & Security › Screen & System Audio Recording.");
            }
        }
    }

    /// Once a second, `~/.config/soundcontrol/status.json`: what the audio path is doing, so
    /// `scripts/check_audio.sh` can verify sound reaches the speakers without playing anything.
    #[cfg(target_os = "macos")]
    fn write_status(&mut self) {
        if self.model.screenshot_mode || self.status_written.is_some_and(|t| t.elapsed().as_secs() < 1) {
            return;
        }
        self.status_written = Some(std::time::Instant::now());
        let (peak_in, peak_out) = std::mem::take(&mut self.status_peaks);
        let wants = self.needs_processing(!self.tapped_apps.is_empty());
        let status = serde_json::json!({
            "pid": std::process::id(),
            "exe": std::env::current_exe().ok(),
            "at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            "needs_processing": wants,
            "tap_on": self.tap.is_some(),
            "tap_starting_secs": self.tap_starting.as_ref().map(|(_, t)| t.elapsed().as_secs()),
            "other_router": self.other_router,
            "capture_works": self.model.capture_works,
            "playing_apps": self.playing_apps,
            "peak_in": peak_in,
            "peak_out": peak_out,
            "output_volume": self.model.system_channels[0].volume,
            "output_muted": self.model.system_channels[0].muted,
        });
        if let Some(home) = std::env::var_os("HOME") {
            let p = std::path::PathBuf::from(home).join(".config/soundcontrol/status.json");
            let _ = crate::model::write_atomic(&p, &status.to_string()); // check_audio.sh never reads half a file
        }
    }

    /// Super Volume Keys: install the key tap when turned on, then apply each press to the Output row.
    #[cfg(target_os = "macos")]
    fn handle_volume_keys(&mut self, ctx: &egui::Context) {
        if self.model.screenshot_mode {
            return;
        }
        let on = self.model.settings.super_volume_keys;
        if on && !crate::volume_keys::installed() {
            match crate::volume_keys::set_enabled(true, ctx) {
                Some(rx) => self.volume_keys = Some(rx),
                None => {
                    self.model.settings.super_volume_keys = false;
                    self.model.toast("Volume keys need Accessibility: allow SoundControl in Permissions, then turn the option on again.");
                    self.model.show_permissions = true;
                    return;
                }
            }
        } else if crate::volume_keys::installed() {
            crate::volume_keys::set_enabled(on, ctx);
        }
        let keys: Vec<_> = self.volume_keys.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        if keys.is_empty() {
            if self.hud_until.is_some_and(|t| std::time::Instant::now() < t) {
                self.show_volume_hud(ctx);
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            } else {
                self.hud_until = None;
            }
            return;
        }
        let dev = self
            .model
            .devices
            .iter()
            .find(|d| d.is_output && d.name == self.model.system_channels[0].device_name)
            .map(|d| (d.id, d.uid.clone()));
        let cap = dev.as_ref().map_or(1.0, |(_, uid)| self.model.device_prefs.max_volume(uid));
        for key in keys {
            let ch = &mut self.model.system_channels[0];
            if key == crate::volume_keys::VolumeKey::Mute {
                ch.muted = !ch.muted;
                continue;
            }
            ch.muted = false;
            ch.volume = crate::volume_keys::step(ch.volume, key, ch.max_volume(), cap);
            let v = ch.volume.min(1.0);
            if let Some((id, _)) = &dev {
                self.local_change_at = std::time::Instant::now();
                self.backend.set_system_volume("sys_output", *id, v, false);
            }
            if self.model.settings.volume_feedback {
                play_volume_feedback();
            }
        }
        self.hud_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1500));
        self.show_volume_hud(ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// A small window near the bottom of the screen with the Output level, like macOS's own.
    #[cfg(target_os = "macos")]
    fn show_volume_hud(&mut self, ctx: &egui::Context) {
        let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1440.0, 900.0));
        let size = vec2(200.0, 200.0);
        let builder = egui::ViewportBuilder::default()
            .with_title("SoundControl Volume")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_mouse_passthrough(true)
            .with_active(false)
            .with_resizable(false)
            .with_inner_size(size)
            .with_position(pos2((screen.x - size.x) / 2.0, screen.y - size.y - 140.0));
        let (vol, muted, max) = {
            let ch = &self.model.system_channels[0];
            (ch.volume, ch.muted, ch.max_volume())
        };
        let accent = self.model.palette().accent;
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("volume_hud"), builder, |ctx, _| {
            egui::CentralPanel::default().frame(Frame::new()).show(ctx, |ui| {
                let r = ui.max_rect();
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(22), Color32::from_rgba_unmultiplied(40, 40, 40, 225));
                draw_monitor_icon(p, pos2(r.center().x, r.top() + 70.0), Color32::WHITE, !muted);
                let label = if muted { "Muted".to_string() } else { format!("{}%", (vol * 100.0).round()) };
                p.text(pos2(r.center().x, r.top() + 130.0), Align2::CENTER_CENTER, label, egui::FontId::proportional(18.0), Color32::WHITE);
                // 16 segments for 0–100 %, then the overdrive part under them in the accent.
                let bar = Rect::from_min_size(pos2(r.left() + 22.0, r.bottom() - 34.0), vec2(r.width() - 44.0, 8.0));
                let n = 16;
                let w = bar.width() / n as f32;
                for i in 0..n {
                    let seg = Rect::from_min_size(pos2(bar.left() + i as f32 * w + 1.0, bar.top()), vec2(w - 2.0, bar.height()));
                    let lit = !muted && vol.min(1.0) * n as f32 > i as f32 + 0.01;
                    p.rect_filled(seg, CornerRadius::same(1), if lit { Color32::WHITE } else { Color32::from_white_alpha(50) });
                }
                if !muted && vol > 1.0 && max > 1.0 {
                    let frac = ((vol - 1.0) / (max - 1.0)).clamp(0.0, 1.0);
                    let over = Rect::from_min_size(pos2(bar.left(), bar.bottom() + 4.0), vec2(bar.width() * frac, 3.0));
                    p.rect_filled(over, CornerRadius::same(1), accent);
                }
            });
        });
    }

    /// Mic mute indicator: a sound when the Input row's mute changes, from any source.
    fn mic_mute_sound(&mut self) {
        let muted = self.model.system_channels[1].muted;
        let was = self.mic_was_muted.replace(muted);
        if was.is_some_and(|w| w != muted) && self.model.settings.mic_mute_indicator && !self.model.screenshot_mode {
            let s = if muted { "/System/Library/Sounds/Bottle.aiff" } else { "/System/Library/Sounds/Pop.aiff" };
            let _ = std::process::Command::new("afplay").arg(s).spawn();
        }
    }

    /// An app holding the output device for itself: nothing else (SoundControl included) can play to it.
    fn exclusive_app(&self) -> Option<String> {
        let out = &self.model.system_channels[0].device_name;
        let pid = self.model.devices.iter().find(|d| d.is_output && &d.name == out)?.hog_pid?;
        if pid as u32 == std::process::id() {
            return None;
        }
        let o = std::process::Command::new("ps").args(["-o", "comm=", "-p", &pid.to_string()]).output().ok()?;
        let path = String::from_utf8_lossy(&o.stdout).trim().to_string();
        Some(path.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("Another app").to_string())
    }

    fn toggle_processing(&mut self) {
        let off = !self.model.settings.processing_off;
        self.model.settings.processing_off = off;
        self.model.toast(if off { "Processing deactivated: Mac audio plays directly." } else { "Processing reactivated." });
    }

    /// One line at the top of the panel while something keeps the effects from working.
    fn render_banner(&mut self, ui: &mut Ui, pal: &Palette) {
        enum Act { None, Reactivate, QuitAnyway, Cancel }
        let mut act = Act::None;
        let msg = if self.quit_warning {
            let apps = self.quit_jumps().join(", ");
            Some((format!("Quitting will make {apps} play at full volume."), vec![("Quit Anyway", 1), ("Cancel", 2)]))
        } else if let Some(app) = self.exclusive_app() {
            Some((format!("{app} is using {} exclusively: other sound and SoundControl's effects can't play there.", self.model.system_channels[0].device_name), vec![]))
        } else if self.model.settings.processing_off {
            Some(("Processing is off: effects and app controls are bypassed.".to_string(), vec![("Reactivate", 0)]))
        } else if let Some(n) = self.other_router.as_ref().filter(|_| self.needs_processing(!self.tapped_apps.is_empty())) {
            Some((format!("{n} is processing Mac audio, so these effects are paused. Quit {n} to use them."), vec![]))
        } else {
            None
        };
        let Some((text, buttons)) = msg else { return };
        Frame::new().fill(pal.accent_card_bg).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(text).size(12.0).color(pal.text_primary));
                for (label, code) in buttons {
                    if pill_button(ui, label, pal).clicked() {
                        act = match code { 0 => Act::Reactivate, 1 => Act::QuitAnyway, _ => Act::Cancel };
                    }
                }
            });
        });
        ui.add_space(6.0);
        match act {
            Act::Reactivate => self.toggle_processing(),
            Act::QuitAnyway => {
                self.quit_confirmed = true;
                self.quit();
            }
            Act::Cancel => self.quit_warning = false,
            Act::None => {}
        }
    }

    fn handle_screenshot_lifecycle(&mut self, ctx: &egui::Context) {
        let Some(target_path) = self.screenshot_path.clone() else {
            return;
        };

        // Keep rendering continuously even when unfocused
        ctx.request_repaint();
        self.frame_count = self.frame_count.saturating_add(1);

        // Request screenshot after ~115 frames so layout and meters are completely settled
        if self.frame_count == 115 && !self.screenshot_requested {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        } else if self.frame_count == 175 {
            // Safety retry if OS delayed first capture
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }

        // Check if screenshot event arrived
        let captured = ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    return Some(image.clone());
                }
            }
            None
        });

        if let Some(color_img) = captured {
            if let Some(parent) = std::path::Path::new(&target_path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let width = color_img.size[0] as u32;
            let height = color_img.size[1] as u32;
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for px in &color_img.pixels {
                rgba.extend_from_slice(&px.to_array());
            }
            if let Err(e) = image::save_buffer(
                &target_path,
                &rgba,
                width,
                height,
                image::ColorType::Rgba8,
            ) {
                eprintln!("Failed to save screenshot to {}: {}", target_path, e);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            std::process::exit(0);
        }
    }

    fn desired_window_size(&self) -> Vec2 {
        let base_w = if self.model.compact_mode { 420.0 } else { 690.0 }; // compact width per mechanics.json
        let extra_w = if self.model.open_eq_editor.is_some() && !self.model.compact_mode {
            464.0
        } else {
            0.0
        };
        // header + footer + outer margins; compact measured ~30 pt taller in screenshots (spacing between stacked pills).
        let mut h = if self.model.compact_mode { 142.0 } else { 112.0 };
        if self.model.system_expanded {
            h += 148.0;
            for ch in &self.model.system_channels {
                if ch.fx_expanded {
                    h += 112.0 + (ch.effects.len() as f32) * 44.0; // includes the effects note
                }
            }
        } else {
            h += 46.0;
        }
        if self.model.apps_expanded {
            // App rows: an FX rack like the system rows, plus a one-line note while processing is off.
            let live = self.apps_controllable();
            h += 54.0;
            if self.model.app_channels.is_empty() {
                h += 40.0;
            }
            for ch in &self.model.app_channels {
                h += 40.0;
                if ch.fx_expanded {
                    h += 112.0 + (ch.effects.len() as f32) * 44.0;
                    if !live {
                        h += 18.0; // the note that per-app control needs the permission
                    }
                }
            }
        } else {
            h += 46.0;
        }
        if self.model.compact_mode && self.model.open_eq_editor.is_some() {
            h += 240.0;
        }
        if self.model.open_hpeq_browser.is_some() {
            h = h.max(540.0);
        }
        // Once a frame has been laid out, its measured height replaces the estimate above.
        vec2(base_w + extra_w, self.measured_h.unwrap_or(h).round().clamp(420.0, 760.0))
    }
}

impl SoundControlApp {
    /// Left click on the menu bar icon toggles the panel under it; clicking elsewhere hides it unless pinned.
    #[cfg(target_os = "macos")]
    fn handle_menubar(&mut self, ctx: &egui::Context) {
        let Some(mb) = &self.menubar else { return };
        let (action, last) = (mb.take_action(), mb.last_click());
        match action {
            Some(crate::menubar::MenuAction::Quit) => {
                self.quit();
                if let Some((icon, mouse)) = last.filter(|_| self.quit_warning && !self.panel_visible) {
                    self.show_panel(ctx, icon, mouse);
                }
            }
            Some(crate::menubar::MenuAction::ToggleProcessing) => self.toggle_processing(),
            Some(crate::menubar::MenuAction::LoadQuickConfig(name)) => {
                if let Some(i) = self.model.quick_configs.iter().position(|c| c.name == name) {
                    self.model.load_quick_config(i);
                    self.push_system_rows();
                    self.model.toast(format!("Loaded {name}"));
                }
            }
            Some(crate::menubar::MenuAction::AudioDevices) => self.open_audio_devices(ctx),
            Some(crate::menubar::MenuAction::OutputGroups) => {
                self.open_panel_page(Page::OutputGroups);
                if let Some((icon, mouse)) = last.filter(|_| !self.panel_visible) {
                    self.show_panel(ctx, icon, mouse);
                }
            }
            None => {}
        }
        let Some(mb) = &self.menubar else { return };
        mb.set_menu(crate::menubar::MenuState {
            quick_configs: self.model.quick_configs.iter().map(|c| c.name.clone()).collect(),
            processing_off: self.model.settings.processing_off,
        });
        let out = &self.model.system_channels[0];
        let mic_off = self.model.settings.mic_mute_indicator && self.model.system_channels[1].muted;
        mb.set_icon(self.model.settings.menu_icon, if out.muted { 0.0 } else { out.volume }, mic_off);
        mb.set_tooltip(if out.muted {
            "Muted, SoundControl".to_string()
        } else {
            format!("Volume {}%, SoundControl", (out.volume * 100.0).round() as i32)
        });
        // eframe shows the window after its first frame; the panel starts hidden until the icon is clicked.
        self.frames = self.frames.saturating_add(1);
        if self.frames <= 2 {
            self.park_panel(ctx);
            ctx.request_repaint();
        }
        if let Some((icon, mouse)) = mb.take_click() {
            // The click on the icon first blurs the panel and hides it; don't reopen it right away.
            let just_hidden = self.panel_hidden_at.is_some_and(|t| t.elapsed().as_millis() < 400);
            if self.panel_visible {
                self.hide_panel(ctx);
            } else if !just_hidden {
                self.show_panel(ctx, icon, mouse);
            }
        }
        // Hide when focus moves elsewhere, but only after the panel actually had it (showing it takes a frame).
        let focused = ctx.input(|i| i.viewport().focused) == Some(true);
        if self.panel_visible && focused {
            self.panel_had_focus = true;
        } else if self.panel_visible
            && !self.panel_had_focus
            && self.panel_shown_at.is_some_and(|t| t.elapsed().as_millis() < 500)
        {
            // The window only takes focus once it is on screen; keep asking for a moment, then stop polling.
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        } else if self.panel_visible && self.panel_had_focus && !self.model.pinned_on_top {
            self.hide_panel(ctx);
        }
    }

    /// Show the panel under the menu bar icon (or where the user last dragged it).
    #[cfg(target_os = "macos")]
    fn show_panel(&mut self, ctx: &egui::Context, icon: [f64; 4], mouse: [f64; 2]) {
        let size = self.desired_window_size();
        let screens = crate::menubar::displays();
        let [left, top] = crate::menubar::place_panel(icon, mouse, &screens, [size.x as f64, size.y as f64])
            .unwrap_or_else(|| {
                // No display under the mouse: fall back to the window's own scale, unclamped.
                let ppp = ctx.native_pixels_per_point().unwrap_or(2.0) as f64;
                [(icon[0] + icon[2] / 2.0) / ppp - size.x as f64 / 2.0, (icon[1] + icon[3]) / ppp + 4.0]
            });
        let pos = self.panel_moved_to.unwrap_or(egui::pos2(left as f32, top as f32));
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.panel_visible = true;
        self.panel_had_focus = false;
        self.panel_shown_at = Some(std::time::Instant::now());
    }

    #[cfg(target_os = "macos")]
    fn hide_panel(&mut self, ctx: &egui::Context) {
        if self.panel_moved_to.is_some() {
            if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
                self.panel_moved_to = Some(r.min);
            }
        }
        self.park_panel(ctx);
        self.panel_visible = false;
        self.panel_hidden_at = Some(std::time::Instant::now());
    }

    /// "Hide" the panel as a 2 pt clear window at the screen's left edge that ignores the mouse.
    /// macOS never redraws an ordered-out window, so with `Visible(false)` the once-a-second work
    /// (tap watchdog, default-output changes, status file) stopped while the panel was closed.
    #[cfg(target_os = "macos")]
    fn park_panel(&self, ctx: &egui::Context) {
        let h = crate::menubar::displays().first().map_or(800.0, |d| d.1[3]);
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(2.0, 2.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(0.0, (h / 2.0) as f32)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    }
}

impl eframe::App for SoundControlApp {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        if self.menubar_mode {
            [0.0; 4] // transparent outside the rounded panel
        } else {
            visuals.panel_fill.to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.model.screenshot_mode {
            // Screenshots keep the mode their flags chose.
            self.model.dark_mode = match self.model.settings.theme.unwrap_or_default() {
                crate::model::ThemeChoice::Dark => true,
                crate::model::ThemeChoice::Light => false,
                crate::model::ThemeChoice::MatchSystem => ctx.system_theme().map_or(self.model.dark_mode, |t| t == egui::Theme::Dark),
            };
        }
        let style_key = (self.model.dark_mode, self.model.settings.accent);
        if self.last_style != Some(style_key) {
            if self.model.settings.accent == crate::model::AccentChoice::MatchSystem {
                self.model.accent_system = read_system_accent();
            }
            apply_egui_style(ctx, &self.model.palette());
            self.last_style = Some(style_key);
        }
        if self.devices_screenshot {
            if !self.initial_sized {
                self.initial_sized = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(820.0, 470.0)));
            }
            self.render_audio_devices(ctx);
            self.handle_screenshot_lifecycle(ctx);
            return;
        }
        if self.permissions_screenshot {
            if !self.initial_sized {
                self.initial_sized = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(800.0, 600.0)));
            }
            self.render_permissions(ctx);
            self.handle_screenshot_lifecycle(ctx);
            return;
        }
        if self.settings_screenshot {
            if !self.initial_sized {
                self.initial_sized = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(480.0, 560.0)));
            }
            self.render_settings(ctx);
            self.handle_screenshot_lifecycle(ctx);
            return;
        }
        self.show_audio_devices_window(ctx);
        self.add_dropped_apps(ctx);
        #[cfg(target_os = "macos")]
        self.handle_volume_keys(ctx);
        self.mic_mute_sound();
        self.show_settings_window(ctx);
        self.show_permissions_window(ctx);
        self.tick_updates(ctx);
        self.tick_nearby(ctx);

        // The startup size in main.rs can't know the restored mode or the open EQ editor; size to fit once.
        // Afterwards, refit whenever the content changes size (app rows come and go, racks open).
        let want_size = self.desired_window_size();
        if (!self.menubar_mode || self.panel_visible) && (!self.initial_sized || self.last_size != Some(want_size)) {
            self.initial_sized = true;
            self.last_size = Some(want_size);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want_size));
        }

        #[cfg(target_os = "macos")]
        self.handle_menubar(ctx);
        self.handle_url_commands();

        // Refresh "playing now" every 2 s, only while the window is on screen (hidden panel: no polling).
        // The reads take 5–40 ms, so they run on a thread; the UI never waits for CoreAudio.
        #[cfg(target_os = "macos")]
        if !self.watching_system && !self.model.screenshot_mode {
            self.watching_system = true;
            let (flag, c) = (self.system_dirty.clone(), ctx.clone());
            crate::audio_tap::watch_system(move || {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                c.request_repaint();
            });
        }
        let minimized = ctx.input(|i| i.viewport().minimized) == Some(true);
        let on_screen = ((!self.menubar_mode || self.panel_visible) && !minimized) || self.model.show_audio_devices;
        let dirty = self.system_dirty.swap(false, std::sync::atomic::Ordering::Relaxed);
        // While the tap runs, keep reading even with the panel hidden: its no-audio check needs to know what plays.
        #[cfg(target_os = "macos")]
        let reading = on_screen || self.tap.is_some();
        #[cfg(not(target_os = "macos"))]
        let reading = on_screen;
        let due = reading && self.playing_checked.is_none_or(|t| t.elapsed().as_secs_f32() >= 2.0);
        if !self.system_read_busy && (dirty || due) {
            self.system_read_busy = true;
            if due {
                self.playing_checked = Some(std::time::Instant::now());
            }
            let (slot, c) = (self.system_read.clone(), ctx.clone());
            std::thread::spawn(move || {
                #[cfg(target_os = "macos")]
                if dirty {
                    crate::audio_tap::watch_new_devices();
                }
                let r = SystemRead::now(due); // the alert volume (osascript, ~50 ms) only on the 2 s refresh
                *slot.lock().unwrap() = Some(r);
                c.request_repaint();
            });
        } else if dirty {
            self.system_dirty.store(true, std::sync::atomic::Ordering::Relaxed); // read again once this one lands
        }
        if let Some(r) = self.system_read.lock().ok().and_then(|mut g| g.take()) {
            self.system_read_busy = false;
            // Drop a read that started before our own change or while a slider is held: it holds old values.
            if r.started > self.local_change_at && !ctx.input(|i| i.pointer.any_down()) {
                self.sync_from_system(r);
            }
        }
        if on_screen {
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        } else if !reading {
            self.playing_checked = None; // re-check as soon as the panel opens
        }

        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        // While the tap runs, wake once a second (even with the panel hidden) to follow output device changes.
        #[cfg(target_os = "macos")]
        if self.tap.is_some() || self.other_router.is_some() {
            // Also while another router holds the audio, to start once it quits.
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        if self.tap_starting.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200)); // pick up the worker's result
        }
        self.tick_meters_and_timers(dt);
        self.persist_if_changed(ctx);

        // Animate only while something moves (live meter, timed-mute ring, toast); otherwise egui repaints on input.
        // The live meter animates while real audio feeds it, but not behind a hidden menu bar panel.
        let animating = (self.output_level_is_real() && (!self.menubar_mode || self.panel_visible))
            || self.model.status_toast.is_some()
            || self
                .model
                .system_channels
                .iter()
                .chain(&self.model.app_channels)
                .any(|c| c.timed_mute.is_some());
        if animating {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        // Keyboard shortcuts
        let cmd_shift = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, k));
        if cmd_shift(egui::Key::D) {
            self.open_audio_devices(ctx);
        }
        if cmd_shift(egui::Key::G) {
            self.open_panel_page(Page::OutputGroups);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.open_panel_page(Page::Settings);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Q)) {
            self.quit();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.model.show_output_groups_modal {
                self.model.show_output_groups_modal = false;
            } else if self.model.open_hpeq_browser.is_some() {
                self.model.open_hpeq_browser = None;
            }
        }

        if self.menubar_mode && !self.panel_visible {
            return; // parked: draw nothing, the window stays clear
        }
        let pal = self.model.palette();
        // In the menu bar the window is transparent: paint one rounded panel and keep the panels clear.
        // The window is one rounded panel tinted by the accent, fading down into the plain color.
        let grad = pal.window_gradient();
        if self.bg_tex.as_ref().is_none_or(|(c, _)| *c != grad) {
            // Three texels: the tint fades out over the top half, the rest is the plain window color.
            let img = egui::ColorImage { size: [1, 3], pixels: vec![grad.0, grad.1, grad.1] };
            self.bg_tex = Some((grad, ctx.load_texture("window-gradient", img, egui::TextureOptions::LINEAR)));
        }
        let tex = self.bg_tex.as_ref().map(|(_, t)| t.id()).unwrap_or_default();
        let (r, radius) = if self.menubar_mode { (ctx.screen_rect().shrink(1.0), 12.0) } else { (ctx.screen_rect(), 0.0) };
        let p = ctx.layer_painter(egui::LayerId::background());
        // UV between the two texel centers, so the gradient runs edge to edge.
        let uv = Rect::from_min_max(pos2(0.5, 1.0 / 6.0), pos2(0.5, 5.0 / 6.0));
        p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(tex, uv));
        if self.menubar_mode {
            p.rect_stroke(r, radius, egui::Stroke::new(1.0_f32, pal.text_muted.gamma_multiply(0.35)), egui::StrokeKind::Inside);
        }
        let panel_fill = Color32::TRANSPARENT;

        // Left attached 10-Band EQ graphic deck (matching screenshot-fx.png!)
        if let Some((is_sys, ch_idx, fx_idx)) = self.model.open_eq_editor {
            let valid = if is_sys {
                self.model
                    .system_channels
                    .get(ch_idx)
                    .and_then(|c| c.effects.get(fx_idx))
                    .map(|e| matches!(e, EffectItem::TenBandEq(_)))
                    .unwrap_or(false)
            } else {
                self.model
                    .app_channels
                    .get(ch_idx)
                    .and_then(|c| c.effects.get(fx_idx))
                    .map(|e| matches!(e, EffectItem::TenBandEq(_)))
                    .unwrap_or(false)
            };

            if valid && !self.model.compact_mode {
                egui::SidePanel::left("eq_editor_panel")
                    .resizable(false)
                    .show_separator_line(false)
                    .exact_width(464.0)
                    .frame(
                        Frame::new()
                            .fill(panel_fill)
                            .inner_margin(Margin {
                                left: 12,
                                right: 4,
                                top: 10,
                                bottom: 10,
                            }),
                    )
                    .show(ctx, |ui| {
                        ui.add_space(34.0);
                        self.render_eq_editor_card(ui, is_sys, ch_idx, fx_idx, &pal);
                    });
            } else if !valid {
                self.model.open_eq_editor = None;
            }
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(panel_fill)
                    .inner_margin(Margin::symmetric(12, 10)),
            )
            .show(ctx, |ui| {
                // Dragging any empty spot moves the menu bar panel; controls added after this win their own clicks.
                if self.menubar_mode {
                    let bg = ui.interact(ui.max_rect(), egui::Id::new("panel_drag"), Sense::drag());
                    if bg.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        self.panel_moved_to = ctx.input(|i| i.viewport().outer_rect).map(|r| r.min);
                    }
                }
                self.render_header(ui, ctx, &pal);
                ui.add_space(6.0);
                self.render_banner(ui, &pal);

                let scroll = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 38.0).max(200.0))
                    .show(ui, |ui| {
                        if self.model.show_output_groups_modal {
                            self.render_output_groups_panel(ui, &pal);
                        } else if let Some((is_sys, ch_idx, fx_idx)) = self.model.open_hpeq_browser {
                            self.render_hpeq_browser_panel(ui, is_sys, ch_idx, fx_idx, &pal);
                        } else {
                            self.render_system_card(ui, &pal);
                            ui.add_space(10.0);
                            self.render_applications_card(ui, &pal);

                            // In compact mode, show EQ editor inline if opened
                            if self.model.compact_mode {
                                if let Some((is_sys, ch_idx, fx_idx)) = self.model.open_eq_editor {
                                    ui.add_space(10.0);
                                    self.render_eq_editor_card(ui, is_sys, ch_idx, fx_idx, &pal);
                                }
                            }
                        }
                    });

                // The window fits what is actually laid out (header, footer and margins stay the same).
                let chrome = ctx.screen_rect().height() - scroll.inner_rect.height();
                self.measured_h = Some(chrome + scroll.content_size.y);
                ui.add_space(6.0);
                self.render_footer(ui, &pal);
            });

        self.push_mute_changes();
        self.handle_screenshot_lifecycle(ctx);
    }
}

/// The click macOS plays when the volume changes (Settings › General › Play feedback).
fn play_volume_feedback() {
    let click = "/System/Library/LoginPlugins/BezelServices.loginPlugin/Contents/Resources/volume.aiff";
    let sound = if std::path::Path::new(click).exists() { click } else { "/System/Library/Sounds/Pop.aiff" };
    let _ = std::process::Command::new("afplay").arg(sound).spawn();
}

impl SoundControlApp {
    /// Apply `soundcontrol://` links (Shortcuts, Terminal…) that macOS delivered; each says what it did in a toast.
    fn handle_url_commands(&mut self) {
        let urls = std::mem::take(&mut *crate::url_commands::PENDING.lock().unwrap());
        for url in urls {
            let done = crate::url_commands::parse(&url).and_then(|c| self.apply_url_command(c));
            if let Err(e) = &done {
                eprintln!("link {url}: {e}");
            }
            let (Ok(msg) | Err(msg)) = done;
            self.model.toast(msg);
        }
    }

    /// (is_system, index) of the row named `name`. A running app without a row gets one.
    fn row_by_name(&mut self, name: &str) -> Result<(bool, usize), String> {
        if let Some(i) = self.model.system_channels.iter().position(|c| c.name.eq_ignore_ascii_case(name)) {
            return Ok((true, i));
        }
        if let Some(i) = self.model.app_channels.iter().position(|c| c.name.eq_ignore_ascii_case(name)) {
            return Ok((false, i));
        }
        let app = self.audio_apps.iter().find(|a| a.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("No app named {name} is open"))?;
        self.model.app_channels.push(new_app_row(&app.name, false));
        Ok((false, self.model.app_channels.len() - 1))
    }

    fn apply_url_command(&mut self, cmd: crate::url_commands::UrlCommand) -> Result<String, String> {
        use crate::url_commands::UrlCommand as C;
        let row_change = |me: &mut Self, name: &str, f: &mut dyn FnMut(&mut AudioSourceChannel) -> String| -> Result<String, String> {
            let (sys, i) = me.row_by_name(name)?;
            let ch = if sys { &mut me.model.system_channels[i] } else { &mut me.model.app_channels[i] };
            let before = ch.volume;
            let msg = f(ch);
            if sys && ch.volume != before {
                me.push_row_volume(i); // mute goes out in push_mute_changes
            }
            Ok(msg)
        };
        match cmd {
            C::Volume { row, value, change } => row_change(self, &row, &mut |ch| {
                let v = value.unwrap_or(ch.volume) + change.unwrap_or(0.0);
                ch.volume = v.clamp(0.0, ch.max_volume());
                format!("{} volume {}%", ch.name, (ch.volume * 100.0).round())
            }),
            C::Mute { row, state } => row_change(self, &row, &mut |ch| {
                ch.muted = state.apply(ch.muted);
                ch.timed_mute = None;
                format!("{} {}", ch.name, if ch.muted { "muted" } else { "unmuted" })
            }),
            C::Boost { row, state } => row_change(self, &row, &mut |ch| {
                ch.magic_boost = state.apply(ch.magic_boost);
                format!("Boost {} for {}", if ch.magic_boost { "on" } else { "off" }, ch.name)
            }),
            C::Device { input, name } => {
                let prefs = &self.model.device_prefs;
                let dev = self
                    .model
                    .devices
                    .iter()
                    .filter(|d| if input { d.is_input } else { d.is_output })
                    .find(|d| d.name.eq_ignore_ascii_case(&name) || prefs.label(d).eq_ignore_ascii_case(&name))
                    .cloned()
                    .ok_or_else(|| format!("No {} device named {name}", if input { "input" } else { "output" }))?;
                let label = prefs.label(&dev).to_string();
                let ch = &mut self.model.system_channels[input as usize];
                self.local_change_at = std::time::Instant::now();
                self.backend.set_default_device(&ch.id, dev.id, self.model.screenshot_mode);
                ch.device_name = dev.name.clone();
                ch.device_icon = dev.icon;
                Ok(format!("{} set to {label}", if input { "Input" } else { "Output" }))
            }
            C::QuickConfig { name } => {
                let i = self.model.quick_configs.iter().position(|c| c.name.eq_ignore_ascii_case(&name)).ok_or_else(|| format!("No scene named {name}"))?;
                self.model.load_quick_config(i);
                self.push_system_rows();
                Ok(format!("Loaded {}", self.model.quick_configs[i].name))
            }
        }
    }
}

/// How much the EQ lowers its input so boosted bands can't push full-scale audio past 0 dBFS.
pub(crate) fn eq_headroom_db(bands: &[f32; 10]) -> f32 {
    bands.iter().copied().fold(0.0, f32::max)
}

fn new_app_row(name: &str, active_audio: bool) -> AudioSourceChannel {
    AudioSourceChannel {
        id: format!("app_{name}"),
        name: name.to_string(),
        is_system: false,
        badge: AppBadgeKind::GenericApp,
        favorite: false,
        volume: 1.0,
        muted: false,
        magic_boost: false,
        device_name: "No Redirect".into(),
        device_icon: DeviceIconKind::Virtual,
        effects: vec![],
        fx_expanded: false,
        timed_mute: None,
        active_audio,
        sim_phase: 0.0,
        meter: Default::default(),
    }
}

/// "/Applications/Music.app" → "Music"; anything that isn't an app bundle → None.
pub(crate) fn dropped_app_name(path: &std::path::Path) -> Option<String> {
    (path.extension()? == "app").then(|| path.file_stem().map(|s| s.to_string_lossy().into_owned())).flatten()
}

/// Another running app that taps and mutes Mac audio the way SoundControl does.
#[cfg(target_os = "macos")]
fn other_audio_router() -> Option<String> {
    const NAMES: &str = "SoundSource|Audio Hijack|Boom 3D|eqMac|FxSound|Background Music";
    let out = std::process::Command::new("pgrep").args(["-x", NAMES]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let pid = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
    let name = std::process::Command::new("ps").args(["-o", "comm=", "-p", &pid]).output().ok()?;
    let path = String::from_utf8_lossy(&name.stdout).trim().to_string();
    Some(path.rsplit('/').next().unwrap_or("Another audio app").to_string())
}

/// macOS's accent color (`defaults read -g AppleAccentColor`; missing means blue).
fn read_system_accent() -> crate::model::AccentChoice {
    let v = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleAccentColor"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok());
    crate::model::AccentChoice::from_apple(v)
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Settings,
    OutputGroups,
}

/// Cards float over the tinted window.
fn card_shadow(pal: &Palette) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(if pal.is_dark { 70 } else { 22 }) }
}

impl SoundControlApp {
    fn render_header(&mut self, ui: &mut Ui, ctx: &egui::Context, pal: &Palette) {
        let header_w = ui.available_width();
        let (header_rect, _) = ui.allocate_exact_size(vec2(header_w, 28.0), Sense::hover());

        // Centered wordmark, one weight.
        let title_y = header_rect.center().y;
        let g = ui.painter().layout_no_wrap("SoundControl".into(), egui::FontId::proportional(15.5), pal.text_primary);
        ui.painter().galley(pos2(header_rect.center().x - g.size().x * 0.5, title_y - g.size().y * 0.5), g, pal.text_primary);

        // Left icons: Pin + Resize toggle
        let pin_rect = Rect::from_center_size(pos2(header_rect.left() + 14.0, title_y), vec2(24.0, 22.0));
        let pin_resp = ui.interact(pin_rect, ui.id().with("hdr_pin"), Sense::click());
        a11y_toggle(ui, &pin_resp, self.model.pinned_on_top, "Keep window on top");
        draw_pin_icon(ui.painter(), pin_rect.center(), pal.accent_ink, self.model.pinned_on_top);
        if pin_resp
            .on_hover_text(if self.model.pinned_on_top {
                "Unpin window"
            } else {
                "Pin window on top"
            })
            .clicked()
        {
            self.model.pinned_on_top = !self.model.pinned_on_top;
            let level = if self.model.pinned_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            // The menu bar panel always floats; there the pin keeps it open when you click elsewhere.
            if !self.menubar_mode {
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            }
            self.model.save_persisted();
        }

        let res_rect = Rect::from_center_size(pos2(header_rect.left() + 44.0, title_y), vec2(26.0, 22.0));
        let res_resp = ui.interact(res_rect, ui.id().with("hdr_res"), Sense::click());
        a11y_toggle(ui, &res_resp, self.model.compact_mode, "Compact view");
        draw_resize_toggle_icon(
            ui.painter(),
            res_rect.center(),
            pal.accent_ink,
            self.model.compact_mode,
        );
        if res_resp
            .on_hover_text(if self.model.compact_mode {
                "Switch to Full View"
            } else {
                "Switch to Compact View"
            })
            .clicked()
        {
            self.model.compact_mode = !self.model.compact_mode;
            let sz = self.desired_window_size();
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(sz));
            self.model.save_persisted();
        }

        // Far-right icons, left to right (also the Tab order): Live Audio Monitor, Settings Gear
        let mon_rect = Rect::from_center_size(pos2(header_rect.right() - 44.0, title_y), vec2(24.0, 22.0));
        let mon_resp = ui.interact(mon_rect, ui.id().with("hdr_mon"), Sense::click());
        // The microphone-and-speaker icon opens Audio Devices (the test tone lives in Settings › DSP Monitor).
        a11y_button(ui, &mon_resp, "Audio Devices");
        draw_monitor_icon(ui.painter(), mon_rect.center(), pal.accent_ink, false);
        if mon_resp.on_hover_text("Audio Devices (⇧⌘D)").clicked() {
            self.open_audio_devices(ui.ctx());
        }

        let gear_rect = Rect::from_center_size(pos2(header_rect.right() - 14.0, title_y), vec2(24.0, 22.0));
        let gear_resp = ui.interact(gear_rect, ui.id().with("hdr_gear"), Sense::click());
        a11y_button(ui, &gear_resp, "Settings menu");
        draw_gear_icon(ui.painter(), gear_rect.center(), pal.accent_ink);
        let menu_id = ui.id().with("gear_menu");
        let gear_resp = gear_resp.on_hover_text("Settings, devices and Quit");
        if gear_resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(menu_id));
        }
        egui::popup::popup_above_or_below_widget(
            ui,
            menu_id,
            &gear_resp,
            egui::AboveOrBelow::Below,
            egui::popup::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.set_min_width(210.0);
                let item = |ui: &mut Ui, label: &str, keys: &str| {
                    ui.add(egui::Button::new(label).shortcut_text(keys).frame(false).min_size(vec2(200.0, 24.0))).clicked()
                };
                if item(ui, "Settings…", "⌘,") {
                    self.open_panel_page(Page::Settings);
                }
                ui.separator();
                if item(ui, "Audio Devices", "⇧⌘D") {
                    self.open_audio_devices(ui.ctx());
                }
                if item(ui, "Output Groups", "⇧⌘G") {
                    self.open_panel_page(Page::OutputGroups);
                }
                if item(ui, "Permissions…", "") {
                    self.model.show_permissions = true;
                }
                let toggle = if self.model.settings.processing_off { "Reactivate Processing" } else { "Deactivate Processing" };
                if item(ui, toggle, "") {
                    self.toggle_processing();
                }
                ui.separator();
                if item(ui, "Quit SoundControl", "⌘Q") {
                    self.quit();
                }
            },
        );
    }

    fn render_system_card(&mut self, ui: &mut Ui, pal: &Palette) {
        let compact = self.model.compact_mode;
        Frame::new()
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border.gamma_multiply(0.55)))
            .corner_radius(CornerRadius::same(14))
            .shadow(card_shadow(pal))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                // Header row with section title and column labels
                ui.horizontal(|ui| {
                    let (chev_r, chev_resp) =
                        ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                    a11y_toggle(ui, &chev_resp, self.model.system_expanded, "System");
                    draw_chevron_circle(
                        ui.painter(),
                        chev_r.center(),
                        9.0,
                        pal.control_bg,
                        pal.text_primary,
                        self.model.system_expanded,
                    );
                    if chev_resp.clicked() {
                        self.model.system_expanded = !self.model.system_expanded;
                    }
                    ui.label(
                        RichText::new("System")
                            .font(crate::theme::bold(15.0))
                            .color(pal.text_primary),
                    );

                    if self.model.system_expanded && !compact {
                        let right_w = 422.0;
                        let spacer = (ui.available_width() - right_w).max(8.0);
                        ui.add_space(spacer);
                        ui.allocate_ui(vec2(150.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Volume").size(11.0).color(pal.text_secondary));
                            });
                        });
                        ui.allocate_ui(vec2(40.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Boost").size(11.0).color(pal.text_secondary));
                            });
                        });
                        ui.allocate_ui(vec2(184.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Device").size(11.0).color(pal.text_secondary));
                            });
                        });
                        ui.allocate_ui(vec2(28.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("FX").size(11.0).color(pal.text_secondary));
                            });
                        });
                    }
                });

                if !self.model.system_expanded {
                    return;
                }

                ui.add_space(6.0);
                let count = self.model.system_channels.len();
                for i in 0..count {
                    self.render_channel_row(ui, true, i, pal);
                    if i + 1 < count {
                        ui.add_space(4.0);
                    }
                }
            });
    }

    fn render_applications_card(&mut self, ui: &mut Ui, pal: &Palette) {
        let compact = self.model.compact_mode;
        Frame::new()
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border.gamma_multiply(0.55)))
            .corner_radius(CornerRadius::same(14))
            .shadow(card_shadow(pal))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (chev_r, chev_resp) =
                        ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                    a11y_toggle(ui, &chev_resp, self.model.apps_expanded, "Applications");
                    draw_chevron_circle(
                        ui.painter(),
                        chev_r.center(),
                        9.0,
                        pal.control_bg,
                        pal.text_primary,
                        self.model.apps_expanded,
                    );
                    if chev_resp.clicked() {
                        self.model.apps_expanded = !self.model.apps_expanded;
                    }
                    ui.label(
                        RichText::new("Applications")
                            .font(crate::theme::bold(15.0))
                            .color(pal.text_primary),
                    );

                    if !self.model.apps_expanded {
                        // Inline muted summary of apps when collapsed
                        let summary = self.playing_apps.join(", ");
                        if !summary.is_empty() {
                            ui.add_space(10.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(summary)
                                        .size(12.0)
                                        .color(pal.text_muted),
                                )
                                .truncate(),
                            );
                        }
                    } else if !compact && !self.model.app_channels.is_empty() {
                        let right_w = 422.0;
                        let spacer = (ui.available_width() - right_w).max(8.0);
                        ui.add_space(spacer);
                        ui.allocate_ui(vec2(150.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Volume").size(11.0).color(pal.text_secondary));
                            });
                        });
                        ui.allocate_ui(vec2(40.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Boost").size(11.0).color(pal.text_secondary));
                            });
                        });
                        ui.allocate_ui(vec2(184.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    RichText::new("Redirect Audio To")
                                        .size(11.0)
                                        .color(pal.text_secondary),
                                );
                            });
                        });
                        ui.allocate_ui(vec2(28.0, 16.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("FX").size(11.0).color(pal.text_secondary));
                            });
                        });
                    }
                });

                if !self.model.apps_expanded {
                    return;
                }

                ui.add_space(6.0);
                let count = self.model.app_channels.len();
                if count == 0 {
                    ui.label(
                        RichText::new("Apps appear here while they play sound.")
                            .size(11.5)
                            .color(pal.text_secondary),
                    );
                }
                let mut remove_idx: Option<usize> = None;
                for i in 0..count {
                    let sig = |c: &AudioSourceChannel| format!("{:?}", (c.volume, c.muted, c.magic_boost, &c.effects, &c.device_name));
                    let before = sig(&self.model.app_channels[i]);
                    let remove = self.render_channel_row(ui, false, i, pal);
                    // Touching an app turns on processing: per-app control just works, no switch.
                    let touched = self.model.app_channels.get(i).is_some_and(|c| sig(c) != before);
                    let _ = touched; // the tap follows on the next tick (manage_tap)
                    if remove {
                        remove_idx = Some(i);
                    }
                    if i + 1 < count {
                        ui.add_space(4.0);
                    }
                }
                if let Some(idx) = remove_idx {
                    self.model.app_channels.remove(idx);
                    self.model.open_eq_editor = None;
                    self.model.open_hpeq_browser = None;
                }
            });
    }

    /// Renders a single System or Application row plus its expandable mint-tinted FX rack.
    /// Returns true if the user requested removing this application row.
    fn render_channel_row(
        &mut self,
        ui: &mut Ui,
        is_system: bool,
        idx: usize,
        pal: &Palette,
    ) -> bool {
        let mut request_remove_app = false;
        let compact = self.model.compact_mode;

        let fx_expanded = if is_system {
            self.model.system_channels[idx].fx_expanded
        } else {
            self.model.app_channels[idx].fx_expanded
        };
        let rack_pal = pal.in_rack();
        let pal = if fx_expanded { &rack_pal } else { pal };

        let real_meter = if is_system { idx == 0 && self.output_level_is_real() } else { self.app_is_tapped(&self.model.app_channels[idx].name) };
        let apps_live = self.apps_controllable();
        let container_frame = if fx_expanded {
            Frame::new()
                .fill(pal.accent_row_bg)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 8))
        } else {
            Frame::new().inner_margin(Margin::symmetric(8, 3))
        };

        let app_tex = if is_system {
            None
        } else {
            let name = self.model.app_channels[idx].name.clone();
            self.app_icon(&ui.ctx().clone(), &name)
        };
        container_frame.show(ui, |ui| {
            let devices_snapshot = self.model.devices.clone();
            let groups_snapshot = self.model.output_groups.clone();
            let prefs = self.model.device_prefs.clone();
            // A device's nickname for display; matching still uses its real name.
            let shown = |name: &str| -> String {
                devices_snapshot.iter().find(|d| d.name == name).map(|d| prefs.label(d).to_string()).unwrap_or_else(|| name.to_string())
            };
            let dry_run = self.model.screenshot_mode;

            let mut vol_changed_to: Option<(String, String, f32)> = None;
            let mut volume_settled = false;
            let mut dev_changed_to: Option<(String, u32)> = None;
            let mut group_picked: Option<(String, String)> = None;
            let mut open_groups_modal = false;
            // Paired Bluetooth and AirPlay receivers that aren't connected: (airplay, id, label).
            let connectable = self.connectable_devices();
            let mut connect_req: Option<(bool, String, String)> = None;
            let mut popup_shown = false;
            let hide_airplay = self.model.settings.hide_airplay;
            let mut toggle_airplay = false;

            {
                let ch: &mut AudioSourceChannel = if is_system {
                    &mut self.model.system_channels[idx]
                } else {
                    &mut self.model.app_channels[idx]
                };

                let is_input = ch.id == "sys_input";
                let max_vol = ch.max_volume();
                let has_fx = ch.has_active_fx();
                let timer_prog = ch.timed_mute.as_ref().map(|t| t.progress());

                ui.horizontal(|ui| {
                    if !is_system && !cfg!(target_os = "macos") {
                        // Per-app control runs on the macOS system tap: elsewhere these would change nothing.
                        ui.disable();
                    }
                    ui.set_height(28.0);
                    if compact {
                        ui.spacing_mut().item_spacing.x = 4.0; // tight, so a row fits 420 pt
                    }

                    // Favorite star (apps) or indent spacer (system, only in full view)
                    if !is_system {
                        let (star_r, star_resp) =
                            ui.allocate_exact_size(vec2(16.0, 22.0), Sense::click());
                        a11y_toggle(ui, &star_resp, ch.favorite, &format!("Favorite {}", ch.name));
                        draw_star(
                            ui.painter(),
                            star_r.center(),
                            6.5,
                            if ch.favorite {
                                pal.accent_ink
                            } else {
                                pal.text_muted
                            },
                            ch.favorite,
                        );
                        if star_resp.on_hover_text("Toggle Favorite").clicked() {
                            ch.favorite = !ch.favorite;
                        }
                    } else if !compact {
                        ui.add_space(16.0);
                    }

                    // Live vertical stereo pill level meter
                    let (meter_r, _) = ui.allocate_exact_size(vec2(10.0, 26.0), Sense::hover());
                    if !real_meter {
                        // Empty well, no level: nothing is measured here. Input is hatched as inactive.
                        draw_level_meter(ui.painter(), meter_r, 0.0, 0.0, false, is_input, pal);
                    } else {
                    draw_level_meter(
                        ui.painter(),
                        meter_r,
                        ch.meter.normalized_level(),
                        ch.meter.normalized_peak(),
                        ch.meter.clipped,
                        is_input && !ch.active_audio,
                        pal,
                    );
                    }

                    // Source Icon (Speaker / Mic / Bell or Geometric App Badge)
                    let (ico_r, ico_resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    if is_system {
                        draw_system_channel_icon(ui.painter(), ico_r.center(), &ch.id, pal);
                    } else if let Some(tex) = app_tex {
                        let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        ui.painter().image(tex, ico_r.expand(2.0), uv, Color32::WHITE);
                    } else {
                        draw_app_badge(ui.painter(), ico_r.center(), ch.badge);
                    }
                    if compact {
                        ico_resp.on_hover_text(&ch.name);
                    }

                    // Source Name (hidden in ultra-compact mode)
                    if !compact {
                        let name_w = 114.0;
                        let (name_rect, _) = ui.allocate_exact_size(vec2(name_w, 22.0), Sense::hover());
                        let max_n = 15;
                        let shown_name: String = if ch.name.chars().count() > max_n {
                            format!(
                                "{}...",
                                ch.name.chars().take(max_n - 1).collect::<String>()
                            )
                        } else {
                            ch.name.clone()
                        };
                        ui.painter().text(
                            pos2(name_rect.left() + 2.0, name_rect.center().y),
                            Align2::LEFT_CENTER,
                            shown_name,
                            egui::FontId::proportional(13.0),
                            pal.text_primary,
                        );
                    }

                    // Mute button
                    let mute_resp = mute_button(ui, &ch.name.clone(), is_input, &mut ch.muted, ch.volume, timer_prog, pal);
                    if mute_resp.clicked() {
                        if !ch.muted {
                            ch.timed_mute = None;
                        }
                    }

                    // Volume slider (generous width in compact mode)
                    let slider_w = if compact {
                        // Compact is a ~420 pt panel: icon-only device pill, long slider.
                        if is_system { 112.0 } else { 92.0 }
                    } else {
                        104.0
                    };
                    let s_resp = volume_slider(ui, &ch.name.clone(), &mut ch.volume, max_vol, ch.muted, slider_w, pal);
                    if ch.id == "sys_output" {
                        // The device's Max Volume (Audio Devices window) caps the slider.
                        // Only a cap the user lowered: the default 1.0 must not block Volume Overdrive.
                        let cap = devices_snapshot.iter().find(|d| d.name == ch.device_name).map_or(1.0, |d| prefs.max_volume(&d.uid));
                        if cap < 1.0 {
                            ch.volume = ch.volume.min(cap);
                        }
                    }
                    let s_resp = if is_system { s_resp } else { s_resp.on_hover_text(format!("Set “{}” volume", ch.name)) };
                    let sfx_settled = s_resp.drag_stopped() || (s_resp.changed() && !s_resp.dragged());
                    if ch.id == "sys_output" && sfx_settled {
                        volume_settled = true;
                    }
                    if is_system && (if ch.id == "sys_effects" { sfx_settled } else { s_resp.changed() }) {
                        vol_changed_to = Some((ch.id.clone(), ch.device_name.clone(), ch.volume));
                    }

                    // Volume percentage readout (exact fixed width, right-aligned)
                    let pct = (ch.volume * 100.0).round() as i32;
                    let (pct_rect, _) = ui.allocate_exact_size(vec2(42.0, 22.0), Sense::hover());
                    let pct_col = if ch.volume > 1.01 {
                        pal.accent_ink
                    } else {
                        pal.text_primary
                    };
                    ui.painter().text(
                        pos2(pct_rect.right() - 2.0, pct_rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{}%", pct),
                        egui::FontId::proportional(11.5),
                        pct_col,
                    );

                    // Magic Boost toggle button (visible in BOTH compact and full mode!)
                    if ch.id == "sys_input" || ch.id == "sys_effects" {
                        ui.allocate_exact_size(vec2(32.0, 22.0), Sense::hover());
                    } else {
                        let _ = ui.allocate_exact_size(vec2(4.0, 22.0), Sense::hover());
                        let mb = magic_boost_button(ui, &ch.name.clone(), &mut ch.magic_boost, pal);
                        mb.on_hover_text("Boost: lifts quiet audio without clipping");
                    }

                    // Device / Redirect Audio To dropdown pill, always named: two outputs can share an icon.
                    let combo_w = if compact { 56.0 } else { 182.0 };
                    let popup_id = ui.make_persistent_id(format!("dev_dd_{}_{}", is_system, idx));
                    let (btn_rect, btn_resp) = ui.allocate_exact_size(vec2(combo_w, 25.0), Sense::click());
                    a11y_button(ui, &btn_resp, &format!("{} device: {}", ch.name, shown(&ch.device_name)));
                    let bg = if btn_resp.hovered() {
                        pal.control_hover
                    } else {
                        pal.control_bg
                    };
                    ui.painter().rect_filled(btn_rect, 12.5, bg);
                    if pal.is_dark {
                        ui.painter().rect_stroke(
                            btn_rect,
                            12.5,
                            Stroke::new(0.8_f32, pal.control_border),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let icon_x = btn_rect.left() + 14.0;
                    draw_device_icon(
                        ui.painter(),
                        pos2(icon_x, btn_rect.center().y),
                        ch.device_icon,
                        pal.text_primary,
                    );
                    if !compact {
                        // Elide by measured width (icon on the left, chevron on the right), not by character count.
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            shown(&ch.device_name),
                            egui::FontId::proportional(11.5),
                            pal.text_primary,
                        );
                        job.wrap = egui::text::TextWrapping::truncate_at_width(btn_rect.width() - 26.0 - 20.0);
                        let galley = ui.painter().layout_job(job);
                        let y = btn_rect.center().y - galley.size().y / 2.0;
                        ui.painter().galley(pos2(btn_rect.left() + 26.0, y), galley, pal.text_primary);
                    }
                    // Up-down chevron on right
                    let cx = btn_rect.right() - 10.0;
                    let cy = btn_rect.center().y;
                    let cs = Stroke::new(1.2_f32, pal.text_secondary);
                    ui.painter().line_segment([pos2(cx - 2.5, cy - 1.5), pos2(cx, cy - 4.0)], cs);
                    ui.painter().line_segment([pos2(cx, cy - 4.0), pos2(cx + 2.5, cy - 1.5)], cs);
                    ui.painter().line_segment([pos2(cx - 2.5, cy + 1.5), pos2(cx, cy + 4.0)], cs);
                    ui.painter().line_segment([pos2(cx, cy + 4.0), pos2(cx + 2.5, cy + 1.5)], cs);

                    let btn_resp = if compact {
                        btn_resp.on_hover_text(shown(&ch.device_name))
                    } else {
                        btn_resp
                    };
                    if btn_resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                    }

                    egui::popup_below_widget(
                        ui,
                        popup_id,
                        &btn_resp,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(210.0);
                            if !is_system {
                                if ui
                                    .selectable_label(
                                        ch.device_name == "No Redirect",
                                        "↑  No Redirect (Follow System)",
                                    )
                                    .clicked()
                                {
                                    ch.device_name = "No Redirect".into();
                                    ch.device_icon = DeviceIconKind::Virtual;
                                }
                                ui.separator();
                            }

                            let mut local_devs = Vec::new();
                            let mut airplay_devs = Vec::new();
                            for d in &devices_snapshot {
                                if is_input && !d.is_input {
                                    continue;
                                }
                                if groups_snapshot.iter().any(|g| g.name == d.name) {
                                    continue; // listed under Output Groups
                                }
                                if !is_input && !d.is_output {
                                    continue;
                                }
                                if d.is_airplay {
                                    airplay_devs.push(d);
                                } else {
                                    local_devs.push(d);
                                }
                            }

                            for d in local_devs {
                                let selected = ch.device_name == d.name;
                                if ui.selectable_label(selected, prefs.label(d)).clicked() {
                                    ch.device_name = d.name.clone();
                                    ch.device_icon = d.icon;
                                    if is_system {
                                        dev_changed_to = Some((ch.id.clone(), d.id));
                                    }
                                }
                            }

                            if !airplay_devs.is_empty() {
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("AirPlay Outputs").size(11.0).color(pal.text_muted));
                                    let t = if hide_airplay { "Show All" } else { "Hide" };
                                    let b = ui.add(egui::Button::new(RichText::new(t).size(11.0)).frame(false));
                                    a11y_button(ui, &b, if hide_airplay { "Show All AirPlay Outputs" } else { "Hide All AirPlay Outputs" });
                                    if b.clicked() {
                                        toggle_airplay = true;
                                    }
                                });
                                for d in airplay_devs.into_iter().filter(|_| !hide_airplay) {
                                    let selected = ch.device_name == d.name;
                                    if ui.selectable_label(selected, prefs.label(d)).clicked() {
                                        ch.device_name = d.name.clone();
                                        ch.device_icon = d.icon;
                                        if is_system {
                                            dev_changed_to = Some((ch.id.clone(), d.id));
                                        }
                                    }
                                }
                            }

                            if !is_input && is_system {
                                ui.separator();
                                ui.label(
                                    RichText::new("Output Groups")
                                        .size(11.0)
                                        .color(pal.text_muted),
                                );
                                for grp in &groups_snapshot {
                                    let selected = ch.device_name == grp.name;
                                    if ui.selectable_label(selected, &grp.name).clicked() {
                                        group_picked = Some((ch.id.clone(), grp.name.clone()));
                                    }
                                }
                                if ui.button("Edit Output Groups...").clicked() {
                                    open_groups_modal = true;
                                }
                                popup_shown = true;
                                if !connectable.is_empty() {
                                    ui.separator();
                                    ui.label(RichText::new("Connect").size(11.0).color(pal.text_muted));
                                    for (airplay, id, label) in &connectable {
                                        let kind = if *airplay { "AirPlay" } else { "Bluetooth" };
                                        if ui.selectable_label(false, format!("{label}  ({kind})")).clicked() {
                                            connect_req = Some((*airplay, id.clone(), label.clone()));
                                        }
                                    }
                                }
                            }
                        },
                    );

                    // FX disclosure button with green FX badge
                    let fx_resp = fx_disclosure_button(ui, &ch.name.clone(), &mut ch.fx_expanded, has_fx, pal);
                    fx_resp.on_hover_text("Show / hide audio effects");
                });
            }

            // Apply CoreAudio changes outside borrow
            if vol_changed_to.is_some() || dev_changed_to.is_some() {
                self.local_change_at = std::time::Instant::now();
            }
            if toggle_airplay {
                self.model.settings.hide_airplay = !hide_airplay;
            }
            if popup_shown {
                self.nearby_wanted_at = Some(std::time::Instant::now());
            }
            if let Some((airplay, id, label)) = connect_req {
                self.connect_nearby(airplay, id, label);
            }
            if volume_settled && self.model.settings.volume_feedback && !dry_run {
                play_volume_feedback();
            }
            if let Some((cid, dname, vol)) = vol_changed_to {
                if cid == "sys_effects" {
                    self.backend.set_alert_volume(vol, dry_run);
                } else if let Some(d) = self.model.devices.iter().find(|d| d.name == dname) {
                    self.backend.set_system_volume(&cid, d.id, vol, dry_run);
                }
            }
            if let Some((cid, did)) = dev_changed_to {
                self.backend.set_default_device(&cid, did, dry_run);
            }
            if let Some((cid, name)) = group_picked {
                self.use_output_group(&cid, &name);
            }
            if open_groups_modal {
                self.model.show_output_groups_modal = true;
                self.model.show_settings = false;
            }

            if !is_system && !apps_live && fx_expanded {
                ui.label(
                    RichText::new("Needs System Audio Recording: see Audio Devices › Permissions.")
                        .size(11.0)
                        .color(pal.text_secondary),
                );
            }
            if fx_expanded {
                ui.add_space(6.0);
                request_remove_app = self.render_fx_rack(ui, is_system, idx, pal);
            }
        });

        request_remove_app
    }

    fn render_fx_rack(
        &mut self,
        ui: &mut Ui,
        is_system: bool,
        ch_idx: usize,
        pal: &Palette,
    ) -> bool {
        let mut remove_fx_idx: Option<usize> = None;
        let mut toggle_eq_idx: Option<usize> = None;
        let mut open_hpeq_idx: Option<usize> = None;
        let mut au_window_err: Option<String> = None;
        let mut remove_app = false;
        let compact = self.model.compact_mode;

        if cfg!(target_os = "macos") {
            // Effects apply to the Mac's real audio on their own; nothing to switch on.
        } else {
            ui.label(
                RichText::new("Effects play only on the Monitor test tone. They don't process your Mac's audio yet.")
                    .size(11.0)
                    .color(pal.text_secondary),
            );
        }

        // Hardware Sample Rate selector for System Output and System Input
        if is_system && (ch_idx == 0 || ch_idx == 1) {
            let dev_name = self.model.system_channels[ch_idx].device_name.clone();
            if let Some(dev_idx) = self.model.devices.iter().position(|d| d.name == dev_name) {
                let current_sr = self.model.devices[dev_idx].sample_rate;
                let avail_rates = self.model.devices[dev_idx].available_sample_rates.clone();
                let dev_id = self.model.devices[dev_idx].id;
                let dry_run = self.model.screenshot_mode;
                let mut picked_sr: Option<f64> = None;

                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let sr_id = ui.make_persistent_id(format!("sr_dd_{}", ch_idx));
                        let (sr_rect, sr_resp) =
                            ui.allocate_exact_size(vec2(174.0, 26.0), Sense::click());
                        a11y_button(ui, &sr_resp, &format!("Sample rate: {} Hz", current_sr as u32));
                        let bg = if sr_resp.hovered() {
                            pal.control_hover
                        } else {
                            pal.control_bg
                        };
                        ui.painter().rect_filled(sr_rect, 13.0, bg);
                        if pal.is_dark {
                            ui.painter().rect_stroke(
                                sr_rect,
                                13.0,
                                Stroke::new(0.8_f32, pal.control_border),
                                egui::StrokeKind::Inside,
                            );
                        }
                        ui.painter().text(
                            pos2(sr_rect.left() + 14.0, sr_rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{:.0} Hz", current_sr),
                            egui::FontId::proportional(12.5),
                            pal.text_primary,
                        );
                        let cx = sr_rect.right() - 12.0;
                        let cy = sr_rect.center().y;
                        let cs = Stroke::new(1.25_f32, pal.text_primary);
                        ui.painter().line_segment([pos2(cx - 2.5, cy - 1.5), pos2(cx, cy - 4.0)], cs);
                        ui.painter().line_segment([pos2(cx, cy - 4.0), pos2(cx + 2.5, cy - 1.5)], cs);
                        ui.painter().line_segment([pos2(cx - 2.5, cy + 1.5), pos2(cx, cy + 4.0)], cs);
                        ui.painter().line_segment([pos2(cx, cy + 4.0), pos2(cx + 2.5, cy + 1.5)], cs);

                        if sr_resp.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(sr_id));
                        }
                        egui::popup_below_widget(
                            ui,
                            sr_id,
                            &sr_resp,
                            egui::PopupCloseBehavior::CloseOnClick,
                            |ui| {
                                ui.set_min_width(150.0);
                                for &sr in &avail_rates {
                                    let selected = (sr - current_sr).abs() < 1.0;
                                    if ui
                                        .selectable_label(selected, format!("{:.0} Hz", sr))
                                        .clicked()
                                    {
                                        picked_sr = Some(sr);
                                    }
                                }
                            },
                        );

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Sample Rate:")
                                .size(12.5)
                                .color(pal.text_primary),
                        );
                    });
                });

                if let Some(new_sr) = picked_sr {
                    if self.backend.set_device_sample_rate(dev_id, new_sr, dry_run) {
                        self.model.devices[dev_idx].sample_rate = new_sr;
                        self.model.toast(format!("Sample Rate set to {:.0} Hz", new_sr));
                    } else {
                        self.model.toast("Device rejected requested Sample Rate");
                    }
                }
                ui.add_space(6.0);
            }
        }

        // Only Output and the apps run through the effects; Input and Sound Effects offer none.
        let takes_fx = !is_system || ch_idx == 0;
        let fx_len = if !takes_fx {
            0
        } else if is_system {
            self.model.system_channels[ch_idx].effects.len()
        } else {
            self.model.app_channels[ch_idx].effects.len()
        };

        for fx_i in 0..fx_len {
            let is_eq_selected = self.model.open_eq_editor == Some((is_system, ch_idx, fx_i));
            let border = if is_eq_selected {
                Stroke::new(1.8_f32, pal.accent)
            } else {
                Stroke::NONE
            };

            Frame::new()
                .fill(pal.accent_card_bg)
                .stroke(border)
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    let capsule_pal = pal.in_capsule();
                    let pal = &capsule_pal;
                    let ch = if is_system {
                        &mut self.model.system_channels[ch_idx]
                    } else {
                        &mut self.model.app_channels[ch_idx]
                    };

                    ui.horizontal(|ui| {
                        ui.set_height(24.0);
                        let fx = &mut ch.effects[fx_i];
                        let mut enabled = fx.is_enabled();
                        if capsule_switch(ui, &mut enabled, fx.title(), pal).changed() {
                            fx.set_enabled(enabled);
                        }

                        let display_title = match fx {
                            EffectItem::TenBandEq(_) if compact => "10-Band Equalizer",
                            _ => fx.title(),
                        };

                        let title_resp = ui.add(
                            egui::Label::new(
                                RichText::new(display_title)
                                    .font(crate::theme::bold(14.0))
                                    .color(pal.text_primary),
                            )
                            .sense(Sense::click()),
                        );

                        let fx_name = fx.title().to_string();
                        match fx {
                            EffectItem::VolumeOverdrive(cfg) => {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if remove_button(ui, &fx_name, pal.text_secondary)
                                        .clicked()
                                    {
                                        remove_fx_idx = Some(fx_i);
                                    }

                                    // Segmented 1x | 2x | 3x | 4x pill
                                    Frame::new()
                                        .fill(pal.control_bg)
                                        .corner_radius(CornerRadius::same(11))
                                        .inner_margin(Margin::symmetric(2, 2))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                for mult in [4u8, 3, 2, 1] {
                                                    let active = cfg.multiplier == mult;
                                                    let fill = if active {
                                                        pal.accent
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    };
                                                    let tc = if active {
                                                        Color32::WHITE
                                                    } else {
                                                        pal.text_primary
                                                    };
                                                    let b = egui::Button::new(
                                                        RichText::new(format!("{}x", mult))
                                                            .size(11.5)
                                                            .color(tc),
                                                    )
                                                    .fill(fill)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(9))
                                                    .min_size(vec2(28.0, 18.0));
                                                    if ui.add(b).clicked() {
                                                        cfg.multiplier = mult;
                                                        let max_v = mult as f32;
                                                        if ch.volume > max_v {
                                                            ch.volume = max_v;
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                });
                            }
                            EffectItem::TenBandEq(cfg) => {
                                if title_resp
                                    .on_hover_text("Click to open / close 10-Band EQ sliders")
                                    .clicked()
                                {
                                    toggle_eq_idx = Some(fx_i);
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if remove_button(ui, &fx_name, pal.text_primary)
                                        .clicked()
                                    {
                                        remove_fx_idx = Some(fx_i);
                                    }

                                    // Preset pill dropdown: sparkline + preset name in both modes, so the active preset is visible.
                                    let pid = ui.make_persistent_id(format!(
                                        "eq_preset_{}_{}_{}",
                                        is_system, ch_idx, fx_i
                                    ));
                                    // Compact: list icon only, as in the reference; the name is in the tooltip and VoiceOver label.
                                    let pill_w = if compact { 58.0 } else { 148.0 };
                                    let (pr, presp) =
                                        ui.allocate_exact_size(vec2(pill_w, 22.0), Sense::click());
                                    a11y_button(ui, &presp, &format!("Equalizer preset: {}", cfg.preset_name));
                                    ui.painter().rect_filled(
                                        pr,
                                        11.0,
                                        if presp.hovered() {
                                            pal.control_hover
                                        } else {
                                            pal.control_bg
                                        },
                                    );
                                    if compact {
                                        let lx = pr.left() + 14.0;
                                        let cy = pr.center().y;
                                        for dy in [-3.5_f32, 0.0, 3.5] {
                                            ui.painter().circle_filled(pos2(lx, cy + dy), 1.0, pal.text_primary);
                                            ui.painter().line_segment(
                                                [pos2(lx + 3.0, cy + dy), pos2(lx + 11.0, cy + dy)],
                                                Stroke::new(1.3_f32, pal.text_primary),
                                            );
                                        }
                                    } else {
                                        let spark_r = Rect::from_min_size(
                                            pos2(pr.left() + 8.0, pr.center().y - 5.0),
                                            vec2(22.0, 10.0),
                                        );
                                        draw_eq_sparkline(ui.painter(), spark_r, &cfg.bands_db, pal.text_primary);
                                        ui.painter().text(
                                            pos2(pr.left() + 36.0, pr.center().y),
                                            Align2::LEFT_CENTER,
                                            &cfg.preset_name,
                                            egui::FontId::proportional(11.5),
                                            pal.text_primary,
                                        );
                                    }
                                    let cx = pr.right() - 11.0;
                                    let cy = pr.center().y;
                                    let cs = Stroke::new(1.2_f32, pal.text_primary);
                                    ui.painter().line_segment([pos2(cx - 2.3, cy - 1.4), pos2(cx, cy - 3.8)], cs);
                                    ui.painter().line_segment([pos2(cx, cy - 3.8), pos2(cx + 2.3, cy - 1.4)], cs);
                                    ui.painter().line_segment([pos2(cx - 2.3, cy + 1.4), pos2(cx, cy + 3.8)], cs);
                                    ui.painter().line_segment([pos2(cx, cy + 3.8), pos2(cx + 2.3, cy + 1.4)], cs);

                                    let presp = if compact {
                                        presp.on_hover_text(format!("Preset: {}", cfg.preset_name))
                                    } else {
                                        presp
                                    };
                                    if presp.clicked() {
                                        ui.memory_mut(|m| m.toggle_popup(pid));
                                    }
                                    egui::popup_below_widget(
                                        ui,
                                        pid,
                                        &presp,
                                        egui::PopupCloseBehavior::CloseOnClick,
                                        |ui| {
                                            egui::ScrollArea::vertical().max_height(260.0).show(
                                                ui,
                                                |ui| {
                                                    ui.set_min_width(170.0);
                                                    for preset in &FACTORY_EQ_PRESETS {
                                                        let sel = cfg.preset_name == preset.name;
                                                        if ui
                                                            .selectable_label(sel, preset.name)
                                                            .clicked()
                                                        {
                                                            cfg.preset_name = preset.name.to_string();
                                                            cfg.bands_db = preset.bands_db;
                                                        }
                                                    }
                                                },
                                            );
                                        },
                                    );

                                    if !compact {
                                        ui.label(
                                            RichText::new("Preset:")
                                                .size(11.5)
                                                .color(pal.text_secondary),
                                        );
                                    }
                                });
                            }
                            EffectItem::HeadphoneEq(cfg) => {
                                if title_resp.clicked() {
                                    open_hpeq_idx = Some(fx_i);
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if remove_button(ui, &fx_name, pal.text_primary)
                                        .clicked()
                                    {
                                        remove_fx_idx = Some(fx_i);
                                    }
                                    if pill_dropdown_button(ui, &cfg.profile_name, pal).clicked() {
                                        open_hpeq_idx = Some(fx_i);
                                    }
                                });
                            }
                            EffectItem::AudioUnit(cfg) => {
                                let presets = self.au_live.get(&cfg.id).map(|h| h.0.presets.clone()).unwrap_or_default();
                                let live = self.au_live.get(&cfg.id).cloned();
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if remove_button(ui, &fx_name, pal.text_primary).clicked() {
                                        remove_fx_idx = Some(fx_i);
                                    }
                                    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                                    if resp.clicked() {
                                        cfg.expanded = !cfg.expanded;
                                    }
                                    let bg = if resp.hovered() { pal.control_hover } else { pal.control_bg };
                                    draw_chevron_circle(ui.painter(), rect.center(), 9.5, bg, pal.text_primary, cfg.expanded);
                                    a11y_toggle(ui, &resp, cfg.expanded, &format!("{fx_name} controls"));
                                    if let Some(h) = live.as_ref().filter(|h| h.0.has_window()) {
                                        let wresp = pill_button(ui, "Window", pal).on_hover_text("Open the effect's own interface");
                                        a11y_button(ui, &wresp, &format!("Open {fx_name} window"));
                                        if wresp.clicked() {
                                            match self.au_windows.get(&cfg.id) {
                                                Some(w) if w.shows(&h.0) => w.show(),
                                                _ => match crate::audio_units::AuWindow::open(&h.0) {
                                                    Ok(w) => {
                                                        self.au_windows.insert(cfg.id, w);
                                                    }
                                                    Err(e) => au_window_err = Some(e),
                                                },
                                            }
                                        }
                                    }
                                    if let (false, Some(h)) = (presets.is_empty(), live) {
                                        let pid = ui.make_persistent_id(("au_preset", cfg.id));
                                        let shown = if cfg.preset.is_empty() { "Preset" } else { cfg.preset.as_str() };
                                        let presp = pill_dropdown_button(ui, shown, pal);
                                        if presp.clicked() {
                                            ui.memory_mut(|m| m.toggle_popup(pid));
                                        }
                                        egui::popup_below_widget(ui, pid, &presp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                                            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                                ui.set_min_width(170.0);
                                                for (n, name) in &presets {
                                                    if ui.selectable_label(cfg.preset == *name, name).clicked() && h.0.load_preset(*n) {
                                                        cfg.preset = name.clone();
                                                        cfg.params = h.0.params.iter().map(|p| (p.id, h.0.get(p.id))).collect();
                                                    }
                                                }
                                            });
                                        });
                                    }
                                });
                            }
                            EffectItem::Balance(cfg) => {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if remove_button(ui, &fx_name, pal.text_primary)
                                        .clicked()
                                    {
                                        remove_fx_idx = Some(fx_i);
                                    }
                                    ui.label(
                                        RichText::new("R")
                                            .size(12.0)
                                            .color(pal.text_secondary),
                                    );
                                    let bal_w = if compact { 120.0 } else { 150.0 };
                                    balance_slider(ui, &mut cfg.balance, bal_w, pal)
                                        .on_hover_text("Drag to adjust L/R Balance (double-click to center)");
                                    ui.label(
                                        RichText::new("L")
                                            .size(12.0)
                                            .color(pal.text_secondary),
                                    );
                                });
                            }
                        }
                    });
                    if let EffectItem::AudioUnit(cfg) = &mut ch.effects[fx_i] {
                        if cfg.expanded {
                            au_controls(ui, cfg, self.au_live.get(&cfg.id), self.au_failed.get(&cfg.id), pal);
                        }
                    }
                });

            ui.add_space(5.0);
        }

        if let Some(e) = au_window_err {
            self.model.toast(e);
        }
        // Handle remove/toggle actions
        if let Some(ri) = remove_fx_idx {
            let ch = if is_system {
                &mut self.model.system_channels[ch_idx]
            } else {
                &mut self.model.app_channels[ch_idx]
            };
            ch.effects.remove(ri);
            let max_v = ch.max_volume();
            if ch.volume > max_v {
                ch.volume = max_v;
            }
            if self.model.open_eq_editor == Some((is_system, ch_idx, ri)) {
                self.model.open_eq_editor = None;
            }
        }
        if let Some(ti) = toggle_eq_idx {
            if self.model.open_eq_editor == Some((is_system, ch_idx, ti)) {
                self.model.open_eq_editor = None;
            } else {
                self.model.open_eq_editor = Some((is_system, ch_idx, ti));
            }
        }
        if let Some(hi) = open_hpeq_idx {
            self.model.open_hpeq_browser = Some((is_system, ch_idx, hi));
        }

        // Bottom controls bar of FX rack: Add Effect | Timed Mute | Options
        ui.horizontal(|ui| {
            if takes_fx {
            // Add Effect menu
            let add_id = ui.make_persistent_id(format!("add_fx_{}_{}", is_system, ch_idx));
            let add_resp = pill_dropdown_button(ui, "Add Effect", pal);
            if add_resp.clicked() {
                self.au_list = None; // read again, so a plugin installed since shows up
                ui.memory_mut(|m| m.toggle_popup(add_id));
            }
            egui::popup_below_widget(
                ui,
                add_id,
                &add_resp,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_min_width(165.0);
                    let ch = if is_system {
                        &mut self.model.system_channels[ch_idx]
                    } else {
                        &mut self.model.app_channels[ch_idx]
                    };
                    if ui.button("Volume Overdrive (up to 4x)").clicked() {
                        ch.effects
                            .push(EffectItem::VolumeOverdrive(VolumeOverdriveConfig::default()));
                    }
                    if ui.button("10-Band EQ").clicked() {
                        ch.effects
                            .push(EffectItem::TenBandEq(TenBandEqConfig::with_preset(
                                "Small Speakers",
                            )));
                    }
                    if ui.button("Headphone EQ (AutoEq)").clicked() {
                        let new_i = ch.effects.len();
                        ch.effects
                            .push(EffectItem::HeadphoneEq(HeadphoneEqConfig::default()));
                        self.model.open_hpeq_browser = Some((is_system, ch_idx, new_i));
                    }
                    if ui.button("Balance (L / R)").clicked() {
                        ch.effects.push(EffectItem::Balance(BalanceConfig::default()));
                    }
                    let list = self.au_list.get_or_insert_with(crate::audio_units::list_effects);
                    if !list.is_empty() {
                        ui.separator();
                        ui.label(RichText::new("Audio Units").size(11.0).color(pal.text_secondary));
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for info in list.iter() {
                                if ui.button(&info.name).clicked() {
                                    ch.effects.push(EffectItem::AudioUnit(crate::model::AudioUnitConfig::new(info)));
                                }
                            }
                        });
                    }
                },
            );
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Options menu (icon-only in compact mode)
                let opt_id = ui.make_persistent_id(format!("opt_fx_{}_{}", is_system, ch_idx));
                let opt_resp = if compact {
                    compact_options_button(ui, pal).on_hover_text("Channel Options")
                } else {
                    pill_badge_button(ui, "gear", "Options", false, pal)
                };
                if opt_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(opt_id));
                }
                egui::popup_below_widget(
                    ui,
                    opt_id,
                    &opt_resp,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(175.0);
                        let ch = if is_system {
                            &mut self.model.system_channels[ch_idx]
                        } else {
                            &mut self.model.app_channels[ch_idx]
                        };
                        if ui.button("Reset Volume to 100%").clicked() {
                            ch.volume = 1.0;
                            ch.muted = false;
                            ch.timed_mute = None;
                        }
                        if ui.button("Clear All Effects").clicked() {
                            ch.effects.clear();
                            if ch.volume > 1.0 {
                                ch.volume = 1.0;
                            }
                        }
                        if !is_system {
                            ui.separator();
                            if ui
                                .button(
                                    RichText::new("Remove Application").color(pal.mute_pink),
                                )
                                .clicked()
                            {
                                remove_app = true;
                            }
                        }
                    },
                );

                // Timed Mute menu (icon-only in compact mode)
                let tm_id = ui.make_persistent_id(format!("tm_fx_{}_{}", is_system, ch_idx));
                let (tm_active, tm_label) = {
                    let ch = if is_system {
                        &self.model.system_channels[ch_idx]
                    } else {
                        &self.model.app_channels[ch_idx]
                    };
                    if let Some(tm) = &ch.timed_mute {
                        let mins = (tm.remaining_secs / 60.0).ceil() as u32;
                        (true, format!("{}m left", mins))
                    } else {
                        (false, "Timed Mute".into())
                    }
                };
                let tm_resp = if compact {
                    compact_timed_mute_button(ui, tm_active, pal).on_hover_text(&tm_label)
                } else {
                    pill_badge_button(ui, "clock", &tm_label, true, pal)
                };
                if tm_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(tm_id));
                }
                egui::popup_below_widget(
                    ui,
                    tm_id,
                    &tm_resp,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(155.0);
                        let ch = if is_system {
                            &mut self.model.system_channels[ch_idx]
                        } else {
                            &mut self.model.app_channels[ch_idx]
                        };
                        for (label, secs) in [
                            ("Mute for 5 Minutes", 300.0),
                            ("Mute for 15 Minutes", 900.0),
                            ("Mute for 30 Minutes", 1800.0),
                            ("Mute for 1 Hour", 3600.0),
                            ("Mute for 2 Hours", 7200.0),
                        ] {
                            if ui.button(label).clicked() {
                                ch.muted = true;
                                ch.timed_mute = Some(TimedMuteState {
                                    total_secs: secs,
                                    remaining_secs: secs,
                                });
                            }
                        }
                        if ch.timed_mute.is_some() {
                            ui.separator();
                            if ui.button("Cancel Timed Mute").clicked() {
                                ch.timed_mute = None;
                                ch.muted = false;
                            }
                        }
                    },
                );
            });
        });

        remove_app
    }

    /// Renders the iconic 10-Band EQ Graphic Equalizer card (matching `screenshot-fx.png`!).
    fn render_eq_editor_card(
        &mut self,
        ui: &mut Ui,
        is_system: bool,
        ch_idx: usize,
        fx_idx: usize,
        pal: &Palette,
    ) {
        let mut close_requested = false;
        let channel_name = if is_system {
            self.model.system_channels[ch_idx].name.clone()
        } else {
            self.model.app_channels[ch_idx].name.clone()
        };

        Frame::new()
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                let ch = if is_system {
                    &mut self.model.system_channels[ch_idx]
                } else {
                    &mut self.model.app_channels[ch_idx]
                };
                let Some(EffectItem::TenBandEq(cfg)) = ch.effects.get_mut(fx_idx) else {
                    close_requested = true;
                    return;
                };

                // Top header: Pin/Close + "10-Band EQ" + Channel subtitle + Master Toggle Switch
                ui.horizontal(|ui| {
                    let (p_rect, p_resp) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::click());
                    a11y_button(ui, &p_resp, "Close 10-Band EQ editor");
                    draw_pin_icon(ui.painter(), p_rect.center(), pal.accent, true);
                    if p_resp.on_hover_text("Close 10-Band EQ editor").clicked() {
                        close_requested = true;
                    }
                    ui.label(
                        RichText::new("10-Band EQ")
                            .size(14.5)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.label(
                        RichText::new(format!("— {}", channel_name))
                            .size(11.5)
                            .color(pal.text_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        capsule_switch(ui, &mut cfg.enabled, "10-Band EQ (editor)", pal);
                    });
                });

                ui.add_space(10.0);

                // Band frequency headers: Preamp | 32Hz .. 16kHz (fixed single-line columns!)
                let fader_h = 144.0;
                let col_w = 32.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;

                    // Preamp column
                    ui.vertical(|ui| {
                        ui.set_width(42.0);
                        ui.with_layout(Layout::top_down(Align::Center), |ui| {
                            let (lr, _) = ui.allocate_exact_size(vec2(42.0, 15.0), Sense::hover());
                            ui.painter().text(
                                lr.center(),
                                Align2::CENTER_CENTER,
                                "Preamp",
                                egui::FontId::proportional(11.0),
                                pal.text_primary,
                            );
                            ui.add_space(4.0);
                            vertical_eq_fader(ui, "Preamp", &mut cfg.preamp_db, fader_h, pal);
                            ui.add_space(3.0);
                            let txt = if cfg.preamp_db.abs() < 0.05 {
                                "0".to_string()
                            } else {
                                format!("{:.1}", cfg.preamp_db)
                            };
                            let (vr, _) = ui.allocate_exact_size(vec2(42.0, 14.0), Sense::hover());
                            ui.painter().text(
                                vr.center(),
                                Align2::CENTER_CENTER,
                                txt,
                                egui::FontId::proportional(11.0),
                                pal.accent_ink,
                            );
                        });
                    });

                    // dB scale labels (+12dB .. -12dB) aligned precisely to fader ends
                    let (scale_rect, _) =
                        ui.allocate_exact_size(vec2(30.0, 19.0 + fader_h + 17.0), Sense::hover());
                    let track_top = scale_rect.top() + 19.0 + 7.0;
                    let track_bot = scale_rect.top() + 19.0 + fader_h - 7.0;
                    let labels = ["+12", "+6", "0", "-6", "-12"]; // dB; "-12dB" no longer fits 30 pt at 11 pt
                    for (li, lbl) in labels.iter().enumerate() {
                        let gy = track_top + (li as f32 / 4.0) * (track_bot - track_top);
                        ui.painter().text(
                            pos2(scale_rect.right() - 2.0, gy),
                            Align2::RIGHT_CENTER,
                            *lbl,
                            egui::FontId::proportional(11.0),
                            pal.text_muted,
                        );
                    }

                    // Background horizontal gridlines behind the 10 band faders
                    let grid_left = ui.cursor().min.x;
                    let grid_w = 10.0 * (col_w + 2.0) - 2.0;
                    for g in 0..5 {
                        let gy = track_top + (g as f32 / 4.0) * (track_bot - track_top);
                        let stroke = if g == 2 {
                            Stroke::new(1.0_f32, pal.card_border)
                        } else {
                            Stroke::new(0.8_f32, pal.eq_grid)
                        };
                        ui.painter().line_segment(
                            [pos2(grid_left, gy), pos2(grid_left + grid_w, gy)],
                            stroke,
                        );
                    }

                    // 10 Frequency Band Faders (strictly single-line labels, never wrapping!)
                    for b in 0..10 {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                                let (lr, _) =
                                    ui.allocate_exact_size(vec2(col_w, 15.0), Sense::hover());
                                ui.painter().text(
                                    lr.center(),
                                    Align2::CENTER_CENTER,
                                    EQ_BAND_LABELS[b].trim_end_matches("Hz"), // "125Hz 250Hz" touch at 11 pt
                                    egui::FontId::proportional(11.0),
                                    pal.text_primary,
                                );
                                ui.add_space(4.0);
                                if vertical_eq_fader(ui, EQ_BAND_LABELS[b], &mut cfg.bands_db[b], fader_h, pal)
                                    .changed()
                                {
                                    cfg.preset_name = "Custom".into();
                                }
                                ui.add_space(3.0);
                                let v = cfg.bands_db[b];
                                let txt = if v.abs() < 0.05 {
                                    "0".to_string()
                                } else {
                                    format!("{:.1}", v)
                                };
                                let (vr, _) =
                                    ui.allocate_exact_size(vec2(col_w, 14.0), Sense::hover());
                                ui.painter().text(
                                    vr.center(),
                                    Align2::CENTER_CENTER,
                                    txt,
                                    egui::FontId::proportional(11.0),
                                    pal.accent_ink,
                                );
                            });
                        });
                    }
                });

                ui.add_space(10.0);

                // Bottom preset selector row (matches screenshot-fx.png)
                ui.horizontal(|ui| {
                    if pill_button(ui, "Flatten", pal).clicked() {
                        cfg.preamp_db = 0.0;
                        cfg.bands_db = [0.0; 10];
                        cfg.preset_name = "Flat (Off)".into();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pid = ui.make_persistent_id("eq_card_preset_dd");
                        let (pr, presp) =
                            ui.allocate_exact_size(vec2(170.0, 24.0), Sense::click());
                        a11y_button(ui, &presp, "Equalizer preset (editor)");
                        ui.painter().rect_filled(
                            pr,
                            11.0,
                            if presp.hovered() {
                                pal.control_hover
                            } else {
                                pal.control_bg
                            },
                        );
                        let spark_r = Rect::from_min_size(
                            pos2(pr.left() + 10.0, pr.center().y - 5.0),
                            vec2(24.0, 10.0),
                        );
                        draw_eq_sparkline(ui.painter(), spark_r, &cfg.bands_db, pal.text_primary);
                        ui.painter().text(
                            pos2(pr.left() + 40.0, pr.center().y),
                            Align2::LEFT_CENTER,
                            &cfg.preset_name,
                            egui::FontId::proportional(12.0),
                            pal.text_primary,
                        );
                        ui.painter().text(
                            pos2(pr.right() - 10.0, pr.center().y),
                            Align2::CENTER_CENTER,
                            "↕",
                            egui::FontId::proportional(11.0),
                            pal.text_secondary,
                        );
                        if presp.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(pid));
                        }
                        egui::popup_below_widget(
                            ui,
                            pid,
                            &presp,
                            egui::PopupCloseBehavior::CloseOnClick,
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(260.0)
                                    .show(ui, |ui| {
                                        ui.set_min_width(180.0);
                                        for preset in &FACTORY_EQ_PRESETS {
                                            let sel = cfg.preset_name == preset.name;
                                            if ui.selectable_label(sel, preset.name).clicked() {
                                                cfg.preset_name = preset.name.to_string();
                                                cfg.bands_db = preset.bands_db;
                                            }
                                        }
                                    });
                            },
                        );

                        ui.label(
                            RichText::new("Preset:")
                                .size(12.0)
                                .color(pal.text_secondary),
                        );
                    });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new("Double-click a slider to reset it to 0 dB.")
                        .size(11.0)
                        .color(pal.text_muted),
                );
            });

        if close_requested {
            self.model.open_eq_editor = None;
        }
    }

    fn render_hpeq_browser_panel(
        &mut self,
        ui: &mut Ui,
        is_system: bool,
        ch_idx: usize,
        fx_idx: usize,
        pal: &Palette,
    ) {
        Frame::new()
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Headphone EQ Profiles (AutoEq Parametric)")
                            .size(14.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_button(ui, "Done", pal).clicked() {
                            self.model.open_hpeq_browser = None;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Search:").size(12.0).color(pal.text_secondary));
                    ui.text_edit_singleline(&mut self.model.hpeq_search);
                });
                ui.add_space(8.0);

                let q = self.model.hpeq_search.to_lowercase();
                // Thousands of AutoEq profiles: draw only the first matches, the search narrows the rest.
                const SHOWN: usize = 100;
                let matching: Vec<&crate::dsp::HeadphoneProfile> = self
                    .model
                    .headphone_profiles
                    .iter()
                    .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.category.to_lowercase().contains(&q))
                    .collect();
                let total = matching.len();
                let profiles: Vec<crate::dsp::HeadphoneProfile> = matching.into_iter().take(SHOWN).cloned().collect();
                if total > SHOWN {
                    ui.label(
                        RichText::new(format!("Showing {SHOWN} of {total}. Type a model name to narrow the list."))
                            .size(11.0)
                            .color(pal.text_secondary),
                    );
                } else if total == 0 {
                    ui.label(RichText::new("No headphones match.").size(11.0).color(pal.text_secondary));
                }
                let current = {
                    let ch = if is_system {
                        self.model.system_channels.get(ch_idx)
                    } else {
                        self.model.app_channels.get(ch_idx)
                    };
                    ch.and_then(|c| c.effects.get(fx_idx))
                        .and_then(|e| match e {
                            EffectItem::HeadphoneEq(cfg) => Some(cfg.profile_name.clone()),
                            _ => None,
                        })
                        .unwrap_or_default()
                };

                for prof in profiles {
                    let sel = prof.name == current;
                    let fill = if sel { pal.accent_card_bg } else { pal.outer_bg };
                    let stroke = if sel {
                        Stroke::new(1.5_f32, pal.accent)
                    } else {
                        Stroke::NONE
                    };
                    Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&prof.name)
                                            .size(12.5)
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}  •  Preamp: {:.1} dB  •  {} parametric filters",
                                            prof.category,
                                            prof.preamp_db,
                                            prof.bands.len()
                                        ))
                                        .size(11.0)
                                        .color(pal.text_secondary),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_button(ui, if sel { "Selected" } else { "Select" }, pal)
                                        .clicked()
                                    {
                                        let ch = if is_system {
                                            self.model.system_channels.get_mut(ch_idx)
                                        } else {
                                            self.model.app_channels.get_mut(ch_idx)
                                        };
                                        if let Some(EffectItem::HeadphoneEq(cfg)) =
                                            ch.and_then(|c| c.effects.get_mut(fx_idx))
                                        {
                                            cfg.profile_name = prof.name.clone();
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            });
    }

    fn render_output_groups_panel(&mut self, ui: &mut Ui, pal: &Palette) {
        Frame::new()
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Output Groups")
                            .size(14.5)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_button(ui, "Done", pal).clicked() {
                            self.model.show_output_groups_modal = false;
                            self.model.save_persisted();
                            // A group in use plays to its new member list right away.
                            for ch in self.model.system_channels.clone() {
                                if self.model.output_groups.iter().any(|g| g.name == ch.device_name) {
                                    self.use_output_group(&ch.id, &ch.device_name);
                                }
                            }
                        }
                    });
                });
                ui.label(
                    RichText::new("Combine multiple output devices to play audio simultaneously.")
                        .size(11.5)
                        .color(pal.text_secondary),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.model.new_group_name);
                    if pill_button(ui, "+ Create Group", pal).clicked() {
                        let name = self.model.new_group_name.trim().to_string();
                        if !name.is_empty() {
                            self.model.output_groups.push(OutputGroup {
                                name,
                                device_names: vec![],
                            });
                            self.model.new_group_name.clear();
                            self.model.save_persisted();
                        }
                    }
                });
                ui.add_space(8.0);

                let group_names: Vec<String> = self.model.output_groups.iter().map(|g| g.name.clone()).collect();
                let out_devs: Vec<String> = self
                    .model
                    .devices
                    .iter()
                    .filter(|d| d.is_output && !group_names.contains(&d.name))
                    .map(|d| d.name.clone())
                    .collect();

                let mut del_idx = None;
                for (gi, grp) in self.model.output_groups.iter_mut().enumerate() {
                    Frame::new()
                        .fill(pal.outer_bg)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&grp.name)
                                        .size(12.5)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .button(RichText::new("Delete").color(pal.mute_pink))
                                        .clicked()
                                    {
                                        del_idx = Some(gi);
                                    }
                                });
                            });
                            for dname in &out_devs {
                                let mut included = grp.device_names.contains(dname);
                                if ui.checkbox(&mut included, dname).changed() {
                                    if included {
                                        grp.device_names.push(dname.clone());
                                    } else {
                                        grp.device_names.retain(|n| n != dname);
                                    }
                                }
                            }
                        });
                    ui.add_space(6.0);
                }
                if let Some(di) = del_idx {
                    let g = self.model.output_groups.remove(di);
                    #[cfg(target_os = "macos")]
                    if !self.model.screenshot_mode {
                        crate::audio_tap::destroy_output_group(&g.name);
                    }
                    let _ = g;
                    self.model.save_persisted();
                }
            });
    }

    fn render_footer(&mut self, ui: &mut Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            // Left: ★ Add Favorite
            let fav_id = ui.make_persistent_id("footer_add_fav");
            let fav_resp = pill_badge_button(ui, "plus", "Add App", true, pal);
            if fav_resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(fav_id));
            }
            egui::popup_below_widget(
                ui,
                fav_id,
                &fav_resp,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_min_width(195.0);
                    ui.label(
                        RichText::new("Add Application")
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                    if self.model.running_apps.is_empty() {
                        ui.label("No running apps found.");
                    } else {
                        let apps = self.model.running_apps.clone();
                        for app in apps.into_iter().take(8) {
                            let short = app
                                .rsplit('.')
                                .next()
                                .unwrap_or(&app)
                                .to_string();
                            let exists = self.model.app_channels.iter().any(|c| c.name == short);
                            if !exists && ui.button(&short).clicked() {
                                let new_id = format!("mac_{}", self.model.app_channels.len() + 1);
                                self.model.app_channels.push(AudioSourceChannel {
                                    id: new_id,
                                    name: short,
                                    is_system: false,
                                    badge: AppBadgeKind::GenericApp,
                                    favorite: true,
                                    volume: 1.0,
                                    muted: false,
                                    magic_boost: false,
                                    device_name: "No Redirect".into(),
                                    device_icon: DeviceIconKind::Virtual,
                                    effects: vec![],
                                    fx_expanded: false,
                                    timed_mute: None,
                                    active_audio: false,
                                    sim_phase: 0.7,
                                    meter: Default::default(),
                                });
                            }
                        }
                    }
                },
            );

            // Center status toast if active
            if let Some((msg, _)) = &self.model.status_toast {
                ui.add_space(12.0);
                ui.label(RichText::new(msg).size(11.0).color(pal.accent_ink));
            }

            // Right: Quick Configs
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let qc_id = ui.make_persistent_id("footer_quick_configs");
                let qc_resp = pill_badge_button(ui, "layers", "Scenes", true, pal);
                if qc_resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(qc_id));
                }
                egui::popup_below_widget(
                    ui,
                    qc_id,
                    &qc_resp,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(210.0);
                        ui.label(
                            RichText::new("Saved Scenes")
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        if self.model.quick_configs.is_empty() {
                            ui.label(
                                RichText::new("No Scenes Saved")
                                    .size(11.5)
                                    .color(pal.text_secondary),
                            );
                        } else {
                            let names: Vec<String> = self
                                .model
                                .quick_configs
                                .iter()
                                .map(|c| c.name.clone())
                                .collect();
                            let mut load_i = None;
                            let mut del_i = None;
                            for (i, n) in names.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.button(n).clicked() {
                                        load_i = Some(i);
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .button(RichText::new("×").color(pal.mute_pink))
                                            .clicked()
                                        {
                                            del_i = Some(i);
                                        }
                                    });
                                });
                            }
                            if let Some(i) = load_i {
                                self.model.load_quick_config(i);
                                self.push_system_rows();
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if let Some(i) = del_i {
                                self.model.quick_configs.remove(i);
                                self.model.save_persisted();
                            }
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.model.new_config_name)
                                    .hint_text("Config name...")
                                    .desired_width(120.0),
                            );
                            if ui.button("Save").clicked() {
                                let name = self.model.new_config_name.clone();
                                self.model.save_quick_config(name);
                                self.model.new_config_name.clear();
                                ui.memory_mut(|m| m.close_popup());
                            }
                        });
                    },
                );
            });
        });
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;

/// One read of the system's audio state, made off the UI thread.
struct SystemRead {
    started: std::time::Instant,
    devices: Vec<crate::model::AudioDeviceInfo>,
    defaults: (Option<String>, Option<String>, Option<String>),
    apps: Vec<crate::audio_mac::AudioApp>,
    alert: Option<f32>,
}

impl SystemRead {
    fn now(with_alert: bool) -> Self {
        let b = AudioBackend::new(false);
        Self {
            started: std::time::Instant::now(),
            devices: b.enumerate_devices(),
            defaults: b.default_device_names(),
            apps: b.audio_apps(),
            alert: if with_alert { AudioBackend::read_alert_volume() } else { None },
        }
    }
}

/// An Audio Unit's parameters as rows of sliders (on/off ones as checkboxes), applied live.
fn au_controls(
    ui: &mut Ui,
    cfg: &mut crate::model::AudioUnitConfig,
    live: Option<&crate::audio_units::AuHandle>,
    failed: Option<&String>,
    pal: &Palette,
) {
    let Some(h) = live else {
        let why = failed.map_or("Opening…", |s| s.as_str());
        ui.label(RichText::new(why).size(11.5).color(pal.text_secondary));
        return;
    };
    if h.0.params.is_empty() {
        ui.label(RichText::new("This effect has no adjustable controls.").size(11.5).color(pal.text_secondary));
        return;
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt(("au_params", cfg.id)).max_height(220.0).show(ui, |ui| {
        for p in &h.0.params {
            let label = format!("{}: {}", cfg.name, p.name);
            let mut v = cfg.params.iter().find(|(id, _)| *id == p.id).map_or(p.default, |e| e.1);
            let before = v;
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(130.0, 18.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(130.0);
                    ui.add(egui::Label::new(RichText::new(&p.name).size(11.5).color(pal.text_primary)).truncate());
                });
                if p.unit == 2 {
                    let mut on = v >= 0.5;
                    let resp = ui.checkbox(&mut on, "");
                    a11y_toggle(ui, &resp, on, &label);
                    v = if on { 1.0 } else { 0.0 };
                } else {
                    ui.spacing_mut().slider_width = (ui.available_width() - 100.0).max(60.0); // room for the value box with its unit
                    let mut s = egui::Slider::new(&mut v, p.min..=p.max);
                    if p.unit == 1 {
                        s = s.step_by(1.0);
                    }
                    // AudioUnitParameterUnit codes
                    s = s.suffix(match p.unit {
                        3 => " %",
                        4 => " s",
                        8 => " Hz",
                        13 => " dB",
                        24 => " ms",
                        _ => "",
                    });
                    let resp = ui.add(s);
                    a11y(ui, &resp, egui::WidgetInfo::slider(true, v as f64, &label));
                }
            });
            if v != before {
                h.0.set(p.id, v);
                match cfg.params.iter_mut().find(|(id, _)| *id == p.id) {
                    Some(e) => e.1 = v,
                    None => cfg.params.push((p.id, v)),
                }
                cfg.preset.clear();
            }
        }
    });
}
