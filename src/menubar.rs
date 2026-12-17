//! Menu bar icon: left click toggles the panel under the icon, right click offers Audio Devices, Output Groups and Quit.
use std::sync::{Arc, Mutex};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    AudioDevices,
    OutputGroups,
    ToggleProcessing,
    LoadQuickConfig(String),
    Quit,
}

/// What the right-click menu shows; rebuilt only when this changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuState {
    pub quick_configs: Vec<String>,
    pub processing_off: bool,
}

fn build_menu(s: &MenuState) -> Option<Menu> {
    use tray_icon::menu::{PredefinedMenuItem, Submenu};
    let menu = Menu::new();
    let qc = Submenu::new("Quick Configs", true);
    if s.quick_configs.is_empty() {
        qc.append(&MenuItem::new("No Quick Configs Saved", false, None)).ok()?;
    }
    for n in &s.quick_configs {
        qc.append(&MenuItem::with_id(format!("qc:{n}"), n, true, None)).ok()?;
    }
    menu.append(&qc).ok()?;
    menu.append(&PredefinedMenuItem::separator()).ok()?;
    menu.append(&MenuItem::with_id("devices", "Audio Devices", true, None)).ok()?;
    menu.append(&MenuItem::with_id("groups", "Output Groups", true, None)).ok()?;
    let toggle = if s.processing_off { "Reactivate Processing" } else { "Deactivate Processing" };
    menu.append(&MenuItem::with_id("processing", toggle, true, None)).ok()?;
    menu.append(&PredefinedMenuItem::separator()).ok()?;
    menu.append(&MenuItem::with_id("quit", "Quit SoundControl", true, None)).ok()?;
    Some(menu)
}

pub struct MenuBar {
    tray: TrayIcon,
    tooltip: Mutex<String>,
    /// Right-click menu item picked, handled on the UI thread.
    picked: Arc<Mutex<Option<MenuAction>>>,
    /// Last left click: icon rect in physical pixels (x, y, width, height), and the mouse in global points.
    click: Arc<Mutex<Option<([f64; 4], [f64; 2])>>>,
    /// Where the icon was at the last click of either button, to open the panel from the right-click menu.
    last: Arc<Mutex<Option<([f64; 4], [f64; 2])>>>,
    icon: Mutex<Option<(crate::model::MenuIcon, i32, bool)>>,
    menu_state: Mutex<MenuState>,
}

