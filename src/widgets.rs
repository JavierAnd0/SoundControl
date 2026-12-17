use crate::model::{AppBadgeKind, DeviceIconKind};
use crate::theme::Palette;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui};
use egui::{WidgetInfo, WidgetType};
use std::f32::consts::PI;

/// Gives a hand-painted control a VoiceOver name and role, and a visible keyboard focus ring.
pub fn a11y(ui: &Ui, resp: &Response, info: WidgetInfo) {
    resp.widget_info(move || info.clone());
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            6.0,
            Stroke::new(2.0_f32, ui.visuals().selection.stroke.color),
            egui::StrokeKind::Outside,
        );
    }
}

pub fn a11y_button(ui: &Ui, resp: &Response, label: &str) {
    a11y(ui, resp, WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
}

pub fn a11y_toggle(ui: &Ui, resp: &Response, on: bool, label: &str) {
    a11y(ui, resp, WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), on, label));
}

/// The small "×" that removes an effect, named for VoiceOver ("Remove Balance", not "multiplication sign").
pub fn remove_button(ui: &mut Ui, what: &str, color: Color32) -> Response {
    // A round button with a drawn ×, as in the reference panel.
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let p = ui.painter();
    let dark = ui.visuals().dark_mode;
    let tint = match (dark, resp.hovered()) {
        (true, false) => Color32::from_rgb(65, 72, 67),
        (true, true) => Color32::from_rgb(80, 88, 82),
        (false, false) => Color32::from_rgb(214, 232, 223),
        (false, true) => Color32::from_rgb(200, 220, 210),
    };
    p.circle_filled(rect.center(), 11.0, tint);
    let c = rect.center();
    let col = if dark { Color32::WHITE } else { color };
    for (a, b) in [(vec2(-4.0, -4.0), vec2(4.0, 4.0)), (vec2(-4.0, 4.0), vec2(4.0, -4.0))] {
        p.line_segment([c + a, c + b], Stroke::new(1.8_f32, col));
    }
    a11y_button(ui, &resp, &format!("Remove {what}"));
    resp
}

/// -1, 0 or +1 from the arrow keys while `resp` has keyboard focus.
fn arrow_step(ui: &Ui, resp: &Response) -> f32 {
    if !resp.has_focus() {
        return 0.0;
    }
    // Keep the arrows for this control instead of egui's focus navigation, as egui's own Slider does.
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            resp.id,
            egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() },
        )
    });
    ui.input(|i| {
        let up = i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp);
        let down = i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown);
        up as i32 as f32 - down as i32 as f32
    })
}

pub fn draw_pin_icon(painter: &Painter, center: Pos2, color: Color32, filled: bool) {
    let s = Stroke::new(1.5_f32, color);
    let head = Rect::from_center_size(pos2(center.x, center.y - 5.0), vec2(7.0, 2.2));
    if filled {
        painter.rect_filled(head, 1.0, color);
        painter.rect_filled(
            Rect::from_center_size(pos2(center.x, center.y - 1.5), vec2(4.0, 5.0)),
            0.8,
            color,
        );
        painter.rect_filled(
            Rect::from_center_size(pos2(center.x, center.y + 1.5), vec2(9.0, 2.0)),
            1.0,
            color,
        );
    } else {
        painter.line_segment([pos2(center.x - 3.5, center.y - 5.5), pos2(center.x + 3.5, center.y - 5.5)], s);
        painter.line_segment([pos2(center.x - 2.0, center.y - 5.0), pos2(center.x - 2.5, center.y + 1.0)], s);
        painter.line_segment([pos2(center.x + 2.0, center.y - 5.0), pos2(center.x + 2.5, center.y + 1.0)], s);
        painter.line_segment([pos2(center.x - 4.5, center.y + 1.5), pos2(center.x + 4.5, center.y + 1.5)], s);
    }
    painter.line_segment([pos2(center.x, center.y + 2.0), pos2(center.x, center.y + 6.5)], s);
}

pub fn draw_resize_toggle_icon(painter: &Painter, center: Pos2, color: Color32, compact: bool) {
    let s = Stroke::new(1.5_f32, color);
    if compact {
        // Vertical capsule with outward left/right chevrons (< 0 >), matching Compact Mode header
        let pill = Rect::from_center_size(center, vec2(6.5, 13.0));
        painter.rect_stroke(pill, 3.0, s, egui::StrokeKind::Inside);
        // Left chevron <
        painter.line_segment([pos2(center.x - 6.0, center.y - 3.0), pos2(center.x - 9.2, center.y)], s);
        painter.line_segment([pos2(center.x - 9.2, center.y), pos2(center.x - 6.0, center.y + 3.0)], s);
        // Right chevron >
        painter.line_segment([pos2(center.x + 6.0, center.y - 3.0), pos2(center.x + 9.2, center.y)], s);
        painter.line_segment([pos2(center.x + 9.2, center.y), pos2(center.x + 6.0, center.y + 3.0)], s);
    } else {
        // Wide box with inward arrows (collapse to compact)
        let rect = Rect::from_center_size(center, vec2(15.0, 11.0));
        painter.rect_stroke(rect, 2.0, Stroke::new(1.4_f32, color), egui::StrokeKind::Inside);
        let st = Stroke::new(1.3_f32, color);
        painter.line_segment([pos2(center.x - 5.2, center.y), pos2(center.x - 1.5, center.y)], st);
        painter.line_segment([pos2(center.x - 3.3, center.y - 2.0), pos2(center.x - 1.5, center.y)], st);
        painter.line_segment([pos2(center.x - 3.3, center.y + 2.0), pos2(center.x - 1.5, center.y)], st);
        painter.line_segment([pos2(center.x + 5.2, center.y), pos2(center.x + 1.5, center.y)], st);
        painter.line_segment([pos2(center.x + 3.3, center.y - 2.0), pos2(center.x + 1.5, center.y)], st);
        painter.line_segment([pos2(center.x + 3.3, center.y + 2.0), pos2(center.x + 1.5, center.y)], st);
    }
}

