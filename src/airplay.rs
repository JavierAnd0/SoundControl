//! AirPlay receivers: found with Bonjour (`dns-sd`, which needs Local Network access) and connected
//! through Control Center's Sound menu (macOS has no public API; needs Accessibility).
//! Blocking calls: run them off the UI thread.
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const std::ffi::c_void) -> u8;
}

pub fn accessibility_allowed() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Shows macOS's "allow Accessibility" prompt (once; afterwards it opens nothing).
pub fn request_accessibility() {
    use objc2_foundation::{NSDictionary, NSNumber, NSString};
    let key = NSString::from_str("AXTrustedCheckOptionPrompt");
    let yes = NSNumber::new_bool(true);
    let dict = NSDictionary::from_retained_objects(&[&*key], &[yes]);
    unsafe { AXIsProcessTrustedWithOptions(objc2::rc::Retained::as_ptr(&dict) as *const _) };
}

/// Receiver names seen on the network within `wait`.
pub fn discover(wait: Duration) -> Vec<String> {
    let Ok(mut child) = Command::new("dns-sd").args(["-B", "_airplay._tcp", "local."]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return vec![];
    };
    let stdout = child.stdout.take();
    let deadline = Instant::now() + wait;
    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(out) = stdout {
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let mut names = Vec::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(line) => {
                if let Some(name) = parse_browse_line(&line) {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    // This Mac is an AirPlay receiver too; it can't play to itself.
    let me = Command::new("scutil").args(["--get", "ComputerName"]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    names.retain(|n| Some(n) != me.as_ref());
    names
}

/// `dns-sd -B` line: "12:00:01.000  Add  3  14 local.  _airplay._tcp.  Living Room TV" → the name.
pub fn parse_browse_line(line: &str) -> Option<String> {
    let mut it = line.split_whitespace();
    let (_time, op) = (it.next()?, it.next()?);
    if op != "Add" {
        return None;
    }
    let rest: Vec<&str> = it.collect();
    let at = rest.iter().position(|w| w.starts_with("_airplay._tcp"))?;
    let name = rest[at + 1..].join(" ");
    (!name.is_empty()).then_some(name)
}

/// Pick `name` in Control Center's Sound menu. shortcut: UI scripting of Control Center, which
/// changes between macOS versions; replace it if Apple ever offers an AirPlay routing API.
pub fn connect(name: &str) -> Result<(), String> {
    if !accessibility_allowed() {
        return Err("SoundControl needs Accessibility access to pick AirPlay devices".into());
    }
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        r#"tell application "System Events" to tell process "ControlCenter"
    set soundItem to first menu bar item of menu bar 1 whose description contains "Sound"
    click soundItem
    delay 0.6
    set targets to (every checkbox of entire contents of window 1 whose (description contains "{escaped}" or name contains "{escaped}"))
    if (count of targets) is 0 then
        key code 53
        error "not in the Sound menu"
    end if
    click item 1 of targets
    delay 0.3
    key code 53
end tell"#
    );
    let out = Command::new("osascript").arg("-e").arg(script).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn browse_lines_give_receiver_names() {
        let p = super::parse_browse_line;
        assert_eq!(p("12:00:01.123  Add        3  14 local.               _airplay._tcp.       Living Room TV").as_deref(), Some("Living Room TV"));
        assert_eq!(p("12:00:02.000  Rmv        0  14 local.               _airplay._tcp.       Living Room TV"), None);
        assert_eq!(p("Browsing for _airplay._tcp.local."), None);
        assert_eq!(p("Timestamp     A/R    Flags  if Domain               Service Type         Instance Name"), None);
    }
}
