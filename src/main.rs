mod audio_mac;
mod audio_units;
mod dsp;
#[cfg(target_os = "macos")]
mod audio_tap;
#[cfg(target_os = "macos")]
mod app_icons;
#[cfg(target_os = "macos")]
mod menubar;
mod model;
mod updates;
mod url_commands;
#[cfg(target_os = "macos")]
mod volume_keys;
#[cfg(target_os = "macos")]
mod bluetooth;
#[cfg(target_os = "macos")]
mod airplay;
mod theme;
mod ui;
mod widgets;

use ui::SoundControlApp;

fn parse_screenshot_arg() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            return args.next();
        }
        if let Some(rest) = arg.strip_prefix("--screenshot=") {
            return Some(rest.to_string());
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    // Developer check: run the system tap for a few seconds and print what reaches it.
    #[cfg(target_os = "macos")]
    if std::env::args().any(|a| a == "--tap-test") {
        tap_test();
        return Ok(());
    }
    let screenshot_path = parse_screenshot_arg();
    let is_screenshot = screenshot_path.is_some();
    // On macOS the app lives in the menu bar; screenshots still use a normal window.
    let menubar = cfg!(target_os = "macos") && !is_screenshot;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SoundControl")
        .with_inner_size([420.0, 560.0])
        .with_min_inner_size([430.0, 360.0])
        .with_resizable(true);

    if menubar {
        viewport = viewport
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop)
            // Closed, the panel is parked as a tiny clear window that ignores the mouse (see
            // `park_panel`): an ordered-out window gets no frames, so it starts parked, not hidden.
            .with_min_inner_size([1.0, 1.0])
            .with_inner_size([2.0, 2.0])
            .with_position([0.0, (menubar::displays().first().map_or(800.0, |d| d.1[3]) / 2.0) as f32])
            .with_mouse_passthrough(true)
            .with_visible(true);
    }

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        options.event_loop_builder = Some(Box::new(move |builder| {
            if is_screenshot {
                builder.with_activate_ignoring_other_apps(false);
            } else {
                builder.with_activation_policy(ActivationPolicy::Accessory); // no Dock icon
            }
        }));
    }

    #[cfg(target_os = "macos")]
    if menubar {
        url_commands::listen();
    }
    eframe::run_native(
        "SoundControl",
        options,
        Box::new(move |cc| {
            let mut app = SoundControlApp::new(screenshot_path);
            theme::install_fonts(&cc.egui_ctx);
            #[cfg(target_os = "macos")]
            if menubar {
                url_commands::wake(cc.egui_ctx.clone());
                app.menubar = menubar::MenuBar::install(&cc.egui_ctx);
                app.menubar_mode = app.menubar.is_some();
                if app.menubar.is_none() {
                    // No icon to open or quit from: show an ordinary window the user can close instead.
                    use egui::ViewportCommand as C;
                    for cmd in [C::Decorations(true), C::Resizable(true), C::WindowLevel(egui::WindowLevel::Normal), C::MinInnerSize(egui::vec2(430.0, 360.0)), C::Visible(true)] {
                        cc.egui_ctx.send_viewport_cmd(cmd);
                    }
                }
            }
            let _ = (cc, menubar);
            // Screenshot mode starts dark and compact; these flags capture the other appearances.
            // Screenshots only: elsewhere they would be saved over the user's choice.
            let args: Vec<String> = std::env::args().collect();
            if is_screenshot && args.iter().any(|a| a == "--light") {
                app.model.dark_mode = false;
            }
            if let Some(i) = args.iter().position(|a| a == "--settings").filter(|_| is_screenshot) {
                app.settings_screenshot = true;
                app.settings_page = match args.get(i + 1).map(String::as_str) {
                    Some("appearance") => ui::SettingsPage::Appearance,
                    Some("audio") => ui::SettingsPage::Audio,
                    _ => ui::SettingsPage::General,
                };
            }
            if is_screenshot && args.iter().any(|a| a == "--permissions") {
                app.permissions_screenshot = true;
            }
            if is_screenshot && args.iter().any(|a| a == "--devices") {
                app.devices_screenshot = true;
            }
            if is_screenshot && args.iter().any(|a| a == "--eq") {
                let out = &mut app.model.system_channels[0];
                out.effects = vec![model::EffectItem::TenBandEq(model::TenBandEqConfig::with_preset("Clear Voices"))];
                out.fx_expanded = true;
                app.model.open_eq_editor = Some((true, 0, 0));
            }
            if is_screenshot && args.iter().any(|a| a == "--full") {
                app.model.compact_mode = false;
                app.model.apps_expanded = true;
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(target_os = "macos")]
fn tap_test() {
    use std::sync::{Arc, Mutex};
    let shared = Arc::new(Mutex::new(audio_tap::TapShared::default()));
    {
        let mut g = shared.lock().unwrap();
        g.params.volume = 1.0;
        // Balance hard left: the right output channel should read ~0 while the input is not.
        g.params.balance = if std::env::args().any(|a| a == "--left") { -1.0 } else { 0.0 };
        g.version = 1;
    }
    match audio_tap::SystemTap::start(shared.clone(), vec![], Default::default()) {
        Err(e) => println!("tap failed: {e}"),
        Ok(tap) => {
            println!("tap running at {} Hz, added latency ~{} frames ({:.1} ms)",
                tap.sample_rate, tap.latency_frames, tap.latency_frames as f64 * 1000.0 / tap.sample_rate);
            for _ in 0..8 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let mut g = shared.lock().unwrap();
                println!("peak in {:.4}  out L {:.4}  R {:.4}", g.peak_in, g.peak_l, g.peak_r);
                (g.peak_in, g.peak_l, g.peak_r) = (0.0, 0.0, 0.0);
            }
            drop(tap);
            println!("tap stopped");
        }
    }
}