pub fn draw_monitor_icon(painter: &Painter, center: Pos2, color: Color32, active: bool) {
    let s = Stroke::new(1.4_f32, color);
    // Tiny mic on left + speaker box on right (matching top-right status icon)
    let mic = Rect::from_center_size(pos2(center.x - 4.0, center.y - 2.0), vec2(4.2, 6.5));
    if active {
        painter.rect_filled(mic, 2.0, color);
    } else {
        painter.rect_stroke(mic, 2.0, s, egui::StrokeKind::Inside);
    }
    painter.line_segment([pos2(center.x - 4.0, center.y + 1.5), pos2(center.x - 4.0, center.y + 5.2)], s);
    painter.line_segment([pos2(center.x - 6.0, center.y + 5.2), pos2(center.x - 2.0, center.y + 5.2)], s);

    let spk = Rect::from_center_size(pos2(center.x + 3.8, center.y + 0.5), vec2(6.5, 9.5));
    painter.rect_stroke(spk, 1.5, s, egui::StrokeKind::Inside);
    painter.circle_filled(pos2(center.x + 3.8, center.y - 1.5), 1.1, color);
    painter.circle_stroke(pos2(center.x + 3.8, center.y + 2.2), 1.9, Stroke::new(1.1_f32, color));
}

pub fn draw_gear_icon(painter: &Painter, center: Pos2, color: Color32) {
    let r_outer = 6.6;
    let r_inner = 4.6;
    for i in 0..8 {
        let a = (i as f32) * (PI / 4.0);
        let p1 = pos2(center.x + a.cos() * r_inner, center.y + a.sin() * r_inner);
        let p2 = pos2(center.x + a.cos() * r_outer, center.y + a.sin() * r_outer);
        painter.line_segment([p1, p2], Stroke::new(2.2_f32, color));
    }
    painter.circle_stroke(center, 4.3, Stroke::new(2.1_f32, color));
}

pub fn draw_chevron_circle(painter: &Painter, center: Pos2, radius: f32, bg: Color32, fg: Color32, down: bool) {
    painter.circle_filled(center, radius, bg);
    let s = Stroke::new(1.6_f32, fg);
    if down {
        painter.line_segment([pos2(center.x - 3.3, center.y - 1.3), pos2(center.x, center.y + 2.0)], s);
        painter.line_segment([pos2(center.x, center.y + 2.0), pos2(center.x + 3.3, center.y - 1.3)], s);
    } else {
        painter.line_segment([pos2(center.x - 1.3, center.y - 3.3), pos2(center.x + 2.0, center.y)], s);
        painter.line_segment([pos2(center.x + 2.0, center.y), pos2(center.x - 1.3, center.y + 3.3)], s);
    }
}

pub fn draw_star(painter: &Painter, center: Pos2, radius: f32, color: Color32, filled: bool) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -PI / 2.0 + (i as f32) * PI / 5.0;
        let r = if i % 2 == 0 { radius } else { radius * 0.44 };
        pts.push(pos2(center.x + angle.cos() * r, center.y + angle.sin() * r));
    }
    if filled {
        painter.add(egui::Shape::convex_polygon(pts.clone(), color, Stroke::NONE));
        // Fill star center nicely with triangles from center
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            painter.add(egui::Shape::convex_polygon(vec![center, a, b], color, Stroke::NONE));
        }
    } else {
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.2_f32, color)));
    }
}

pub fn draw_level_meter(
    painter: &Painter,
    rect: Rect,
    level: f32,
    peak: f32,
    clipped: bool,
    hatched: bool,
    pal: &Palette,
) {
    let r = rect.width() * 0.5;
    painter.rect_filled(rect, r, pal.meter_bg);
    if hatched {
        // Subtle diagonal hatching for inactive input channel
        let mut y = rect.top() + 3.0;
        while y < rect.bottom() {
            let p1 = pos2(rect.left() + 1.0, y);
            let p2 = pos2(rect.right() - 1.0, (y - 5.0).max(rect.top() + 1.0));
            painter.line_segment([p1, p2], Stroke::new(1.0_f32, pal.meter_hatch));
            y += 3.5;
        }
        return;
    }

    let lv = level.clamp(0.0, 1.0);
    if lv > 0.02 {
        let fill_h = (rect.height() * lv).max(rect.width());
        let fill_rect = Rect::from_min_max(
            pos2(rect.left(), (rect.bottom() - fill_h).max(rect.top())),
            rect.max,
        );
        let col = if clipped { pal.mute_pink } else { pal.accent };
        painter.rect_filled(fill_rect, r, col);
    }

    let pk = peak.clamp(0.0, 1.0);
    if pk > 0.08 {
        let py = rect.bottom() - rect.height() * pk;
        let py = py.clamp(rect.top() + 2.5, rect.bottom() - 2.5);
        painter.line_segment(
            [pos2(rect.left() + 1.5, py), pos2(rect.right() - 1.5, py)],
            Stroke::new(1.5_f32, Color32::WHITE),
        );
    }
}