impl MenuBar {
    pub fn install(ctx: &egui::Context) -> Option<Self> {
        let click = Arc::new(Mutex::new(None));
        let last = Arc::new(Mutex::new(None));
        let (sink, last_sink, repaint) = (click.clone(), last.clone(), ctx.clone());
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { rect, button, button_state: MouseButtonState::Down, .. } = &e {
                let icon = [rect.position.x, rect.position.y, rect.size.width as f64, rect.size.height as f64];
                *last_sink.lock().unwrap() = Some((icon, mouse_location()));
                let _ = button;
            }
            if let TrayIconEvent::Click { rect, button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let icon = [rect.position.x, rect.position.y, rect.size.width as f64, rect.size.height as f64];
                *sink.lock().unwrap() = Some((icon, mouse_location()));
                repaint.request_repaint();
            }
        }));
        // Handled on the UI thread, so Quit lets a running system tap fade out first.
        let picked = Arc::new(Mutex::new(None));
        let (slot, wake) = (picked.clone(), ctx.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let id = e.id.0.as_str();
            let action = match id {
                "devices" => MenuAction::AudioDevices,
                "groups" => MenuAction::OutputGroups,
                "processing" => MenuAction::ToggleProcessing,
                "quit" => MenuAction::Quit,
                _ => match id.strip_prefix("qc:") {
                    Some(n) => MenuAction::LoadQuickConfig(n.to_string()),
                    None => return,
                },
            };
            *slot.lock().unwrap() = Some(action);
            wake.request_repaint();
        })));
        let menu = build_menu(&MenuState::default())?;
        let tray = TrayIconBuilder::new()
            .with_icon_templated(make_icon(crate::model::MenuIcon::Speaker, 1.0))
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("SoundControl")
            .build()
            .map_err(|e| eprintln!("menu bar icon: {e}"))
            .ok()?;
        Some(Self { tray, tooltip: Mutex::new(String::new()), picked, click, last, icon: Mutex::new(None), menu_state: Mutex::new(MenuState::default()) })
    }

    /// Show the chosen icon; Volume Level redraws when its number of waves changes.
    /// `mic_off` adds a dot in the corner while the input is muted.
    pub fn set_icon(&self, kind: crate::model::MenuIcon, volume: f32, mic_off: bool) {
        let key = (kind, if kind == crate::model::MenuIcon::VolumeLevel { (volume * 3.0).ceil() as i32 } else { 0 }, mic_off);
        let mut last = self.icon.lock().unwrap();
        if *last != Some(key) {
            let mut px = icon_pixels(kind, volume);
            if mic_off {
                for y in 0..36usize {
                    for x in 0..36usize {
                        let (dx, dy) = (x as f32 + 0.5 - 31.0, y as f32 + 0.5 - 31.0);
                        if dx * dx + dy * dy < 20.0 {
                            px[(y * 36 + x) * 4 + 3] = 255;
                        }
                    }
                }
            }
            let _ = self.tray.set_icon_templated(Icon::from_rgba(px, 36, 36).ok());
            *last = Some(key);
        }
    }

    pub fn set_menu(&self, s: MenuState) {
        let mut last = self.menu_state.lock().unwrap();
        if *last != s {
            if let Some(m) = build_menu(&s) {
                self.tray.set_menu(Some(Box::new(m)));
            }
            *last = s;
        }
    }

    pub fn take_action(&self) -> Option<MenuAction> {
        self.picked.lock().unwrap().take()
    }

    /// Hover text of the icon, e.g. "Volume 31%, SoundControl". Only touches the tray on a change.
    pub fn set_tooltip(&self, text: String) {
        let mut last = self.tooltip.lock().unwrap();
        if *last != text {
            let _ = self.tray.set_tooltip(Some(&text));
            *last = text;
        }
    }

    pub fn last_click(&self) -> Option<([f64; 4], [f64; 2])> {
        *self.last.lock().unwrap()
    }

    pub fn take_click(&self) -> Option<([f64; 4], [f64; 2])> {
        self.click.lock().unwrap().take()
    }
}

/// A 36×36 template glyph (alpha only) for the chosen menu bar icon; `volume` (0..1) fills Volume Level.
pub fn icon_pixels(kind: crate::model::MenuIcon, volume: f32) -> Vec<u8> {
    use crate::model::MenuIcon as K;
    const N: usize = 36;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5 - 18.0);
            let speaker = ((4.0..10.0).contains(&fx) && fy.abs() < 5.0) || ((10.0..18.0).contains(&fx) && fy.abs() < 5.0 + (fx - 10.0) * 0.9);
            let r = ((fx - 16.0).powi(2) + fy.powi(2)).sqrt();
            let arc = |c: f32| (r - c).abs() < 1.6 && fx > 19.0 && fy.abs() < (r * 0.75);
            let on = match kind {
                K::Speaker => speaker || arc(8.0) || arc(14.0),
                K::VolumeLevel => {
                    let waves = (volume * 3.0).ceil() as i32; // 0 to 3 waves
                    speaker || (waves >= 1 && arc(6.5)) || (waves >= 2 && arc(11.0)) || (waves >= 3 && arc(15.5))
                }
                K::Waves => {
                    // Five rounded bars of a waveform.
                    let bars = [(6.0, 4.0), (12.0, 9.0), (18.0, 13.0), (24.0, 9.0), (30.0, 4.0)];
                    bars.iter().any(|&(cx, h)| (fx - cx).abs() < 1.8 && fy.abs() < h)
                }
                K::Equalizer => {
                    // Three slider tracks, each with a knob at a different height.
                    [(9.0, -6.0), (18.0, 5.0), (27.0, -1.0)].iter().any(|&(cx, knob)| {
                        let track = (fx - cx).abs() < 1.0 && fy.abs() < 13.0;
                        let k = (fx - cx).abs() < 4.0 && (fy - knob).abs() < 2.5;
                        track || k
                    })
                }
            };
            if on {
                px[(y * N + x) * 4 + 3] = 255;
            }
        }
    }
    px
}

fn make_icon(kind: crate::model::MenuIcon, volume: f32) -> Icon {
    Icon::from_rgba(icon_pixels(kind, volume), 36, 36).expect("36×36 RGBA")
}


