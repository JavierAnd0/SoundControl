//! The Mac's audio through SoundControl's effects, with Core Audio process taps (macOS 14.2+).
//!
//! One private aggregate device plays to the default output. Its inputs are muted taps: one
//! global tap for everything except this app and the apps with their own settings, then one tap
//! per such app. The IOProc runs each app through its own `EffectChain`, mixes it with the rest,
//! runs the mix through the Output chain and an `OutputGuard`, and writes it to the output.
//! Taps and private aggregates die with the process.
use crate::audio_mac::MonitorDspParams;
use crate::audio_units::MAX_FRAMES;
use crate::dsp::EffectChain;
use objc2::rc::Retained;
use objc2::AllocAnyThread;
use objc2_core_audio::*;
use objc2_core_audio_types::{AudioBufferList, AudioTimeStamp};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSObject, NSString};
use std::ffi::{c_void, CStr};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Most apps that can have their own tap at once (plus the global one).
pub const MAX_APP_TAPS: usize = 16;

/// An app that gets its own tap: its name and CoreAudio process objects.
#[derive(Clone, Debug, PartialEq)]
pub struct TapApp {
    pub name: String,
    pub objects: Vec<u32>,
    /// Another output device for this app; None plays it with the rest of the Mac.
    pub output: Option<AudioObjectID>,
}

/// What the UI sends to the tap and reads back from it.
#[derive(Default)]
pub struct TapShared {
    /// The Output row's chain, run on the whole mix.
    pub params: MonitorDspParams,
    /// One per tapped app, in `SystemTap::apps` order: that app row's own chain.
    pub app_params: Vec<MonitorDspParams>,
    /// Bump after changing the params; the audio thread copies them only when this changes.
    pub version: u64,
    pub peak_in: f32,
    pub peak_l: f32,
    pub peak_r: f32,
    /// Per tapped app, max-held (L, R) after its chain. Sized by the UI before the tap starts.
    pub app_peaks: Vec<(f32, f32)>,
}

/// Last stage before the speakers: fades in over 50 ms when the tap starts and out when it
/// stops, turns NaN or infinity into silence and never lets a sample past full scale.
pub struct OutputGuard {
    gain: f32,
    target: f32,
    step: f32,
}

impl OutputGuard {
    pub fn new(sample_rate: f64) -> Self {
        Self { gain: 0.0, target: 1.0, step: (1.0 / (0.05 * sample_rate)) as f32 }
    }

    pub fn fade_out(&mut self) {
        self.target = 0.0;
    }

    pub fn apply(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.gain = if self.gain < self.target {
            (self.gain + self.step).min(self.target)
        } else {
            (self.gain - self.step).max(self.target)
        };
        let safe = |x: f32| if x.is_finite() { (x * self.gain).clamp(-1.0, 1.0) } else { 0.0 };
        (safe(l), safe(r))
    }
}

/// The per-sample DSP of the tap, without CoreAudio, so it can be tested silently.
pub struct Mixer {
    output: EffectChain,
    apps: Vec<EffectChain>,
    /// For local app k, its index in `TapShared::app_params` and `app_peaks`.
    app_idx: Vec<usize>,
    /// The route to the system output: runs the Output row's chain. Other routes play their apps as they are.
    main: bool,
    guard: OutputGuard,
    params: MonitorDspParams,
    app_params: Vec<MonitorDspParams>,
    /// Per local app and for the mix: one block of stereo, sized at start so `block` never allocates.
    app_bufs: Vec<[Vec<f32>; 2]>,
    out_buf: [Vec<f32>; 2],
}

impl Mixer {
    /// `app_idx`: which of the `total` tapped apps this route plays.
    pub fn new(sample_rate: f64, app_idx: Vec<usize>, total: usize, main: bool) -> Self {
        let apps_n = app_idx.len();
        Self {
            output: EffectChain::new(sample_rate),
            apps: app_idx.iter().map(|_| EffectChain::new(sample_rate)).collect(),
            app_idx,
            main,
            guard: OutputGuard::new(sample_rate),
            params: MonitorDspParams::default(),
            app_params: vec![MonitorDspParams::default(); total],
            app_bufs: (0..apps_n).map(|_| [vec![0.0; MAX_FRAMES], vec![0.0; MAX_FRAMES]]).collect(),
            out_buf: [vec![0.0; MAX_FRAMES], vec![0.0; MAX_FRAMES]],
        }
    }

    /// Take new settings. `app_params` must have one entry per tapped app, or the apps keep theirs.
    pub fn set_params(&mut self, params: &MonitorDspParams, app_params: &[MonitorDspParams]) {
        self.params.clone_from(params);
        self.output.prepare(&self.params);
        if app_params.len() == self.app_params.len() {
            self.app_params.clone_from_slice(app_params);
            for (c, &j) in self.apps.iter_mut().zip(&self.app_idx) {
                c.prepare(&self.app_params[j]);
            }
        }
    }