pub fn draw_system_channel_icon(painter: &Painter, center: Pos2, kind: &str, pal: &Palette) {
    let color = pal.text_primary;
    let cutout = if pal.is_dark { pal.card_bg } else { Color32::WHITE };
    match kind {
        "sys_output" => {
            // Crisp speaker cabinet icon (white silhouette on dark, dark on light)
            let box_r = Rect::from_center_size(center, vec2(12.5, 16.5));
            painter.rect_filled(box_r, 2.4, color);
            painter.circle_filled(pos2(center.x, center.y - 3.8), 1.6, cutout);
            painter.circle_stroke(pos2(center.x, center.y + 3.0), 3.2, Stroke::new(1.6_f32, cutout));
        }
        "sys_input" => {
            // Crisp microphone icon
            let cap = Rect::from_center_size(pos2(center.x, center.y - 2.5), vec2(6.5, 10.0));
            painter.rect_filled(cap, 3.2, color);
            let s = Stroke::new(1.5_f32, color);
            // U cradle
            let mut pts = Vec::new();
            for i in 0..=10 {
                let a = PI * (i as f32) / 10.0;
                pts.push(pos2(center.x + a.cos() * 5.2, center.y + 0.5 + a.sin() * 4.5));
            }
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([pos2(center.x, center.y + 5.0), pos2(center.x, center.y + 8.0)], s);
            painter.line_segment([pos2(center.x - 3.5, center.y + 8.0), pos2(center.x + 3.5, center.y + 8.0)], s);
        }
        _ => {
            // Crisp notification bell icon
            painter.circle_filled(pos2(center.x, center.y - 5.5), 1.6, color);
            let body = vec![
                pos2(center.x - 4.0, center.y - 4.5),
                pos2(center.x + 4.0, center.y - 4.5),
                pos2(center.x + 6.5, center.y + 4.0),
                pos2(center.x - 6.5, center.y + 4.0),
            ];
            painter.add(egui::Shape::convex_polygon(body, color, Stroke::NONE));
            painter.circle_filled(pos2(center.x, center.y - 1.5), 4.2, color);
            painter.circle_filled(pos2(center.x, center.y + 5.8), 2.1, color);
        }
    }
}

pub fn draw_app_badge(painter: &Painter, center: Pos2, badge: AppBadgeKind) {
    let r = Rect::from_center_size(center, vec2(20.0, 20.0));
    match badge {
        AppBadgeKind::Browser => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(244, 118, 45));
            painter.circle_filled(pos2(center.x + 0.5, center.y + 0.5), 6.2, Color32::from_rgb(76, 54, 152));
            painter.circle_filled(pos2(center.x - 2.0, center.y - 1.5), 3.6, Color32::from_rgb(255, 196, 62));
        }
        AppBadgeKind::WebCompass => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(44, 148, 242));
            painter.circle_stroke(center, 6.2, Stroke::new(1.5_f32, Color32::WHITE));
            let needle = vec![
                pos2(center.x + 3.5, center.y - 3.5),
                pos2(center.x + 1.0, center.y + 1.0),
                pos2(center.x - 3.5, center.y + 3.5),
                pos2(center.x - 1.0, center.y - 1.0),
            ];
            painter.add(egui::Shape::convex_polygon(needle, Color32::WHITE, Stroke::NONE));
        }
        AppBadgeKind::MusicNote => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(245, 62, 92));
            let s = Stroke::new(1.7_f32, Color32::WHITE);
            painter.line_segment([pos2(center.x - 2.2, center.y + 3.8), pos2(center.x - 2.2, center.y - 3.6)], s);
            painter.line_segment([pos2(center.x + 3.8, center.y + 2.4), pos2(center.x + 3.8, center.y - 4.8)], s);
            painter.line_segment([pos2(center.x - 2.5, center.y - 3.4), pos2(center.x + 4.1, center.y - 4.8)], Stroke::new(2.2_f32, Color32::WHITE));
            painter.circle_filled(pos2(center.x - 3.7, center.y + 4.0), 2.1, Color32::WHITE);
            painter.circle_filled(pos2(center.x + 2.3, center.y + 2.8), 2.1, Color32::WHITE);
        }
        AppBadgeKind::MediaCone => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(242, 134, 34));
            let tri = vec![
                pos2(center.x, center.y - 5.5),
                pos2(center.x + 5.5, center.y + 5.0),
                pos2(center.x - 5.5, center.y + 5.0),
            ];
            painter.add(egui::Shape::convex_polygon(tri, Color32::WHITE, Stroke::NONE));
        }
        AppBadgeKind::VoiceWave => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(92, 108, 240));
            for (dx, h) in [(-4.2, 5.0), (-1.4, 9.5), (1.4, 7.0), (4.2, 4.5)] {
                painter.line_segment(
                    [pos2(center.x + dx, center.y - h * 0.5), pos2(center.x + dx, center.y + h * 0.5)],
                    Stroke::new(1.7_f32, Color32::WHITE),
                );
            }
        }
        AppBadgeKind::Terminal => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(48, 52, 60));
            let s = Stroke::new(1.5_f32, Color32::from_rgb(102, 230, 165));
            painter.line_segment([pos2(center.x - 4.5, center.y - 3.0), pos2(center.x - 1.0, center.y)], s);
            painter.line_segment([pos2(center.x - 1.0, center.y), pos2(center.x - 4.5, center.y + 3.0)], s);
            painter.line_segment([pos2(center.x + 0.5, center.y + 3.0), pos2(center.x + 4.8, center.y + 3.0)], s);
        }
        AppBadgeKind::GenericApp => {
            painter.rect_filled(r, 5.0, Color32::from_rgb(96, 128, 160));
            painter.circle_stroke(center, 4.5, Stroke::new(1.8_f32, Color32::WHITE));
        }
    }
}