#[repr(C)]
struct CGPoint { x: f64, y: f64 }
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreate(source: *const std::ffi::c_void) -> *mut std::ffi::c_void;
    fn CGEventGetLocation(event: *mut std::ffi::c_void) -> CGPoint;
    fn CFRelease(cf: *const std::ffi::c_void);
}

/// Mouse position in global points, top-left origin (unlike tray-icon's rect, not tied to one display's scale).
fn mouse_location() -> [f64; 2] {
    unsafe {
        let e = CGEventCreate(std::ptr::null());
        if e.is_null() {
            return [f64::NAN; 2];
        }
        let p = CGEventGetLocation(e);
        CFRelease(e);
        [p.x, p.y]
    }
}

/// Every display as (backing scale, [x, y, width, height] in global points, top-left origin).
pub fn displays() -> Vec<(f64, [f64; 4])> {
    #[repr(C)]
    struct CGRect { x: f64, y: f64, w: f64, h: f64 }
    extern "C" {
        fn CGGetActiveDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayBounds(id: u32) -> CGRect;
        fn CGDisplayCopyDisplayMode(id: u32) -> *mut std::ffi::c_void;
        fn CGDisplayModeGetPixelWidth(mode: *mut std::ffi::c_void) -> usize;
        fn CGDisplayModeGetWidth(mode: *mut std::ffi::c_void) -> usize;
        fn CGDisplayModeRelease(mode: *mut std::ffi::c_void);
    }
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    if unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) } != 0 {
        return Vec::new();
    }
    ids[..n as usize]
        .iter()
        .map(|&id| unsafe {
            let b = CGDisplayBounds(id);
            let mode = CGDisplayCopyDisplayMode(id);
            let mut scale = 1.0;
            if !mode.is_null() {
                let (px, pt) = (CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetWidth(mode));
                if pt > 0 {
                    scale = px as f64 / pt as f64;
                }
                CGDisplayModeRelease(mode);
            }
            (scale, [b.x, b.y, b.w, b.h])
        })
        .collect()
}

/// Top-left of a panel of `size` points under the icon at `click` (physical pixels, scaled by its display),
/// on the display under `mouse` (global points), kept inside that display.
pub fn place_panel(click: [f64; 4], mouse: [f64; 2], screens: &[(f64, [f64; 4])], size: [f64; 2]) -> Option<[f64; 2]> {
    let [x, y, w, h] = click;
    let (s, [bx, by, bw, bh]) = *screens
        .iter()
        .find(|(_, [bx, by, bw, bh])| (*bx..bx + bw).contains(&mouse[0]) && (*by..by + bh).contains(&mouse[1]))?;
    let left = ((x + w / 2.0) / s - size[0] / 2.0).min(bx + bw - size[0] - 8.0).max(bx + 8.0);
    let top = ((y + h) / s + 4.0).min(by + bh - 8.0);
    Some([left, top])
}

#[cfg(test)]
mod tests {
    use super::place_panel;

    #[test]
    fn panel_stays_on_the_clicked_display() {
        // Retina primary 1440×900 pt, non-Retina secondary 1920×1080 pt to its right.
        let screens = [(2.0, [0.0, 0.0, 1440.0, 900.0]), (1.0, [1440.0, 0.0, 1920.0, 1080.0])];
        // Icon at 2800 pt on the secondary (scale 1): centered under it.
        let p = place_panel([2800.0, 0.0, 24.0, 24.0], [2812.0, 10.0], &screens, [520.0, 600.0]).unwrap();
        assert_eq!(p, [2552.0, 28.0]);
        // The same physical rect on the Retina primary is 1400 pt: clamped inside the primary's right edge.
        let p = place_panel([2800.0, 0.0, 48.0, 48.0], [1412.0, 10.0], &screens, [520.0, 600.0]).unwrap();
        assert_eq!(p, [912.0, 28.0]);
        // Icon near the secondary's right edge: clamped inside the secondary, not the primary.
        let p = place_panel([3340.0, 0.0, 24.0, 24.0], [3350.0, 10.0], &screens, [520.0, 600.0]).unwrap();
        assert_eq!(p, [2832.0, 28.0]);
        assert!(place_panel([0.0; 4], [-5.0, -5.0], &screens, [520.0, 600.0]).is_none());
    }
}
