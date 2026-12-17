use crate::dsp::{HeadphoneProfile, DEFAULT_SAMPLE_RATE};
use crate::model::{AudioDeviceInfo, DeviceIconKind, MonitorToneKind};
use std::sync::{Arc, Mutex};

/// Snapshot of DSP parameters sent from UI thread to live audio preview monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorDspParams {
    pub enabled: bool,
    pub tone_kind: MonitorToneKind,
    pub volume: f32,
    pub muted: bool,
    pub magic_boost: bool,
    pub balance: f32,
    pub eq_enabled: bool,
    pub eq_preamp_db: f32,
    pub eq_bands_db: [f32; 10],
    pub hpeq_enabled: bool,
    pub hpeq_profile: Option<HeadphoneProfile>,
    /// The row's enabled Audio Unit effects, in order; they run after the built-in chain (tap only).
    pub aus: Vec<crate::audio_units::AuHandle>,
}

impl Default for MonitorDspParams {
    fn default() -> Self {
        Self {
            enabled: false,
            tone_kind: MonitorToneKind::WarmChord,
            volume: 0.35,
            muted: false,
            magic_boost: false,
            balance: 0.0,
            eq_enabled: false,
            eq_preamp_db: 0.0,
            eq_bands_db: [0.0; 10],
            hpeq_enabled: false,
            hpeq_profile: None,
            aus: Vec::new(),
        }
    }
}

/// One app's CoreAudio process objects (the app and its helpers).
#[derive(Clone, Debug, PartialEq)]
pub struct AudioApp {
    pub name: String,
    /// The outermost .app bundle (or the executable), for its icon.
    pub path: String,
    pub objects: Vec<u32>,
    pub playing: bool,
}

pub struct LiveMonitorState {
    pub params: MonitorDspParams,
    pub live_peak_l: f32,
    pub live_peak_r: f32,
}

impl Default for LiveMonitorState {
    fn default() -> Self {
        Self {
            params: MonitorDspParams::default(),
            live_peak_l: 0.0,
            live_peak_r: 0.0,
        }
    }
}

pub struct AudioBackend {
    pub monitor: Arc<Mutex<LiveMonitorState>>,
    #[cfg(target_os = "macos")]
    _queue_handle: Option<mac_queue::AudioMonitorThread>,
}

impl AudioBackend {
    pub fn new(enable_audio_thread: bool) -> Self {
        let monitor = Arc::new(Mutex::new(LiveMonitorState::default()));
        #[cfg(target_os = "macos")]
        let _queue_handle = if enable_audio_thread {
            mac_queue::AudioMonitorThread::start(monitor.clone())
        } else {
            None
        };
        #[cfg(not(target_os = "macos"))]
        let _ = enable_audio_thread;
        Self {
            monitor,
            #[cfg(target_os = "macos")]
            _queue_handle,
        }
    }

    pub fn enumerate_devices(&self) -> Vec<AudioDeviceInfo> {
        #[cfg(target_os = "macos")]
        {
            mac_coreaudio::enumerate_devices()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Vec::new()
        }
    }

    pub fn default_device_names(&self) -> (Option<String>, Option<String>, Option<String>) {
        #[cfg(target_os = "macos")]
        {
            mac_coreaudio::default_device_names()
        }
        #[cfg(not(target_os = "macos"))]
        {
            (None, None, None)
        }
    }

    pub fn set_system_volume(&self, channel_id: &str, device_id: u32, volume: f32, dry_run: bool) {
        if dry_run {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let is_input = channel_id == "sys_input";
            mac_coreaudio::set_device_volume(device_id, is_input, volume.clamp(0.0, 1.0));
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (channel_id, device_id, volume);
        }
    }

    /// macOS alert (Sound Effects) volume, 0..1. Blocking (~50 ms): call off the UI thread.
    /// The `com.apple.sound.beep.volume` preference uses another scale, so ask the system like Sound settings does.
    pub fn read_alert_volume() -> Option<f32> {
        let out = std::process::Command::new("osascript")
            .args(["-e", "alert volume of (get volume settings)"])
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse::<f32>().ok().map(|v| (v / 100.0).clamp(0.0, 1.0))
    }

    pub fn set_alert_volume(&self, volume: f32, dry_run: bool) {
        if dry_run {
            return;
        }
        let pct = (volume.clamp(0.0, 1.0) * 100.0).round() as i32;
        // Fire and forget: the UI must not wait for osascript.
        let _ = std::process::Command::new("osascript")
            .args(["-e", &format!("set volume alert volume {pct}")])
            .spawn();
    }

    pub fn set_system_mute(&self, channel_id: &str, device_id: u32, muted: bool, dry_run: bool) {
        if dry_run {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let is_input = channel_id == "sys_input";
            mac_coreaudio::set_device_mute(device_id, is_input, muted);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (channel_id, device_id, muted);
        }
    }

    pub fn set_default_device(&self, channel_id: &str, device_id: u32, dry_run: bool) {
        if dry_run {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            mac_coreaudio::set_default_device(channel_id, device_id);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (channel_id, device_id);
        }
    }

    pub fn set_device_sample_rate(&self, device_id: u32, sample_rate: f64, dry_run: bool) -> bool {
        if dry_run {
            return true;
        }
        #[cfg(target_os = "macos")]
        {
            mac_coreaudio::set_sample_rate(device_id, sample_rate)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (device_id, sample_rate);
            true
        }
    }

