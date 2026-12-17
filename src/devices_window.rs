//! The Audio Devices window: every device on the left, the picked one's settings on the right,
//! plus Permissions and Preferred Device Order. Included as a child module of `ui`.
use super::*;
use crate::model::AudioDeviceInfo;
use egui::{ComboBox, Grid, Response, TextEdit, WidgetInfo, WidgetType};

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) enum DevicesPage {
    /// The default output, until the user picks something.
    #[default]
    DefaultOutput,
    Device(String),
    Permissions,
    Order,
}

const LIST_W: f32 = 250.0;

impl SoundControlApp {
    /// Opens (or keeps) the Audio Devices window. Called every frame from `update`.
    pub(crate) fn show_audio_devices_window(&mut self, ctx: &egui::Context) {
        if !self.model.show_audio_devices {
            self.devices_window_focused = false;
            return;
        }
        let id = egui::ViewportId::from_hash_of("audio_devices");
        let builder = egui::ViewportBuilder::default()
            .with_title("Audio Devices")
            .with_inner_size([820.0, 470.0])
            .with_min_inner_size([680.0, 400.0]);
        ctx.show_viewport_immediate(id, builder, |ctx, _class| {
            if !self.devices_window_focused {
                // A menu bar app isn't in front by itself: bring the new window forward once.
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.devices_window_focused = true;
            }
            self.render_audio_devices(ctx);
            if ctx.input(|i| i.viewport().close_requested()) {
                self.model.show_audio_devices = false;
            }
        });
    }

