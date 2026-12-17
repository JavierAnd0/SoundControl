//! Third-party (and Apple) Audio Unit effects hosted in a row's chain.
//! The C AudioUnit API (AudioToolbox) through FFI: it covers AUv2 and AUv3 effects alike.
//! SoundControl draws controls from the unit's parameters; units with their own (Cocoa, AUv2) view
//! can also open it in a window. AUv3-only units have no window here (no block-based view request yet).

use std::sync::Arc;

/// An installed effect: what the Add Effect menu lists and what a saved row refers to.
#[derive(Clone, Debug, PartialEq)]
pub struct AuInfo {
    pub name: String,
    /// type, subtype, manufacturer (four-char codes)
    pub kind: [u32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuParam {
    pub id: u32,
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// AudioUnitParameterUnit: 1 indexed, 2 boolean, 13 dB, 8 Hz, …
    pub unit: u32,
}

/// The instance shared by the UI (parameters) and one tap route (rendering).
#[derive(Clone)]
pub struct AuHandle(pub Arc<AuInstance>);

impl PartialEq for AuHandle {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}
impl std::fmt::Debug for AuHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AU({})", self.0.name)
    }
}

/// Largest block `render` takes; the tap's IOProc hands over at most this many frames at a time.
pub const MAX_FRAMES: usize = 4096;

pub use imp::*;