    /// One block of `n` frames (at most MAX_FRAMES): `rest(i)` is the global tap, `app(k, i)` this
    /// route's app tap k. Each row runs its built-in chain, then its Audio Units. Writes each app's
    /// level to `app_peaks` (indexed like `TapShared::app_peaks`). Returns the guarded stereo block.
    pub fn block(
        &mut self,
        n: usize,
        rest: impl Fn(usize) -> (f32, f32),
        app: impl Fn(usize, usize) -> (f32, f32),
        app_peaks: &mut [(f32, f32)],
    ) -> (&[f32], &[f32]) {
        let n = n.min(MAX_FRAMES);
        for (k, (chain, &j)) in self.apps.iter_mut().zip(&self.app_idx).enumerate() {
            let p = &self.app_params[j];
            let [bl, br] = &mut self.app_bufs[k];
            for i in 0..n {
                let (al, ar) = app(k, i);
                (bl[i], br[i]) = if p.muted { (0.0, 0.0) } else { chain.process(al, ar, p) };
            }
            if !p.muted {
                for au in &p.aus {
                    au.0.render(&mut bl[..n], &mut br[..n]);
                }
            }
            if let Some(pk) = app_peaks.get_mut(j) {
                for i in 0..n {
                    *pk = (pk.0.max(bl[i].abs()), pk.1.max(br[i].abs()));
                }
            }
        }
        let [ol, or] = &mut self.out_buf;
        let apps = &self.app_bufs[..self.apps.len()];
        for i in 0..n {
            let (mut l, mut r) = rest(i);
            for [bl, br] in apps {
                l += bl[i];
                r += br[i];
            }
            (ol[i], or[i]) = if !self.main {
                (l, r)
            } else if self.params.muted {
                (0.0, 0.0)
            } else {
                self.output.process(l, r, &self.params)
            };
        }
        if self.main && !self.params.muted {
            for au in &self.params.aus {
                au.0.render(&mut ol[..n], &mut or[..n]);
            }
        }
        for i in 0..n {
            (ol[i], or[i]) = self.guard.apply(ol[i], or[i]); // last, always
        }
        (&ol[..n], &or[..n])
    }

    /// One frame (tests): `block` with n = 1.
    #[cfg(test)]
    pub fn frame(&mut self, rest: (f32, f32), app: impl Fn(usize) -> (f32, f32), app_peaks: &mut [(f32, f32)]) -> (f32, f32) {
        let (l, r) = self.block(1, |_| rest, |k, _| app(k), app_peaks);
        (l[0], r[0])
    }
}

struct Ctx {
    shared: Arc<Mutex<TapShared>>,
    mixer: Mixer,
    version: u64,
    stopping: AtomicBool,
    /// Scratch for per-app peaks, sized at start so the IOProc never allocates.
    app_peaks: Vec<(f32, f32)>,
    /// Input buffers that belong to the output device itself (e.g. a headset mic) come before the taps'.
    skip_inputs: usize,
    /// The first tap is the global one (the system output's route only).
    has_global: bool,
    /// Output buffer index of each member device's main stream; the mix goes to all of them.
    out_firsts: Vec<usize>,
    /// Set by the first IOProc call: macOS is delivering the taps' audio.
    called: AtomicBool,
    /// Play the mix only once the taps mute the originals; before that the IOProc outputs silence.
    live: AtomicBool,
}

/// One private aggregate playing to one output device, with its taps and IOProc.
struct Route {
    taps: Vec<AudioObjectID>,
    /// Each tap's description, to switch it to muted once the route runs.
    descs: Vec<Retained<CATapDescription>>,
    aggregate: AudioObjectID,
    proc_id: AudioDeviceIOProcID,
    ctx: *mut Ctx,
}

/// Settings › Audio choices the tap is built with; a change rebuilds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TapOptions {
    /// Process objects of excluded apps: never tapped, so they play directly.
    pub excluded: Vec<AudioObjectID>,
    /// IO buffer of each aggregate (Latency setting); 0 keeps the device's own.
    pub buffer_frames: u32,
}

pub struct SystemTap {
    /// The system output's route first, then one per other device an app is sent to.
    routes: Vec<Route>,
    /// The apps with their own tap, in the order of `TapShared::app_params`.
    pub apps: Vec<TapApp>,
    /// The output device the aggregate plays to; rebuild when the default output changes.
    pub output: AudioObjectID,
    /// The output device's nominal rate when the tap started; rebuild when it changes, or the
    /// effects keep running at the old rate (EQ bands shift, the lookahead changes length).
    pub output_rate: f64,
    pub opts: TapOptions,
    pub sample_rate: f64,
    pub latency_frames: u32,
}

/// Our private aggregate devices, so device lists can skip them: querying one while its IOProc
/// runs blocks for seconds (measured 23–90 s for one enumeration).
static OWN_AGGREGATES: Mutex<Vec<AudioObjectID>> = Mutex::new(Vec::new());

pub fn is_own_aggregate(dev: AudioObjectID) -> bool {
    OWN_AGGREGATES.lock().map(|v| v.contains(&dev)).unwrap_or(false)
}

fn set_own_aggregate(dev: AudioObjectID, own: bool) {
    if let Ok(mut v) = OWN_AGGREGATES.lock() {
        v.retain(|&d| d != dev);
        if own {
            v.push(dev);
        }
    }
}

pub fn default_output() -> Option<AudioObjectID> {
    get(kAudioObjectSystemObject as AudioObjectID, addr(kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal), None)
        .filter(|&d| d != 0)
}

unsafe impl Send for SystemTap {}

fn addr(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain }
}

