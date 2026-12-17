use crate::dsp::{all_headphone_profiles, HeadphoneProfile, MeterState, FACTORY_EQ_PRESETS};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceIconKind {
    BuiltInMac,
    Speaker,
    Headphones,
    Microphone,
    Bluetooth,
    AirPlay,
    Group,
    Virtual,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: u32,
    pub name: String,
    pub icon: DeviceIconKind,
    pub is_output: bool,
    pub is_input: bool,
    pub is_airplay: bool,
    pub sample_rate: f64,
    pub available_sample_rates: Vec<f64>,
    pub volume: f32,
    pub muted: bool,
    /// Stable across reboots and reconnects; keys nicknames, max volume and the preferred order.
    pub uid: String,
    pub out_channels: u32,
    pub in_channels: u32,
    /// Input-side volume of a device that has both sides (`volume` is then the output's).
    pub in_volume: f32,
    /// Output channels (1-based) that carry left and right.
    pub stereo_pair: (u32, u32),
    /// Output balance, 0 = left, 0.5 = centered, 1 = right; None if the device has none.
    pub balance: Option<f32>,
    /// Process holding the device exclusively ("hog mode"), if any.
    #[serde(default)]
    pub hog_pid: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppBadgeKind {
    Browser,
    WebCompass,
    MusicNote,
    MediaCone,
    VoiceWave,
    Terminal,
    GenericApp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VolumeOverdriveConfig {
    pub enabled: bool,
    /// 1, 2, 3, or 4 (1x .. 4x = up to 400%).
    pub multiplier: u8,
}

impl Default for VolumeOverdriveConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            multiplier: 1,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TenBandEqConfig {
    pub enabled: bool,
    pub preset_name: String,
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

impl Default for TenBandEqConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            preset_name: "Flat (Off)".into(),
            preamp_db: 0.0,
            bands_db: [0.0; 10],
        }
    }
}

impl TenBandEqConfig {
    pub fn with_preset(name: &str) -> Self {
        if let Some(p) = FACTORY_EQ_PRESETS.iter().find(|p| p.name == name) {
            Self {
                enabled: true,
                preset_name: p.name.to_string(),
                preamp_db: 0.0,
                bands_db: p.bands_db,
            }
        } else {
            Self::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeadphoneEqConfig {
    pub enabled: bool,
    pub profile_name: String,
}

impl Default for HeadphoneEqConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            profile_name: "Open-Back Reference Over-Ear".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BalanceConfig {
    pub enabled: bool,
    /// -1.0 (Left) .. +1.0 (Right)
    pub balance: f32,
}

impl Default for BalanceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            balance: 0.0,
        }
    }
}

/// An Audio Unit effect in a row. The live instance is kept by the UI (`SoundControlApp::au_live`), keyed by `id`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioUnitConfig {
    pub enabled: bool,
    /// Unique per effect in the rack, so the instance survives reordering and removals.
    pub id: u64,
    pub name: String,
    /// type, subtype, manufacturer
    pub kind: [u32; 3],
    /// Parameter values (id, value), restored when the unit opens.
    pub params: Vec<(u32, f32)>,
    #[serde(default)]
    pub preset: String,
    #[serde(default)]
    pub expanded: bool,
}