#[cfg(target_os = "macos")]
mod imp {
    use super::{AuInfo, AuParam, MAX_FRAMES};
    use objc2_core_audio_types::{AudioBuffer, AudioStreamBasicDescription, AudioTimeStamp, AudioTimeStampFlags};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSRect, NSSize, NSString};
    use std::cell::UnsafeCell;
    use std::ffi::c_void;
    use std::sync::Arc;

    /// A unit's own interface in a floating window. Closing (or dropping) it never touches the audio.
    pub struct AuWindow {
        win: Retained<AnyObject>,
        /// The view talks to the unit, so the unit must outlive the window.
        _au: Arc<AuInstance>,
    }

    impl AuWindow {
        /// Opens `au`'s own view in a window. Main thread only.
        pub fn open(au: &Arc<AuInstance>) -> Result<Self, String> {
            let main: bool = unsafe { msg_send![class!(NSThread), isMainThread] };
            if !main {
                return Err("plugin windows open on the main thread only".into());
            }
            let view = au.cocoa_view()?;
            unsafe {
                let frame: NSRect = msg_send![&*view, frame];
                let alloc: *mut AnyObject = msg_send![class!(NSWindow), alloc];
                // titled | closable | miniaturizable; buffered backing
                let raw: *mut AnyObject = msg_send![alloc, initWithContentRect: NSRect::new(Default::default(), frame.size), styleMask: 7usize, backing: 2usize, defer: false];
                let win = Retained::from_raw(raw).ok_or("NSWindow init failed")?;
                let _: () = msg_send![&*win, setReleasedWhenClosed: false];
                let _: () = msg_send![&*win, setContentView: &*view];
                let _: () = msg_send![&*win, setTitle: &*NSString::from_str(&au.name)];
                let _: () = msg_send![&*win, setLevel: 3isize]; // floating, like the panel
                let _: () = msg_send![&*win, center];
                let me = AuWindow { win, _au: au.clone() };
                me.show();
                Ok(me)
            }
        }

        pub fn show(&self) {
            unsafe {
                let _: () = msg_send![&*self.win, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
                let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
                let _: () = msg_send![app, activateIgnoringOtherApps: true];
            }
        }

        /// The window shows this instance (it is replaced when the sample rate changes).
        pub fn shows(&self, au: &Arc<AuInstance>) -> bool {
            Arc::ptr_eq(&self._au, au)
        }
    }

    impl Drop for AuWindow {
        fn drop(&mut self) {
            unsafe {
                let _: () = msg_send![&*self.win, close];
            }
        }
    }

    type AudioUnit = *mut c_void;
    type AudioComponent = *mut c_void;
    type CFTypeRef = *const c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct AudioComponentDescription {
        component_type: u32,
        sub_type: u32,
        manufacturer: u32,
        flags: u32,
        flags_mask: u32,
    }

    #[repr(C)]
    struct AudioUnitParameterInfo {
        name: [u8; 52],
        unit_name: CFTypeRef,
        clump_id: u32,
        cf_name: CFTypeRef,
        unit: u32,
        min: f32,
        max: f32,
        default: f32,
        flags: u32,
    }

    #[repr(C)]
    struct AuPreset {
        number: i32,
        name: CFTypeRef,
    }

    type RenderProc = unsafe extern "C" fn(*mut c_void, *mut u32, *const AudioTimeStamp, u32, u32, *mut Abl2) -> i32;

    #[repr(C)]
    struct RenderCallback {
        proc_: RenderProc,
        ref_con: *mut c_void,
    }

    /// An AudioBufferList with room for two buffers (non-interleaved stereo).
    #[repr(C)]
    struct Abl2 {
        n: u32,
        bufs: [AudioBuffer; 2],
    }

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioComponentFindNext(after: AudioComponent, desc: *const AudioComponentDescription) -> AudioComponent;
        fn AudioComponentCopyName(c: AudioComponent, name: *mut CFTypeRef) -> i32;
        fn AudioComponentGetDescription(c: AudioComponent, desc: *mut AudioComponentDescription) -> i32;
        fn AudioComponentInstanceNew(c: AudioComponent, out: *mut AudioUnit) -> i32;
        fn AudioComponentInstanceDispose(u: AudioUnit) -> i32;
        fn AudioUnitInitialize(u: AudioUnit) -> i32;
        fn AudioUnitUninitialize(u: AudioUnit) -> i32;
        fn AudioUnitSetProperty(u: AudioUnit, id: u32, scope: u32, elem: u32, data: *const c_void, size: u32) -> i32;
        fn AudioUnitGetProperty(u: AudioUnit, id: u32, scope: u32, elem: u32, data: *mut c_void, size: *mut u32) -> i32;
        fn AudioUnitGetPropertyInfo(u: AudioUnit, id: u32, scope: u32, elem: u32, size: *mut u32, writable: *mut u8) -> i32;
        fn AudioUnitGetParameter(u: AudioUnit, id: u32, scope: u32, elem: u32, value: *mut f32) -> i32;
        fn AudioUnitSetParameter(u: AudioUnit, id: u32, scope: u32, elem: u32, value: f32, offset: u32) -> i32;
        fn AudioUnitRender(u: AudioUnit, flags: *mut u32, ts: *const AudioTimeStamp, bus: u32, frames: u32, data: *mut Abl2) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: CFTypeRef);
        fn CFStringGetCString(s: CFTypeRef, buf: *mut u8, len: isize, enc: u32) -> u8;
        fn CFArrayGetCount(a: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(a: CFTypeRef, i: isize) -> *const c_void;
    }

    const EFFECT: u32 = u32::from_be_bytes(*b"aufx");
    const SCOPE_GLOBAL: u32 = 0;
    const SCOPE_INPUT: u32 = 1;
    const SCOPE_OUTPUT: u32 = 2;
    const PROP_PARAMETER_LIST: u32 = 3;
    const PROP_PARAMETER_INFO: u32 = 4;
    const PROP_STREAM_FORMAT: u32 = 8;
    const PROP_MAX_FRAMES: u32 = 14;
    const PROP_RENDER_CALLBACK: u32 = 23;
    const PROP_FACTORY_PRESETS: u32 = 24;
    const PROP_PRESENT_PRESET: u32 = 36;
    const PROP_COCOA_UI: u32 = 31;

    /// AudioUnitCocoaViewInfo with one view class.
    #[repr(C)]
    struct CocoaViewInfo {
        bundle: CFTypeRef,
        class: CFTypeRef,
    }
    const FLAG_HAS_CF_NAME: u32 = 1 << 27;
    const FLAG_CF_NAME_RELEASE: u32 = 1 << 4;
    const FLAG_WRITABLE: u32 = 1 << 31;

    fn cf_string(s: CFTypeRef) -> String {
        if s.is_null() {
            return String::new();
        }
        let mut buf = [0u8; 512];
        if unsafe { CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, 0x0800_0100) } == 0 {
            return String::new();
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    }

    /// "Apple: AUDelay" → "AUDelay (Apple)".
    fn display_name(full: &str) -> String {
        match full.split_once(": ") {
            Some((maker, name)) => format!("{name} ({maker})"),
            None => full.to_string(),
        }
    }

    /// Every installed stereo-capable effect, sorted by name. Includes Apple's own (AUDelay, AUReverb2…).
    pub fn list_effects() -> Vec<AuInfo> {
        let want = AudioComponentDescription { component_type: EFFECT, ..Default::default() };
        let mut out = Vec::new();
        let mut c: AudioComponent = std::ptr::null_mut();
        loop {
            c = unsafe { AudioComponentFindNext(c, &want) };
            if c.is_null() {
                break;
            }
            let mut d = AudioComponentDescription::default();
            let mut name: CFTypeRef = std::ptr::null();
            unsafe {
                AudioComponentGetDescription(c, &mut d);
                AudioComponentCopyName(c, &mut name);
            }
            let n = cf_string(name);
            if !name.is_null() {
                unsafe { CFRelease(name) };
            }
            out.push(AuInfo { name: display_name(&n), kind: [d.component_type, d.sub_type, d.manufacturer] });
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    struct RenderState {
        in_l: Vec<f32>,
        in_r: Vec<f32>,
        sample_time: f64,
    }

    pub struct AuInstance {
        unit: AudioUnit,
        state: Box<UnsafeCell<RenderState>>,
        pub name: String,
        pub rate: f64,
        pub params: Vec<AuParam>,
        pub presets: Vec<(i32, String)>,
    }

    // SAFETY: parameter calls are thread-safe in the AudioUnit API; `state` is touched only by
    // `render`, which one tap route calls from its IOProc thread.
    unsafe impl Send for AuInstance {}
    unsafe impl Sync for AuInstance {}

    unsafe extern "C" fn input_proc(ref_con: *mut c_void, _flags: *mut u32, _ts: *const AudioTimeStamp, _bus: u32, frames: u32, data: *mut Abl2) -> i32 {
        let st = &*(ref_con as *const RenderState);
        let n = (frames as usize).min(MAX_FRAMES);
        let abl = &mut *data;
        for (k, src) in [&st.in_l, &st.in_r].into_iter().enumerate().take(abl.n as usize) {
            let b = &mut abl.bufs[k];
            if b.mData.is_null() {
                b.mData = src.as_ptr() as *mut c_void; // the AU reads our input in place
            } else {
                std::ptr::copy_nonoverlapping(src.as_ptr(), b.mData as *mut f32, n);
            }
            b.mDataByteSize = (n * 4) as u32;
        }
        0
    }

    impl AuInstance {
        /// Opens the effect for float stereo at `rate`. Errors when it isn't installed or can't do stereo.
        pub fn new(info: &AuInfo, rate: f64) -> Result<Self, String> {
            let d = AudioComponentDescription { component_type: info.kind[0], sub_type: info.kind[1], manufacturer: info.kind[2], ..Default::default() };
            let comp = unsafe { AudioComponentFindNext(std::ptr::null_mut(), &d) };
            if comp.is_null() {
                return Err(format!("{} is not installed", info.name));
            }
            let mut unit: AudioUnit = std::ptr::null_mut();
            // shortcut: opens synchronously on the UI thread; an out-of-process AUv3 can take a moment. Move it to a worker if adding a unit ever freezes the panel visibly.
            let st = unsafe { AudioComponentInstanceNew(comp, &mut unit) };
            if st != 0 || unit.is_null() {
                return Err(format!("{} couldn't be opened (OSStatus {st})", info.name));
            }
            let state = Box::new(UnsafeCell::new(RenderState { in_l: vec![0.0; MAX_FRAMES], in_r: vec![0.0; MAX_FRAMES], sample_time: 0.0 }));
            let mut me = AuInstance { unit, state, name: info.name.clone(), rate, params: Vec::new(), presets: Vec::new() };
            let fmt = AudioStreamBasicDescription {
                mSampleRate: rate,
                mFormatID: u32::from_be_bytes(*b"lpcm"),
                mFormatFlags: 1 | 8 | 32, // float, packed, non-interleaved
                mBytesPerPacket: 4,
                mFramesPerPacket: 1,
                mBytesPerFrame: 4,
                mChannelsPerFrame: 2,
                mBitsPerChannel: 32,
                mReserved: 0,
            };
            let set = |id, scope, p: *const c_void, size: usize| unsafe { AudioUnitSetProperty(unit, id, scope, 0, p, size as u32) };
            let sz = std::mem::size_of::<AudioStreamBasicDescription>();
            let max = MAX_FRAMES as u32;
            let cb = RenderCallback { proc_: input_proc, ref_con: me.state.get() as *mut c_void };
            for (what, st) in [
                ("stereo input", set(PROP_STREAM_FORMAT, SCOPE_INPUT, &fmt as *const _ as _, sz)),
                ("stereo output", set(PROP_STREAM_FORMAT, SCOPE_OUTPUT, &fmt as *const _ as _, sz)),
                ("block size", set(PROP_MAX_FRAMES, SCOPE_GLOBAL, &max as *const _ as _, 4)),
                ("input", set(PROP_RENDER_CALLBACK, SCOPE_INPUT, &cb as *const _ as _, std::mem::size_of::<RenderCallback>())),
                ("start", unsafe { AudioUnitInitialize(unit) }),
            ] {
                if st != 0 {
                    return Err(format!("{} doesn't accept {what} (OSStatus {st})", info.name)); // Drop disposes it
                }
            }
            me.params = me.read_params();
            me.presets = me.read_presets();
            Ok(me)
        }

        fn read_params(&self) -> Vec<AuParam> {
            let mut size = 0u32;
            if unsafe { AudioUnitGetPropertyInfo(self.unit, PROP_PARAMETER_LIST, SCOPE_GLOBAL, 0, &mut size, std::ptr::null_mut()) } != 0 {
                return Vec::new();
            }
            let mut ids = vec![0u32; size as usize / 4];
            if unsafe { AudioUnitGetProperty(self.unit, PROP_PARAMETER_LIST, SCOPE_GLOBAL, 0, ids.as_mut_ptr() as _, &mut size) } != 0 {
                return Vec::new();
            }
            ids.into_iter()
                .filter_map(|id| {
                    let mut info: AudioUnitParameterInfo = unsafe { std::mem::zeroed() };
                    let mut sz = std::mem::size_of::<AudioUnitParameterInfo>() as u32;
                    if unsafe { AudioUnitGetProperty(self.unit, PROP_PARAMETER_INFO, SCOPE_GLOBAL, id, &mut info as *mut _ as _, &mut sz) } != 0 {
                        return None;
                    }
                    let name = if info.flags & FLAG_HAS_CF_NAME != 0 && !info.cf_name.is_null() {
                        let n = cf_string(info.cf_name);
                        if info.flags & FLAG_CF_NAME_RELEASE != 0 {
                            unsafe { CFRelease(info.cf_name) };
                        }
                        n
                    } else {
                        let end = info.name.iter().position(|&b| b == 0).unwrap_or(52);
                        String::from_utf8_lossy(&info.name[..end]).into_owned()
                    };
                    (info.flags & FLAG_WRITABLE != 0 && info.max > info.min)
                        .then(|| AuParam { id, name, min: info.min, max: info.max, default: info.default, unit: info.unit })
                })
                .collect()
        }

        fn read_presets(&self) -> Vec<(i32, String)> {
            let mut arr: CFTypeRef = std::ptr::null();
            let mut sz = std::mem::size_of::<CFTypeRef>() as u32;
            if unsafe { AudioUnitGetProperty(self.unit, PROP_FACTORY_PRESETS, SCOPE_GLOBAL, 0, &mut arr as *mut _ as _, &mut sz) } != 0 || arr.is_null() {
                return Vec::new();
            }
            let out = (0..unsafe { CFArrayGetCount(arr) })
                .map(|i| {
                    let p = unsafe { &*(CFArrayGetValueAtIndex(arr, i) as *const AuPreset) };
                    (p.number, cf_string(p.name))
                })
                .collect();
            unsafe { CFRelease(arr) };
            out
        }

        /// The unit ships its own (Cocoa) interface.
        // shortcut: AUv2 Cocoa views only; AUv3-only units keep the sliders. Add the block-based kAudioUnitProperty_RequestViewController once an AUv3 plugin is installed to test it.
        pub fn has_window(&self) -> bool {
            let mut size = 0u32;
            unsafe { AudioUnitGetPropertyInfo(self.unit, PROP_COCOA_UI, SCOPE_GLOBAL, 0, &mut size, std::ptr::null_mut()) == 0 && size as usize >= std::mem::size_of::<CocoaViewInfo>() }
        }

        /// The unit's own view, made by the factory class in its bundle. Main thread only.
        fn cocoa_view(&self) -> Result<Retained<AnyObject>, String> {
            let mut info = CocoaViewInfo { bundle: std::ptr::null(), class: std::ptr::null() };
            let mut size = std::mem::size_of::<CocoaViewInfo>() as u32;
            let st = unsafe { AudioUnitGetProperty(self.unit, PROP_COCOA_UI, SCOPE_GLOBAL, 0, &mut info as *mut _ as _, &mut size) };
            if st != 0 || info.bundle.is_null() || info.class.is_null() {
                return Err(format!("{} has no window of its own", self.name));
            }
            // CFURL and CFString are toll-free bridged to NSURL and NSString.
            let view = unsafe {
                let url = &*(info.bundle as *const AnyObject);
                let class_name = &*(info.class as *const NSString);
                let bundle: Option<Retained<AnyObject>> = msg_send![class!(NSBundle), bundleWithURL: url];
                let cls: *const AnyClass = match &bundle {
                    Some(b) => msg_send![&**b, classNamed: class_name],
                    None => std::ptr::null(),
                };
                let view = if cls.is_null() {
                    None
                } else {
                    let factory: Option<Retained<AnyObject>> = msg_send![&*cls, new];
                    // The unit pointer is passed as `void *`; objc2 checks encodings only in debug builds.
                    factory.and_then(|f| -> Option<Retained<AnyObject>> {
                        msg_send![&*f, uiViewForAudioUnit: self.unit, withSize: NSSize::new(420.0, 320.0)]
                    })
                };
                CFRelease(info.bundle);
                CFRelease(info.class);
                view
            };
            view.ok_or_else(|| format!("{}'s window couldn't be created", self.name))
        }

        pub fn get(&self, id: u32) -> f32 {
            let mut v = 0.0;
            unsafe { AudioUnitGetParameter(self.unit, id, SCOPE_GLOBAL, 0, &mut v) };
            v
        }

        pub fn set(&self, id: u32, v: f32) {
            unsafe { AudioUnitSetParameter(self.unit, id, SCOPE_GLOBAL, 0, v, 0) };
        }

        /// Load factory preset `number`; the parameters change with it.
        pub fn load_preset(&self, number: i32) -> bool {
            let mut arr: CFTypeRef = std::ptr::null();
            let mut sz = std::mem::size_of::<CFTypeRef>() as u32;
            if unsafe { AudioUnitGetProperty(self.unit, PROP_FACTORY_PRESETS, SCOPE_GLOBAL, 0, &mut arr as *mut _ as _, &mut sz) } != 0 || arr.is_null() {
                return false;
            }
            let mut ok = false;
            for i in 0..unsafe { CFArrayGetCount(arr) } {
                let p = unsafe { &*(CFArrayGetValueAtIndex(arr, i) as *const AuPreset) };
                if p.number == number {
                    let pre = AuPreset { number, name: p.name };
                    ok = unsafe { AudioUnitSetProperty(self.unit, PROP_PRESENT_PRESET, SCOPE_GLOBAL, 0, &pre as *const _ as _, std::mem::size_of::<AuPreset>() as u32) } == 0;
                }
            }
            unsafe { CFRelease(arr) };
            ok
        }

        /// Process a stereo block in place (IOProc thread). On a render error the input passes unchanged.
        /// Never allocates; blocks above MAX_FRAMES are cut to it.
        pub fn render(&self, l: &mut [f32], r: &mut [f32]) {
            let n = l.len().min(r.len()).min(MAX_FRAMES);
            if n == 0 {
                return;
            }
            // SAFETY: only this route's IOProc calls render, so nothing else touches the state now.
            let st = unsafe { &mut *self.state.get() };
            st.in_l[..n].copy_from_slice(&l[..n]);
            st.in_r[..n].copy_from_slice(&r[..n]);
            let buf = |p: &mut [f32]| AudioBuffer { mNumberChannels: 1, mDataByteSize: (n * 4) as u32, mData: p.as_mut_ptr() as *mut c_void };
            let mut abl = Abl2 { n: 2, bufs: [buf(l), buf(r)] };
            let mut ts: AudioTimeStamp = unsafe { std::mem::zeroed() };
            ts.mSampleTime = st.sample_time;
            ts.mFlags = AudioTimeStampFlags::SampleTimeValid;
            let mut flags = 0u32;
            let status = unsafe { AudioUnitRender(self.unit, &mut flags, &ts, 0, n as u32, &mut abl) };
            st.sample_time += n as f64;
            if status != 0 {
                l[..n].copy_from_slice(&st.in_l[..n]);
                r[..n].copy_from_slice(&st.in_r[..n]);
                return;
            }
            // Some units hand back their own buffers instead of filling ours.
            for (k, dst) in [&mut *l, &mut *r].into_iter().enumerate() {
                let p = abl.bufs[k].mData as *const f32;
                if !p.is_null() && p != dst.as_ptr() {
                    unsafe { std::ptr::copy_nonoverlapping(p, dst.as_mut_ptr(), n) };
                }
            }
        }
    }

    impl Drop for AuInstance {
        fn drop(&mut self) {
            unsafe {
                AudioUnitUninitialize(self.unit);
                AudioComponentInstanceDispose(self.unit);
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::{AuInfo, AuParam};
    pub fn list_effects() -> Vec<AuInfo> {
        Vec::new()
    }
    pub struct AuInstance {
        pub name: String,
        pub rate: f64,
        pub params: Vec<AuParam>,
        pub presets: Vec<(i32, String)>,
    }
    impl AuInstance {
        pub fn new(info: &AuInfo, _rate: f64) -> Result<Self, String> {
            Err(format!("{}: Audio Units need macOS", info.name))
        }
        pub fn get(&self, _id: u32) -> f32 {
            0.0
        }
        pub fn set(&self, _id: u32, _v: f32) {}
        pub fn load_preset(&self, _n: i32) -> bool {
            false
        }
        pub fn render(&self, _l: &mut [f32], _r: &mut [f32]) {}
        pub fn has_window(&self) -> bool {
            false
        }
    }
    pub struct AuWindow;
    impl AuWindow {
        pub fn open(_au: &std::sync::Arc<AuInstance>) -> Result<Self, String> {
            Err("plugin windows need macOS".into())
        }
        pub fn show(&self) {}
        pub fn shows(&self, _au: &std::sync::Arc<AuInstance>) -> bool {
            false
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// Apple's AUDelay ships with macOS: open it, read its controls, and run audio through it.
    #[test]
    fn apple_delay_opens_and_processes() {
        let list = list_effects();
        let info = list.iter().find(|i| i.kind[1] == u32::from_be_bytes(*b"dely") && i.kind[2] == u32::from_be_bytes(*b"appl")).expect("AUDelay listed");
        assert_eq!(info.name, "AUDelay (Apple)");
        let au = AuInstance::new(info, 48000.0).expect("opens");
        assert!(au.params.iter().any(|p| p.name.to_lowercase().contains("dry")), "{:?}", au.params);
        let wet = au.params.iter().find(|p| p.name.to_lowercase().contains("dry")).unwrap();
        au.set(wet.id, wet.max); // all wet: an impulse comes out later, not at once
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        l[0] = 1.0;
        r[0] = 1.0;
        au.render(&mut l, &mut r);
        assert!(l[0].abs() < 0.5, "fully wet delay still passed the impulse at once: {}", l[0]);
        assert!(l.iter().chain(&r).all(|s| s.is_finite()));
        assert!(au.has_window(), "AUDelay ships a Cocoa view");
    }
}