fn fourcc(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

fn get<T: Copy>(obj: AudioObjectID, a: AudioObjectPropertyAddress, qualifier: Option<&u32>) -> Option<T> {
    let mut v = std::mem::MaybeUninit::<T>::uninit();
    let mut size = std::mem::size_of::<T>() as u32;
    let (qs, qp) = match qualifier {
        Some(q) => (4, q as *const u32 as *const c_void),
        None => (0, ptr::null()),
    };
    let st = unsafe {
        AudioObjectGetPropertyData(obj, NonNull::from(&a), qs, qp, NonNull::from(&mut size), NonNull::new(v.as_mut_ptr() as *mut c_void)?)
    };
    (st == 0).then(|| unsafe { v.assume_init() })
}

fn device_uid(dev: AudioObjectID) -> Option<Retained<NSString>> {
    let raw: *const NSString = get(dev, addr(fourcc(b"uid "), kAudioObjectPropertyScopeGlobal), None)?;
    unsafe { Retained::from_raw(raw as *mut NSString) } // the HAL returns a +1 CFString
}

fn key(k: &CStr) -> Retained<NSString> {
    NSString::from_str(k.to_str().unwrap_or_default())
}

fn obj<T: objc2::Message>(x: Retained<T>) -> Retained<NSObject> {
    unsafe { Retained::cast_unchecked(x) }
}

fn input_stream_count(dev: AudioObjectID) -> usize {
    stream_count(dev, kAudioObjectPropertyScopeInput)
}

fn stream_count(dev: AudioObjectID, scope: u32) -> usize {
    let a = addr(fourcc(b"stm#"), scope);
    let mut size = 0u32;
    let st = unsafe { AudioObjectGetPropertyDataSize(dev, NonNull::from(&a), 0, ptr::null(), NonNull::from(&mut size)) };
    if st == 0 { size as usize / 4 } else { 0 }
}

fn numbers(ids: &[u32]) -> Retained<NSArray<NSNumber>> {
    let v: Vec<Retained<NSNumber>> = ids.iter().map(|&i| NSNumber::new_u32(i)).collect();
    NSArray::from_retained_slice(&v)
}

/// Creates one muted, private stereo tap; returns its id and UID.
fn create_tap(desc: &CATapDescription, name: &str) -> Result<(AudioObjectID, Retained<NSString>), String> {
    unsafe {
        desc.setName(&NSString::from_str(name));
        desc.setPrivate(true);
        // Unmuted until the route runs (`SystemTap::go_live`): if macOS stalls the start (it waits
        // for the System Audio Recording answer), the Mac keeps its sound instead of going silent.
        desc.setMuteBehavior(CATapMuteBehavior::Unmuted);
    }
    let uid = unsafe { desc.UUID().UUIDString() };
    let mut tap: AudioObjectID = 0;
    let st = unsafe { AudioHardwareCreateProcessTap(Some(desc), &mut tap) };
    if st != 0 || tap == 0 {
        return Err(format!("could not create the audio tap (OSStatus {st}); macOS 14.2 or later is required"));
    }
    Ok((tap, uid))
}

impl SystemTap {
    /// Builds and starts every route. On any failure everything created so far is destroyed,
    /// so the Mac's audio is left exactly as it was.
    pub fn start(shared: Arc<Mutex<TapShared>>, mut apps: Vec<TapApp>, opts: TapOptions) -> Result<Self, String> {
        apps.truncate(MAX_APP_TAPS);
        let output = default_output().ok_or("no default output device")?;
        let output_rate: f64 =
            get(output, addr(kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal), None).unwrap_or(0.0);
        // An app sent to the system output itself just plays with the rest.
        let redirect = |a: &TapApp| a.output.filter(|&o| o != output);
        let main_idx: Vec<usize> = (0..apps.len()).filter(|&i| redirect(&apps[i]).is_none()).collect();
        let (main, sample_rate, latency_frames) = start_route(&shared, output, true, &apps, main_idx, 0, &opts)?;
        let mut tap = Self { routes: vec![main], apps: vec![], output, output_rate, opts: opts.clone(), sample_rate, latency_frames };
        let mut others: Vec<AudioObjectID> = Vec::new();
        for o in apps.iter().filter_map(redirect) {
            if !others.contains(&o) {
                others.push(o);
            }
        }
        for (n, dev) in others.into_iter().enumerate() {
            let idx: Vec<usize> = (0..apps.len()).filter(|&i| redirect(&apps[i]) == Some(dev)).collect();
            // On error `tap` is dropped here, which tears down the routes already running.
            let (route, _, _) = start_route(&shared, dev, false, &apps, idx, n + 1, &opts)?;
            tap.routes.push(route);
        }
        tap.apps = apps;
        // On error `tap` is dropped, which tears everything down; nothing was muted yet.
        tap.go_live()?;
        Ok(tap)
    }
}

/// One aggregate playing to `output`: the global tap if `global`, plus the taps of `apps[idx]`.
/// Returns the route, its sample rate and its added latency in frames.
fn start_route(
    shared: &Arc<Mutex<TapShared>>,
    output: AudioObjectID,
    global: bool,
    apps: &[TapApp],
    idx: Vec<usize>,
    n: usize,
    opts: &TapOptions,
) -> Result<(Route, f64, u32), String> {
    {
        let system = kAudioObjectSystemObject as AudioObjectID;
        let members = route_members(output);
        let member_uids: Vec<Retained<NSString>> = members.iter().filter_map(|&d| device_uid(d)).collect();
        if member_uids.len() != members.len() {
            return Err("output device has no UID".into());
        }
        let output_uid = member_uids[0].clone();

        // The global tap leaves out this app (its Monitor tone) and every app tapped on its own.
        let pid = std::process::id();
        let me: Option<AudioObjectID> = get(system, addr(fourcc(b"id2p"), kAudioObjectPropertyScopeGlobal), Some(&pid));
        let mut exclude: Vec<u32> = me.filter(|&m| m != 0).into_iter().collect();
        exclude.extend(apps.iter().flat_map(|a| a.objects.iter().copied()));
        exclude.extend(opts.excluded.iter().copied());

        let mut taps: Vec<AudioObjectID> = Vec::new();
        let destroy_taps = |taps: &[AudioObjectID]| {
            for &t in taps {
                unsafe { AudioHardwareDestroyProcessTap(t) };
            }
        };
        let mut entries: Vec<Retained<NSDictionary<NSString, NSObject>>> = Vec::new();
        let mut descs = Vec::new();
        if global {
            let g = unsafe { CATapDescription::initStereoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &numbers(&exclude)) };
            descs.push((g, "SoundControl system tap".to_string()));
        }
        for a in idx.iter().map(|&i| &apps[i]) {
            let d = unsafe { CATapDescription::initStereoMixdownOfProcesses(CATapDescription::alloc(), &numbers(&a.objects)) };
            descs.push((d, format!("SoundControl tap: {}", a.name)));
        }
        let mut kept = Vec::new();
        for (d, name) in descs {
            match create_tap(&d, &name) {
                Ok((tap, uid)) => {
                    taps.push(tap);
                    kept.push(d);
                    entries.push(NSDictionary::<NSString, NSObject>::from_retained_objects(
                        &[&*key(kAudioSubTapUIDKey), &*key(kAudioSubTapDriftCompensationKey)],
                        &[obj(uid), obj(NSNumber::new_bool(true))],
                    ));
                }
                Err(e) => {
                    destroy_taps(&taps);
                    return Err(e);
                }
            }
        }

        let agg_uid = NSString::from_str(&format!("local.dev.soundcontrol.tap.{}.{n}", std::process::id()));
        let subs: Vec<Retained<NSDictionary<NSString, NSObject>>> = member_uids
            .iter()
            .enumerate()
            .map(|(i, u)| {
                NSDictionary::<NSString, NSObject>::from_retained_objects(
                    &[&*key(kAudioSubDeviceUIDKey), &*key(kAudioSubDeviceDriftCompensationKey)],
                    &[obj(u.clone()), obj(NSNumber::new_bool(i > 0))],
                )
            })
            .collect();
        let desc_dict = NSDictionary::<NSString, NSObject>::from_retained_objects(
            &[
                &*key(kAudioAggregateDeviceNameKey),
                &*key(kAudioAggregateDeviceUIDKey),
                &*key(kAudioAggregateDeviceMainSubDeviceKey),
                &*key(kAudioAggregateDeviceIsPrivateKey),
                &*key(kAudioAggregateDeviceIsStackedKey),
                &*key(kAudioAggregateDeviceTapAutoStartKey),
                &*key(kAudioAggregateDeviceSubDeviceListKey),
                &*key(kAudioAggregateDeviceTapListKey),
            ],
            &[
                obj(NSString::from_str("SoundControl")),
                obj(agg_uid),
                obj(output_uid),
                obj(NSNumber::new_bool(true)),
                obj(NSNumber::new_bool(members.len() > 1)), // stacked: an output group plays to every member
                obj(NSNumber::new_bool(true)),
                obj(NSArray::from_retained_slice(&subs)),
                obj(NSArray::from_retained_slice(&entries)),
            ],
        );
        let cf: &CFDictionary = unsafe { &*(Retained::as_ptr(&desc_dict) as *const CFDictionary) };
        let mut aggregate: AudioObjectID = 0;
        let st = unsafe { AudioHardwareCreateAggregateDevice(cf, NonNull::from(&mut aggregate)) };
        if st != 0 || aggregate == 0 {
            destroy_taps(&taps);
            return Err(format!("could not create the aggregate device (OSStatus {st})"));
        }
        let destroy_all = |proc_id: AudioDeviceIOProcID| unsafe {
            if proc_id.is_some() {
                AudioDeviceDestroyIOProcID(aggregate, proc_id);
            }
            AudioHardwareDestroyAggregateDevice(aggregate);
            destroy_taps(&taps);
        };

        let sample_rate: f64 =
            get(aggregate, addr(kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal), None).unwrap_or(48_000.0);
        if opts.buffer_frames > 0 {
            let a = addr(kAudioDevicePropertyBufferFrameSize, kAudioObjectPropertyScopeGlobal);
            let v = opts.buffer_frames;
            // Best effort: a device that refuses the size keeps its own.
            unsafe { AudioObjectSetPropertyData(aggregate, NonNull::from(&a), 0, ptr::null(), 4, NonNull::from(&v).cast()) };
        }
        let buffer: u32 = get(aggregate, addr(kAudioDevicePropertyBufferFrameSize, kAudioObjectPropertyScopeGlobal), None).unwrap_or(0);
        let dev_latency: u32 = get(members[0], addr(kAudioDevicePropertyLatency, kAudioObjectPropertyScopeOutput), None).unwrap_or(0);
        let safety: u32 = get(members[0], addr(kAudioDevicePropertySafetyOffset, kAudioObjectPropertyScopeOutput), None).unwrap_or(0);
        // Each member's first output stream, in the aggregate's buffer order.
        let mut out_firsts = Vec::new();
        let mut at = 0;
        for &m in &members {
            out_firsts.push(at);
            at += stream_count(m, kAudioObjectPropertyScopeOutput).max(1);
        }

        let ctx = Box::into_raw(Box::new(Ctx {
            shared: shared.clone(),
            mixer: Mixer::new(sample_rate, idx, apps.len(), global),
            version: u64::MAX,
            stopping: AtomicBool::new(false),
            app_peaks: vec![(0.0, 0.0); apps.len()],
            skip_inputs: members.iter().map(|&m| input_stream_count(m)).sum(),
            has_global: global,
            out_firsts,
            called: AtomicBool::new(false),
            live: AtomicBool::new(false),
        }));
        let mut proc_id: AudioDeviceIOProcID = None;
        let st = unsafe { AudioDeviceCreateIOProcID(aggregate, Some(io_proc), ctx as *mut c_void, NonNull::from(&mut proc_id)) };
        if st != 0 || proc_id.is_none() {
            destroy_all(None);
            drop(unsafe { Box::from_raw(ctx) });
            return Err(format!("could not attach to the aggregate device (OSStatus {st})"));
        }
        set_own_aggregate(aggregate, true);
        let st = unsafe { AudioDeviceStart(aggregate, proc_id) };
        if st != 0 {
            set_own_aggregate(aggregate, false);
            destroy_all(proc_id);
            drop(unsafe { Box::from_raw(ctx) });
            return Err(format!("could not start the aggregate device (OSStatus {st})"));
        }
        Ok((
            Route { taps, descs: kept, aggregate, proc_id, ctx },
            sample_rate,
            // Magic Boost's fixed lookahead (512) + one buffer + the device's own latency.
            crate::dsp::COMPRESSOR_LOOKAHEAD_FRAMES as u32 + buffer + dev_latency + safety,
        ))
    }
}

