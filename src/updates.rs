//! Software Update: asks GitHub Releases for a newer version. Only the request is sent: no usage data.
use crate::model::UpdateChannel;

/// The GitHub repository ("owner/name") that publishes SoundControl's releases (`scripts/release.sh`).
pub const REPO: Option<&str> = Some("JavierAnd0/SoundControl");

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateResult {
    UpToDate,
    Available { version: String, url: String },
    Failed(String),
}

/// Blocking: run it on a thread. Uses the system's curl, so no HTTP library is bundled.
pub fn check(channel: UpdateChannel) -> UpdateResult {
    let Some(repo) = REPO else { return UpdateResult::Failed("No release channel set".into()) };
    // /releases lists prereleases too; /releases/latest skips them.
    let url = match channel {
        UpdateChannel::Official => format!("https://api.github.com/repos/{repo}/releases/latest"),
        UpdateChannel::Test => format!("https://api.github.com/repos/{repo}/releases?per_page=1"),
    };
    let out = std::process::Command::new("curl")
        .args(["-sSL", "--max-time", "10", "-H", "Accept: application/vnd.github+json", "-A", "SoundControl", &url])
        .output();
    let body = match out {
        Ok(o) if o.status.success() => o.stdout,
        Ok(o) => return UpdateResult::Failed(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => return UpdateResult::Failed(e.to_string()),
    };
    let json: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => return UpdateResult::Failed(format!("unexpected reply: {e}")),
    };
    // An empty repo or one with no releases answers 404 "Not Found" (or an empty list).
    if json["message"].as_str().is_some_and(|m| m != "Not Found") {
        return UpdateResult::Failed(format!("GitHub: {}", json["message"].as_str().unwrap_or_default()));
    }
    let release = if json.is_array() { json.get(0).cloned().unwrap_or_default() } else { json };
    let (Some(tag), Some(page)) = (release["tag_name"].as_str(), release["html_url"].as_str()) else {
        return UpdateResult::Failed("no releases published yet".into());
    };
    if is_newer(tag, env!("CARGO_PKG_VERSION")) {
        UpdateResult::Available { version: tag.trim_start_matches('v').to_string(), url: page.to_string() }
    } else {
        UpdateResult::UpToDate
    }
}

/// "v1.2.10" > "1.2.9"; a prerelease ("1.3.0-beta.1") is older than its release ("1.3.0").
pub fn is_newer(tag: &str, current: &str) -> bool {
    let parse = |s: &str| {
        let s = s.trim().trim_start_matches('v');
        let (core, pre) = s.split_once('-').map_or((s, None), |(c, p)| (c, Some(p.to_string())));
        let nums: Vec<u64> = core.split('.').map(|n| n.parse().unwrap_or(0)).collect();
        (nums, pre)
    };
    let ((a, ap), (b, bp)) = (parse(tag), parse(current));
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    match (ap, bp) {
        (None, Some(_)) => true,
        (Some(x), Some(y)) => x > y,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn release_versions_compare() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("1.2.10", "1.2.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(is_newer("0.2.0", "0.2.0-beta.1"), "a release is newer than its prerelease");
        assert!(!is_newer("0.2.0-beta.1", "0.2.0"));
        assert!(is_newer("0.2.0-beta.2", "0.2.0-beta.1"));
    }
}