    /// Output channels that carry left and right (1-based), as Audio MIDI Setup's "Configure Speakers".
    pub fn set_stereo_pair(&self, device_id: u32, left: u32, right: u32, dry_run: bool) -> bool {
        if dry_run {
            return true;
        }
        #[cfg(target_os = "macos")]
        return mac_coreaudio::set_stereo_pair(device_id, left, right);
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (device_id, left, right);
            false
        }
    }

    /// The device's own output balance (0 left, 0.5 centered, 1 right), in hardware.
    pub fn set_balance(&self, device_id: u32, balance: f32, dry_run: bool) -> bool {
        if dry_run {
            return true;
        }
        #[cfg(target_os = "macos")]
        return mac_coreaudio::set_balance(device_id, balance);
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (device_id, balance);
            false
        }
    }

    /// Volume of any device's output or input side, default or not.
    pub fn set_device_volume(&self, device_id: u32, is_input: bool, volume: f32, dry_run: bool) {
        if dry_run {
            return;
        }
        #[cfg(target_os = "macos")]
        mac_coreaudio::set_device_volume(device_id, is_input, volume);
        #[cfg(not(target_os = "macos"))]
        let _ = (device_id, is_input, volume);
    }

    /// Apps with CoreAudio process objects, for per-app taps. Read-only.
    pub fn audio_apps(&self) -> Vec<AudioApp> {
        #[cfg(target_os = "macos")]
        {
            mac_coreaudio::audio_apps()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Vec::new()
        }
    }

    pub fn discover_running_apps(&self) -> Vec<String> {
        #[cfg(target_os = "macos")]
        {
            mac_coreaudio::discover_running_apps()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Vec::new()
        }
    }
}


#[cfg(target_os = "macos")]
mod mac_coreaudio {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;

    type OSStatus = i32;
    type AudioObjectID = u32;
    type AudioObjectPropertySelector = u32;
    type AudioObjectPropertyScope = u32;
    type AudioObjectPropertyElement = u32;

    const K_AUDIO_OBJECT_SYSTEM_OBJECT: AudioObjectID = 1;
    const K_PROP_DEVICES: u32 = u32::from_be_bytes(*b"dev#");
    const K_PROP_DEFAULT_OUTPUT: u32 = u32::from_be_bytes(*b"dOut");
    const K_PROP_DEFAULT_INPUT: u32 = u32::from_be_bytes(*b"dIn ");
    const K_PROP_DEFAULT_SYSTEM_OUTPUT: u32 = u32::from_be_bytes(*b"sOut");
    const K_PROP_DEVICE_NAME_CF: u32 = u32::from_be_bytes(*b"lnam");
    const K_PROP_TRANSPORT_TYPE: u32 = u32::from_be_bytes(*b"tran");
    const K_PROP_STREAM_CONFIG: u32 = u32::from_be_bytes(*b"slay");
    const K_PROP_SAMPLE_RATE: u32 = u32::from_be_bytes(*b"nsrt");
    const K_PROP_AVAIL_SAMPLE_RATES: u32 = u32::from_be_bytes(*b"nsr#");
    const K_PROP_VOLUME_SCALAR: u32 = u32::from_be_bytes(*b"volm");
    const K_PROP_VIRTUAL_MAIN_VOLUME: u32 = u32::from_be_bytes(*b"vmvc");
    const K_PROP_MUTE: u32 = u32::from_be_bytes(*b"mute");
    const K_PROP_DEVICE_UID: u32 = u32::from_be_bytes(*b"uid ");
    const K_PROP_STEREO_CHANNELS: u32 = u32::from_be_bytes(*b"dch2");
    const K_PROP_VIRTUAL_MAIN_BALANCE: u32 = u32::from_be_bytes(*b"vmbc");

    const K_SCOPE_GLOBAL: u32 = u32::from_be_bytes(*b"glob");
    const K_SCOPE_INPUT: u32 = u32::from_be_bytes(*b"inpt");
    const K_SCOPE_OUTPUT: u32 = u32::from_be_bytes(*b"outp");
    const K_ELEMENT_MAIN: u32 = 0;

    #[repr(C)]
    struct AudioObjectPropertyAddress {
        selector: AudioObjectPropertySelector,
        scope: AudioObjectPropertyScope,
        element: AudioObjectPropertyElement,
    }

    #[repr(C)]
    struct AudioBuffer {
        number_channels: u32,
        data_byte_size: u32,
        data: *mut c_void,
    }

    #[repr(C)]
    struct AudioBufferList {
        number_buffers: u32,
        buffers: [AudioBuffer; 1],
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
            in_qualifier_data_size: u32,
            in_qualifier_data: *const c_void,
            out_data_size: *mut u32,
        ) -> OSStatus;

        fn AudioObjectGetPropertyData(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
            in_qualifier_data_size: u32,
            in_qualifier_data: *const c_void,
            io_data_size: *mut u32,
            out_data: *mut c_void,
        ) -> OSStatus;

        fn AudioObjectSetPropertyData(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
            in_qualifier_data_size: u32,
            in_qualifier_data: *const c_void,
            in_data_size: u32,
            in_data: *const c_void,
        ) -> OSStatus;

        fn AudioObjectHasProperty(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
        ) -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringGetCString(
            the_string: *const c_void,
            buffer: *mut u8,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFRelease(cf: *const c_void);
    }

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