pub fn draw_device_icon(painter: &Painter, center: Pos2, kind: DeviceIconKind, color: Color32) {
    let s = Stroke::new(1.3_f32, color);
    match kind {
        DeviceIconKind::BuiltInMac => {
            let screen = Rect::from_center_size(pos2(center.x, center.y - 1.2), vec2(11.5, 8.0));
            painter.rect_stroke(screen, 1.4, s, egui::StrokeKind::Inside);
            painter.line_segment([pos2(center.x, center.y + 2.8), pos2(center.x, center.y + 5.0)], s);
            painter.line_segment([pos2(center.x - 3.5, center.y + 5.2), pos2(center.x + 3.5, center.y + 5.2)], s);
        }
        DeviceIconKind::Speaker | DeviceIconKind::Bluetooth => {
            let box_r = Rect::from_center_size(center, vec2(8.0, 11.5));
            painter.rect_stroke(box_r, 1.5, s, egui::StrokeKind::Inside);
            painter.circle_filled(pos2(center.x, center.y - 2.6), 1.0, color);
            painter.circle_stroke(pos2(center.x, center.y + 2.0), 2.1, Stroke::new(1.2_f32, color));
        }
        DeviceIconKind::Headphones => {
            let mut arc = Vec::new();
            for i in 0..=10 {
                let a = PI + PI * (i as f32) / 10.0;
                arc.push(pos2(center.x + a.cos() * 5.0, center.y + 1.0 + a.sin() * 5.0));
            }
            painter.add(egui::Shape::line(arc, s));
            painter.rect_filled(Rect::from_center_size(pos2(center.x - 4.8, center.y + 2.5), vec2(2.6, 5.0)), 1.0, color);
            painter.rect_filled(Rect::from_center_size(pos2(center.x + 4.8, center.y + 2.5), vec2(2.6, 5.0)), 1.0, color);
        }
        DeviceIconKind::Microphone => {
            painter.rect_filled(Rect::from_center_size(pos2(center.x, center.y - 1.8), vec2(4.4, 7.0)), 2.2, color);
            painter.line_segment([pos2(center.x, center.y + 2.0), pos2(center.x, center.y + 5.2)], s);
            painter.line_segment([pos2(center.x - 2.8, center.y + 5.2), pos2(center.x + 2.8, center.y + 5.2)], s);
        }
        DeviceIconKind::AirPlay => {
            painter.circle_stroke(center, 5.2, Stroke::new(1.1_f32, color));
            painter.circle_stroke(center, 2.8, Stroke::new(1.1_f32, color));
            let tri = vec![
                pos2(center.x, center.y + 1.5),
                pos2(center.x + 3.5, center.y + 5.6),
                pos2(center.x - 3.5, center.y + 5.6),
            ];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        DeviceIconKind::Group => {
            // Tiny house / multi-room icon
            let roof = vec![
                pos2(center.x, center.y - 5.2),
                pos2(center.x + 5.5, center.y),
                pos2(center.x - 5.5, center.y),
            ];
            painter.add(egui::Shape::convex_polygon(roof, color, Stroke::NONE));
            painter.rect_filled(Rect::from_center_size(pos2(center.x, center.y + 2.6), vec2(7.5, 5.2)), 0.8, color);
        }
        DeviceIconKind::Virtual => {
            // Upward arrow ("No Redirect")
            painter.line_segment([pos2(center.x, center.y + 5.0), pos2(center.x, center.y - 4.5)], Stroke::new(1.5_f32, color));
            painter.line_segment([pos2(center.x - 3.5, center.y - 1.0), pos2(center.x, center.y - 4.8)], Stroke::new(1.5_f32, color));
            painter.line_segment([pos2(center.x + 3.5, center.y - 1.0), pos2(center.x, center.y - 4.8)], Stroke::new(1.5_f32, color));
        }
    }
}

/// Interactive Mute icon button (speaker or mic) with optional Timed Mute circular countdown ring.
pub fn mute_button(
    ui: &mut Ui,
    name: &str,
    is_input: bool,
    muted: &mut bool,
    volume: f32,
    timer_progress: Option<f32>,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
    if resp.clicked() {
        *muted = !*muted;
    }
    let painter = ui.painter();
    let c = rect.center();
    let color = if *muted { pal.mute_pink } else { pal.text_primary };

    if let Some(prog) = timer_progress {
        // Draw circular timed mute countdown ring
        painter.circle_stroke(c, 10.0, Stroke::new(1.6_f32, pal.track_bg));
        let steps = 28;
        let max_step = ((steps as f32) * prog).round() as usize;
        if max_step >= 1 {
            let mut pts = Vec::with_capacity(max_step + 1);
            for i in 0..=max_step {
                let a = -PI / 2.0 + 2.0 * PI * (i as f32) / (steps as f32);
                pts.push(pos2(c.x + a.cos() * 10.0, c.y + a.sin() * 10.0));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(1.9_f32, pal.mute_pink)));
        }
    }

    if is_input {
        let cap = Rect::from_center_size(pos2(c.x - 1.5, c.y - 1.5), vec2(4.4, 7.2));
        painter.rect_filled(cap, 2.2, color);
        let s = Stroke::new(1.3_f32, color);
        painter.line_segment([pos2(c.x - 1.5, c.y + 2.3), pos2(c.x - 1.5, c.y + 5.5)], s);
        painter.line_segment([pos2(c.x - 4.0, c.y + 5.5), pos2(c.x + 1.0, c.y + 5.5)], s);
        if *muted {
            painter.line_segment([pos2(c.x + 2.5, c.y - 2.5), pos2(c.x + 6.5, c.y + 1.5)], Stroke::new(1.5_f32, pal.mute_pink));
            painter.line_segment([pos2(c.x + 6.5, c.y - 2.5), pos2(c.x + 2.5, c.y + 1.5)], Stroke::new(1.5_f32, pal.mute_pink));
        } else {
            // Subtle input level dots
            for dy in [-3.0, 0.0, 3.0] {
                painter.circle_filled(pos2(c.x + 4.2, c.y + dy), 1.0, color);
            }
        }
    } else {
        // Speaker body polygon
        let spk = vec![
            pos2(c.x - 6.5, c.y - 2.5),
            pos2(c.x - 3.5, c.y - 2.5),
            pos2(c.x - 0.5, c.y - 5.2),
            pos2(c.x - 0.5, c.y + 5.2),
            pos2(c.x - 3.5, c.y + 2.5),
            pos2(c.x - 6.5, c.y + 2.5),
        ];
        painter.add(egui::Shape::convex_polygon(spk, color, Stroke::NONE));

        if *muted {
            let xs = Stroke::new(1.5_f32, pal.mute_pink);
            painter.line_segment([pos2(c.x + 2.2, c.y - 2.4), pos2(c.x + 6.4, c.y + 1.8)], xs);
            painter.line_segment([pos2(c.x + 6.4, c.y - 2.4), pos2(c.x + 2.2, c.y + 1.8)], xs);
        } else {
            let waves = if volume <= 0.01 {
                0
            } else if volume < 0.45 {
                1
            } else if volume < 0.85 {
                2
            } else {
                3
            };
            for w in 0..waves {
                let rad = 2.8 + (w as f32) * 2.3;
                let mut arc = Vec::new();
                for step in 0..=8 {
                    let a = -0.75 + 1.5 * (step as f32) / 8.0;
                    arc.push(pos2(c.x + 0.5 + a.cos() * rad, c.y + a.sin() * rad));
                }
                painter.add(egui::Shape::line(arc, Stroke::new(1.25_f32, color)));
            }
        }
    }

    a11y_toggle(ui, &resp, *muted, &format!("Mute {name}"));
    resp
}