impl SystemTap {
    /// Mute the tapped originals and play the mix. Waits up to 1 s for the IOProcs to run: when
    /// nothing plays, macOS may not call them yet, so after that it goes live anyway. Every stall
    /// seen so far happened earlier, inside `AudioDeviceCreateIOProcID` (permission dialog), while
    /// the taps were still unmuted; if audio never arrives, `manage_tap`'s 3 s watchdog stops the tap.
    fn go_live(&self) -> Result<(), String> {
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs_f32() < 1.0 && !self.routes.iter().all(|r| unsafe { (*r.ctx).called.load(Ordering::Relaxed) }) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        for r in &self.routes {
            for (&tap, d) in r.taps.iter().zip(&r.descs) {
                unsafe { d.setMuteBehavior(CATapMuteBehavior::Muted) };
                let a = addr(kAudioTapPropertyDescription, kAudioObjectPropertyScopeGlobal);
                let ptr_to_desc: *const CATapDescription = &**d;
                let st = unsafe {
                    AudioObjectSetPropertyData(tap, NonNull::from(&a), 0, ptr::null(), std::mem::size_of::<*const c_void>() as u32, NonNull::from(&ptr_to_desc).cast())
                };
                if st != 0 {
                    return Err(format!("could not mute the tapped audio (OSStatus {st})"));
                }
            }
            unsafe { (*r.ctx).live.store(true, Ordering::Relaxed) };
        }
        Ok(())
    }
}