    fn get_cf_string(id: AudioObjectID, selector: u32) -> Option<String> {
        let addr = AudioObjectPropertyAddress { selector, scope: K_SCOPE_GLOBAL, element: K_ELEMENT_MAIN };
        let mut cf_str: *const c_void = ptr::null();
        let mut size = std::mem::size_of::<*const c_void>() as u32;
        let st = unsafe { AudioObjectGetPropertyData(id, &addr, 0, ptr::null(), &mut size, &mut cf_str as *mut _ as *mut c_void) };
        if st != 0 || cf_str.is_null() {
            return None;
        }
        let mut buf = [0u8; 512];
        let ok = unsafe { CFStringGetCString(cf_str, buf.as_mut_ptr(), buf.len() as isize, K_CF_STRING_ENCODING_UTF8) };
        unsafe { CFRelease(cf_str) };
        (ok != 0).then(|| unsafe { std::ffi::CStr::from_ptr(buf.as_ptr() as *const std::ffi::c_char) }.to_string_lossy().into_owned())
    }

    fn get_f32(id: AudioObjectID, selector: u32, scope: u32) -> Option<f32> {
        let addr = AudioObjectPropertyAddress { selector, scope, element: K_ELEMENT_MAIN };
        if unsafe { AudioObjectHasProperty(id, &addr) } == 0 {
            return None;
        }
        let mut v: f32 = 0.0;
        let mut size = 4u32;
        let st = unsafe { AudioObjectGetPropertyData(id, &addr, 0, ptr::null(), &mut size, &mut v as *mut f32 as *mut c_void) };
        (st == 0).then_some(v)
    }

    fn get_u32s(id: AudioObjectID, selector: u32, scope: u32) -> Option<Vec<u32>> {
        let addr = AudioObjectPropertyAddress { selector, scope, element: K_ELEMENT_MAIN };
        let mut size = 0u32;
        if unsafe { AudioObjectGetPropertyDataSize(id, &addr, 0, ptr::null(), &mut size) } != 0 || size == 0 {
            return None;
        }
        let mut v = vec![0u32; size as usize / 4];
        let st = unsafe { AudioObjectGetPropertyData(id, &addr, 0, ptr::null(), &mut size, v.as_mut_ptr() as *mut c_void) };
        (st == 0).then_some(v)
    }

    fn set_prop<T>(id: AudioObjectID, selector: u32, scope: u32, value: &T) -> bool {
        let addr = AudioObjectPropertyAddress { selector, scope, element: K_ELEMENT_MAIN };
        let st = unsafe {
            AudioObjectSetPropertyData(id, &addr, 0, ptr::null(), std::mem::size_of::<T>() as u32, value as *const T as *const c_void)
        };
        st == 0
    }

    pub fn set_stereo_pair(id: AudioObjectID, left: u32, right: u32) -> bool {
        set_prop(id, K_PROP_STEREO_CHANNELS, K_SCOPE_OUTPUT, &[left, right])
    }

    pub fn set_balance(id: AudioObjectID, balance: f32) -> bool {
        set_prop(id, K_PROP_VIRTUAL_MAIN_BALANCE, K_SCOPE_OUTPUT, &balance.clamp(0.0, 1.0))
    }

    fn get_device_name(id: AudioObjectID) -> Option<String> {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_DEVICE_NAME_CF,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let mut cf_str: *const c_void = ptr::null();
        let mut size = std::mem::size_of::<*const c_void>() as u32;
        let status = unsafe {
            AudioObjectGetPropertyData(
                id,
                &addr,
                0,
                ptr::null(),
                &mut size,
                &mut cf_str as *mut _ as *mut c_void,
            )
        };
        if status != 0 || cf_str.is_null() {
            return None;
        }
        let mut buf = [0u8; 256];
        let ok = unsafe {
            CFStringGetCString(
                cf_str,
                buf.as_mut_ptr(),
                buf.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
            )
        };
        unsafe { CFRelease(cf_str) };
        if ok != 0 {
            let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            Some(String::from_utf8_lossy(&buf[..len]).to_string())
        } else {
            None
        }
    }

