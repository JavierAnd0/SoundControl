//! The Permissions window (cards with Required/Optional and Enable/Enabled) and
//! the background scan of nearby Bluetooth and AirPlay devices. Child module of `ui`.
use super::*;

/// What the last background scan found (Bluetooth, AirPlay, permission states).
#[derive(Clone, Debug, Default)]
pub(crate) struct Nearby {
    #[cfg(target_os = "macos")]
    pub bluetooth: Vec<crate::bluetooth::PairedDevice>,
    pub airplay: Vec<String>,
    pub bluetooth_allowed: Option<bool>,
    pub accessibility: bool,
    pub scanned: bool,
}

const PANE: &str = "x-apple.systempreferences:com.apple.preference.security?";

impl SoundControlApp {
    pub(crate) fn show_permissions_window(&mut self, ctx: &egui::Context) {
        if !self.model.show_permissions {
            self.permissions_window_focused = false;
            return;
        }
        let id = egui::ViewportId::from_hash_of("permissions");
        let builder = egui::ViewportBuilder::default()
            .with_title("SoundControl Permissions")
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([680.0, 480.0]);
        ctx.show_viewport_immediate(id, builder, |ctx, _| {
            if !self.permissions_window_focused {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.permissions_window_focused = true;
            }
            self.render_permissions(ctx);
            if ctx.input(|i| i.viewport().close_requested()) {
                self.model.show_permissions = false;
            }
        });
    }

    /// Scan for Bluetooth and AirPlay devices every 10 s while a window that shows them is open.
    pub(crate) fn tick_nearby(&mut self, ctx: &egui::Context) {
        if let Some(n) = self.nearby_slot.lock().ok().and_then(|mut g| g.take()) {
            self.nearby = n;
            self.nearby_busy = false;
        }
        if let Some(msg) = self.connect_slot.lock().ok().and_then(|mut g| g.take()) {
            self.model.toast(msg);
            self.system_dirty.store(true, std::sync::atomic::Ordering::Relaxed); // read the new device
        }
        let menu_open = self.nearby_wanted_at.is_some_and(|t| t.elapsed().as_secs() < 2);
        let wanted = self.model.show_audio_devices || self.model.show_permissions || menu_open;
        if !wanted || self.nearby_busy || self.model.screenshot_mode || self.nearby_at.is_some_and(|t| t.elapsed().as_secs() < 10) {
            return;
        }
        self.nearby_busy = true;
        self.nearby_at = Some(std::time::Instant::now());
        let (slot, c) = (self.nearby_slot.clone(), ctx.clone());
        std::thread::spawn(move || {
            #[cfg(target_os = "macos")]
            let bluetooth_allowed = crate::bluetooth::permission();
            let n = Nearby {
                // Only once allowed: listing paired devices would show macOS's prompt by surprise.
                bluetooth: if bluetooth_allowed == Some(true) { crate::bluetooth::paired_audio_devices() } else { vec![] },
                airplay: crate::airplay::discover(std::time::Duration::from_secs(2)),
                bluetooth_allowed,
                accessibility: crate::airplay::accessibility_allowed(),
                scanned: true,
            };
            #[cfg(not(target_os = "macos"))]
            let n = Nearby { scanned: true, ..Default::default() };
            *slot.lock().unwrap() = Some(n);
            c.request_repaint();
        });
        ctx.request_repaint_after(std::time::Duration::from_secs(10));
    }

    /// Nearby devices that aren't audio devices yet: (airplay, id to connect with, label).
    pub(crate) fn connectable_devices(&self) -> Vec<(bool, String, String)> {
        let known = |name: &str| self.model.devices.iter().any(|d| d.name == name);
        let mut out = Vec::new();
        #[cfg(target_os = "macos")]
        for b in self.nearby.bluetooth.iter().filter(|b| !b.connected && !known(&b.name)) {
            out.push((false, b.address.clone(), b.name.clone()));
        }
        for a in self.nearby.airplay.iter().filter(|a| !known(a) && !self.model.settings.hide_airplay) {
            out.push((true, a.clone(), a.clone()));
        }
        out
    }

    /// Connect a Bluetooth (by address) or AirPlay (by name) device on a thread; the result is a toast.
    pub(crate) fn connect_nearby(&mut self, airplay: bool, id: String, label: String) {
        if self.model.screenshot_mode {
            return;
        }
        self.model.toast(format!("Connecting to {label}…"));
        let slot = self.connect_slot.clone();
        std::thread::spawn(move || {
            #[cfg(target_os = "macos")]
            let r = if airplay { crate::airplay::connect(&id) } else { crate::bluetooth::connect(&id) };
            #[cfg(not(target_os = "macos"))]
            let r: Result<(), String> = { let _ = (airplay, id); Err("needs macOS".into()) };
            *slot.lock().unwrap() = Some(match r {
                Ok(()) => format!("Connected to {label}"),
                Err(e) => format!("Couldn't connect to {label}: {e}"),
            });
        });
        self.nearby_at = None; // rescan soon
    }

