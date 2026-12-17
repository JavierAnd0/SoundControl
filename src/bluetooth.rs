//! Paired Bluetooth audio devices (IOBluetooth) and the Bluetooth permission (CoreBluetooth).
//! The calls can block for seconds: run them off the UI thread.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::msg_send;
use objc2_foundation::{NSArray, NSString};

#[link(name = "IOBluetooth", kind = "framework")]
extern "C" {}
#[link(name = "CoreBluetooth", kind = "framework")]
extern "C" {}

#[derive(Clone, Debug, PartialEq)]
pub struct PairedDevice {
    pub name: String,
    pub address: String,
    pub connected: bool,
}

/// Bluetooth class of device "major" 0x04: audio/video (headphones, speakers).
const MAJOR_AUDIO: u32 = 0x04;

/// Paired audio devices, connected or not.
pub fn paired_audio_devices() -> Vec<PairedDevice> {
    let Some(cls) = AnyClass::get(c"IOBluetoothDevice") else { return vec![] };
    let list: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![cls, pairedDevices] };
    let Some(list) = list else { return vec![] };
    let mut out = Vec::new();
    for dev in list.iter() {
        let major: u32 = unsafe { msg_send![&*dev, deviceClassMajor] };
        if major != MAJOR_AUDIO {
            continue;
        }
        let name: Option<Retained<NSString>> = unsafe { msg_send![&*dev, name] };
        let address: Option<Retained<NSString>> = unsafe { msg_send![&*dev, addressString] };
        let connected: bool = unsafe { msg_send![&*dev, isConnected] };
        out.push(PairedDevice {
            name: name.map(|n| n.to_string()).unwrap_or_default(),
            address: address.map(|a| a.to_string()).unwrap_or_default(),
            connected,
        });
    }
    out
}

/// Connect a paired device by address. Blocking (up to the device's page timeout).
pub fn connect(address: &str) -> Result<(), String> {
    let cls = AnyClass::get(c"IOBluetoothDevice").ok_or("IOBluetooth unavailable")?;
    let addr = NSString::from_str(address);
    let dev: Option<Retained<AnyObject>> = unsafe { msg_send![cls, deviceWithAddressString: &*addr] };
    let dev = dev.ok_or("device not found")?;
    let status: i32 = unsafe { msg_send![&*dev, openConnection] };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("the device didn't answer (IOReturn {status:#x})"))
    }
}

/// CBManager.authorization: true once Bluetooth access is allowed; None while not asked yet.
pub fn permission() -> Option<bool> {
    let cls = AnyClass::get(c"CBManager")?;
    let auth: isize = unsafe { msg_send![cls, authorization] };
    match auth {
        0 => None,      // not determined
        3 => Some(true), // allowed always
        _ => Some(false),
    }
}

/// Shows macOS's Bluetooth prompt (creating a central manager asks for it the first time).
pub fn request_permission() {
    let Some(cls) = AnyClass::get(c"CBCentralManager") else { return };
    unsafe {
        let m: *mut AnyObject = msg_send![cls, alloc];
        let m: *mut AnyObject = msg_send![m, init];
        // Kept for the app's lifetime: releasing it right away can cancel the prompt.
        let _ = m;
    }
}