    fn count_channels(id: AudioObjectID, scope: u32) -> u32 {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_STREAM_CONFIG,
            scope,
            element: K_ELEMENT_MAIN,
        };
        let mut size: u32 = 0;
        let st = unsafe {
            AudioObjectGetPropertyDataSize(id, &addr, 0, ptr::null(), &mut size)
        };
        if st != 0 || size == 0 {
            return 0;
        }
        let mut raw = vec![0u8; size as usize];
        let st = unsafe {
            AudioObjectGetPropertyData(
                id,
                &addr,
                0,
                ptr::null(),
                &mut size,
                raw.as_mut_ptr() as *mut c_void,
            )
        };
        if st != 0 {
            return 0;
        }
        unsafe {
            let list = &*(raw.as_ptr() as *const AudioBufferList);
            let n = list.number_buffers as usize;
            let buffers_ptr = list.buffers.as_ptr();
            let mut total = 0u32;
            for i in 0..n {
                total += (*buffers_ptr.add(i)).number_channels;
            }
            total
        }
    }

    fn get_transport_icon(id: AudioObjectID, name: &str, is_input_only: bool) -> (DeviceIconKind, bool) {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_TRANSPORT_TYPE,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let mut tran: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let _ = unsafe {
            AudioObjectGetPropertyData(
                id,
                &addr,
                0,
                ptr::null(),
                &mut size,
                &mut tran as *mut _ as *mut c_void,
            )
        };
        let lower = name.to_lowercase();
        let is_airplay = tran == u32::from_be_bytes(*b"airp") || lower.contains("airplay");
        let icon = if is_airplay {
            DeviceIconKind::AirPlay
        } else if tran == u32::from_be_bytes(*b"blue")
            || tran == u32::from_be_bytes(*b"blta")
            || lower.contains("bluetooth")
            || lower.contains("pods")
        {
            DeviceIconKind::Bluetooth
        } else if lower.contains("headphone") || lower.contains("earbud") {
            DeviceIconKind::Headphones
        } else if is_input_only || lower.contains("mic") {
            DeviceIconKind::Microphone
        } else if tran == u32::from_be_bytes(*b"bltn") {
            DeviceIconKind::BuiltInMac
        } else if tran == u32::from_be_bytes(*b"virt") {
            DeviceIconKind::Virtual
        } else if tran == u32::from_be_bytes(*b"grup") {
            DeviceIconKind::Group
        } else {
            DeviceIconKind::Speaker
        };
        (icon, is_airplay)
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AudioValueRange {
        minimum: f64,
        maximum: f64,
    }

    fn get_sample_rate(id: AudioObjectID) -> f64 {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_SAMPLE_RATE,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let mut sr: f64 = 48000.0;
        let mut size = std::mem::size_of::<f64>() as u32;
        let _ = unsafe {
            AudioObjectGetPropertyData(
                id,
                &addr,
                0,
                ptr::null(),
                &mut size,
                &mut sr as *mut _ as *mut c_void,
            )
        };
        sr
    }

    fn get_available_sample_rates(id: AudioObjectID, current: f64) -> Vec<f64> {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_AVAIL_SAMPLE_RATES,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let mut size: u32 = 0;
        let st = unsafe {
            AudioObjectGetPropertyDataSize(id, &addr, 0, ptr::null(), &mut size)
        };
        let mut rates = Vec::new();
        if st == 0 && size >= std::mem::size_of::<AudioValueRange>() as u32 {
            let count = (size as usize) / std::mem::size_of::<AudioValueRange>();
            let mut ranges = vec![
                AudioValueRange {
                    minimum: 0.0,
                    maximum: 0.0
                };
                count
            ];
            let st2 = unsafe {
                AudioObjectGetPropertyData(
                    id,
                    &addr,
                    0,
                    ptr::null(),
                    &mut size,
                    ranges.as_mut_ptr() as *mut c_void,
                )
            };
            if st2 == 0 {
                let common = [44100.0, 48000.0, 88200.0, 96000.0, 176400.0, 192000.0];
                for r in ranges {
                    if (r.maximum - r.minimum).abs() < 1.0 && r.minimum > 0.0 {
                        if !rates.iter().any(|&x: &f64| (x - r.minimum).abs() < 1.0) {
                            rates.push(r.minimum);
                        }
                    } else {
                        for &c in &common {
                            if c >= r.minimum - 1.0
                                && c <= r.maximum + 1.0
                                && !rates.iter().any(|&x: &f64| (x - c).abs() < 1.0)
                            {
                                rates.push(c);
                            }
                        }
                    }
                }
            }
        }
        if !rates.iter().any(|&x| (x - current).abs() < 1.0) && current > 0.0 {
            rates.push(current);
        }
        if rates.is_empty() {
            rates = vec![44100.0, 48000.0, 88200.0, 96000.0];
        }
        rates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        rates
    }

    pub fn set_sample_rate(id: AudioObjectID, sample_rate: f64) -> bool {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_SAMPLE_RATE,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let st = unsafe {
            AudioObjectSetPropertyData(
                id,
                &addr,
                0,
                ptr::null(),
                std::mem::size_of::<f64>() as u32,
                &sample_rate as *const _ as *const c_void,
            )
        };
        st == 0
    }

    fn get_device_volume(id: AudioObjectID, is_input: bool) -> f32 {
        let scope = if is_input { K_SCOPE_INPUT } else { K_SCOPE_OUTPUT };
        for (sel, elem) in [
            (K_PROP_VIRTUAL_MAIN_VOLUME, K_ELEMENT_MAIN),
            (K_PROP_VOLUME_SCALAR, K_ELEMENT_MAIN),
            (K_PROP_VOLUME_SCALAR, 1),
        ] {
            let addr = AudioObjectPropertyAddress {
                selector: sel,
                scope,
                element: elem,
            };
            if unsafe { AudioObjectHasProperty(id, &addr) } != 0 {
                let mut vol: f32 = 0.5;
                let mut size = std::mem::size_of::<f32>() as u32;
                let st = unsafe {
                    AudioObjectGetPropertyData(
                        id,
                        &addr,
                        0,
                        ptr::null(),
                        &mut size,
                        &mut vol as *mut _ as *mut c_void,
                    )
                };
                if st == 0 {
                    return vol.clamp(0.0, 1.0);
                }
            }
        }
        0.5
    }

    fn get_device_mute(id: AudioObjectID, is_input: bool) -> bool {
        let scope = if is_input { K_SCOPE_INPUT } else { K_SCOPE_OUTPUT };
        for elem in [K_ELEMENT_MAIN, 1] {
            let addr = AudioObjectPropertyAddress {
                selector: K_PROP_MUTE,
                scope,
                element: elem,
            };
            if unsafe { AudioObjectHasProperty(id, &addr) } != 0 {
                let mut muted: u32 = 0;
                let mut size = std::mem::size_of::<u32>() as u32;
                let st = unsafe {
                    AudioObjectGetPropertyData(
                        id,
                        &addr,
                        0,
                        ptr::null(),
                        &mut size,
                        &mut muted as *mut _ as *mut c_void,
                    )
                };
                if st == 0 {
                    return muted != 0;
                }
            }
        }
        false
    }

    pub fn set_device_volume(id: AudioObjectID, is_input: bool, vol: f32) {
        let scope = if is_input { K_SCOPE_INPUT } else { K_SCOPE_OUTPUT };
        let v = vol.clamp(0.0, 1.0);
        for (sel, elem) in [
            (K_PROP_VIRTUAL_MAIN_VOLUME, K_ELEMENT_MAIN),
            (K_PROP_VOLUME_SCALAR, K_ELEMENT_MAIN),
            (K_PROP_VOLUME_SCALAR, 1),
            (K_PROP_VOLUME_SCALAR, 2),
        ] {
            let addr = AudioObjectPropertyAddress {
                selector: sel,
                scope,
                element: elem,
            };
            if unsafe { AudioObjectHasProperty(id, &addr) } != 0 {
                let _ = unsafe {
                    AudioObjectSetPropertyData(
                        id,
                        &addr,
                        0,
                        ptr::null(),
                        std::mem::size_of::<f32>() as u32,
                        &v as *const _ as *const c_void,
                    )
                };
                if sel == K_PROP_VIRTUAL_MAIN_VOLUME || elem == K_ELEMENT_MAIN {
                    break;
                }
            }
        }
    }

    pub fn set_device_mute(id: AudioObjectID, is_input: bool, muted: bool) {
        let scope = if is_input { K_SCOPE_INPUT } else { K_SCOPE_OUTPUT };
        let m: u32 = if muted { 1 } else { 0 };
        for elem in [K_ELEMENT_MAIN, 1, 2] {
            let addr = AudioObjectPropertyAddress {
                selector: K_PROP_MUTE,
                scope,
                element: elem,
            };
            if unsafe { AudioObjectHasProperty(id, &addr) } != 0 {
                let _ = unsafe {
                    AudioObjectSetPropertyData(
                        id,
                        &addr,
                        0,
                        ptr::null(),
                        std::mem::size_of::<u32>() as u32,
                        &m as *const _ as *const c_void,
                    )
                };
                if elem == K_ELEMENT_MAIN {
                    break;
                }
            }
        }
    }

    fn get_default_device_id(selector: u32) -> Option<AudioObjectID> {
        let addr = AudioObjectPropertyAddress {
            selector,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let mut id: AudioObjectID = 0;
        let mut size = std::mem::size_of::<AudioObjectID>() as u32;
        let st = unsafe {
            AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                &mut size,
                &mut id as *mut _ as *mut c_void,
            )
        };
        if st == 0 && id != 0 {
            Some(id)
        } else {
            None
        }
    }

    pub fn set_default_device(channel_id: &str, device_id: AudioObjectID) {
        let selector = match channel_id {
            "sys_output" => K_PROP_DEFAULT_OUTPUT,
            "sys_input" => K_PROP_DEFAULT_INPUT,
            "sys_effects" => K_PROP_DEFAULT_SYSTEM_OUTPUT,
            _ => return,
        };
        let addr = AudioObjectPropertyAddress {
            selector,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let _ = unsafe {
            AudioObjectSetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                std::mem::size_of::<AudioObjectID>() as u32,
                &device_id as *const _ as *const c_void,
            )
        };
    }

    pub fn default_device_names() -> (Option<String>, Option<String>, Option<String>) {
        let out = get_default_device_id(K_PROP_DEFAULT_OUTPUT).and_then(get_device_name);
        let inp = get_default_device_id(K_PROP_DEFAULT_INPUT).and_then(get_device_name);
        let sfx = get_default_device_id(K_PROP_DEFAULT_SYSTEM_OUTPUT).and_then(get_device_name);
        (out, inp, sfx)
    }

    pub fn enumerate_devices() -> Vec<AudioDeviceInfo> {
        let addr = AudioObjectPropertyAddress {
            selector: K_PROP_DEVICES,
            scope: K_SCOPE_GLOBAL,
            element: K_ELEMENT_MAIN,
        };
        let mut size: u32 = 0;
        let st = unsafe {
            AudioObjectGetPropertyDataSize(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                &mut size,
            )
        };
        if st != 0 || size == 0 {
            return vec![];
        }
        let count = (size as usize) / std::mem::size_of::<AudioObjectID>();
        let mut ids = vec![0u32; count];
        let st = unsafe {
            AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                &mut size,
                ids.as_mut_ptr() as *mut c_void,
            )
        };
        if st != 0 {
            return vec![];
        }

        let mut devices = Vec::new();
        for id in ids.into_iter().filter(|&id| !crate::audio_tap::is_own_aggregate(id)) {
            let Some(name) = get_device_name(id) else {
                continue;
            };
            let out_ch = count_channels(id, K_SCOPE_OUTPUT);
            let in_ch = count_channels(id, K_SCOPE_INPUT);
            if out_ch == 0 && in_ch == 0 {
                continue;
            }
            let is_input_only = out_ch == 0 && in_ch > 0;
            let (icon, is_airplay) = get_transport_icon(id, &name, is_input_only);
            let sample_rate = get_sample_rate(id);
            let available_sample_rates = get_available_sample_rates(id, sample_rate);
            let volume = get_device_volume(id, is_input_only);
            let muted = get_device_mute(id, is_input_only);
            let uid = get_cf_string(id, K_PROP_DEVICE_UID).unwrap_or_else(|| name.clone());
            let stereo_pair = get_u32s(id, K_PROP_STEREO_CHANNELS, K_SCOPE_OUTPUT)
                .filter(|v| v.len() == 2)
                .map(|v| (v[0], v[1]))
                .unwrap_or((1, 2.min(out_ch.max(1))));
            let balance = get_f32(id, K_PROP_VIRTUAL_MAIN_BALANCE, K_SCOPE_OUTPUT).filter(|_| out_ch > 1);
            let in_volume = if in_ch > 0 { get_device_volume(id, true) } else { 0.0 };
            // 'oink': the pid that took the device for itself, -1 when free.
            let hog_pid = get_u32s(id, u32::from_be_bytes(*b"oink"), K_SCOPE_GLOBAL).and_then(|v| v.first().copied()).map(|p| p as i32).filter(|&p| p > 0);
            devices.push(AudioDeviceInfo {
                id,
                name,
                icon,
                is_output: out_ch > 0,
                is_input: in_ch > 0,
                is_airplay,
                sample_rate,
                available_sample_rates,
                volume,
                muted,
                uid,
                out_channels: out_ch,
                in_channels: in_ch,
                in_volume,
                stereo_pair,
                balance,
                hog_pid,
            });
        }
        devices
    }

    /// Every app with CoreAudio process objects (macOS 14.2+), its objects grouped under the
    /// outermost .app (helpers included), and whether any of them is playing right now.
    pub fn audio_apps() -> Vec<AudioApp> {
        const K_PROP_PROCESS_LIST: u32 = u32::from_be_bytes(*b"prs#");
        const K_PROP_PROCESS_PID: u32 = u32::from_be_bytes(*b"ppid");
        const K_PROP_PROCESS_RUNNING_OUTPUT: u32 = u32::from_be_bytes(*b"piro");
        extern "C" {
            fn proc_pidpath(pid: i32, buf: *mut u8, size: u32) -> i32;
            // Private but stable libSystem call: the app an XPC helper (e.g. Safari's WebKit GPU process) plays for.
            fn responsibility_get_pid_responsible_for_pid(pid: i32) -> i32;
        }
        fn get_u32(obj: AudioObjectID, selector: u32) -> Option<u32> {
            let addr = AudioObjectPropertyAddress { selector, scope: K_SCOPE_GLOBAL, element: K_ELEMENT_MAIN };
            let mut v: u32 = 0;
            let mut size = 4u32;
            let st = unsafe {
                AudioObjectGetPropertyData(obj, &addr, 0, ptr::null(), &mut size, &mut v as *mut u32 as *mut c_void)
            };
            (st == 0).then_some(v)
        }

        let addr = AudioObjectPropertyAddress { selector: K_PROP_PROCESS_LIST, scope: K_SCOPE_GLOBAL, element: K_ELEMENT_MAIN };
        let mut size: u32 = 0;
        // Fails on macOS before 14.2, which has no process objects: show nothing.
        if unsafe { AudioObjectGetPropertyDataSize(K_AUDIO_OBJECT_SYSTEM_OBJECT, &addr, 0, ptr::null(), &mut size) } != 0 {
            return Vec::new();
        }
        let mut ids = vec![0u32; size as usize / 4];
        if unsafe {
            AudioObjectGetPropertyData(K_AUDIO_OBJECT_SYSTEM_OBJECT, &addr, 0, ptr::null(), &mut size, ids.as_mut_ptr() as *mut c_void)
        } != 0
        {
            return Vec::new();
        }
        ids.truncate(size as usize / 4);

        // Any running copy of this app (the menu bar instance plays the Monitor) is not "another app".
        let me = std::env::current_exe().ok().and_then(|p| app_name_from_path(&p.to_string_lossy()));
        let mut apps: Vec<AudioApp> = Vec::new();
        for id in ids {
            let playing = get_u32(id, K_PROP_PROCESS_RUNNING_OUTPUT) == Some(1);
            let Some(pid) = get_u32(id, K_PROP_PROCESS_PID).map(|p| p as i32) else { continue };
            if pid == std::process::id() as i32 {
                continue; // our own Monitor (its responsible app is the launching terminal)
            }
            let pid = match unsafe { responsibility_get_pid_responsible_for_pid(pid) } {
                r if r > 0 => r,
                _ => pid,
            };
            let mut buf = [0u8; 4096];
            let n = unsafe { proc_pidpath(pid, buf.as_mut_ptr(), buf.len() as u32) };
            if n <= 0 {
                continue;
            }
            let path = String::from_utf8_lossy(&buf[..n as usize]).into_owned();
            // Audio drivers and system daemons (other routers' drivers too) are not apps.
            if ["/Library/", "/System/Library/", "/usr/libexec/", "/usr/sbin/"].iter().any(|d| path.starts_with(d)) {
                continue;
            }
            if let Some(name) = app_name_from_path(&path) {
                if me.as_ref().is_some_and(|m| m.eq_ignore_ascii_case(&name)) {
                    continue;
                }
                match apps.iter_mut().find(|a| a.name == name) {
                    Some(a) => {
                        a.objects.push(id);
                        a.playing |= playing;
                    }
                    None => {
                        let bundle = path.find(".app/").map_or(path.clone(), |i| path[..i + 4].to_string());
                        apps.push(AudioApp { name, path: bundle, objects: vec![id], playing })
                    }
                }
            }
        }
        apps
    }

    pub fn discover_running_apps() -> Vec<String> {
        let output = std::process::Command::new("lsappinfo")
            .args(["list", "-only", "bundleIdentifier"])
            .output();
        let mut apps = Vec::new();
        if let Ok(out) = output {
            let s = String::from_utf8_lossy(&out.stdout);
            for line in s.lines() {
                if let Some(rest) = line.split('"').nth(1) {
                    if !rest.is_empty()
                        && !rest.contains("loginwindow")
                        && !rest.contains("Dock")
                        && !rest.contains("ControlCenter")
                        && !rest.contains("WindowManager")
                        && !apps.contains(&rest.to_string())
                    {
                        apps.push(rest.to_string());
                    }
                }
            }
        }
        apps.truncate(16);
        apps
    }
}