/// Custom horizontal volume slider: thin track, emerald/pink fill, circular thumb.
pub fn volume_slider(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    max_val: f32,
    muted: bool,
    width: f32,
    pal: &Palette,
) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let pad = 7.0;
    let track_left = rect.left() + pad;
    let track_right = rect.right() - pad;
    let track_w = (track_right - track_left).max(1.0);

    if resp.double_clicked() {
        *value = 1.0_f32.min(max_val);
        resp.mark_changed();
    } else if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_left) / track_w).clamp(0.0, 1.0);
            *value = (t * max_val * 100.0).round() / 100.0;
            resp.mark_changed();
        }
    }
    let step = arrow_step(ui, &resp);
    if step != 0.0 {
        *value = (*value + step * 0.05).clamp(0.0, max_val);
        resp.mark_changed();
    }

    let t = (*value / max_val.max(0.01)).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let knob_x = track_left + t * track_w;

    let painter = ui.painter();
    let track_rect = Rect::from_min_max(pos2(track_left, cy - 2.0), pos2(track_right, cy + 2.0));
    painter.rect_filled(track_rect, 2.0, pal.track_bg);

    let fill_col = if muted { pal.mute_pink } else { pal.accent };
    let fill_rect = Rect::from_min_max(pos2(track_left, cy - 2.0), pos2(knob_x, cy + 2.0));
    painter.rect_filled(fill_rect, 2.0, fill_col);

    // Optional 100% tick mark when Volume Overdrive > 1x
    if max_val > 1.05 {
        let tick_x = track_left + (1.0 / max_val) * track_w;
        painter.line_segment(
            [pos2(tick_x, cy - 5.0), pos2(tick_x, cy + 5.0)],
            Stroke::new(1.2_f32, pal.text_muted),
        );
    }

    // Soft-shadowed capsule thumb
    let thumb_rect = Rect::from_center_size(pos2(knob_x, cy), vec2(15.0, 11.5));
    painter.rect_filled(
        thumb_rect.translate(vec2(0.0, 1.0)),
        5.8,
        Color32::from_black_alpha(32),
    );
    painter.rect_filled(thumb_rect, 5.8, pal.knob_fill);
    painter.rect_stroke(thumb_rect, 5.8, Stroke::new(0.8_f32, pal.knob_border), egui::StrokeKind::Inside);

    a11y(ui, &resp, WidgetInfo::slider(ui.is_enabled(), (*value * 100.0) as f64, format!("{name} volume")));
    resp
}