    pub(crate) fn render_permissions(&mut self, ctx: &egui::Context) {
        let pal = self.model.palette();
        let bg = crate::theme::mix(pal.accent, Color32::BLACK, 0.72);
        egui::CentralPanel::default().frame(Frame::new().fill(bg).inner_margin(Margin::same(24))).show(ctx, |ui| {
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                ui.add_space((ui.available_height() / 2.0 - 120.0).max(0.0));
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(28), Color32::from_rgb(226, 240, 236));
                    let ink = crate::theme::mix(pal.accent, Color32::BLACK, 0.3);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_center_size(r.center(), vec2(72.0, 72.0))), |ui| {
                        self.menu_icon_sized(ui, crate::model::MenuIcon::Speaker, 72.0, Some(ink));
                    });
                    ui.add_space(38.0); // the scope ends at the icon, 24 pt above the tile's bottom
                    ui.label(RichText::new("System Permissions").font(crate::theme::bold(26.0)).color(Color32::WHITE));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("SoundControl needs System Audio Recording to process your Mac's audio. The others add Bluetooth and AirPlay devices.")
                            .size(15.0)
                            .color(Color32::from_gray(200)),
                    );
                });

                let ui = &mut cols[1];
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.permission_cards(ui, &pal));
            });
        });
    }

    fn permission_cards(&mut self, ui: &mut Ui, pal: &Palette) {
        let n = self.nearby.clone();
        let audio = self.model.capture_works;
        let cards: [(&str, &str, &str, bool, Option<bool>); 4] = [
            (
                "System Audio Recording",
                "Lets SoundControl run your Mac's audio through its effects and control each app's volume.",
                "Privacy_AudioCapture",
                true,
                audio,
            ),
            ("Bluetooth", "Lets SoundControl connect your paired Bluetooth headphones and speakers.", "Privacy_Bluetooth", false, n.bluetooth_allowed),
            ("Accessibility", "Lets SoundControl use the volume keys (Super Volume Keys) and pick AirPlay devices in Control Center.", "Privacy_Accessibility", false, Some(n.accessibility).filter(|_| n.scanned)),
            ("Local Network", "Lets SoundControl find AirPlay devices on your network.", "Privacy_LocalNetwork", false, (!n.airplay.is_empty()).then_some(true)),
        ];
        for (title, text, pane, required, state) in cards {
            let card = Frame::new().fill(Color32::from_rgb(68, 68, 68)).corner_radius(CornerRadius::same(22)).inner_margin(Margin::symmetric(18, 16));
            let resp = card.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0); // room for the Required/Optional tag
                    ui.label(RichText::new(title).font(crate::theme::bold(19.0)).color(Color32::WHITE));
                    ui.label(RichText::new(text).size(14.0).color(Color32::from_gray(225)));
                    ui.add_space(8.0);
                    if state == Some(true) {
                        ui.label(RichText::new("✓ Enabled").font(crate::theme::bold(16.0)).color(pal.accent));
                    } else {
                        let label = if state == Some(false) && required { "Not allowed: Enable" } else { "Enable" };
                        let b = ui.add(egui::Button::new(label).min_size(vec2(110.0, 30.0)));
                        a11y_button(ui, &b, &format!("Enable {title}"));
                        if b.clicked() && !self.model.screenshot_mode {
                            self.enable_permission(title, pane);
                        }
                    }
                });
            });
            // The Required/Optional tag in the top-right corner.
            let r = resp.response.rect;
            let tag = Rect::from_min_size(pos2(r.right() - 110.0, r.top()), vec2(110.0, 26.0));
            ui.painter().rect_filled(tag, CornerRadius { nw: 0, ne: 22, sw: 12, se: 0 }, Color32::from_gray(96));
            ui.painter().text(tag.center(), Align2::CENTER_CENTER, if required { "Required" } else { "Optional" }, egui::FontId::proportional(14.0), Color32::WHITE);
            ui.add_space(14.0);
        }
    }

    fn enable_permission(&mut self, title: &str, pane: &str) {
        #[cfg(target_os = "macos")]
        match title {
            "Bluetooth" if self.nearby.bluetooth_allowed.is_none() => crate::bluetooth::request_permission(),
            "Accessibility" if !self.nearby.accessibility => crate::airplay::request_accessibility(),
            _ => {}
        }
        if title == "System Audio Recording" {
            self.model.capture_works = None; // try the tap again once it's allowed
        }
        let _ = std::process::Command::new("open").arg(format!("{PANE}{pane}")).spawn();
        self.nearby_at = None;
    }
}