/// Optional real-time macOS AudioQueue synthesis + DSP monitor thread so users can audition
/// their 10-Band EQ, Volume Overdrive, Magic Boost, Headphone EQ, and Balance live!
#[cfg(target_os = "macos")]
mod mac_queue {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;

    type AudioQueueRef = *mut c_void;
    type AudioQueueBufferRef = *mut AudioQueueBuffer;
    type OSStatus = i32;

    const K_AUDIO_FORMAT_LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
    const K_AUDIO_FORMAT_FLAG_IS_FLOAT: u32 = 1 << 0;
    const K_AUDIO_FORMAT_FLAG_IS_PACKED: u32 = 1 << 3;

    #[repr(C)]
    struct AudioStreamBasicDescription {
        sample_rate: f64,
        format_id: u32,
        format_flags: u32,
        bytes_per_packet: u32,
        frames_per_packet: u32,
        bytes_per_frame: u32,
        channels_per_frame: u32,
        bits_per_channel: u32,
        reserved: u32,
    }

    #[repr(C)]
    struct AudioQueueBuffer {
        audio_data_bytes_capacity: u32,
        audio_data: *mut c_void,
        audio_data_byte_size: u32,
        user_data: *mut c_void,
        packet_description_capacity: u32,
        packet_descriptions: *mut c_void,
        packet_description_count: u32,
    }