/// Circular Magic Boost chevron stack button (`^^^`).
pub fn magic_boost_button(ui: &mut Ui, name: &str, enabled: &mut bool, pal: &Palette) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    if resp.clicked() {
        *enabled = !*enabled;
        resp.mark_changed();
    }
    let c = rect.center();
    let bg = if *enabled {
        pal.accent
    } else if resp.hovered() {
        pal.control_hover
    } else {
        pal.control_bg
    };
    let fg = if *enabled { Color32::WHITE } else { pal.text_primary };
    let painter = ui.painter();
    painter.circle_filled(c, 10.0, bg);
    let s = Stroke::new(1.35_f32, fg);
    for dy in [-3.2, 0.0, 3.2] {
        painter.line_segment([pos2(c.x - 3.3, c.y + dy + 1.2), pos2(c.x, c.y + dy - 1.5)], s);
        painter.line_segment([pos2(c.x, c.y + dy - 1.5), pos2(c.x + 3.3, c.y + dy + 1.2)], s);
    }
    a11y_toggle(ui, &resp, *enabled, &format!("Magic Boost, {name}"));
    resp
}

/// Circular FX chevron disclosure button with optional green `FX` badge.
pub fn fx_disclosure_button(
    ui: &mut Ui,
    name: &str,
    expanded: &mut bool,
    has_active_fx: bool,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
    if resp.clicked() {
        *expanded = !*expanded;
    }
    let c = pos2(rect.center().x - 1.0, rect.center().y + 1.0);
    let bg = if resp.hovered() {
        pal.control_hover
    } else {
        pal.control_bg
    };
    let painter = ui.painter();
    draw_chevron_circle(painter, c, 9.5, bg, pal.text_primary, *expanded);

    if has_active_fx {
        let badge = Rect::from_min_size(pos2(c.x + 1.0, c.y - 12.0), vec2(15.5, 9.5));
        painter.rect_filled(badge, 3.0, pal.accent);
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "FX",
            FontId::proportional(7.5),
            Color32::WHITE,
        );
    }
    a11y_toggle(ui, &resp, *expanded, &format!("{name} effects"));
    resp
}

/// Capsule toggle switch (emerald pill, light & dark mode).
pub fn capsule_switch(ui: &mut Ui, on: &mut bool, label: &str, pal: &Palette) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let painter = ui.painter();
    let r = rect.height() * 0.5;
    if pal.is_dark {
        // Off uses the hover tone so the switch still shows on the green rack, where track = rack capsule.
        let bg = if *on { pal.accent } else { pal.control_hover };
        painter.rect_filled(rect, r, bg);
        let knob_w = 20.0;
        let knob_h = rect.height() - 3.0;
        let knob_x = if *on {
            rect.right() - knob_w * 0.5 - 1.5
        } else {
            rect.left() + knob_w * 0.5 + 1.5
        };
        let knob = Rect::from_center_size(pos2(knob_x, rect.center().y), vec2(knob_w, knob_h));
        painter.rect_filled(knob, knob_h * 0.5, pal.accent_card_bg);
        painter.rect_stroke(
            knob,
            knob_h * 0.5,
            Stroke::new(1.2_f32, if *on { pal.accent } else { pal.text_muted }),
            egui::StrokeKind::Inside,
        );
    } else {
        let bg = if *on { pal.accent } else { pal.track_bg };
        painter.rect_filled(rect, r, bg);
        let knob_x = if *on {
            rect.right() - r
        } else {
            rect.left() + r
        };
        let knob_c = pos2(knob_x, rect.center().y);
        painter.circle_filled(knob_c + vec2(0.0, 0.7), r - 2.3, Color32::from_black_alpha(30));
        painter.circle_filled(knob_c, r - 2.3, Color32::WHITE);
    }
    a11y_toggle(ui, &resp, *on, label);
    resp
}

/// Custom L ---|--- R balance slider (vertical capsule thumb + center tick).
pub fn balance_slider(ui: &mut Ui, balance: &mut f32, width: f32, pal: &Palette) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click_and_drag());
    let pad = 6.0;
    let left = rect.left() + pad;
    let right = rect.right() - pad;
    let span = (right - left).max(1.0);
    let cy = rect.center().y;

    if resp.double_clicked() {
        *balance = 0.0;
        resp.mark_changed();
    } else if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - left) / span).clamp(0.0, 1.0);
            let mut val = t * 2.0 - 1.0;
            if val.abs() < 0.05 {
                val = 0.0;
            }
            *balance = (val * 100.0).round() / 100.0;
            resp.mark_changed();
        }
    }
    let step = arrow_step(ui, &resp);
    if step != 0.0 {
        *balance = (*balance + step * 0.1).clamp(-1.0, 1.0);
        resp.mark_changed();
    }

    let p = ui.painter();
    let track_col = if pal.is_dark {
        Color32::from_rgb(76, 78, 82)
    } else {
        pal.track_bg
    };
    p.line_segment([pos2(left, cy), pos2(right, cy)], Stroke::new(2.0_f32, track_col));
    // End ticks & center tick
    p.line_segment([pos2(left, cy - 4.0), pos2(left, cy + 4.0)], Stroke::new(1.2_f32, track_col));
    p.line_segment([pos2(right, cy - 4.0), pos2(right, cy + 4.0)], Stroke::new(1.2_f32, track_col));
    let mid_x = (left + right) * 0.5;
    p.line_segment([pos2(mid_x, cy - 4.0), pos2(mid_x, cy + 4.0)], Stroke::new(1.2_f32, track_col));

    let t = ((*balance + 1.0) * 0.5).clamp(0.0, 1.0);
    let kx = left + t * span;
    let thumb = Rect::from_center_size(pos2(kx, cy), vec2(8.0, 16.5));
    p.rect_filled(thumb.translate(vec2(0.0, 1.0)), 4.0, Color32::from_black_alpha(45));
    p.rect_filled(thumb, 4.0, pal.knob_fill);
    a11y(ui, &resp, WidgetInfo::slider(ui.is_enabled(), *balance as f64, "Balance position, left to right"));
    resp
}

