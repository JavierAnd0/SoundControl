//! Headless checks of what VoiceOver and the keyboard get, via the AccessKit tree.
//! Run: cargo test --release ui::tests
use super::SoundControlApp;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness_full() -> Harness<'static, SoundControlApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1154.0, 604.0))
        .build_eframe(|_| {
            let mut app = SoundControlApp::for_tests();
            // Full view with the Output EQ editor open, so every control family is on screen.
            app.model.compact_mode = false;
            app.model.apps_expanded = true;
            // Output starts with no effects; add an EQ so its editor can open.
            let out = &mut app.model.system_channels[0];
            out.effects = vec![
                crate::model::EffectItem::Balance(Default::default()),
                crate::model::EffectItem::TenBandEq(crate::model::TenBandEqConfig::with_preset("Laptop Speakers")),
            ];
            out.fx_expanded = true;
            app.model.open_eq_editor = Some((true, 0, 1));
            app
        });
    h.run_steps(3);
    h
}

/// The default startup view: compact, no EQ editor.
fn harness() -> Harness<'static, SoundControlApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, 560.0))
        .build_eframe(|_| SoundControlApp::for_tests());
    h.run_steps(3);
    h
}

#[test]
fn every_control_has_a_name() {
    let h = harness_full();
    let mut unnamed = Vec::new();
    let mut count = 0;
    for role in [Role::Button, Role::CheckBox, Role::Slider] {
        for n in h.query_all_by_role(role) {
            count += 1;
            if n.label().map_or(true, |l| l.trim().is_empty()) {
                unnamed.push(format!("{role:?} at {:?}", n.bounding_box()));
            }
        }
    }
    assert!(count > 15, "only {count} controls in the tree");
    assert!(unnamed.is_empty(), "unnamed controls: {unnamed:#?}");
    let mut labels: Vec<String> = [Role::Button, Role::CheckBox, Role::Slider]
        .into_iter()
        .flat_map(|r| h.query_all_by_role(r).map(|n| n.label().unwrap_or_default()).collect::<Vec<_>>())
        .collect();
    labels.sort();
    let dupes: Vec<_> = labels.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0].clone()).collect();
    assert!(dupes.is_empty(), "controls VoiceOver can't tell apart: {dupes:?}");
    for label in ["Mute Output", "Output volume", "Boost, Output", "Mute Sound Effects", "Keep window on top", "Compact view", "Settings menu", "Preamp gain, dB", "32Hz gain, dB", "16kHz gain, dB"] {
        assert!(h.query_by_label(label).is_some(), "no control named {label:?}");
    }
    assert!(h.query_by_label_contains("Output device: ").is_some());
}

#[test]
fn tab_reaches_header_then_output_row() {
    let mut h = harness();
    let mut order = Vec::new();
    for _ in 0..8 {
        h.press_key(egui::Key::Tab);
        h.run_steps(2);
        if let Some(n) = h.query_by(|n| n.is_focused()) {
            order.push(n.label().unwrap_or_default());
        }
    }
    println!("tab order: {order:?}");
    let pos = |l: &str| order.iter().position(|x| x == l);
    let (pin, mute) = (pos("Keep window on top"), pos("Mute Output"));
    assert!(pin.is_some() && mute.is_some(), "tab order: {order:?}");
    assert!(pin < mute, "header should come before the Output row: {order:?}");
    assert!(pos("Audio Devices") < pos("Settings menu"), "Tab should follow the icons left to right: {order:?}");
}

#[test]
fn keyboard_changes_volume_and_mute() {
    let mut h = harness();
    let before = h.state().model.system_channels[0].volume;
    h.get_by_label("Output volume").focus();
    h.run_steps(2);
    h.press_key(egui::Key::ArrowRight);
    h.run_steps(2);
    h.press_key(egui::Key::ArrowRight);
    h.run_steps(2);
    let after = h.state().model.system_channels[0].volume;
    assert!((after - (before + 0.10).min(1.0)).abs() < 1e-4, "volume {before} -> {after}");
    // Arrows must adjust the slider, not move focus away from it.
    let focused = h.query_by(|n| n.is_focused()).and_then(|n| n.label());
    assert_eq!(focused.as_deref(), Some("Output volume"));

    let muted = h.state().model.system_channels[0].muted;
    h.get_by_label("Mute Output").focus();
    h.run_steps(2);
    h.press_key(egui::Key::Space);
    h.run_steps(2);
    assert_ne!(h.state().model.system_channels[0].muted, muted, "Space did not toggle mute");
}