    type AudioQueueOutputCallback =
        extern "C" fn(*mut c_void, AudioQueueRef, AudioQueueBufferRef);

    #[link(name = "AudioToolbox", kind = "framework")]
    extern "C" {
        fn AudioQueueNewOutput(
            in_format: *const AudioStreamBasicDescription,
            in_callback_proc: AudioQueueOutputCallback,
            in_user_data: *mut c_void,
            in_callback_run_loop: *mut c_void,
            in_callback_run_loop_mode: *const c_void,
            in_flags: u32,
            out_aq: *mut AudioQueueRef,
        ) -> OSStatus;

        fn AudioQueueAllocateBuffer(
            in_aq: AudioQueueRef,
            in_buffer_byte_size: u32,
            out_buffer: *mut AudioQueueBufferRef,
        ) -> OSStatus;

        fn AudioQueueEnqueueBuffer(
            in_aq: AudioQueueRef,
            in_buffer: AudioQueueBufferRef,
            in_num_packet_descs: u32,
            in_packet_descs: *const c_void,
        ) -> OSStatus;

        fn AudioQueueStart(in_aq: AudioQueueRef, in_start_time: *const c_void) -> OSStatus;
        fn AudioQueueStop(in_aq: AudioQueueRef, in_immediate: u8) -> OSStatus;
        fn AudioQueueDispose(in_aq: AudioQueueRef, in_immediate: u8) -> OSStatus;
    }