/// Compact icon-only Timed Mute pill button ([clock + muted-speaker v]).
pub fn compact_timed_mute_button(ui: &mut Ui, active: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(58.0, 24.0), Sense::click());
    let bg = if resp.hovered() { pal.control_hover } else { pal.control_bg };
    let p = ui.painter();
    p.rect_filled(rect, 12.0, bg);
    let fg = if active { pal.mute_pink } else { pal.text_primary };

    // Tiny clock circle on left
    let c1 = pos2(rect.left() + 14.0, rect.center().y);
    p.circle_stroke(c1, 5.0, Stroke::new(1.25_f32, fg));
    p.line_segment([c1, pos2(c1.x, c1.y - 2.6)], Stroke::new(1.25_f32, fg));
    p.line_segment([c1, pos2(c1.x + 2.2, c1.y + 1.2)], Stroke::new(1.25_f32, fg));

    // Tiny crossed speaker in middle
    let c2 = pos2(rect.left() + 29.0, rect.center().y);
    let spk = vec![
        pos2(c2.x - 3.5, c2.y - 1.6),
        pos2(c2.x - 1.6, c2.y - 1.6),
        pos2(c2.x + 0.5, c2.y - 3.6),
        pos2(c2.x + 0.5, c2.y + 3.6),
        pos2(c2.x - 1.6, c2.y + 1.6),
        pos2(c2.x - 3.5, c2.y + 1.6),
    ];
    p.add(egui::Shape::convex_polygon(spk, fg, Stroke::NONE));
    p.line_segment([pos2(c2.x - 4.0, c2.y - 4.0), pos2(c2.x + 4.0, c2.y + 4.0)], Stroke::new(1.2_f32, fg));

    // Down chevron on right
    let cx = rect.right() - 10.0;
    let cy = rect.center().y;
    let s = Stroke::new(1.25_f32, pal.text_secondary);
    p.line_segment([pos2(cx - 2.8, cy - 1.2), pos2(cx, cy + 1.8)], s);
    p.line_segment([pos2(cx, cy + 1.8), pos2(cx + 2.8, cy - 1.2)], s);
    a11y_button(ui, &resp, "Timed mute");
    resp
}

/// Compact icon-only Options pill button ([double gears]).
pub fn compact_options_button(ui: &mut Ui, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    let bg = if resp.hovered() { pal.control_hover } else { pal.control_bg };
    let p = ui.painter();
    p.rect_filled(rect, 12.0, bg);
    let fg = pal.text_primary;
    for (dx, dy, r) in [(-3.5, -1.5, 3.0_f32), (3.5, 2.0, 2.6_f32)] {
        let c = pos2(rect.center().x + dx, rect.center().y + dy);
        p.circle_stroke(c, r, Stroke::new(1.3_f32, fg));
        for i in 0..6 {
            let a = (i as f32) * (PI / 3.0);
            p.line_segment(
                [
                    pos2(c.x + a.cos() * r, c.y + a.sin() * r),
                    pos2(c.x + a.cos() * (r + 1.6), c.y + a.sin() * (r + 1.6)),
                ],
                Stroke::new(1.2_f32, fg),
            );
        }
    }
    a11y_button(ui, &resp, "Effect options");
    resp
}

/// Draw a tiny EQ curve sparkline (like the Small Speakers icon inside the Preset selector).
pub fn draw_eq_sparkline(painter: &Painter, rect: Rect, bands_db: &[f32; 10], color: Color32) {
    let mut pts = Vec::with_capacity(10);
    for (i, &db) in bands_db.iter().enumerate() {
        let x = rect.left() + (i as f32 / 9.0) * rect.width();
        let norm = (db / 12.0).clamp(-1.0, 1.0);
        let y = rect.center().y - norm * (rect.height() * 0.46);
        pts.push(pos2(x, y));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(1.3_f32, color)));
}