impl Drop for SystemTap {
    fn drop(&mut self) {
        // Fade out before stopping, so turning it off or rebuilding it never clicks.
        for r in &self.routes {
            unsafe { (*r.ctx).stopping.store(true, Ordering::Relaxed) };
        }
        std::thread::sleep(std::time::Duration::from_millis(70));
        for r in &self.routes {
            set_own_aggregate(r.aggregate, false);
            unsafe {
                AudioDeviceStop(r.aggregate, r.proc_id);
                AudioDeviceDestroyIOProcID(r.aggregate, r.proc_id);
                AudioHardwareDestroyAggregateDevice(r.aggregate);
                for &t in &r.taps {
                    AudioHardwareDestroyProcessTap(t);
                }
                // The IOProc is stopped and destroyed, so nothing uses the context any more.
                drop(Box::from_raw(r.ctx));
            }
        }
    }
}

/// Where tap `k`'s left and right samples live: (left, right, stride in floats).
/// Each stereo tap is one interleaved buffer or two mono buffers.
#[derive(Clone, Copy)]
struct TapView {
    l: *const f32,
    r: *const f32,
    stride: usize,
    frames: usize,
}

unsafe fn tap_views(bufs: &[objc2_core_audio_types::AudioBuffer], out: &mut [Option<TapView>; MAX_APP_TAPS + 1]) {
    let mut i = 0;
    for slot in out.iter_mut() {
        *slot = None;
        let Some(b) = bufs.get(i) else { continue };
        let n = b.mNumberChannels.max(1) as usize;
        let frames = b.mDataByteSize as usize / 4 / n;
        let p = b.mData as *const f32;
        let right = bufs.get(i + 1);
        // Step past the whole tap even when a buffer is null, or the next app reads this one's channels.
        i += if n >= 2 { 1 } else { 2 };
        if p.is_null() {
            continue;
        }
        *slot = Some(if n >= 2 {
            TapView { l: p, r: p.add(1), stride: n, frames }
        } else if let Some(b2) = right.filter(|b2| !b2.mData.is_null()) {
            TapView { l: p, r: b2.mData as *const f32, stride: 1, frames: frames.min(b2.mDataByteSize as usize / 4) }
        } else {
            TapView { l: p, r: p, stride: 1, frames }
        });
    }
}

