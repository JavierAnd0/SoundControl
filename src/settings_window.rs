//! The Settings window: General, Appearance and Audio tabs. Child module of `ui`.
use super::*;
use crate::model::{AccentChoice, MenuIcon, ThemeChoice, UpdateChannel};
use crate::updates::UpdateResult;
use egui::{ComboBox, WidgetInfo, WidgetType};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) enum SettingsPage {
    #[default]
    General,
    Appearance,
    Audio,
}

impl SoundControlApp {
    pub(crate) fn show_settings_window(&mut self, ctx: &egui::Context) {
        if !self.model.show_settings {
            self.settings_window_focused = false;
            return;
        }
        let id = egui::ViewportId::from_hash_of("settings");
        let builder = egui::ViewportBuilder::default()
            .with_title("Settings")
            .with_inner_size([480.0, 560.0])
            .with_min_inner_size([440.0, 420.0]);
        ctx.show_viewport_immediate(id, builder, |ctx, _| {
            if !self.settings_window_focused {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.settings_window_focused = true;
            }
            self.render_settings(ctx);
            if ctx.input(|i| i.viewport().close_requested()) {
                self.model.show_settings = false;
            }
        });
    }

    pub(crate) fn render_settings(&mut self, ctx: &egui::Context) {
        let pal = self.model.palette();
        // An app dropped on Settings is excluded from processing.
        let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| super::dropped_app_name(f.path.as_deref()?)).collect());
        for n in dropped {
            if !self.model.settings.excluded_apps.contains(&n) {
                self.model.settings.excluded_apps.push(n);
                self.settings_page = SettingsPage::Audio;
            }
        }
        let bar = if pal.is_dark { Color32::from_rgb(58, 58, 58) } else { Color32::from_rgb(226, 226, 226) };
        egui::TopBottomPanel::top("settings_tabs").frame(Frame::new().fill(bar).inner_margin(Margin::symmetric(12, 10))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let w = 3.0 * 104.0 + 2.0 * 6.0;
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                for (page, label) in [(SettingsPage::General, "General"), (SettingsPage::Appearance, "Appearance"), (SettingsPage::Audio, "Audio")] {
                    if settings_tab(ui, page, label, self.settings_page == page, &pal).clicked() {
                        self.settings_page = page;
                    }
                }
            });
        });
        egui::CentralPanel::default().frame(Frame::new().fill(pal.card_bg).inner_margin(Margin::symmetric(22, 16))).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.settings_page {
                SettingsPage::General => self.render_general(ui, &pal),
                SettingsPage::Appearance => self.render_appearance(ui, &pal),
                SettingsPage::Audio => self.render_audio_settings(ui, &pal),
            });
        });
    }

    fn render_general(&mut self, ui: &mut Ui, pal: &Palette) {
        section(ui, "General", pal);
        let bundle = app_bundle_path();
        let mut at_login = login_plist_path().is_some_and(|p| p.exists());
        let r = ui.add_enabled(bundle.is_some(), egui::Checkbox::new(&mut at_login, "Start SoundControl at Login"));
        let r = if bundle.is_none() { r.on_disabled_hover_text("Only the app bundle (target/SoundControl.app) can start at login.") } else { r };
        if r.changed() && !self.model.screenshot_mode {
            if let Err(e) = set_start_at_login(at_login, bundle.as_deref()) {
                self.model.toast(format!("Couldn't change Start at Login: {e}"));
            }
        }
        ui.checkbox(&mut self.model.settings.volume_feedback, "Play feedback when volume is changed");
        ui.checkbox(&mut self.model.settings.super_volume_keys, "Volume keys control SoundControl")
            .on_hover_text("The keyboard's volume keys control SoundControl: finer steps with ⌥⇧, past 100 % with Volume Overdrive. Needs Accessibility.");
        ui.checkbox(&mut self.model.settings.mic_mute_indicator, "Audio indicators for mic muting");
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Software Update").font(crate::theme::bold(16.0)).color(pal.text_primary));
            ui.add_space(8.0);
            let busy = self.update_checking;
            if ui.add_enabled(!busy, egui::Button::new(if busy { "Checking…" } else { "Check Now…" })).clicked() {
                self.start_update_check(ui.ctx(), true);
            }
        });
        ui.checkbox(&mut self.model.settings.check_updates, "Periodically check for updates");
        ui.label(RichText::new("Checks ask GitHub for the newest release, once a day. Nothing else is sent.").size(11.5).color(pal.text_secondary));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Check For:");
            let mut ch = self.model.settings.update_channel;
            let c = ComboBox::from_id_salt("update_channel")
                .width(180.0)
                .selected_text(if ch == UpdateChannel::Official { "Official Releases" } else { "Test Releases" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut ch, UpdateChannel::Official, "Official Releases");
                    ui.selectable_value(&mut ch, UpdateChannel::Test, "Test Releases");
                });
            a11y(ui, &c.response, WidgetInfo::labeled(WidgetType::ComboBox, true, "Check for"));
            self.model.settings.update_channel = ch;
        });
        ui.label(
            RichText::new("Official releases are recommended for most users. Test releases bring fixes and features earlier, with less testing.")
                .size(11.5)
                .color(pal.text_secondary),
        );
        ui.add_space(6.0);
        match self.update_result.clone() {
            Some(UpdateResult::UpToDate) => {
                ui.label(RichText::new(format!("SoundControl {} is up to date.", env!("CARGO_PKG_VERSION"))).color(pal.accent_ink));
            }
            Some(UpdateResult::Available { version, url }) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("SoundControl {version} is available.")).color(pal.accent_ink));
                    if ui.link("Download…").clicked() && !self.model.screenshot_mode {
                        let _ = std::process::Command::new("open").arg(url).spawn();
                    }
                });
            }
            Some(UpdateResult::Failed(e)) => {
                ui.label(RichText::new(format!("Couldn't check: {e}")).color(pal.text_secondary));
            }
            None => {}
        }
    }

    /// Ask GitHub on a thread; `manual` also reports "up to date".
    pub(crate) fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.update_checking || self.model.screenshot_mode {
            return;
        }
        self.update_checking = true;
        self.update_manual = manual;
        let (slot, c, channel) = (self.update_slot.clone(), ctx.clone(), self.model.settings.update_channel);
        std::thread::spawn(move || {
            let r = crate::updates::check(channel);
            *slot.lock().unwrap() = Some(r);
            c.request_repaint();
        });
    }

    /// Daily check and results; called every frame.
    pub(crate) fn tick_updates(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.update_slot.lock().ok().and_then(|mut g| g.take()) {
            self.update_checking = false;
            if let UpdateResult::Available { version, .. } = &r {
                self.model.toast(format!("SoundControl {version} is available: Settings › General."));
            }
            if self.update_manual || !matches!(r, UpdateResult::Failed(_)) {
                self.update_result = Some(r);
            }
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let s = &self.model.settings;
        if s.check_updates && crate::updates::REPO.is_some() && now.saturating_sub(s.last_update_check) > 86_400 && !self.model.screenshot_mode {
            self.model.settings.last_update_check = now;
            self.start_update_check(ctx, false);
        }
    }

    fn render_appearance(&mut self, ui: &mut Ui, pal: &Palette) {
        section(ui, "Theme", pal);
        ui.horizontal(|ui| {
            ui.add_space(((ui.available_width() - 3.0 * 104.0) / 2.0).max(0.0));
            for (t, label) in [(ThemeChoice::MatchSystem, "Match System"), (ThemeChoice::Light, "Light"), (ThemeChoice::Dark, "Dark")] {
                let on = self.model.settings.theme == Some(t);
                if theme_thumb(ui, t, label, on, pal).clicked() {
                    self.model.settings.theme = Some(t);
                }
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Accent color:");
            let mut a = self.model.settings.accent;
            let swatch = |a: AccentChoice, dark: bool| match a {
                AccentChoice::MatchSystem => None,
                a => Some(Palette::for_mode(dark).with_accent(a).accent),
            };
            let shown = |a: AccentChoice| match swatch(a, pal.is_dark) {
                Some(c) => RichText::new(format!("●  {}", a.label())).color(c),
                None => RichText::new(format!("◐  {}", a.label())),
            };
            let c = ComboBox::from_id_salt("accent").width(170.0).selected_text(shown(a)).show_ui(ui, |ui| {
                for choice in AccentChoice::ALL {
                    ui.selectable_value(&mut a, choice, shown(choice));
                }
            });
            a11y(ui, &c.response, WidgetInfo::labeled(WidgetType::ComboBox, true, "Accent color"));
            self.model.settings.accent = a;
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);
        section(ui, "Menu Bar Icon", pal);
        let mut icon = self.model.settings.menu_icon;
        let c = ComboBox::from_id_salt("menu_icon").width(220.0).selected_text(icon.label()).show_ui(ui, |ui| {
            for k in MenuIcon::ALL {
                ui.horizontal(|ui| {
                    self.menu_icon_preview(ui, k);
                    ui.selectable_value(&mut icon, k, k.label());
                });
            }
        });
        a11y(ui, &c.response, WidgetInfo::labeled(WidgetType::ComboBox, true, "Menu bar icon"));
        self.model.settings.menu_icon = icon;
        ui.horizontal(|ui| {
            self.menu_icon_preview(ui, icon);
            ui.label(RichText::new("Shown in the menu bar now.").size(11.5).color(pal.text_secondary));
        });
    }

    /// The same 36×36 glyph the menu bar gets, at 18 pt.
    pub(crate) fn menu_icon_preview(&mut self, ui: &mut Ui, kind: MenuIcon) {
        self.menu_icon_sized(ui, kind, 18.0, None);
    }

    pub(crate) fn menu_icon_sized(&mut self, ui: &mut Ui, kind: MenuIcon, size: f32, tint: Option<Color32>) {
        #[cfg(target_os = "macos")]
        {
            let fg = tint.unwrap_or_else(|| ui.visuals().text_color());
            let tex = self.icon_textures.entry(kind).or_insert_with(|| {
                let mut px = crate::menubar::icon_pixels(kind, 1.0);
                for p in px.chunks_mut(4) {
                    p[0] = 255;
                    p[1] = 255;
                    p[2] = 255;
                }
                ui.ctx().load_texture(format!("menu_icon_{kind:?}"), egui::ColorImage::from_rgba_unmultiplied([36, 36], &px), Default::default())
            });
            ui.add(egui::Image::new((tex.id(), vec2(size, size))).tint(fg));
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (ui, kind, size, tint);
    }

    fn render_audio_settings(&mut self, ui: &mut Ui, pal: &Palette) {
        section(ui, "Audio Processing", pal);
        ui.horizontal(|ui| {
            ui.label("Latency:");
            ui.spacing_mut().slider_width = 280.0;
            let mut l = self.model.settings.latency as f32;
            let r = ui.add(egui::Slider::new(&mut l, 0.0..=3.0).step_by(1.0).show_value(false));
            a11y(ui, &r, WidgetInfo::slider(true, l as f64, "Processing latency"));
            if r.changed() {
                self.model.settings.latency = l as u8;
            }
            ui.label(RichText::new(format!("{} frames", self.model.settings.buffer_frames())).color(pal.text_secondary));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Lower Latency").size(11.5).color(pal.text_secondary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new("More Reliable").size(11.5).color(pal.text_secondary)));
        });
        ui.label(
            RichText::new("Lower latency reduces delay (and echo from microphones) but makes skips in the audio more likely.")
                .size(11.5)
                .color(pal.text_secondary),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        section(ui, "Excluded Applications", pal);
        let mut remove = None;
        Frame::new().fill(pal.control_bg).corner_radius(CornerRadius::same(14)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_min_height(90.0);
            ui.set_width(ui.available_width());
            if self.model.settings.excluded_apps.is_empty() {
                ui.label(RichText::new("No apps excluded.").color(pal.text_secondary));
            }
            for (i, name) in self.model.settings.excluded_apps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if remove_button(ui, &format!("exclusion of {name}"), pal.text_secondary).clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
        });
        if let Some(i) = remove {
            self.model.settings.excluded_apps.remove(i);
        }
        let mut candidates: Vec<String> = self.audio_apps.iter().map(|a| a.name.clone()).collect();
        candidates.extend(self.model.app_channels.iter().map(|c| c.name.clone()));
        candidates.sort();
        candidates.dedup();
        candidates.retain(|n| !self.model.settings.excluded_apps.contains(n));
        let mut add = None;
        let c = ComboBox::from_id_salt("add_exclusion").selected_text("Add Exclusion").show_ui(ui, |ui| {
            if candidates.is_empty() {
                ui.label("No other apps use audio right now.");
            }
            for n in &candidates {
                if ui.selectable_label(false, n).clicked() {
                    add = Some(n.clone());
                }
            }
        });
        a11y(ui, &c.response, WidgetInfo::labeled(WidgetType::ComboBox, true, "Add exclusion"));
        if let Some(n) = add {
            self.model.settings.excluded_apps.push(n);
        }
        ui.label(
            RichText::new("SoundControl processes all audio by default. Excluded apps play directly, without effects or per-app control. Drag an app here to exclude it.")
                .size(11.5)
                .color(pal.text_secondary),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        section(ui, "Test Tone", pal);
        ui.horizontal(|ui| {
            capsule_switch(ui, &mut self.model.monitor_enabled, "Play test tone", pal);
            ui.label("Play a test tone through the Output effects");
        });
        ui.horizontal(|ui| {
            ui.label("Signal:");
            for (kind, name) in [
                (MonitorToneKind::WarmChord, "Warm Chord"),
                (MonitorToneKind::PinkNoise, "Pink Noise"),
                (MonitorToneKind::SineSweep, "Frequency Sweep"),
            ] {
                if ui.selectable_label(self.model.monitor_tone_kind == kind, name).clicked() {
                    self.model.monitor_tone_kind = kind;
                }
            }
        });
    }
}

fn section(ui: &mut Ui, title: &str, pal: &Palette) {
    ui.label(RichText::new(title).font(crate::theme::bold(16.0)).color(pal.text_primary));
    ui.add_space(2.0);
}

fn settings_tab(ui: &mut Ui, page: SettingsPage, label: &str, on: bool, pal: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(104.0, 68.0), Sense::click());
    a11y(ui, &resp, WidgetInfo::selected(WidgetType::SelectableLabel, true, on, format!("{label} settings")));
    let p = ui.painter();
    if on || resp.hovered() {
        let fill = match (pal.is_dark, on) {
            (true, true) => Color32::from_rgb(82, 82, 82),
            (true, false) => Color32::from_rgb(70, 70, 70),
            (false, true) => Color32::from_rgb(206, 206, 206),
            (false, false) => Color32::from_rgb(216, 216, 216),
        };
        p.rect_filled(rect, CornerRadius::same(10), fill);
    }
    let c = pos2(rect.center().x, rect.top() + 24.0);
    let fg = if pal.is_dark { Color32::WHITE } else { Color32::from_rgb(60, 60, 60) };
    match page {
        SettingsPage::General => {
            // A toggle switch standing up.
            let r = Rect::from_center_size(c, vec2(18.0, 28.0));
            p.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(240, 240, 240));
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0_f32, Color32::from_gray(150)), egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(12.0, 10.0)), CornerRadius::same(2), Color32::from_gray(205));
        }
        SettingsPage::Appearance => {
            // An eye.
            p.circle_filled(c, 15.0, pal.accent);
            p.circle_filled(c, 8.0, Color32::WHITE);
            p.circle_filled(c, 4.5, Color32::from_rgb(40, 40, 60));
        }
        SettingsPage::Audio => {
            // A speaker cabinet.
            let r = Rect::from_center_size(c, vec2(22.0, 30.0));
            p.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(52, 72, 86));
            p.circle_stroke(pos2(c.x, c.y - 7.0), 3.0, Stroke::new(1.5_f32, Color32::from_gray(220)));
            p.circle_stroke(pos2(c.x, c.y + 5.0), 6.0, Stroke::new(1.8_f32, Color32::from_gray(220)));
        }
    }
    let text = if on { pal.accent_ink } else { fg };
    p.text(pos2(rect.center().x, rect.bottom() - 13.0), Align2::CENTER_CENTER, label, egui::FontId::proportional(14.0), text);
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(2.0_f32, pal.accent_ink), egui::StrokeKind::Inside);
    }
    resp
}