#[test]
fn timed_mute_reaches_the_system_and_expires() {
    let mut h = harness();
    // A timed mute must be sent to macOS like the mute button, and undone when it runs out.
    h.state_mut().model.system_channels[0].muted = true;
    h.state_mut().model.system_channels[0].timed_mute =
        Some(crate::model::TimedMuteState { total_secs: 0.5, remaining_secs: 0.5 });
    h.run_steps(1);
    assert!(h.state().applied_mute[0], "timed mute was not sent to the system");
    for _ in 0..30 {
        h.run_steps(1);
    }
    assert!(h.state().model.system_channels[0].timed_mute.is_none(), "timed mute did not expire");
    assert!(!h.state().applied_mute[0], "expiry did not unmute the system");
}

#[test]
fn settings_survive_a_save() {
    use crate::model::PersistedState;
    let mut app = SoundControlApp::for_tests();
    app.model.system_channels[0].magic_boost = true;
    let mut music = app.model.system_channels[1].clone();
    (music.name, music.is_system, music.volume, music.device_name) = ("Music".into(), false, 0.4, "No Redirect".into());
    let untouched = crate::model::AudioSourceChannel { name: "Safari".into(), volume: 1.0, ..music.clone() };
    app.model.app_channels = vec![music, untouched];
    let saved: PersistedState = serde_json::from_str(&app.model.persisted_json()).unwrap();
    assert!(saved.system_fx[0].magic_boost, "Output's Magic Boost was not saved");
    assert_eq!(saved.apps.len(), 1, "only the changed app should be kept");
    assert_eq!((saved.apps[0].name.as_str(), saved.apps[0].volume), ("Music", 0.4));
}

#[test]
fn quick_config_names_a_missing_device() {
    let mut app = SoundControlApp::for_tests();
    app.model.system_channels[0].device_name = "Unplugged Headphones".into();
    app.model.save_quick_config("Desk".into());
    app.model.system_channels[0].device_name = "Something Else".into();
    app.model.load_quick_config(app.model.quick_configs.len() - 1);
    app.push_system_rows();
    let toast = app.model.status_toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
    assert_eq!(app.model.system_channels[0].device_name, "Unplugged Headphones");
    assert!(toast.contains("Unplugged Headphones"), "no warning for the missing device: {toast}");
}

fn test_device(name: &str, uid: &str, out: u32, inp: u32) -> crate::model::AudioDeviceInfo {
    crate::model::AudioDeviceInfo {
        id: uid.len() as u32 + 100,
        name: name.into(),
        icon: crate::model::DeviceIconKind::Speaker,
        is_output: out > 0,
        is_input: inp > 0,
        is_airplay: false,
        sample_rate: 48000.0,
        available_sample_rates: vec![44100.0, 48000.0],
        volume: 0.5,
        muted: false,
        uid: uid.into(),
        out_channels: out,
        in_channels: inp,
        in_volume: 0.3,
        stereo_pair: (1, 2),
        balance: if out > 1 { Some(0.5) } else { None },
        hog_pid: None,
    }
}

#[test]
fn audio_devices_window_controls_are_named() {
    let mut h = Harness::builder().with_size(egui::vec2(820.0, 470.0)).build_eframe(|_| {
        let mut app = SoundControlApp::for_tests();
        app.devices_screenshot = true;
        app.model.devices = vec![test_device("Desk Speakers", "desk", 2, 0), test_device("Interface", "iface", 4, 2)];
        app.model.system_channels[0].device_name = "Desk Speakers".into();
        app
    });
    h.run_steps(3);
    let mut labels = Vec::new();
    for role in [Role::Button, Role::Slider, Role::ComboBox, Role::TextInput] {
        for n in h.query_all_by_role(role) {
            let l = n.label().unwrap_or_default();
            assert!(!l.trim().is_empty(), "unnamed {role:?} at {:?}", n.bounding_box());
            labels.push(l);
        }
    }
    labels.sort();
    let dupes: Vec<_> = labels.windows(2).filter(|w| w[0] == w[1]).collect();
    assert!(dupes.is_empty(), "duplicate names: {dupes:?}");
    for l in ["Desk Speakers output volume", "Desk Speakers maximum volume", "Desk Speakers balance", "Desk Speakers Left channel", "Desk Speakers sample rate", "Nickname:"] {
        assert!(h.query_by_label(l).is_some(), "no control named {l:?} in {labels:?}");
    }
    assert!(h.query_by_label("Interface").is_some(), "device list misses the input/output device");
}