unsafe extern "C-unwind" fn io_proc(
    _dev: AudioObjectID,
    _now: NonNull<AudioTimeStamp>,
    input: NonNull<AudioBufferList>,
    _in_time: NonNull<AudioTimeStamp>,
    output: NonNull<AudioBufferList>,
    _out_time: NonNull<AudioTimeStamp>,
    client: *mut c_void,
) -> i32 {
    let ctx = &mut *(client as *mut Ctx);
    if let Ok(g) = ctx.shared.try_lock() {
        if g.version != ctx.version {
            // shortcut: clones (allocates) on the audio thread, only when a setting changes; move to a lock-free swap if it ever glitches.
            ctx.mixer.set_params(&g.params, &g.app_params);
            ctx.version = g.version;
        }
    }
    if ctx.stopping.load(Ordering::Relaxed) {
        ctx.mixer.guard.fade_out();
    }

    let bufs = |l: NonNull<AudioBufferList>| {
        let l = l.as_ptr();
        std::slice::from_raw_parts((*l).mBuffers.as_ptr(), (*l).mNumberBuffers as usize)
    };
    let ins = bufs(input);
    let outs = bufs(output);
    // HAL IOProc data is always Float32. Tap 0 is the global one, then one per app.
    let mut views = [None; MAX_APP_TAPS + 1];
    tap_views(ins.get(ctx.skip_inputs..).unwrap_or(&[]), &mut views);
    // Routes to other devices have no global tap: their first tap is their first app.
    let off = ctx.has_global as usize;
    let read = |v: &Option<TapView>, i: usize| -> (f32, f32) {
        match v {
            Some(v) if i < v.frames => (*v.l.add(i * v.stride), *v.r.add(i * v.stride)),
            _ => (0.0, 0.0),
        }
    };
    let (mut peak_in, mut peak_l, mut peak_r) = (0f32, 0f32, 0f32);
    for p in ctx.app_peaks.iter_mut() {
        *p = (0.0, 0.0);
    }

    for ob in outs {
        if !ob.mData.is_null() {
            std::slice::from_raw_parts_mut(ob.mData as *mut f32, ob.mDataByteSize as usize / 4).fill(0.0);
        }
    }
    ctx.called.store(true, Ordering::Relaxed);
    if !ctx.live.load(Ordering::Relaxed) {
        return 0; // the originals still play: adding the mix would double them
    }
    // Every member device's main stream carries the same stereo pair (one member unless it's a group).
    let main = ctx.out_firsts.first().and_then(|&k| outs.get(k)).filter(|b| !b.mData.is_null());
    if let Some(ob) = main {
        let frames = ob.mDataByteSize as usize / 4 / ob.mNumberChannels.max(1) as usize;
        let global = ctx.has_global;
        let rest = |i: usize| if global { read(&views[0], i) } else { (0.0, 0.0) };
        for i in 0..frames {
            let (a, b) = rest(i);
            peak_in = peak_in.max(a.abs()).max(b.abs());
        }
        let mut start = 0;
        while start < frames {
            let n = (frames - start).min(MAX_FRAMES);
            let (bl, br) = ctx.mixer.block(n, |i| rest(start + i), |k, i| read(&views[k + off], start + i), &mut ctx.app_peaks);
            for (i, (&l, &r)) in bl.iter().zip(br).enumerate() {
                let i = start + i;
                peak_l = peak_l.max(l.abs());
                peak_r = peak_r.max(r.abs());
                for &k in &ctx.out_firsts {
                    let Some(b) = outs.get(k).filter(|b| !b.mData.is_null()) else { continue };
                    let ch = b.mNumberChannels.max(1) as usize;
                    if (i + 1) * ch * 4 > b.mDataByteSize as usize {
                        continue;
                    }
                    let p = b.mData as *mut f32;
                    *p.add(i * ch) = l;
                    if ch > 1 {
                        *p.add(i * ch + 1) = r;
                    }
                }
            }
            start += n;
        }
    }

    if let Ok(mut g) = ctx.shared.try_lock() {
        // Max-hold until the UI reads and clears them.
        let app_in = ctx.app_peaks.iter().fold(0f32, |m, p| m.max(p.0).max(p.1));
        g.peak_in = g.peak_in.max(peak_in).max(app_in);
        g.peak_l = g.peak_l.max(peak_l);
        g.peak_r = g.peak_r.max(peak_r);
        if g.app_peaks.len() == ctx.app_peaks.len() {
            for (dst, src) in g.app_peaks.iter_mut().zip(&ctx.app_peaks) {
                *dst = (dst.0.max(src.0), dst.1.max(src.1));
            }
        }
    }
    0
}

type Notify = Box<dyn Fn() + Send + Sync>;

unsafe extern "C-unwind" fn on_property(
    _obj: AudioObjectID,
    _n: u32,
    _addrs: NonNull<AudioObjectPropertyAddress>,
    client: *mut c_void,
) -> i32 {
    (*(client as *const Notify))();
    0
}

fn all_devices() -> Vec<AudioObjectID> {
    id_list(kAudioObjectSystemObject as AudioObjectID, kAudioHardwarePropertyDevices)
}

/// A property that holds a list of object ids; empty when the object doesn't have it.
fn id_list(obj: AudioObjectID, selector: u32) -> Vec<AudioObjectID> {
    let a = addr(selector, kAudioObjectPropertyScopeGlobal);
    let mut size = 0u32;
    if unsafe { AudioObjectGetPropertyDataSize(obj, NonNull::from(&a), 0, ptr::null(), NonNull::from(&mut size)) } != 0 || size == 0 {
        return vec![];
    }
    let mut ids = vec![0u32; size as usize / 4];
    let st = unsafe {
        AudioObjectGetPropertyData(obj, NonNull::from(&a), 0, ptr::null(), NonNull::from(&mut size), NonNull::new_unchecked(ids.as_mut_ptr() as *mut c_void))
    };
    if st != 0 { vec![] } else { ids }
}

/// The devices a route plays to: an output group's members (an aggregate can't sit inside the
/// tap's aggregate), or the device itself.
fn route_members(output: AudioObjectID) -> Vec<AudioObjectID> {
    let m = id_list(output, kAudioAggregateDevicePropertyActiveSubDeviceList);
    if m.is_empty() { vec![output] } else { m }
}

fn group_uid(name: &str) -> String {
    format!("com.soundcontrol.group.{name}")
}

fn find_by_uid(uid: &str) -> Option<AudioObjectID> {
    all_devices().into_iter().filter(|&d| !is_own_aggregate(d)).find(|&d| device_uid(d).is_some_and(|u| u.to_string() == uid))
}

/// Removes the output group's device, if it exists. macOS picks another default output if it was one.
pub fn destroy_output_group(name: &str) {
    if let Some(d) = find_by_uid(&group_uid(name)) {
        unsafe { AudioHardwareDestroyAggregateDevice(d) };
    }
}