impl AudioUnitConfig {
    pub fn new(info: &crate::audio_units::AuInfo) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let id = nanos ^ NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self { enabled: true, id, name: info.name.clone(), kind: info.kind, params: Vec::new(), preset: String::new(), expanded: true }
    }

    pub fn info(&self) -> crate::audio_units::AuInfo {
        crate::audio_units::AuInfo { name: self.name.clone(), kind: self.kind }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EffectItem {
    VolumeOverdrive(VolumeOverdriveConfig),
    TenBandEq(TenBandEqConfig),
    HeadphoneEq(HeadphoneEqConfig),
    Balance(BalanceConfig),
    AudioUnit(AudioUnitConfig),
}

impl EffectItem {
    pub fn title(&self) -> &str {
        match self {
            EffectItem::VolumeOverdrive(_) => "Volume Overdrive",
            EffectItem::TenBandEq(_) => "10-Band EQ",
            EffectItem::HeadphoneEq(_) => "Headphone EQ",
            EffectItem::Balance(_) => "Balance",
            EffectItem::AudioUnit(c) => &c.name,
        }
    }

    pub fn is_enabled(&self) -> bool {
        match self {
            EffectItem::VolumeOverdrive(c) => c.enabled,
            EffectItem::TenBandEq(c) => c.enabled,
            EffectItem::HeadphoneEq(c) => c.enabled,
            EffectItem::Balance(c) => c.enabled,
            EffectItem::AudioUnit(c) => c.enabled,
        }
    }

    pub fn set_enabled(&mut self, v: bool) {
        match self {
            EffectItem::VolumeOverdrive(c) => c.enabled = v,
            EffectItem::TenBandEq(c) => c.enabled = v,
            EffectItem::HeadphoneEq(c) => c.enabled = v,
            EffectItem::Balance(c) => c.enabled = v,
            EffectItem::AudioUnit(c) => c.enabled = v,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimedMuteState {
    pub total_secs: f32,
    pub remaining_secs: f32,
}

impl TimedMuteState {
    pub fn progress(&self) -> f32 {
        if self.total_secs <= 0.0 {
            0.0
        } else {
            (self.remaining_secs / self.total_secs).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioSourceChannel {
    pub id: String,
    pub name: String,
    pub is_system: bool,
    pub badge: AppBadgeKind,
    pub favorite: bool,
    /// 0.0 .. 1.0 normal, up to 4.0 when Volume Overdrive 4x is active.
    pub volume: f32,
    pub muted: bool,
    pub magic_boost: bool,
    /// None = "No Redirect" (for apps) or current system device id for system rows.
    pub device_name: String,
    pub device_icon: DeviceIconKind,
    pub effects: Vec<EffectItem>,
    pub fx_expanded: bool,
    pub timed_mute: Option<TimedMuteState>,
    pub active_audio: bool,
    pub sim_phase: f32,
    #[serde(skip)]
    pub meter: MeterState,
}

impl AudioSourceChannel {
    pub fn max_volume(&self) -> f32 {
        for fx in &self.effects {
            if let EffectItem::VolumeOverdrive(cfg) = fx {
                if cfg.enabled {
                    return (cfg.multiplier.clamp(1, 4)) as f32;
                }
            }
        }
        1.0
    }

    /// Differs from a fresh app row: worth remembering for next time.
    pub fn is_customized(&self) -> bool {
        self.favorite || self.volume != 1.0 || self.muted || self.magic_boost || !self.effects.is_empty() || self.device_name != "No Redirect"
    }

    pub fn has_active_fx(&self) -> bool {
        self.effects.iter().any(|e| e.is_enabled())
    }

    /// An effect that changes the sound: a centered balance or a flat EQ doesn't, so it doesn't
    /// need Mac audio to go through the tap.
    pub fn has_audible_fx(&self) -> bool {
        self.effects.iter().any(|e| match e {
            EffectItem::TenBandEq(c) => c.enabled && (c.preamp_db != 0.0 || c.bands_db.iter().any(|&b| b != 0.0)),
            EffectItem::Balance(c) => c.enabled && c.balance != 0.0,
            EffectItem::HeadphoneEq(c) => c.enabled,
            EffectItem::AudioUnit(c) => c.enabled,
            EffectItem::VolumeOverdrive(_) => false, // only acts above 100 %, which `volume > 1` covers
        })
    }

    pub fn balance_value(&self) -> f32 {
        for fx in &self.effects {
            if let EffectItem::Balance(cfg) = fx {
                if cfg.enabled {
                    return cfg.balance;
                }
            }
        }
        0.0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutputGroup {
    pub name: String,
    pub device_names: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuickConfig {
    pub name: String,
    pub system_channels: Vec<AudioSourceChannel>,
    pub app_channels: Vec<AudioSourceChannel>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedState {
    pub dark_mode: bool,
    pub compact_mode: bool,
    pub pinned_on_top: bool,
    pub quick_configs: Vec<QuickConfig>,
    pub output_groups: Vec<OutputGroup>,
    /// System rows' effects and Magic Boost (volume, mute and device stay with macOS).
    #[serde(default)]
    pub system_fx: Vec<AudioSourceChannel>,
    /// Apps the user changed or made favorites, restored when the app plays again.
    #[serde(default)]
    pub apps: Vec<AudioSourceChannel>,
    #[serde(default)]
    pub devices: DevicePrefs,
    #[serde(default)]
    pub settings: AppSettings,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum ThemeChoice {
    MatchSystem,
    Light,
    #[default]
    Dark,
}

/// macOS's accent colors, plus SoundControl's own green.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum AccentChoice {
    MatchSystem,
    #[default]
    Marigold,
    Green,
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Graphite,
}

impl AccentChoice {
    pub const ALL: [AccentChoice; 10] = [
        AccentChoice::MatchSystem,
        AccentChoice::Marigold,
        AccentChoice::Green,
        AccentChoice::Blue,
        AccentChoice::Purple,
        AccentChoice::Pink,
        AccentChoice::Red,
        AccentChoice::Orange,
        AccentChoice::Yellow,
        AccentChoice::Graphite,
    ];
    pub fn label(self) -> &'static str {
        match self {
            AccentChoice::MatchSystem => "Match System",
            AccentChoice::Marigold => "Marigold",
            AccentChoice::Green => "Green",
            AccentChoice::Blue => "Blue",
            AccentChoice::Purple => "Purple",
            AccentChoice::Pink => "Pink",
            AccentChoice::Red => "Red",
            AccentChoice::Orange => "Orange",
            AccentChoice::Yellow => "Yellow",
            AccentChoice::Graphite => "Graphite",
        }
    }
    /// macOS's `AppleAccentColor` value (missing means the default, blue).
    pub fn from_apple(v: Option<i32>) -> Self {
        match v {
            Some(-1) => AccentChoice::Graphite,
            Some(0) => AccentChoice::Red,
            Some(1) => AccentChoice::Orange,
            Some(2) => AccentChoice::Yellow,
            Some(3) => AccentChoice::Green,
            Some(5) => AccentChoice::Purple,
            Some(6) => AccentChoice::Pink,
            _ => AccentChoice::Blue,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum MenuIcon {
    #[default]
    Speaker,
    Waves,
    Equalizer,
    /// Fills with the Output volume.
    VolumeLevel,
}

impl MenuIcon {
    pub const ALL: [MenuIcon; 4] = [MenuIcon::Speaker, MenuIcon::Waves, MenuIcon::Equalizer, MenuIcon::VolumeLevel];
    pub fn label(self) -> &'static str {
        match self {
            MenuIcon::Speaker => "Speaker",
            MenuIcon::Waves => "Sound Waves",
            MenuIcon::Equalizer => "Equalizer",
            MenuIcon::VolumeLevel => "Volume Level",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum UpdateChannel {
    #[default]
    Official,
    Test,
}

/// The Settings window's choices.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    /// None in files saved before themes: read from `dark_mode`.
    pub theme: Option<ThemeChoice>,
    pub accent: AccentChoice,
    pub menu_icon: MenuIcon,
    pub volume_feedback: bool,
    pub check_updates: bool,
    pub update_channel: UpdateChannel,
    /// Unix seconds of the last automatic check.
    pub last_update_check: u64,
    /// 0 = lowest latency … 3 = most reliable (the tap's buffer size).
    pub latency: u8,
    /// Apps whose audio SoundControl leaves alone.
    pub excluded_apps: Vec<String>,
    /// Deactivate Processing: Mac audio plays directly, effects and app controls are bypassed.
    pub processing_off: bool,
    /// Hide the AirPlay section of the device menus.
    pub hide_airplay: bool,
    /// Super Volume Keys: the keyboard's volume keys drive SoundControl (needs Accessibility).
    pub super_volume_keys: bool,
    /// Play a sound when the input is muted or unmuted; the menu bar icon also shows a dot.
    pub mic_mute_indicator: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: None,
            accent: AccentChoice::Marigold,
            menu_icon: MenuIcon::Speaker,
            volume_feedback: false,
            check_updates: true,
            update_channel: UpdateChannel::Official,
            last_update_check: 0,
            latency: 2,
            excluded_apps: vec![],
            processing_off: false,
            hide_airplay: false,
            super_volume_keys: false,
            mic_mute_indicator: true,
        }
    }
}

impl AppSettings {
    /// Buffer frames for the tap's aggregate device.
    pub fn buffer_frames(&self) -> u32 {
        [128, 256, 512, 1024][self.latency.min(3) as usize]
    }
}

/// SoundControl's own settings per device, keyed by device UID. macOS doesn't know about them.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DevicePrefs {
    /// Name shown in place of the device's own.
    #[serde(default)]
    pub nicknames: std::collections::BTreeMap<String, String>,
    /// Output volume cap (0..1); missing means 100 %.
    #[serde(default)]
    pub max_volume: std::collections::BTreeMap<String, f32>,
    /// Devices in the order to switch to when they connect, highest first.
    #[serde(default)]
    pub preferred_outputs: Vec<String>,
    #[serde(default)]
    pub preferred_inputs: Vec<String>,
    /// Names of devices in the order lists, to show them while they're disconnected.
    #[serde(default)]
    pub names: std::collections::BTreeMap<String, String>,
}

impl DevicePrefs {
    pub fn max_volume(&self, uid: &str) -> f32 {
        self.max_volume.get(uid).copied().unwrap_or(1.0)
    }

    /// The device's nickname, or its own name.
    pub fn label<'a>(&'a self, dev: &'a AudioDeviceInfo) -> &'a str {
        self.nicknames.get(&dev.uid).map(String::as_str).filter(|n| !n.is_empty()).unwrap_or(&dev.name)
    }

    /// Devices just connected: the one to switch to, if any ranks above `current` (or `current` isn't listed).
    pub fn pick_on_connect(order: &[String], appeared: &[&str], current: &str) -> Option<String> {
        let rank = |uid: &str| order.iter().position(|u| u == uid);
        let best = appeared.iter().filter_map(|u| rank(u)).min()?;
        match rank(current) {
            Some(cur) if cur <= best => None,
            _ => Some(order[best].clone()),
        }
    }
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            dark_mode: true,
            compact_mode: true,
            pinned_on_top: false,
            system_fx: vec![],
            apps: vec![],
            devices: DevicePrefs::default(),
            settings: AppSettings::default(),
            quick_configs: vec![],
            output_groups: vec![OutputGroup {
                name: "Studio Multi-Output".into(),
                device_names: vec![],
            }],
        }
    }
}


pub struct AppModel {
    pub system_expanded: bool,
    pub apps_expanded: bool,
    pub system_channels: Vec<AudioSourceChannel>,
    pub app_channels: Vec<AudioSourceChannel>,
    /// Saved settings per app name, applied when that app gets a row again.
    pub saved_apps: Vec<AudioSourceChannel>,
    pub devices: Vec<AudioDeviceInfo>,
    pub running_apps: Vec<String>,
    pub headphone_profiles: Vec<HeadphoneProfile>,
    pub output_groups: Vec<OutputGroup>,
    pub quick_configs: Vec<QuickConfig>,

    pub dark_mode: bool,
    pub compact_mode: bool,
    pub pinned_on_top: bool,
    pub show_settings: bool,

    /// Which channel & effect index currently has its EQ editor open: (is_system, channel_idx, fx_idx)
    pub open_eq_editor: Option<(bool, usize, usize)>,
    /// Which channel & effect index currently has its Headphone EQ browser open
    pub open_hpeq_browser: Option<(bool, usize, usize)>,
    pub hpeq_search: String,

    /// Output Groups modal
    pub show_output_groups_modal: bool,
    /// The Audio Devices window is open.
    pub show_audio_devices: bool,
    pub show_permissions: bool,
    pub device_prefs: DevicePrefs,
    pub settings: AppSettings,
    /// macOS's accent color, read when Match System is chosen.
    pub accent_system: AccentChoice,
    /// Whether Mac audio reached the tap the last time it ran (None: not checked this session).
    pub capture_works: Option<bool>,
    pub new_group_name: String,

    /// Quick Config save input
    pub new_config_name: String,

    /// Live DSP test tone / audio monitor state
    pub monitor_enabled: bool,
    pub monitor_tone_kind: MonitorToneKind,

    pub status_toast: Option<(String, f32)>,
    pub screenshot_mode: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorToneKind {
    WarmChord,
    PinkNoise,
    SineSweep,
}

/// Write `contents` to `path` all at once: a temporary file, then a rename. A crash or power loss
/// mid-write leaves the old file whole instead of a cut-off one.
pub fn write_atomic(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}

/// The saved state at `path`. A file that can't be read (cut off, or from a newer version) is
/// moved to `<name>.bad` when `move_aside`, so the next save doesn't overwrite it, and a warning says so.
pub(crate) fn load_state_from(path: &std::path::Path, move_aside: bool) -> (Option<PersistedState>, Option<String>) {
    let Ok(txt) = std::fs::read_to_string(path) else { return (None, None) }; // first launch
    match serde_json::from_str(&txt) {
        Ok(s) => (Some(s), None),
        Err(e) => {
            eprintln!("{} can't be read: {e}", path.display());
            let mut bad = path.as_os_str().to_owned();
            bad.push(".bad");
            if !move_aside || std::fs::rename(path, &bad).is_err() {
                return (None, Some("Saved settings couldn't be read; starting with the defaults.".into()));
            }
            let msg = format!("Saved settings couldn't be read; starting with the defaults. The old file is kept as {}.", std::path::Path::new(&bad).display());
            (None, Some(msg))
        }
    }
}

impl AppModel {
    pub fn new(devices: Vec<AudioDeviceInfo>, running_apps: Vec<String>, screenshot_mode: bool) -> Self {
        // Tests and screenshots read the saved state too, but never move the user's file aside.
        let (persisted, load_warning) = match Self::config_path() {
            Some(p) => load_state_from(&p, !screenshot_mode),
            None => (None, None),
        };
        let persisted = persisted.unwrap_or_default();

        let default_out = devices
            .iter()
            .find(|d| d.is_output)
            .cloned()
            .unwrap_or(AudioDeviceInfo {
                id: 0,
                name: "No output device".into(),
                icon: DeviceIconKind::Speaker,
                is_output: true,
                is_input: false,
                is_airplay: false,
                sample_rate: 48000.0,
                available_sample_rates: vec![44100.0, 48000.0, 88200.0, 96000.0],
                volume: 0.0,
                muted: false,
                uid: String::new(),
                out_channels: 0,
                in_channels: 0,
                in_volume: 0.0,
                stereo_pair: (1, 2),
                balance: None,
                hog_pid: None,
            });

        let default_in = devices
            .iter()
            .find(|d| d.is_input)
            .cloned()
            .unwrap_or(AudioDeviceInfo {
                id: 0,
                name: "No input device".into(),
                icon: DeviceIconKind::Microphone,
                is_output: false,
                is_input: true,
                is_airplay: false,
                sample_rate: 48000.0,
                available_sample_rates: vec![44100.0, 48000.0],
                volume: 0.0,
                muted: false,
                uid: String::new(),
                out_channels: 0,
                in_channels: 0,
                in_volume: 0.0,
                stereo_pair: (1, 2),
                balance: None,
                hog_pid: None,
            });

        let system_channels = vec![
            AudioSourceChannel {
                id: "sys_output".into(),
                name: "Output".into(),
                is_system: true,
                badge: AppBadgeKind::GenericApp,
                favorite: false,
                volume: default_out.volume.clamp(0.0, 1.0),
                muted: default_out.muted,
                magic_boost: false,
                device_name: default_out.name.clone(),
                device_icon: default_out.icon,
                // Neutral: no effects until the user adds one.
                effects: vec![],
                fx_expanded: false,
                timed_mute: None,
                active_audio: true,
                sim_phase: 0.4,
                meter: MeterState::default(),
            },
            AudioSourceChannel {
                id: "sys_input".into(),
                name: "Input".into(),
                is_system: true,
                badge: AppBadgeKind::GenericApp,
                favorite: false,
                volume: default_in.volume.clamp(0.0, 1.0),
                muted: default_in.muted,
                magic_boost: false,
                device_name: default_in.name.clone(),
                device_icon: default_in.icon,
                effects: vec![],
                fx_expanded: false,
                timed_mute: None,
                active_audio: false,
                sim_phase: 1.7,
                meter: MeterState::default(),
            },
            AudioSourceChannel {
                id: "sys_effects".into(),
                name: "Sound Effects".into(),
                is_system: true,
                badge: AppBadgeKind::GenericApp,
                favorite: false,
                volume: 1.0,
                muted: false,
                magic_boost: false,
                device_name: default_out.name.clone(),
                device_icon: default_out.icon,
                effects: vec![],
                fx_expanded: false,
                timed_mute: None,
                active_audio: false,
                sim_phase: 2.9,
                meter: MeterState::default(),
            },
        ];

        let mut system_channels = system_channels;
        // Screenshots and tests start from the defaults, so they don't depend on this Mac's saved state.
        let (saved_apps, app_channels) = if screenshot_mode {
            (Vec::new(), Vec::new())
        } else {
            for ch in system_channels.iter_mut() {
                if let Some(saved) = persisted.system_fx.iter().find(|s| s.id == ch.id) {
                    // Effects only run on Output; older versions let Input and Sound Effects keep some.
                    ch.effects = if ch.id == "sys_output" { saved.effects.clone() } else { Vec::new() };
                    ch.magic_boost = saved.magic_boost;
                    ch.fx_expanded = saved.fx_expanded;
                }
            }
            // Favorites have a row even before they play.
            let favs = persisted.apps.iter().filter(|a| a.favorite).map(|a| AudioSourceChannel { active_audio: false, ..a.clone() }).collect();
            (persisted.apps.clone(), favs)
        };

        let device_prefs = if screenshot_mode { DevicePrefs::default() } else { persisted.devices.clone() };
        let mut settings = if screenshot_mode { AppSettings::default() } else { persisted.settings.clone() };
        settings.theme = Some(settings.theme.unwrap_or(if persisted.dark_mode || screenshot_mode { ThemeChoice::Dark } else { ThemeChoice::Light }));
        let start_dark = if screenshot_mode { true } else { persisted.dark_mode };
        let start_compact = if screenshot_mode { true } else { persisted.compact_mode };

        Self {
            system_expanded: true,
            apps_expanded: !start_compact,
            system_channels,
            app_channels,
            saved_apps,
            devices,
            running_apps,
            headphone_profiles: all_headphone_profiles(),
            output_groups: persisted.output_groups,
            quick_configs: persisted.quick_configs,
            device_prefs,
            capture_works: None,
            settings,
            accent_system: AccentChoice::Marigold,
            dark_mode: start_dark,
            compact_mode: start_compact,
            pinned_on_top: persisted.pinned_on_top,
            show_settings: false,
            open_eq_editor: None, // the band editor opens only when you click the EQ row, as in the original
            open_hpeq_browser: None,
            hpeq_search: String::new(),
            show_output_groups_modal: false,
            show_audio_devices: false,
            show_permissions: false,
            new_group_name: String::new(),
            new_config_name: String::new(),
            monitor_enabled: false,
            monitor_tone_kind: MonitorToneKind::WarmChord,
            status_toast: load_warning.map(|w| (w, 10.0)),
            screenshot_mode,
        }
    }

    pub fn config_path() -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        let dir = PathBuf::from(home).join(".config").join("soundcontrol");
        let _ = std::fs::create_dir_all(&dir);
        Some(dir.join("state.json"))
    }

    /// Everything `state.json` holds, as JSON. App rows the user left at the defaults aren't kept.
    pub fn persisted_json(&self) -> String {
        let mut apps: Vec<AudioSourceChannel> =
            self.app_channels.iter().filter(|c| c.is_customized()).map(|c| AudioSourceChannel { timed_mute: None, ..c.clone() }).collect();
        // Settings of apps that aren't on screen right now.
        apps.extend(self.saved_apps.iter().filter(|s| !self.app_channels.iter().any(|c| c.name == s.name)).cloned());
        let state = PersistedState {
            dark_mode: self.dark_mode,
            compact_mode: self.compact_mode,
            pinned_on_top: self.pinned_on_top,
            quick_configs: self.quick_configs.clone(),
            output_groups: self.output_groups.clone(),
            system_fx: self.system_channels.iter().map(|c| AudioSourceChannel { timed_mute: None, ..c.clone() }).collect(),
            apps,
            devices: self.device_prefs.clone(),
            settings: self.settings.clone(),
        };
        serde_json::to_string_pretty(&state).unwrap_or_default()
    }

    pub fn save_persisted(&self) {
        if self.screenshot_mode {
            return;
        }
        if let Some(path) = Self::config_path() {
            let json = self.persisted_json();
            if !json.is_empty() {
                if let Err(e) = write_atomic(&path, &json) {
                    eprintln!("couldn't save {}: {e}", path.display());
                }
            }
        }
    }

    /// The palette for the current theme and accent.
    pub fn palette(&self) -> crate::theme::Palette {
        let accent = match self.settings.accent {
            AccentChoice::MatchSystem => self.accent_system,
            a => a,
        };
        crate::theme::Palette::for_mode(self.dark_mode).with_accent(accent)
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), 2.8));
    }

    pub fn save_quick_config(&mut self, name: String) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.quick_configs.retain(|c| c.name != trimmed);
        self.quick_configs.push(QuickConfig {
            name: trimmed.clone(),
            system_channels: self.system_channels.clone(),
            app_channels: self.app_channels.clone(),
        });
        self.save_persisted();
        self.toast(format!("Saved scene \"{}\"", trimmed));
    }

    pub fn load_quick_config(&mut self, idx: usize) {
        if let Some(cfg) = self.quick_configs.get(idx).cloned() {
            self.system_channels = cfg.system_channels;
            self.app_channels = cfg.app_channels;
            self.toast(format!("Loaded scene \"{}\"", cfg.name));
        }
    }
}