#[test]
fn preferred_order_switches_only_upward() {
    use crate::model::DevicePrefs;
    let order = vec!["a".to_string(), "b".to_string()];
    assert_eq!(DevicePrefs::pick_on_connect(&order, &["a"], "b").as_deref(), Some("a"));
    assert_eq!(DevicePrefs::pick_on_connect(&order, &["b"], "a"), None, "a lower device must not take over");
    assert_eq!(DevicePrefs::pick_on_connect(&order, &["c"], "b"), None, "unlisted devices never switch");
    assert_eq!(DevicePrefs::pick_on_connect(&order, &["b"], "speakers").as_deref(), Some("b"));

    // End to end in dry-run: the listed device connecting becomes the default.
    let mut app = SoundControlApp::for_tests();
    app.model.devices = vec![test_device("Speakers", "spk", 2, 0)];
    app.model.system_channels[0].device_name = "Speakers".into();
    app.model.device_prefs.preferred_outputs = vec!["phones".into()];
    let before: Vec<String> = vec!["spk".into()];
    app.model.devices.push(test_device("Headphones", "phones", 2, 0));
    app.switch_to_preferred(&before);
    assert_eq!(app.model.system_channels[0].device_name, "Headphones");
}

#[test]
fn device_prefs_survive_a_save() {
    use crate::model::PersistedState;
    let mut app = SoundControlApp::for_tests();
    app.model.device_prefs.nicknames.insert("spk".into(), "Desk".into());
    app.model.device_prefs.max_volume.insert("spk".into(), 0.6);
    let saved: PersistedState = serde_json::from_str(&app.model.persisted_json()).unwrap();
    assert_eq!(saved.devices, app.model.device_prefs);
    let d = test_device("Speakers", "spk", 2, 0);
    assert_eq!((saved.devices.label(&d), saved.devices.max_volume("spk")), ("Desk", 0.6));
}

#[test]
fn processing_runs_only_when_something_needs_it() {
    let mut app = SoundControlApp::for_tests();
    app.model.system_channels[0].effects.clear();
    app.model.system_channels[0].magic_boost = false;
    app.model.system_channels[0].volume = 0.5;
    assert!(!app.needs_processing(false), "nothing to do: Mac audio should play directly");
    assert!(app.needs_processing(true), "a changed app needs the tap");
    app.model.system_channels[0].magic_boost = true;
    assert!(app.needs_processing(false));
}

#[cfg(target_os = "macos")]
#[test]
fn tap_starts_with_the_output_settings_not_the_monitor_defaults() {
    let mut app = SoundControlApp::for_tests();
    app.model.system_channels[0].volume = 0.44; // hardware volume: the tap must pass audio at full level
    let (p, apps) = app.tap_params(&[]);
    assert_eq!(p.volume, 1.0, "the tap would scale the Mac's audio down");
    assert!(apps.is_empty());
}

/// Every named-control check for a second window drawn alone (as its screenshot flag does).
fn assert_named(h: &Harness<'_, SoundControlApp>, must: &[&str]) {
    let mut labels = Vec::new();
    for role in [Role::Button, Role::Slider, Role::ComboBox, Role::TextInput, Role::CheckBox, Role::RadioButton] {
        for n in h.query_all_by_role(role) {
            let l = n.label().unwrap_or_default();
            assert!(!l.trim().is_empty(), "unnamed {role:?} at {:?}", n.bounding_box());
            labels.push(l);
        }
    }
    labels.sort();
    let dupes: Vec<_> = labels.windows(2).filter(|w| w[0] == w[1]).collect();
    assert!(dupes.is_empty(), "duplicate names: {dupes:?}");
    for l in must {
        assert!(h.query_by_label(l).is_some(), "no control named {l:?} in {labels:?}");
    }
}

#[test]
fn settings_window_controls_are_named() {
    use super::SettingsPage;
    for (page, must) in [
        (SettingsPage::General, &["General settings", "Play feedback when volume is changed", "Volume keys control SoundControl", "Audio indicators for mic muting", "Check for"][..]),
        (SettingsPage::Appearance, &["Match System theme", "Dark theme", "Accent color", "Menu bar icon"][..]),
        (SettingsPage::Audio, &["Processing latency", "Add exclusion", "Play test tone"][..]),
    ] {
        let mut h = Harness::builder().with_size(egui::vec2(480.0, 560.0)).build_eframe(move |_| {
            let mut app = SoundControlApp::for_tests();
            app.settings_screenshot = true;
            app.settings_page = page;
            app
        });
        h.run_steps(3);
        assert_named(&h, must);
    }
}

#[test]
fn permissions_window_controls_are_named() {
    let mut h = Harness::builder().with_size(egui::vec2(800.0, 600.0)).build_eframe(|_| {
        let mut app = SoundControlApp::for_tests();
        app.permissions_screenshot = true;
        app
    });
    h.run_steps(3);
    assert_named(&h, &["Enable System Audio Recording", "Enable Bluetooth", "Enable Accessibility", "Enable Local Network"]);
}