/// Vertical EQ fader (-12 dB .. +12 dB) matching `screenshot-fx.png`.
pub fn vertical_eq_fader(ui: &mut Ui, label: &str, db: &mut f32, height: f32, pal: &Palette) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(24.0, height), Sense::click_and_drag());
    let pad = 7.0;
    let top = rect.top() + pad;
    let bottom = rect.bottom() - pad;
    let span = (bottom - top).max(1.0);

    if resp.double_clicked() {
        *db = 0.0;
        resp.mark_changed();
    } else if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((bottom - pos.y) / span).clamp(0.0, 1.0);
            let raw = t * 24.0 - 12.0;
            *db = (raw * 10.0).round() / 10.0;
            resp.mark_changed();
        }
    }
    let step = arrow_step(ui, &resp);
    if step != 0.0 {
        *db = (*db + step * 0.5).clamp(-12.0, 12.0);
        resp.mark_changed();
    }

    let t = ((*db + 12.0) / 24.0).clamp(0.0, 1.0);
    let knob_y = bottom - t * span;
    let cx = rect.center().x;

    let painter = ui.painter();
    let track = Rect::from_min_max(pos2(cx - 2.0, top), pos2(cx + 2.0, bottom));
    painter.rect_filled(track, 2.0, pal.accent_soft);

    // Highlight active portion from 0 dB center to knob
    let mid_y = (top + bottom) * 0.5;
    let active_bar = Rect::from_min_max(
        pos2(cx - 2.0, knob_y.min(mid_y)),
        pos2(cx + 2.0, knob_y.max(mid_y)),
    );
    painter.rect_filled(active_bar, 2.0, pal.accent);

    let thumb = Rect::from_center_size(pos2(cx, knob_y), vec2(17.0, 10.0));
    painter.rect_filled(thumb.translate(vec2(0.0, 1.0)), 5.0, Color32::from_black_alpha(32));
    painter.rect_filled(thumb, 5.0, pal.knob_fill);
    painter.rect_stroke(thumb, 5.0, Stroke::new(0.8_f32, pal.knob_border), egui::StrokeKind::Inside);

    a11y(ui, &resp, WidgetInfo::slider(ui.is_enabled(), *db as f64, format!("{label} gain, dB")));
    resp
}

/// Pill button with subtle rounded corners (footer & drawer pills).
pub fn pill_button(ui: &mut Ui, text: &str, pal: &Palette) -> Response {
    let btn = egui::Button::new(egui::RichText::new(text).size(12.0).color(pal.text_primary))
        .fill(pal.control_bg)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(11));
    ui.add(btn)
}

/// Pill dropdown button with crisp vector downward chevron (never relies on missing Unicode glyphs).
pub fn pill_dropdown_button(ui: &mut Ui, text: &str, pal: &Palette) -> Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::proportional(12.0),
        pal.text_primary,
    );
    let w = galley.size().x + 30.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    let bg = if resp.hovered() {
        pal.control_hover
    } else {
        pal.control_bg
    };
    let p = ui.painter();
    p.rect_filled(rect, 12.0, bg);
    p.galley(
        pos2(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5),
        galley,
        pal.text_primary,
    );
    let cx = rect.right() - 11.0;
    let cy = rect.center().y;
    let s = Stroke::new(1.3_f32, pal.text_secondary);
    p.line_segment([pos2(cx - 3.2, cy - 1.5), pos2(cx, cy + 2.0)], s);
    p.line_segment([pos2(cx, cy + 2.0), pos2(cx + 3.2, cy - 1.5)], s);
    a11y_button(ui, &resp, text);
    resp
}

/// Pill button with a vector leading icon + label + optional vector chevron.
pub fn pill_badge_button(
    ui: &mut Ui,
    kind: &str,
    text: &str,
    has_chevron: bool,
    pal: &Palette,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::proportional(12.0),
        pal.text_primary,
    );
    let right_pad = if has_chevron { 22.0 } else { 10.0 };
    let w = 26.0 + galley.size().x + right_pad;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    let bg = if resp.hovered() {
        pal.control_hover
    } else {
        pal.control_bg
    };
    let p = ui.painter();
    p.rect_filled(rect, 12.0, bg);

    let ic = pos2(rect.left() + 13.0, rect.center().y);
    match kind {
        "star" => draw_star(p, ic, 5.5, pal.text_primary, true),
        "clock" => {
            p.circle_stroke(ic, 5.4, Stroke::new(1.3_f32, pal.text_primary));
            p.line_segment([ic, pos2(ic.x, ic.y - 3.0)], Stroke::new(1.3_f32, pal.text_primary));
            p.line_segment([ic, pos2(ic.x + 2.5, ic.y + 1.2)], Stroke::new(1.3_f32, pal.text_primary));
        }
        "gear" => {
            let s = Stroke::new(1.3_f32, pal.text_primary);
            for i in 0..6 {
                let a = (i as f32) * (PI / 3.0);
                p.line_segment(
                    [pos2(ic.x + a.cos() * 3.0, ic.y + a.sin() * 3.0), pos2(ic.x + a.cos() * 5.2, ic.y + a.sin() * 5.2)],
                    s,
                );
            }
            p.circle_stroke(ic, 3.0, s);
        }
        "sliders" => {
            p.circle_stroke(ic, 5.5, Stroke::new(1.2_f32, pal.text_primary));
            let s = Stroke::new(1.1_f32, pal.text_primary);
            for dy in [-2.2, 0.0, 2.2] {
                p.line_segment([pos2(ic.x - 3.2, ic.y + dy), pos2(ic.x + 3.2, ic.y + dy)], s);
            }
        }
        _ => {}
    }

    p.galley(
        pos2(rect.left() + 24.0, rect.center().y - galley.size().y * 0.5),
        galley,
        pal.text_primary,
    );

    if has_chevron {
        let cx = rect.right() - 11.0;
        let cy = rect.center().y;
        let s = Stroke::new(1.3_f32, pal.text_secondary);
        p.line_segment([pos2(cx - 3.2, cy - 1.5), pos2(cx, cy + 2.0)], s);
        p.line_segment([pos2(cx, cy + 2.0), pos2(cx + 3.2, cy - 1.5)], s);
    }

    a11y_button(ui, &resp, text);
    resp
}