    struct CallbackContext {
        shared: Arc<Mutex<LiveMonitorState>>,
        chain: crate::dsp::EffectChain,
        phase: f64,
        rng_state: u32,
        pink_b: [f32; 3],
    }

    extern "C" fn output_callback(
        user_data: *mut c_void,
        aq: AudioQueueRef,
        buf_ref: AudioQueueBufferRef,
    ) {
        if user_data.is_null() || buf_ref.is_null() {
            return;
        }
        let ctx = unsafe { &mut *(user_data as *mut CallbackContext) };
        let params = {
            match ctx.shared.lock() {
                Ok(g) => g.params.clone(),
                Err(_) => return,
            }
        };

        let buf = unsafe { &mut *buf_ref };
        let frames = (buf.audio_data_bytes_capacity as usize) / 8; // 2ch * f32
        let samples =
            unsafe { std::slice::from_raw_parts_mut(buf.audio_data as *mut f32, frames * 2) };

        if !params.enabled || params.muted {
            samples.fill(0.0);
            buf.audio_data_byte_size = (frames * 8) as u32;
            if let Ok(mut g) = ctx.shared.lock() {
                g.live_peak_l = 0.0;
                g.live_peak_r = 0.0;
            }
            unsafe {
                AudioQueueEnqueueBuffer(aq, buf_ref, 0, ptr::null());
            }
            return;
        }

        ctx.chain.prepare(&params);

        let mut peak_l: f32 = 0.0;
        let mut peak_r: f32 = 0.0;
        let sr = DEFAULT_SAMPLE_RATE;

        for i in 0..frames {
            let t = ctx.phase / sr;
            ctx.phase += 1.0;

            let (mut l, mut r) = match params.tone_kind {
                MonitorToneKind::WarmChord => {
                    // Rich warm harmonic chord (C3 + G3 + E4 + B4) to easily hear EQ & Overdrive
                    let s1 = (2.0 * std::f64::consts::PI * 130.81 * t).sin() as f32;
                    let s2 = (2.0 * std::f64::consts::PI * 196.00 * t).sin() as f32;
                    let s3 = (2.0 * std::f64::consts::PI * 329.63 * t).sin() as f32;
                    let s4 = (2.0 * std::f64::consts::PI * 493.88 * t).sin() as f32;
                    let s5 = (2.0 * std::f64::consts::PI * 1046.50 * t).sin() as f32 * 0.25;
                    let env = 0.8 + 0.2 * (2.0 * std::f64::consts::PI * 0.5 * t).sin() as f32;
                    let base = (s1 * 0.35 + s2 * 0.25 + s3 * 0.20 + s4 * 0.14 + s5) * 0.28 * env;
                    (base, base * 0.96)
                }
                MonitorToneKind::PinkNoise => {
                    ctx.rng_state = ctx
                        .rng_state
                        .wrapping_mul(1664525)
                        .wrapping_add(1013904223);
                    let white = ((ctx.rng_state >> 9) as f32 / (1u32 << 23) as f32) * 2.0 - 1.0;
                    ctx.pink_b[0] = 0.99765 * ctx.pink_b[0] + white * 0.0990460;
                    ctx.pink_b[1] = 0.96300 * ctx.pink_b[1] + white * 0.2965164;
                    ctx.pink_b[2] = 0.57000 * ctx.pink_b[2] + white * 1.0526913;
                    let pink = (ctx.pink_b[0] + ctx.pink_b[1] + ctx.pink_b[2] + white * 0.1848) * 0.08;
                    (pink, pink)
                }
                MonitorToneKind::SineSweep => {
                    let cyc = (t % 4.0) / 4.0;
                    let freq = 60.0 * (200.0_f64).powf(cyc);
                    let s = (2.0 * std::f64::consts::PI * freq * t).sin() as f32 * 0.22;
                    (s, s)
                }
            };

            (l, r) = ctx.chain.process(l, r, &params);

            peak_l = peak_l.max(l.abs());
            peak_r = peak_r.max(r.abs());
            samples[i * 2] = l;
            samples[i * 2 + 1] = r;
        }

        buf.audio_data_byte_size = (frames * 8) as u32;
        if let Ok(mut g) = ctx.shared.lock() {
            g.live_peak_l = peak_l;
            g.live_peak_r = peak_r;
        }
        unsafe {
            AudioQueueEnqueueBuffer(aq, buf_ref, 0, ptr::null());
        }
    }