#[test]
fn every_accent_keeps_text_readable() {
    use crate::model::AccentChoice;
    use crate::theme::{contrast, Palette};
    for dark in [false, true] {
        for a in AccentChoice::ALL.into_iter().filter(|&a| a != AccentChoice::MatchSystem) {
            let p = Palette::for_mode(dark).with_accent(a);
            for bg in [p.card_bg, p.outer_bg] {
                assert!(contrast(p.accent_ink, bg) >= 4.5, "{a:?} ink on {bg:?} (dark {dark}): {:.2}", contrast(p.accent_ink, bg));
            }
            // Secondary text on an open effects rack.
            let r = p.in_rack();
            let c = contrast(r.text_secondary, r.accent_row_bg);
            assert!(c >= 4.5 || !dark, "{a:?} text on its rack: {c:.2}");
        }
    }
}

#[test]
fn excluded_apps_get_no_tap_and_no_row() {
    use crate::audio_mac::AudioApp;
    let mut app = SoundControlApp::for_tests();
    let music = |n: &str, o| AudioApp { name: n.into(), path: String::new(), objects: vec![o], playing: true };
    app.audio_apps = vec![music("Music", 7), music("Zoom", 9)];
    app.sync_app_rows(&app.audio_apps.clone());
    for ch in app.model.app_channels.iter_mut() {
        ch.volume = 0.5; // both changed, so both would be tapped
    }
    app.model.settings.excluded_apps = vec!["Zoom".into()];
    let taps: Vec<String> = app.wanted_app_taps().into_iter().map(|t| t.name).collect();
    assert_eq!(taps, ["Music"]);
    app.sync_app_rows(&app.audio_apps.clone());
    assert!(app.model.app_channels.iter().all(|c| c.name != "Zoom"), "an excluded app keeps no row");
}