/// Creates (or re-creates) an output group: a public multi-output device that plays to every
/// member at once, like Audio MIDI Setup's. The first member keeps the clock; the others follow it.
pub fn create_output_group(name: &str, members: &[AudioObjectID]) -> Result<AudioObjectID, String> {
    if members.is_empty() {
        return Err(format!("\"{name}\" has no connected devices"));
    }
    destroy_output_group(name);
    let uids: Vec<Retained<NSString>> = members.iter().filter_map(|&d| device_uid(d)).collect();
    if uids.len() != members.len() {
        return Err("a device in the group has no UID".into());
    }
    let subs: Vec<Retained<NSDictionary<NSString, NSObject>>> = uids
        .iter()
        .enumerate()
        .map(|(i, u)| {
            NSDictionary::<NSString, NSObject>::from_retained_objects(
                &[&*key(kAudioSubDeviceUIDKey), &*key(kAudioSubDeviceDriftCompensationKey)],
                &[obj(u.clone()), obj(NSNumber::new_bool(i > 0))],
            )
        })
        .collect();
    let desc = NSDictionary::<NSString, NSObject>::from_retained_objects(
        &[
            &*key(kAudioAggregateDeviceNameKey),
            &*key(kAudioAggregateDeviceUIDKey),
            &*key(kAudioAggregateDeviceMainSubDeviceKey),
            &*key(kAudioAggregateDeviceIsPrivateKey),
            &*key(kAudioAggregateDeviceIsStackedKey),
            &*key(kAudioAggregateDeviceSubDeviceListKey),
        ],
        &[
            obj(NSString::from_str(name)),
            obj(NSString::from_str(&group_uid(name))),
            obj(uids[0].clone()),
            obj(NSNumber::new_bool(false)),
            obj(NSNumber::new_bool(true)),
            obj(NSArray::from_retained_slice(&subs)),
        ],
    );
    let cf: &CFDictionary = unsafe { &*(Retained::as_ptr(&desc) as *const CFDictionary) };
    let mut dev: AudioObjectID = 0;
    let st = unsafe { AudioHardwareCreateAggregateDevice(cf, NonNull::from(&mut dev)) };
    if st != 0 || dev == 0 {
        return Err(format!("macOS couldn't create \"{name}\" (OSStatus {st})"));
    }
    Ok(dev)
}

/// Calls `notify` (on a HAL thread) when a default device, the device list, or any device's
/// volume or mute changes, so the UI follows the volume keys and Control Center at once.
pub fn watch_system(notify: impl Fn() + Send + Sync + 'static) {
    // Lives for the whole app, like the listeners themselves.
    let client = Box::into_raw(Box::new(Box::new(notify) as Notify)) as usize;
    let watched = Arc::new(Mutex::new(std::collections::HashSet::<AudioObjectID>::new()));
    let listen = move |obj: AudioObjectID, sel: u32, scope: u32| unsafe {
        AudioObjectAddPropertyListener(obj, NonNull::from(&addr(sel, scope)), Some(on_property), client as *mut c_void);
    };
    let sys = kAudioObjectSystemObject as AudioObjectID;
    for sel in [kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyDefaultInputDevice, kAudioHardwarePropertyDevices] {
        listen(sys, sel, kAudioObjectPropertyScopeGlobal);
    }
    let add_devices = move || {
        let mut w = watched.lock().unwrap();
        for d in all_devices() {
            if is_own_aggregate(d) || !w.insert(d) {
                continue;
            }
            for scope in [kAudioObjectPropertyScopeOutput, kAudioObjectPropertyScopeInput] {
                listen(d, fourcc(b"vmvc"), scope);
                listen(d, kAudioDevicePropertyMute, scope);
            }
        }
    };
    add_devices();
    // shortcut: devices plugged in later are watched from the next device-list change via the UI's call to `watch_new_devices`; fine for a handful of devices. Watch them as they appear if a newly plugged device's volume keys stop updating the panel.
    *NEW_DEVICES.lock().unwrap() = Some(Box::new(add_devices));
}

static NEW_DEVICES: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

/// Start watching devices that appeared since `watch_system` (call after a device-list change).
pub fn watch_new_devices() {
    if let Some(f) = NEW_DEVICES.lock().unwrap().as_ref() {
        f();
    }
}

#[cfg(test)]
mod tests {
    use super::{tap_views, Mixer, OutputGuard, TapView, MAX_APP_TAPS};
    use crate::audio_mac::MonitorDspParams;
    use objc2_core_audio_types::AudioBuffer;

    /// Each slot's (left, right) at frame 1, read the way the IOProc does.
    fn slots(bufs: &[AudioBuffer]) -> Vec<Option<(f32, f32)>> {
        let mut views: [Option<TapView>; MAX_APP_TAPS + 1] = [None; MAX_APP_TAPS + 1];
        unsafe {
            tap_views(bufs, &mut views);
            views.iter().take(3).map(|v| v.map(|v| (*v.l.add(v.stride), *v.r.add(v.stride)))).collect()
        }
    }

    #[test]
    fn each_tap_reads_its_own_buffers() {
        let buf = |ch: u32, d: &mut [f32]| AudioBuffer { mNumberChannels: ch, mDataByteSize: (d.len() * 4) as u32, mData: d.as_mut_ptr().cast() };
        let null = |ch: u32| AudioBuffer { mNumberChannels: ch, mDataByteSize: 0, mData: std::ptr::null_mut() };
        let (mut a, mut b) = ([0.0, 0.0, 1.0, 2.0], [0.0, 0.0, 3.0, 4.0]);
        // Interleaved: one buffer per tap.
        assert_eq!(slots(&[buf(2, &mut a), buf(2, &mut b)]), [Some((1.0, 2.0)), Some((3.0, 4.0)), None]);
        // Two mono buffers per tap.
        let (mut l1, mut r1, mut l2, mut r2) = ([0.0, 1.0], [0.0, 2.0], [0.0, 3.0], [0.0, 4.0]);
        assert_eq!(slots(&[buf(1, &mut l1), buf(1, &mut r1), buf(1, &mut l2), buf(1, &mut r2)]), [Some((1.0, 2.0)), Some((3.0, 4.0)), None]);
        // The device's own inputs come first and are skipped.
        let mut mic = [0.0, 9.0];
        let with_mic = [buf(1, &mut mic), buf(2, &mut a), buf(2, &mut b)];
        assert_eq!(slots(&with_mic[1..]), [Some((1.0, 2.0)), Some((3.0, 4.0)), None]);
        // A null buffer silences its own tap and never shifts the next one.
        assert_eq!(slots(&[null(2), buf(2, &mut b)]), [None, Some((3.0, 4.0)), None]);
        assert_eq!(slots(&[null(1), buf(1, &mut r1), buf(1, &mut l2), buf(1, &mut r2)]), [None, Some((3.0, 4.0)), None]);
        assert_eq!(slots(&[buf(1, &mut l1), null(1), buf(1, &mut l2), buf(1, &mut r2)]), [Some((1.0, 1.0)), Some((3.0, 4.0)), None]);
    }