/// A small window picture for each theme, outlined in the accent when chosen.
fn theme_thumb(ui: &mut Ui, theme: ThemeChoice, label: &str, on: bool, pal: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(104.0, 92.0), Sense::click());
    a11y(ui, &resp, WidgetInfo::selected(WidgetType::RadioButton, true, on, format!("{label} theme")));
    let p = ui.painter();
    let win = Rect::from_center_size(pos2(rect.center().x, rect.top() + 32.0), vec2(80.0, 56.0));
    let (light, dark) = (Color32::from_rgb(236, 236, 236), Color32::from_rgb(40, 40, 40));
    match theme {
        ThemeChoice::Light => {
            p.rect_filled(win, CornerRadius::same(6), light);
        }
        ThemeChoice::Dark => {
            p.rect_filled(win, CornerRadius::same(6), dark);
        }
        ThemeChoice::MatchSystem => {
            p.rect_filled(win, CornerRadius::same(6), light);
            let tri = vec![win.right_top(), win.right_bottom(), win.left_bottom()];
            p.add(egui::Shape::convex_polygon(tri, dark, Stroke::NONE));
        }
    }
    let bar = Rect::from_min_size(win.min, vec2(win.width(), 12.0));
    let bar_col = if theme == ThemeChoice::Dark { Color32::from_rgb(58, 58, 58) } else { Color32::from_rgb(214, 214, 214) };
    p.rect_filled(bar, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, bar_col);
    for (i, col) in [Color32::from_rgb(255, 95, 87), Color32::from_rgb(254, 188, 46), Color32::from_rgb(40, 200, 64)].into_iter().enumerate() {
        p.circle_filled(pos2(win.left() + 9.0 + i as f32 * 9.0, bar.center().y), 3.0, col);
    }
    if on {
        p.rect_stroke(win.expand(3.0), CornerRadius::same(8), Stroke::new(3.0_f32, pal.accent), egui::StrokeKind::Outside);
    }
    p.text(pos2(rect.center().x, rect.bottom() - 10.0), Align2::CENTER_CENTER, label, egui::FontId::proportional(13.5), pal.text_primary);
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(2.0_f32, pal.accent_ink), egui::StrokeKind::Inside);
    }
    resp
}

/// The .app this binary runs from, if any.
fn app_bundle_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(|p| p.to_path_buf())
}

fn login_plist_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/LaunchAgents/local.dev.soundcontrol.plist"))
}

/// A LaunchAgent that opens the bundle at login (through `open`, so macOS treats it as the app).
pub(crate) fn login_plist(app: &str) -> String {
    let esc = app.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>local.dev.soundcontrol</string>
<key>ProgramArguments</key><array><string>/usr/bin/open</string><string>{esc}</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
    )
}

fn set_start_at_login(on: bool, app: Option<&std::path::Path>) -> Result<(), String> {
    let path = login_plist_path().ok_or("no home folder")?;
    if on {
        let app = app.ok_or("not running from an app bundle")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, login_plist(&app.to_string_lossy())).map_err(|e| e.to_string())
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}
