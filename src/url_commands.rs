//! `soundcontrol://` links, so the Shortcuts app ("Open URLs"), Terminal (`open`), Raycast or
//! Alfred can drive SoundControl:
//!
//! - `soundcontrol://volume?app=Music&value=50` (percent; `change=-10` for a step instead)
//! - `soundcontrol://mute?app=Output&state=on|off|toggle` (toggle when `state` is left out)
//! - `soundcontrol://boost?app=Safari&state=on`
//! - `soundcontrol://output?device=AirPods` and `soundcontrol://input?device=…` (name or nickname)
//! - `soundcontrol://scene?name=Work` (old form: `quickconfig?name=`)
//!
//! `app` is a row: Output, Input, Sound Effects, or an application's name. Names ignore case.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Switch {
    On,
    Off,
    Toggle,
}

impl Switch {
    pub fn apply(self, now: bool) -> bool {
        match self {
            Switch::On => true,
            Switch::Off => false,
            Switch::Toggle => !now,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UrlCommand {
    /// `value` sets (0–1 and above with Overdrive), `change` adds; both as fractions.
    Volume { row: String, value: Option<f32>, change: Option<f32> },
    Mute { row: String, state: Switch },
    Boost { row: String, state: Switch },
    Device { input: bool, name: String },
    QuickConfig { name: String },
}

/// `%XX` and `+` decoding for query values.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse(url: &str) -> Result<UrlCommand, String> {
    let rest = url
        .strip_prefix("soundcontrol://")
        .or_else(|| url.strip_prefix("soundcontrol:"))
        .ok_or_else(|| format!("not a soundcontrol:// link: {url}"))?;
    let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
    let action = action.trim_end_matches('/').to_lowercase();
    let pairs: Vec<(String, String)> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (decode(k).to_lowercase(), decode(v))
        })
        .collect();
    let get = |k: &str| pairs.iter().find(|(key, _)| key == k).map(|(_, v)| v.trim().to_string());
    let need = |k: &str| get(k).filter(|v| !v.is_empty()).ok_or_else(|| format!("{action}: missing {k}="));
    let pct = |k: &str| -> Result<Option<f32>, String> {
        match get(k) {
            None => Ok(None),
            Some(v) => v.trim_end_matches('%').parse::<f32>().map(|n| Some(n / 100.0)).map_err(|_| format!("{k}={v} is not a number")),
        }
    };
    let state = || -> Result<Switch, String> {
        match get("state").map(|s| s.to_lowercase()).as_deref() {
            None | Some("toggle") => Ok(Switch::Toggle),
            Some("on" | "true" | "1") => Ok(Switch::On),
            Some("off" | "false" | "0") => Ok(Switch::Off),
            Some(v) => Err(format!("state={v}: use on, off or toggle")),
        }
    };
    match action.as_str() {
        "volume" => {
            let (value, change) = (pct("value")?, pct("change")?);
            if value.is_none() && change.is_none() {
                return Err("volume: give value= or change=".into());
            }
            Ok(UrlCommand::Volume { row: need("app")?, value, change })
        }
        "mute" => Ok(UrlCommand::Mute { row: need("app")?, state: state()? }),
        "boost" => Ok(UrlCommand::Boost { row: need("app")?, state: state()? }),
        "output" | "input" => Ok(UrlCommand::Device { input: action == "input", name: need("device")? }),
        "scene" | "quickconfig" => Ok(UrlCommand::QuickConfig { name: need("name")? }),
        _ => Err(format!("unknown action: {action}")),
    }
}

/// Links macOS delivered and the UI hasn't applied yet.
pub static PENDING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

static CTX: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

/// Wake the UI when a link arrives (before this, links wait in `PENDING` for the first frame).
pub fn wake(ctx: egui::Context) {
    let _ = CTX.set(ctx);
    ctx_repaint();
}

fn ctx_repaint() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

/// Receive `soundcontrol://` links from macOS (kAEGetURL Apple events) into `PENDING`. Call it
/// before the app finishes launching, or the link that launched it is lost.
#[cfg(target_os = "macos")]
pub fn listen() {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{class, define_class, msg_send, sel, AllocAnyThread};
    use objc2_foundation::NSString;

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "SoundControlURLHandler"]
        struct Handler;

        impl Handler {
            #[unsafe(method(handleURL:withReplyEvent:))]
            fn handle_url(&self, event: &AnyObject, _reply: &AnyObject) {
                let key = u32::from_be_bytes(*b"----"); // keyDirectObject
                let desc: Option<Retained<AnyObject>> = unsafe { msg_send![event, paramDescriptorForKeyword: key] };
                let url: Option<Retained<NSString>> = desc.and_then(|d| unsafe { msg_send![&*d, stringValue] });
                if let Some(u) = url {
                    PENDING.lock().unwrap().push(u.to_string());
                    ctx_repaint();
                }
            }
        }
    );

    let handler: Retained<Handler> = unsafe { msg_send![Handler::alloc(), init] };
    let gurl = u32::from_be_bytes(*b"GURL");
    unsafe {
        let mgr: *mut AnyObject = msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let _: () = msg_send![mgr, setEventHandler: &*handler, andSelector: sel!(handleURL:withReplyEvent:), forEventClass: gurl, andEventID: gurl];
    }
    std::mem::forget(handler); // the event manager doesn't retain its handler; it lives for the app's life
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_parse_into_commands() {
        assert_eq!(
            parse("soundcontrol://volume?app=Music&value=50").unwrap(),
            UrlCommand::Volume { row: "Music".into(), value: Some(0.5), change: None }
        );
        assert_eq!(
            parse("soundcontrol://volume?app=Google%20Chrome&change=-10").unwrap(),
            UrlCommand::Volume { row: "Google Chrome".into(), value: None, change: Some(-0.1) }
        );
        assert_eq!(parse("soundcontrol://mute?app=Output").unwrap(), UrlCommand::Mute { row: "Output".into(), state: Switch::Toggle });
        assert_eq!(parse("soundcontrol://boost/?app=Sound+Effects&state=ON").unwrap(), UrlCommand::Boost { row: "Sound Effects".into(), state: Switch::On });
        assert_eq!(parse("soundcontrol://output?device=AirPods%20Pro").unwrap(), UrlCommand::Device { input: false, name: "AirPods Pro".into() });
        assert_eq!(parse("soundcontrol://quickconfig?name=Work").unwrap(), UrlCommand::QuickConfig { name: "Work".into() });
        assert_eq!(parse("soundcontrol://scene?name=Work").unwrap(), UrlCommand::QuickConfig { name: "Work".into() });
        // Mistakes come back as a reason, never a guess.
        assert!(parse("soundcontrol://volume?app=Music").is_err());
        assert!(parse("soundcontrol://volume?app=Music&value=loud").is_err());
        assert!(parse("soundcontrol://mute?state=on").is_err());
        assert!(parse("soundcontrol://mute?app=Music&state=maybe").is_err());
        assert!(parse("soundcontrol://explode").is_err());
        assert!(parse("https://example.com").is_err());
        assert_eq!(decode("50%"), "50%");
        assert_eq!(decode("%C3%A9t%C3%A9"), "été");
    }
}