#[test]
fn login_item_plist_is_valid() {
    let xml = super::settings_window::login_plist("/Apps/Sound & Co.app");
    assert!(xml.contains("<string>/Apps/Sound &amp; Co.app</string>"));
    assert!(xml.contains("<key>RunAtLoad</key><true/>"));
    #[cfg(target_os = "macos")]
    {
        let dir = std::env::temp_dir().join(format!("sc-login-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("t.plist");
        std::fs::write(&f, &xml).unwrap();
        let ok = std::process::Command::new("plutil").arg("-lint").arg(&f).status().unwrap().success();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ok, "plutil rejects the login plist");
    }
}

#[test]
fn deactivate_processing_turns_the_tap_off() {
    let mut app = SoundControlApp::for_tests();
    app.model.system_channels[0].magic_boost = true;
    assert!(app.needs_processing(true));
    app.toggle_processing();
    assert!(!app.needs_processing(true), "Deactivate Processing must let Mac audio play directly");
    app.toggle_processing();
    assert!(app.needs_processing(false));
}

#[test]
fn processing_off_banner_offers_reactivate() {
    let mut h = Harness::builder().with_size(egui::vec2(420.0, 700.0)).build_eframe(|_| {
        let mut app = SoundControlApp::for_tests();
        app.model.settings.processing_off = true;
        app
    });
    h.run_steps(3);
    h.get_by_label("Reactivate").click();
    h.run_steps(2);
    assert!(!h.state().model.settings.processing_off);
}

#[test]
fn only_app_bundles_can_be_dropped() {
    use std::path::Path;
    assert_eq!(super::dropped_app_name(Path::new("/Applications/Google Chrome.app")).as_deref(), Some("Google Chrome"));
    assert_eq!(super::dropped_app_name(Path::new("/Users/me/song.mp3")), None);
    assert_eq!(super::dropped_app_name(Path::new("/Applications")), None);
}

#[test]
fn output_is_neutral_by_default_and_eq_never_clips() {
    let app = SoundControlApp::for_tests();
    let out = &app.model.system_channels[0];
    assert!(out.effects.is_empty() && !out.magic_boost, "Output must start with no effects");
    // A centered balance or a flat EQ changes nothing, so it must not route audio through the tap.
    let mut ch = out.clone();
    ch.effects = vec![crate::model::EffectItem::Balance(Default::default()), crate::model::EffectItem::TenBandEq(Default::default())];
    assert!(!ch.has_audible_fx());
    // The EQ lowers its input by its highest boost; cuts need no headroom.
    assert_eq!(super::eq_headroom_db(&[5.5, 4.25, 3.5, 2.5, 1.25, 0.0, -1.25, -2.5, -3.5, -4.25]), 5.5);
    assert_eq!(super::eq_headroom_db(&[-3.0; 10]), 0.0);
}

#[cfg(target_os = "macos")]
#[test]
fn an_audio_unit_effect_opens_with_named_controls() {
    let mut h = Harness::builder().with_size(egui::vec2(420.0, 900.0)).build_eframe(|_| {
        let mut app = SoundControlApp::for_tests();
        let info = crate::audio_units::list_effects().into_iter().find(|i| i.name == "AUDelay (Apple)").expect("AUDelay");
        let out = &mut app.model.system_channels[0];
        out.effects.push(crate::model::EffectItem::AudioUnit(crate::model::AudioUnitConfig::new(&info)));
        out.fx_expanded = true;
        app
    });
    h.run_steps(4);
    assert!(h.query_by_label("AUDelay (Apple) controls").is_some());
    let mut names: Vec<String> = h.query_all_by_label_contains("AUDelay (Apple): ").filter_map(|n| n.label()).collect();
    assert!(names.len() >= 3, "parameter sliders: {names:?}");
    let n = names.len();
    names.dedup();
    assert_eq!(names.len(), n, "two parameters share a name");
    // Its values were read from the unit, so they persist and the tap gets the live instance.
    let app = h.state();
    let crate::model::EffectItem::AudioUnit(cfg) = &app.model.system_channels[0].effects[0] else { panic!() };
    assert!(!cfg.params.is_empty());
    assert_eq!(app.channel_params(&app.model.system_channels[0]).aus.len(), 1);
    assert!(app.model.system_channels[0].has_audible_fx(), "an enabled unit routes audio through the tap");
}

#[test]
fn soundcontrol_links_change_rows() {
    let mut h = harness();
    crate::url_commands::PENDING.lock().unwrap().extend(
        ["soundcontrol://volume?app=output&value=40", "soundcontrol://mute?app=Sound%20Effects&state=on", "soundcontrol://boost?app=Output", "soundcontrol://volume?app=NoSuchApp&value=10"]
            .map(String::from),
    );
    h.run_steps(2);
    let m = &h.state().model;
    assert!((m.system_channels[0].volume - 0.4).abs() < 1e-6);
    assert!(m.system_channels[2].muted);
    assert!(m.system_channels[0].magic_boost, "boost with no state toggles it on");
    assert!(m.app_channels.iter().all(|c| c.name != "NoSuchApp"), "an unknown app gets no row");
}

#[test]
fn a_cut_off_settings_file_is_kept_aside_not_overwritten() {
    use crate::model::{load_state_from, write_atomic, PersistedState};
    let dir = std::env::temp_dir().join(format!("sc-state-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("state.json");
    // A save writes the whole file and leaves no temporary behind.
    let good = serde_json::to_string(&PersistedState::default()).unwrap();
    write_atomic(&path, &good).unwrap();
    assert!(!dir.join("state.json.tmp").exists());
    assert!(load_state_from(&path, true).0.is_some());
    // A file cut off mid-write: defaults, a warning, and the old file moved aside for recovery.
    std::fs::write(&path, &good[..good.len() / 2]).unwrap();
    let (state, warning) = load_state_from(&path, true);
    assert!(state.is_none() && warning.is_some_and(|w| w.contains(".bad")));
    assert!(!path.exists() && dir.join("state.json.bad").exists());
    // Without permission to move it (tests, screenshots), the file stays put.
    std::fs::write(&path, "{").unwrap();
    load_state_from(&path, false);
    assert!(path.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn input_and_sound_effects_offer_no_effects() {
    let mut h = Harness::builder().with_size(egui::vec2(420.0, 1000.0)).build_eframe(|_| {
        let mut app = SoundControlApp::for_tests();
        for ch in app.model.system_channels.iter_mut() {
            ch.fx_expanded = true;
        }
        app
    });
    h.run_steps(3);
    // Only Output's rack can add effects: the tap never runs the other system rows' chains.
    assert_eq!(h.query_all_by_label("Add Effect").count(), 1);
}

#[test]
fn a_volume_link_leaves_the_devices_alone() {
    let mut app = SoundControlApp::for_tests();
    // Pushing every row would try to select this one too and warn that it's missing.
    app.model.system_channels[1].device_name = "Unplugged Mic".into();
    let cmd = crate::url_commands::parse("soundcontrol://volume?app=Output&value=40").unwrap();
    app.apply_url_command(cmd).unwrap();
    assert!((app.model.system_channels[0].volume - 0.4).abs() < 1e-6);
    assert!(app.model.status_toast.is_none(), "the link touched another row: {:?}", app.model.status_toast);
}