    pub struct AudioMonitorThread {
        aq: AudioQueueRef,
        ctx_ptr: *mut CallbackContext,
    }

    unsafe impl Send for AudioMonitorThread {}

    impl AudioMonitorThread {
        pub fn start(shared: Arc<Mutex<LiveMonitorState>>) -> Option<Self> {
            let desc = AudioStreamBasicDescription {
                sample_rate: DEFAULT_SAMPLE_RATE,
                format_id: K_AUDIO_FORMAT_LINEAR_PCM,
                format_flags: K_AUDIO_FORMAT_FLAG_IS_FLOAT | K_AUDIO_FORMAT_FLAG_IS_PACKED,
                bytes_per_packet: 8,
                frames_per_packet: 1,
                bytes_per_frame: 8,
                channels_per_frame: 2,
                bits_per_channel: 32,
                reserved: 0,
            };

            let ctx = Box::new(CallbackContext {
                shared,
                chain: crate::dsp::EffectChain::new(DEFAULT_SAMPLE_RATE),
                phase: 0.0,
                rng_state: 0x1234_5678,
                pink_b: [0.0; 3],
            });
            let ctx_ptr = Box::into_raw(ctx);

            let mut aq: AudioQueueRef = ptr::null_mut();
            let st = unsafe {
                AudioQueueNewOutput(
                    &desc,
                    output_callback,
                    ctx_ptr as *mut c_void,
                    ptr::null_mut(),
                    ptr::null(),
                    0,
                    &mut aq,
                )
            };
            if st != 0 || aq.is_null() {
                unsafe {
                    drop(Box::from_raw(ctx_ptr));
                }
                return None;
            }

            for _ in 0..3 {
                let mut buf: AudioQueueBufferRef = ptr::null_mut();
                if unsafe { AudioQueueAllocateBuffer(aq, 1024 * 8, &mut buf) } == 0 && !buf.is_null() {
                    output_callback(ctx_ptr as *mut c_void, aq, buf);
                }
            }
            let _ = unsafe { AudioQueueStart(aq, ptr::null()) };
            Some(Self { aq, ctx_ptr })
        }
    }

    impl Drop for AudioMonitorThread {
        fn drop(&mut self) {
            unsafe {
                AudioQueueStop(self.aq, 1);
                AudioQueueDispose(self.aq, 1);
                drop(Box::from_raw(self.ctx_ptr));
            }
        }
    }
}

/// The outermost `.app` in an executable path, so a helper inside Chrome.app counts as "Google Chrome".
/// Plain command-line tools (afplay, coreaudiod) use the executable name.
fn app_name_from_path(path: &str) -> Option<String> {
    if let Some(i) = path.find(".app/") {
        let before = &path[..i];
        return Some(before[before.rfind('/').map_or(0, |j| j + 1)..].to_string());
    }
    path.rsplit('/').next().filter(|s| !s.is_empty()).map(str::to_string)
}

#[cfg(test)]
mod app_name_tests {
    use super::app_name_from_path;

    #[test]
    fn outermost_app_wins() {
        let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper";
        assert_eq!(app_name_from_path(helper).as_deref(), Some("Google Chrome"));
        assert_eq!(app_name_from_path("/System/Applications/Music.app/Contents/MacOS/Music").as_deref(), Some("Music"));
        assert_eq!(app_name_from_path("/usr/bin/afplay").as_deref(), Some("afplay"));
    }
}