    #[test]
    fn guard_fades_in_and_never_passes_full_scale() {
        let mut g = OutputGuard::new(48_000.0);
        // Fade-in: the first sample of a loud signal is almost silent, 50 ms later it passes untouched.
        let (first, _) = g.apply(0.8, 0.8);
        assert!(first < 0.001, "first sample {first}");
        for _ in 0..2_400 {
            g.apply(0.8, 0.8);
        }
        assert_eq!(g.apply(0.8, -0.8), (0.8, -0.8));
        // Garbage from a broken buffer or filter never reaches the speakers.
        assert_eq!(g.apply(f32::NAN, f32::INFINITY), (0.0, 0.0));
        assert_eq!(g.apply(5.0, -40.0), (1.0, -1.0));
        // Fade-out when the tap stops: silent within 50 ms, no cut.
        g.fade_out();
        let (half, _) = (0..1_200).fold((0.0, 0.0), |_, _| g.apply(0.8, 0.8));
        assert!(half > 0.3 && half < 0.5, "halfway {half}");
        for _ in 0..1_300 {
            g.apply(0.8, 0.8);
        }
        assert_eq!(g.apply(0.8, 0.8), (0.0, 0.0));
    }

    #[test]
    fn each_app_gets_its_own_volume_and_mute() {
        let sr = 48_000.0;
        let flat = MonitorDspParams { volume: 1.0, ..Default::default() };
        let half = MonitorDspParams { volume: 0.5, ..Default::default() };
        let muted = MonitorDspParams { volume: 1.0, muted: true, ..Default::default() };
        let mut m = Mixer::new(sr, vec![0, 1], 2, true);
        m.set_params(&flat, &[half, muted]);
        let mut peaks = [(0.0, 0.0); 2];
        // Rest of the Mac at 0.1, app 0 at 0.4 (should come out at 0.2), app 1 at 0.3 (muted).
        let mut last = (0.0, 0.0);
        for _ in 0..(sr as usize / 2) {
            last = m.frame((0.1, 0.1), |k| if k == 0 { (0.4, 0.4) } else { (0.3, 0.3) }, &mut peaks);
        }
        assert!((last.0 - 0.3).abs() < 0.01, "mix {last:?}, expected 0.1 + 0.4 × 0.5");
        // Peaks are max-held; the volume glides from 1.0 to 0.5 over ~15 ms, so read a settled frame.
        peaks = [(0.0, 0.0); 2];
        m.frame((0.1, 0.1), |k| if k == 0 { (0.4, 0.4) } else { (0.3, 0.3) }, &mut peaks);
        assert!((peaks[0].0 - 0.2).abs() < 0.01, "app 0 level {:?}", peaks[0]);
        assert_eq!(peaks[1], (0.0, 0.0), "muted app must be silent");
    }

    #[test]
    fn an_app_sent_elsewhere_skips_the_output_chain() {
        let sr = 48_000.0;
        // Output row muted at half volume: it must not touch an app playing on another device.
        let output_row = MonitorDspParams { volume: 0.5, muted: true, ..Default::default() };
        let apps = [MonitorDspParams { volume: 1.0, ..Default::default() }, MonitorDspParams { volume: 0.5, ..Default::default() }];
        // This route plays only app 1 of two.
        let mut m = Mixer::new(sr, vec![1], 2, false);
        m.set_params(&output_row, &apps);
        let mut peaks = [(0.0, 0.0); 2];
        let mut last = (0.0, 0.0);
        for _ in 0..(sr as usize / 2) {
            last = m.frame((0.0, 0.0), |_| (0.4, 0.4), &mut peaks);
        }
        assert!((last.0 - 0.2).abs() < 0.01, "got {last:?}, expected 0.4 × 0.5 with no Output chain");
        assert_eq!(peaks[0], (0.0, 0.0), "app 0 isn't on this route");
        assert!(peaks[1].0 > 0.19, "app 1's level goes to its own slot: {:?}", peaks[1]);
    }

    /// Apple's AUHipass removes DC: a steady 0.4 through an app row with it, or through the
    /// Output row with it, must come out near 0 in a block-processed mix.
    #[test]
    fn audio_units_run_in_app_rows_and_the_output_row() {
        use crate::audio_units::{list_effects, AuHandle, AuInstance};
        let sr = 48_000.0;
        let info = list_effects().into_iter().find(|i| i.kind[1] == u32::from_be_bytes(*b"hpas")).expect("AUHipass");
        let hp = || AuHandle(std::sync::Arc::new(AuInstance::new(&info, sr).unwrap()));
        let flat = MonitorDspParams { volume: 1.0, ..Default::default() };
        let run = |out: &MonitorDspParams, app: &MonitorDspParams| {
            let mut m = Mixer::new(sr, vec![0], 1, true);
            m.set_params(out, std::slice::from_ref(app));
            let mut peaks = [(0.0, 0.0); 1];
            let mut last = 0.0;
            for _ in 0..(sr as usize / 512) {
                last = m.block(512, |_| (0.0, 0.0), |_, _| (0.4, 0.4), &mut peaks).0[511];
            }
            last
        };
        assert!((run(&flat, &flat) - 0.4).abs() < 0.01, "no units: the signal passes");
        let app = MonitorDspParams { aus: vec![hp()], ..flat.clone() };
        assert!(run(&flat, &app).abs() < 0.01, "app row unit didn't run");
        let out = MonitorDspParams { aus: vec![hp()], ..flat.clone() };
        assert!(run(&out, &flat).abs() < 0.01, "Output row unit didn't run");
    }
}
