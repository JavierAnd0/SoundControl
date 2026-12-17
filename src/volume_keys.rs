//! Super Volume Keys: the keyboard's volume keys drive SoundControl's Output volume (finer
//! steps with ⌥⇧, past 100 % with Volume Overdrive). A CGEventTap on its own thread swallows the
//! keys while enabled; it needs Accessibility. Without it macOS keeps handling the keys.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VolumeKey {
    Up { fine: bool },
    Down { fine: bool },
    Mute,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static PORT: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static SINK: OnceLock<Mutex<(Sender<VolumeKey>, egui::Context)>> = OnceLock::new();

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, cb: TapCallback, info: *mut c_void) -> *mut c_void;
    fn CGEventTapEnable(port: *mut c_void, enable: bool);
    fn CGEventGetFlags(event: *mut c_void) -> u64;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFMachPortCreateRunLoopSource(alloc: *const c_void, port: *mut c_void, order: isize) -> *mut c_void;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(rl: *mut c_void, source: *mut c_void, mode: *const c_void);
    fn CFRunLoopRun();
    static kCFRunLoopCommonModes: *const c_void;
}

type TapCallback = extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;

const NX_SYSDEFINED: u32 = 14;
const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const TAP_DISABLED_BY_USER: u32 = 0xFFFF_FFFF;
const FLAG_SHIFT: u64 = 1 << 17;
const FLAG_ALT: u64 = 1 << 19;

/// The data1 of an NSSystemDefined event (subtype 8) → which key, if pressed down (repeats included).
pub fn decode(subtype: i16, data1: isize, flags: u64) -> Option<VolumeKey> {
    if subtype != 8 {
        return None;
    }
    let code = (data1 as u64 & 0xFFFF_0000) >> 16;
    let down = ((data1 as u64 & 0xFF00) >> 8) == 0x0A;
    if !down {
        return None;
    }
    let fine = flags & (FLAG_SHIFT | FLAG_ALT) == (FLAG_SHIFT | FLAG_ALT);
    match code {
        0 => Some(VolumeKey::Up { fine }),
        1 => Some(VolumeKey::Down { fine }),
        7 => Some(VolumeKey::Mute),
        _ => None,
    }
}

/// Key ups of the keys we handle, so they are swallowed too.
fn is_volume_key(subtype: i16, data1: isize) -> bool {
    subtype == 8 && matches!((data1 as u64 & 0xFFFF_0000) >> 16, 0 | 1 | 7)
}

extern "C" fn callback(_proxy: *mut c_void, kind: u32, event: *mut c_void, _info: *mut c_void) -> *mut c_void {
    if kind == TAP_DISABLED_BY_TIMEOUT || kind == TAP_DISABLED_BY_USER {
        // macOS turns a slow tap off; turn it back on.
        unsafe { CGEventTapEnable(PORT.load(Ordering::Relaxed), true) };
        return event;
    }
    if kind != NX_SYSDEFINED || !ENABLED.load(Ordering::Relaxed) {
        return event;
    }
    let Some(cls) = AnyClass::get(c"NSEvent") else { return event };
    let ns: Option<Retained<AnyObject>> = unsafe { msg_send![cls, eventWithCGEvent: event] };
    let Some(ns) = ns else { return event };
    let subtype: i16 = unsafe { msg_send![&*ns, subtype] };
    let data1: isize = unsafe { msg_send![&*ns, data1] };
    if !is_volume_key(subtype, data1) {
        return event;
    }
    if let Some(key) = decode(subtype, data1, unsafe { CGEventGetFlags(event) }) {
        if let Some(sink) = SINK.get() {
            if let Ok(s) = sink.lock() {
                let _ = s.0.send(key);
                s.1.request_repaint();
            }
        }
    }
    std::ptr::null_mut() // swallowed: macOS doesn't change the volume or show its HUD
}