    pub(crate) fn render_audio_devices(&mut self, ctx: &egui::Context) {
        let pal = self.model.palette();
        egui::SidePanel::left("devices_list")
            .exact_width(LIST_W)
            .resizable(false)
            .frame(Frame::new().fill(pal.outer_bg).inner_margin(Margin::symmetric(12, 14)))
            .show(ctx, |ui| self.render_devices_list(ui, &pal));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.card_bg).inner_margin(Margin::symmetric(26, 18)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.devices_page.clone() {
                    DevicesPage::Permissions => self.render_permissions_page(ui, &pal),
                    DevicesPage::Order => self.render_order_page(ui, &pal),
                    page => {
                        let uid = match page {
                            DevicesPage::Device(uid) => Some(uid),
                            _ => self.default_output_uid(),
                        };
                        match uid.and_then(|u| self.model.devices.iter().find(|d| d.uid == u).cloned()) {
                            Some(dev) => self.render_device_page(ui, &dev, &pal),
                            None => {
                                ui.label(RichText::new("This device is no longer connected.").color(pal.text_secondary));
                            }
                        }
                    }
                });
            });
    }

    fn default_output_uid(&self) -> Option<String> {
        let name = &self.model.system_channels[0].device_name;
        self.model.devices.iter().find(|d| &d.name == name).map(|d| d.uid.clone())
    }

    /// Devices the window lists: not our output groups (they have their own panel).
    fn listed_devices(&self) -> Vec<AudioDeviceInfo> {
        self.model.devices.iter().filter(|d| !self.model.output_groups.iter().any(|g| g.name == d.name)).cloned().collect()
    }

    fn render_devices_list(&mut self, ui: &mut Ui, pal: &Palette) {
        let devices = self.listed_devices();
        let selected_uid = match &self.devices_page {
            DevicesPage::Device(u) => Some(u.clone()),
            DevicesPage::DefaultOutput => self.default_output_uid(),
            _ => None,
        };
        let sections: [(&str, fn(&AudioDeviceInfo) -> bool); 3] = [
            ("Input Devices", |d| d.is_input && !d.is_output),
            ("Output Devices", |d| d.is_output && !d.is_input),
            ("Input/Output Devices", |d| d.is_input && d.is_output),
        ];
        for (title, keep) in sections {
            let in_section: Vec<&AudioDeviceInfo> = devices.iter().filter(|d| keep(d)).collect();
            if in_section.is_empty() {
                continue;
            }
            ui.label(RichText::new(title).font(crate::theme::bold(14.0)).color(pal.text_primary));
            ui.add_space(2.0);
            for d in in_section {
                let label = self.model.device_prefs.label(d).to_string();
                let on = selected_uid.as_deref() == Some(d.uid.as_str());
                if list_row(ui, &label, Some(d.icon), on, pal).clicked() {
                    self.devices_page = DevicesPage::Device(d.uid.clone());
                }
            }
            ui.add_space(10.0);
        }
        let connectable = self.connectable_devices();
        if !connectable.is_empty() {
            ui.label(RichText::new("Not Connected").font(crate::theme::bold(14.0)).color(pal.text_primary));
            ui.add_space(2.0);
            for (airplay, id, label) in connectable {
                let icon = if airplay { DeviceIconKind::AirPlay } else { DeviceIconKind::Bluetooth };
                let r = list_row(ui, &format!("Connect {label}"), Some(icon), false, pal);
                if r.clicked() {
                    self.connect_nearby(airplay, id, label);
                }
            }
            ui.add_space(10.0);
        }
        ui.separator();
        ui.add_space(4.0);
        if list_row(ui, "Permissions", None, self.devices_page == DevicesPage::Permissions, pal).clicked() {
            self.devices_page = DevicesPage::Permissions;
        }
        if list_row(ui, "Preferred Device Order", None, self.devices_page == DevicesPage::Order, pal).clicked() {
            self.devices_page = DevicesPage::Order;
        }
    }

    fn render_device_page(&mut self, ui: &mut Ui, dev: &AudioDeviceInfo, pal: &Palette) {
        let dry = self.model.screenshot_mode;
        ui.label(RichText::new(self.model.device_prefs.label(dev)).font(crate::theme::bold(18.0)).color(pal.text_primary));
        ui.add_space(10.0);

        // Nickname: SoundControl shows it in place of the device's name; empty means the real name.
        let mut nick = self.model.device_prefs.nicknames.get(&dev.uid).cloned().unwrap_or_default();
        let resp = ui
            .horizontal(|ui| {
                let l = ui.label(RichText::new("Nickname:").color(pal.text_primary));
                let r = ui
                    .add(TextEdit::singleline(&mut nick).hint_text("Nickname").desired_width(260.0).background_color(pal.control_bg))
                    .labelled_by(l.id)
                    .on_hover_text(format!("Shown in place of “{}” in SoundControl", dev.name));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (input, side) in [(false, "Output"), (true, "Input")] {
                        let has = if input { dev.is_input } else { dev.is_output };
                        let channel = if input { "sys_input" } else { "sys_output" };
                        let is_default = self.model.system_channels.iter().any(|c| c.id == channel && c.device_name == dev.name);
                        if !has {
                            continue;
                        }
                        let text = if is_default { format!("Default {side}") } else { format!("Use for {side}") };
                        let b = ui.add_enabled(!is_default, egui::Button::new(text));
                        if b.clicked() {
                            self.local_change_at = std::time::Instant::now();
                            self.backend.set_default_device(channel, dev.id, dry);
                            if let Some(c) = self.model.system_channels.iter_mut().find(|c| c.id == channel) {
                                c.device_name = dev.name.clone();
                                c.device_icon = dev.icon;
                            }
                        }
                    }
                });
                r
            })
            .inner;
        if resp.changed() {
            if nick.trim().is_empty() {
                self.model.device_prefs.nicknames.remove(&dev.uid);
            } else {
                self.model.device_prefs.nicknames.insert(dev.uid.clone(), nick);
            }
        }
        ui.add_space(8.0);

        let both = dev.is_input && dev.is_output;
        let input = if both { self.devices_input_tab } else { dev.is_input };
        if both {
            ui.horizontal(|ui| {
                for (tab_input, name) in [(false, "Output"), (true, "Input")] {
                    if ui.selectable_label(input == tab_input, name).clicked() {
                        self.devices_input_tab = tab_input;
                    }
                }
            });
            ui.add_space(8.0);
        }
        let name = self.model.device_prefs.label(dev).to_string();
        Grid::new(("device_grid", &dev.uid, input)).num_columns(3).spacing([14.0, 14.0]).show(ui, |ui| {
            let row_label = |ui: &mut Ui, text: &str| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(text).color(pal.text_primary)));
            };
            let pct = |ui: &mut Ui, v: f32| {
                ui.label(RichText::new(format!("{}%", (v * 100.0).round())).color(pal.accent_ink));
            };

            row_label(ui, if input { "Input Volume:" } else { "Output Volume:" });
            let mut vol = if input && both { dev.in_volume } else { dev.volume };
            let cap = if input { 1.0 } else { self.model.device_prefs.max_volume(&dev.uid) };
            let side = if input { "input" } else { "output" };
            if volume_slider(ui, &format!("{name} {side}"), &mut vol, 1.0, false, 300.0, pal).changed() {
                vol = vol.min(cap);
                self.set_device_volume_here(dev, input, vol);
            }
            pct(ui, vol);
            ui.end_row();

            if !input {
                row_label(ui, "Max Volume:");
                let mut max = cap;
                if volume_slider(ui, &format!("{name} maximum"), &mut max, 1.0, false, 300.0, pal)
                    .on_hover_text("SoundControl keeps the volume at or below this, even from the volume keys.")
                    .changed()
                {
                    let max = max.max(0.05);
                    if max >= 0.995 {
                        self.model.device_prefs.max_volume.remove(&dev.uid);
                    } else {
                        self.model.device_prefs.max_volume.insert(dev.uid.clone(), max);
                    }
                    if dev.volume > max {
                        self.set_device_volume_here(dev, false, max);
                    }
                }
                pct(ui, max);
                ui.end_row();

                row_label(ui, "Left / Right Channel:");
                ui.horizontal(|ui| {
                    let (mut l, mut r) = dev.stereo_pair;
                    let enabled = dev.out_channels >= 2;
                    let mut changed = false;
                    for (which, ch) in [("Left", &mut l), ("Right", &mut r)] {
                        let c = ui
                            .add_enabled_ui(enabled, |ui| {
                                ComboBox::from_id_salt((which, &dev.uid)).width(54.0).selected_text(ch.to_string()).show_ui(ui, |ui| {
                                    for n in 1..=dev.out_channels.max(1) {
                                        changed |= ui.selectable_value(ch, n, n.to_string()).changed();
                                    }
                                })
                            })
                            .inner
                            .response;
                        a11y(ui, &c, WidgetInfo::labeled(WidgetType::ComboBox, enabled, format!("{name} {which} channel")));
                        if !enabled {
                            c.on_disabled_hover_text("This device has one channel.");
                        }
                    }
                    if changed && self.backend.set_stereo_pair(dev.id, l, r, dry) {
                        self.update_device(&dev.uid, |d| d.stereo_pair = (l, r));
                    }
                });
                ui.end_row();

                row_label(ui, "Balance:");
                let mut b = dev.balance.map_or(0.0, |v| (v - 0.5) * 2.0);
                let r = ui.add_enabled_ui(dev.balance.is_some(), |ui| balance_slider(ui, &mut b, 300.0, pal)).inner;
                a11y(ui, &r, WidgetInfo::slider(dev.balance.is_some(), b as f64, format!("{name} balance")));
                let r = if dev.balance.is_none() { r.on_disabled_hover_text("This device has no balance control of its own. Use the Balance effect on the Output row instead (it needs Process Mac audio).") } else { r };
                if r.changed() {
                    let v = (b / 2.0 + 0.5).clamp(0.0, 1.0);
                    self.local_change_at = std::time::Instant::now();
                    if self.backend.set_balance(dev.id, v, dry) {
                        self.update_device(&dev.uid, |d| d.balance = Some(v));
                    }
                }
                let text = match b {
                    b if b.abs() < 0.02 => "Centered".to_string(),
                    b if b < 0.0 => format!("Left {}%", (-b * 100.0).round()),
                    b => format!("Right {}%", (b * 100.0).round()),
                };
                ui.label(RichText::new(text).color(pal.accent_ink));
                ui.end_row();
            }

            row_label(ui, "Sample Rate:");
            let mut rate = dev.sample_rate;
            let c = ComboBox::from_id_salt(("rate", &dev.uid))
                .width(160.0)
                .selected_text(format!("{:.0} Hz", dev.sample_rate))
                .show_ui(ui, |ui| {
                    for &r in &dev.available_sample_rates {
                        ui.selectable_value(&mut rate, r, format!("{r:.0} Hz"));
                    }
                })
                .response;
            a11y(ui, &c, WidgetInfo::labeled(WidgetType::ComboBox, true, format!("{name} sample rate")));
            if rate != dev.sample_rate && self.backend.set_device_sample_rate(dev.id, rate, dry) {
                self.update_device(&dev.uid, |d| d.sample_rate = rate);
            }
            ui.end_row();
        });
    }

    fn set_device_volume_here(&mut self, dev: &AudioDeviceInfo, input: bool, vol: f32) {
        self.local_change_at = std::time::Instant::now();
        self.backend.set_device_volume(dev.id, input, vol, self.model.screenshot_mode);
        let both = dev.is_input && dev.is_output;
        self.update_device(&dev.uid, |d| if input && both { d.in_volume = vol } else { d.volume = vol });
        let channel = if input { "sys_input" } else { "sys_output" };
        if let Some(c) = self.model.system_channels.iter_mut().find(|c| c.id == channel && c.device_name == dev.name) {
            c.volume = vol;
        }
    }

    /// Mirror a change we just sent to macOS, until the next device read confirms it.
    fn update_device(&mut self, uid: &str, f: impl FnOnce(&mut AudioDeviceInfo)) {
        self.local_change_at = std::time::Instant::now();
        if let Some(d) = self.model.devices.iter_mut().find(|d| d.uid == uid) {
            f(d);
        }
    }

    fn render_permissions_page(&mut self, ui: &mut Ui, pal: &Palette) {
        ui.label(RichText::new("Permissions").font(crate::theme::bold(18.0)).color(pal.text_primary));
        ui.add_space(10.0);
        ui.label(RichText::new("System Audio Recording").strong().color(pal.text_primary));
        ui.label(
            RichText::new("Effects on Output, per-app volume and routing need it: macOS only hands an app the sound of other apps with this permission.")
                .color(pal.text_secondary),
        );
        ui.add_space(6.0);
        let (status, color) = match self.model.capture_works {
            Some(true) => ("Working: Mac audio reaches SoundControl.", pal.accent_ink),
            Some(false) => ("Not allowed: no audio reached SoundControl, so effects and app controls are paused.", pal.mute_pink),
            None => ("Not checked yet: it is checked the first time an effect or app change runs while something plays.", pal.text_secondary),
        };
        ui.label(RichText::new(status).color(color));
        ui.add_space(8.0);
        if pill_button(ui, "Open System Settings", pal).clicked() && !self.model.screenshot_mode {
            let _ = std::process::Command::new("open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture")
                .spawn();
        }
        if self.model.capture_works == Some(false) && pill_button(ui, "Try Again", pal).clicked() {
            self.model.capture_works = None;
        }
        if pill_button(ui, "All Permissions…", pal).clicked() {
            self.model.show_permissions = true;
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new("In System Settings: Privacy & Security › Screen & System Audio Recording › System Audio Recording Only, then turn on SoundControl.")
                .size(11.5)
                .color(pal.text_secondary),
        );
    }

    fn render_order_page(&mut self, ui: &mut Ui, pal: &Palette) {
        ui.label(RichText::new("Preferred Device Order").font(crate::theme::bold(18.0)).color(pal.text_primary));
        ui.add_space(4.0);
        ui.label(
            RichText::new("When a device higher on a list connects, it becomes the default. Choosing a device yourself still works as usual.")
                .color(pal.text_secondary),
        );
        ui.add_space(10.0);
        for input in [false, true] {
            let title = if input { "Input" } else { "Output" };
            ui.label(RichText::new(title).font(crate::theme::bold(14.0)).color(pal.text_primary));
            let devices = self.listed_devices();
            let mut order = if input { self.model.device_prefs.preferred_inputs.clone() } else { self.model.device_prefs.preferred_outputs.clone() };
            let mut changed = false;
            let mut i = 0;
            while i < order.len() {
                let uid = order[i].clone();
                let connected = devices.iter().find(|d| d.uid == uid);
                let label = match connected {
                    Some(d) => self.model.device_prefs.label(d).to_string(),
                    None => self.model.device_prefs.names.get(&uid).cloned().unwrap_or_else(|| uid.clone()),
                };
                let mut remove = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}.", i + 1)).color(pal.text_secondary));
                    let color = if connected.is_some() { pal.text_primary } else { pal.text_muted };
                    let l = ui.label(RichText::new(&label).color(color));
                    if connected.is_none() {
                        l.on_hover_text("Not connected");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        remove = remove_button(ui, &format!("{label} from {title} order"), pal.text_secondary).clicked();
                        let down = ui.add_enabled(i + 1 < order.len(), egui::Button::new("↓").small());
                        a11y_button(ui, &down, &format!("Move {label} down in {title} order"));
                        let up = ui.add_enabled(i > 0, egui::Button::new("↑").small());
                        a11y_button(ui, &up, &format!("Move {label} up in {title} order"));
                        if up.clicked() {
                            order.swap(i, i - 1);
                            changed = true;
                        }
                        if down.clicked() {
                            order.swap(i, i + 1);
                            changed = true;
                        }
                    });
                });
                if remove {
                    order.remove(i);
                    changed = true;
                    continue;
                }
                i += 1;
            }
            let addable: Vec<&AudioDeviceInfo> =
                devices.iter().filter(|d| if input { d.is_input } else { d.is_output }).filter(|d| !order.contains(&d.uid)).collect();
            if !addable.is_empty() {
                let mut add: Option<(String, String)> = None;
                let c = ComboBox::from_id_salt(("add_order", input)).selected_text(format!("Add {} device…", title.to_lowercase())).show_ui(ui, |ui| {
                    for d in &addable {
                        if ui.selectable_label(false, self.model.device_prefs.label(d)).clicked() {
                            add = Some((d.uid.clone(), d.name.clone()));
                        }
                    }
                });
                a11y(ui, &c.response, WidgetInfo::labeled(WidgetType::ComboBox, true, format!("Add {title} device to order")));
                if let Some((uid, name)) = add {
                    self.model.device_prefs.names.insert(uid.clone(), name);
                    order.push(uid);
                    changed = true;
                }
            }
            if changed {
                if input {
                    self.model.device_prefs.preferred_inputs = order;
                } else {
                    self.model.device_prefs.preferred_outputs = order;
                }
            }
            ui.add_space(14.0);
        }
    }
}

/// One row of the left list: icon, name, and the green pill when selected.
fn list_row(ui: &mut Ui, label: &str, icon: Option<DeviceIconKind>, selected: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    a11y(ui, &resp, WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(15), pal.accent);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(15), pal.control_hover);
    }
    let fg = if selected { Color32::WHITE } else { pal.text_primary };
    let mut x = rect.left() + 12.0;
    if let Some(kind) = icon {
        draw_device_icon(p, pos2(x + 7.0, rect.center().y), kind, fg);
        x += 24.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), egui::FontId::proportional(14.0), fg);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - x - 8.0);
    let g = p.layout_job(job);
    p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(15), Stroke::new(2.0_f32, pal.accent_ink), egui::StrokeKind::Inside);
    }
    resp
}