/// Turn the keys on or off. The first time on, installs the tap (needs Accessibility; returns
/// false without it) and gives back the receiver for the key presses.
pub fn set_enabled(on: bool, ctx: &egui::Context) -> Option<Receiver<VolumeKey>> {
    ENABLED.store(on, Ordering::Relaxed);
    if !on || !PORT.load(Ordering::Relaxed).is_null() {
        return None;
    }
    let (tx, rx) = channel();
    if SINK.set(Mutex::new((tx, ctx.clone()))).is_err() {
        return None;
    }
    let (ready_tx, ready_rx) = channel();
    std::thread::Builder::new()
        .name("volume-keys".into())
        .spawn(move || unsafe {
            // Session tap, head insert, active (can swallow), NX_SYSDEFINED only.
            let port = CGEventTapCreate(1, 0, 0, 1 << NX_SYSDEFINED, callback, std::ptr::null_mut());
            let _ = ready_tx.send(!port.is_null());
            if port.is_null() {
                return;
            }
            PORT.store(port, Ordering::Relaxed);
            let src = CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), src, kCFRunLoopCommonModes);
            CGEventTapEnable(port, true);
            CFRunLoopRun();
        })
        .ok()?;
    if ready_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or(false) {
        Some(rx)
    } else {
        ENABLED.store(false, Ordering::Relaxed);
        None
    }
}

pub fn installed() -> bool {
    !PORT.load(Ordering::Relaxed).is_null()
}

/// The next Output volume for a key; `max` is the overdrive limit, `cap` a lowered Max Volume.
pub fn step(volume: f32, key: VolumeKey, max: f32, cap: f32) -> f32 {
    let limit = if cap < 1.0 { cap } else { max };
    let (dir, fine) = match key {
        VolumeKey::Up { fine } => (1.0, fine),
        VolumeKey::Down { fine } => (-1.0, fine),
        VolumeKey::Mute => return volume,
    };
    let s = if fine { 1.0 / 64.0 } else { 1.0 / 16.0 };
    // Snap to the step grid so ups and downs land on the same values.
    (((volume / s).round() + dir) * s).clamp(0.0, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_decode_from_system_events() {
        // Volume up, key down: code 0 << 16 | 0x0A << 8.
        assert_eq!(decode(8, 0x0A00, 0), Some(VolumeKey::Up { fine: false }));
        assert_eq!(decode(8, (1 << 16) | 0x0A00, FLAG_SHIFT | FLAG_ALT), Some(VolumeKey::Down { fine: true }));
        assert_eq!(decode(8, (7 << 16) | 0x0A00, 0), Some(VolumeKey::Mute));
        assert_eq!(decode(8, 0x0B00, 0), None, "key up");
        assert_eq!(decode(8, (16 << 16) | 0x0A00, 0), None, "play/pause is not ours");
        assert_eq!(decode(7, 0x0A00, 0), None);
    }

    #[test]
    fn steps_snap_and_respect_limits() {
        assert_eq!(step(0.5, VolumeKey::Up { fine: false }, 1.0, 1.0), 0.5625);
        assert_eq!(step(0.51, VolumeKey::Down { fine: false }, 1.0, 1.0), 0.4375);
        assert_eq!(step(1.0, VolumeKey::Up { fine: false }, 1.0, 1.0), 1.0, "no overdrive: stops at 100 %");
        assert_eq!(step(1.0, VolumeKey::Up { fine: false }, 2.0, 1.0), 1.0625, "overdrive passes 100 %");
        assert_eq!(step(0.6, VolumeKey::Up { fine: false }, 2.0, 0.6), 0.6, "a lowered Max Volume wins");
        assert_eq!(step(0.0, VolumeKey::Down { fine: true }, 1.0, 1.0), 0.0);
        assert!((step(0.5, VolumeKey::Up { fine: true }, 1.0, 1.0) - (0.5 + 1.0 / 64.0)).abs() < 1e-6);
    }
}
