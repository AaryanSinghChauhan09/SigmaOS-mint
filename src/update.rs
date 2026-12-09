//! Linux Mint update-manager model: apt source parsing,
//! package upgrade candidates, and refresh/upgrade workflow.
//! Debian/apt-inspired, Mint-flavored (mintUpdate/mintupgrade).
#![forbid(unsafe_code)]
use std::collections::BTreeMap;

/// A package's update state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PkgState {
    /// Not installed.
    NotInstalled,
    /// Installed, no upgrade.
    Installed,
    /// Upgrade candidate available.
    Upgradable,
    /// Held back by pin/hold.
    Held,
    /// Newly installable (not installed but in sources).
    Available,
}

/// One package entry in the update list.
#[derive(Debug, Clone)]
pub struct PkgEntry {
    pub name: String,
    pub installed_version: Option<String>,
    pub candidate_version: Option<String>,
    pub state: PkgState,
    /// Origin (repo) e.g. "mint", "ubuntu", "debian".
    pub origin: String,
    /// Whether user marked it for update in mintUpdate.
    pub selected: bool,
    /// Whether it's a security update.
    pub security: bool,
}

/// An apt source line (deb/deb-src).
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLine {
    /// "deb" or "deb-src".
    pub kind: String,
    pub uri: String,
    pub suite: String,
    /// Components (main, restricted, universe, multiverse).
    pub components: Vec<String>,
    /// Options like [arch=amd64 signed-by=...]
    pub options: Vec<String>,
}

/// Parse an apt sources.list line (single-line form; ignores comments).
pub fn parse_source_line(line: &str) -> Option<SourceLine> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    // strip trailing [options]
    let (body, opts) = if let Some(br) = line.find('[') {
        if line.ends_with(']') {
            (&line[..br], line[br + 1..line.len() - 1].to_string())
        } else {
            (line, String::new())
        }
    } else {
        (line, String::new())
    };
    let toks: Vec<&str> = body.split_whitespace().collect();
    if toks.len() < 3 {
        return None;
    }
    let kind = toks[0].to_string();
    if kind != "deb" && kind != "deb-src" && !kind.starts_with("deb ") {
        return None;
    }
    let uri = toks[1].to_string();
    let suite = toks[2].to_string();
    let components = toks[3..].iter().map(|s| s.to_string()).collect();
    let options = if opts.is_empty() {
        Vec::new()
    } else {
        opts.split_whitespace().map(|s| s.to_string()).collect()
    };
    Some(SourceLine {
        kind,
        uri,
        suite,
        components,
        options,
    })
}

/// Parse a whole sources file.
pub fn parse_sources(text: &str) -> Vec<SourceLine> {
    text.lines().filter_map(parse_source_line).collect()
}

/// Parse `apt list --upgradable` output:
/// `name/suite version arch [origin]` lines.
pub fn parse_upgradable(text: &str) -> Vec<PkgEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("Listing") {
            continue;
        }
        // format: "pkg/suite old new arch [origin]" or "pkg/suite arch [origin]"
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let name_suite = parts[0];
        let name = name_suite
            .split('/')
            .next()
            .unwrap_or(name_suite)
            .to_string();
        // find version-looking token
        let mut versions = parts[1..].iter().filter(|p| {
            p.chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
        });
        let _old = versions.next();
        let new = versions.next().map(|s| s.to_string());
        let origin = parts
            .iter()
            .rev()
            .find(|p| p.starts_with('[') && p.ends_with(']'))
            .map(|s| s.trim_matches(|c| c == '[' || c == ']').to_string())
            .unwrap_or_else(|| "unknown".into());
        out.push(PkgEntry {
            name,
            installed_version: None,
            candidate_version: new,
            state: PkgState::Upgradable,
            security: origin.contains("security") || origin.contains("-security"),
            origin,
            selected: false,
        });
    }
    out
}

/// Update manager workflow: which packages to upgrade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    /// Refresh package lists only.
    Refresh,
    /// Apply selected upgrades.
    UpgradeSelected,
    /// Apply all upgradable.
    UpgradeAll,
    /// Simulate (apt-get -s).
    Simulate,
}

/// Build the apt-get argv for an action + selected packages.
pub fn apt_argv(action: UpdateAction, pkgs: &[&str], simulate: bool) -> Vec<String> {
    let mut v = Vec::new();
    match action {
        UpdateAction::Refresh => {
            v.push("apt-get".into());
            v.push("update".into());
        }
        UpdateAction::UpgradeSelected | UpdateAction::UpgradeAll => {
            v.push("apt-get".into());
            if simulate {
                v.push("-s".into());
            }
            v.push("install".into());
            v.push("-y".into());
            if action == UpdateAction::UpgradeAll {
                v.push("--only-upgrade".into());
            }
            for p in pkgs {
                v.push(p.to_string());
            }
        }
        UpdateAction::Simulate => {
            v.push("apt-get".into());
            v.push("-s".into());
            v.push("install".into());
            for p in pkgs {
                v.push(p.to_string());
            }
        }
    }
    v
}

/// Select all upgradable packages (respecting holds).
pub fn select_upgradable(entries: &mut [PkgEntry]) -> usize {
    let mut n = 0;
    for e in entries.iter_mut() {
        if e.state == PkgState::Upgradable {
            e.selected = true;
            n += 1;
        }
    }
    n
}

/// Summary counts by state.
pub fn summarize(entries: &[PkgEntry]) -> BTreeMap<PkgState, usize> {
    let mut m = BTreeMap::new();
    for e in entries {
        *m.entry(e.state).or_insert(0) += 1;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_source_lines() {
        let text = "# comment\ndeb http://archive.ubuntu.com/ubuntu noble main restricted universe\ndeb-src http://x/y sid contrib non-free [arch=amd64]\n";
        let srcs = parse_sources(text);
        assert_eq!(srcs.len(), 2);
        assert_eq!(srcs[0].kind, "deb");
        assert_eq!(srcs[0].suite, "noble");
        assert_eq!(srcs[0].components, vec!["main", "restricted", "universe"]);
        assert_eq!(srcs[1].options, vec!["arch=amd64"]);
    }

    #[test]
    fn parses_upgradable() {
        let text = "Listing...\nfirefox/noble-updates 1:128.0-1 1:129.0-1 amd64 [Ubuntu:mojom/129.0-1]\nlinux-image-generic/noble-updates 6.8.0-31 6.8.0-35 amd64 [Ubuntu:linux/6.8.0-35]\n";
        let pkgs = parse_upgradable(text);
        assert_eq!(pkgs.len(), 2);
        assert_eq!(pkgs[0].name, "firefox");
        assert_eq!(pkgs[0].candidate_version.as_deref(), Some("1:129.0-1"));
        assert!(pkgs[0].security == false);
    }

    #[test]
    fn builds_apt_argv() {
        let v = apt_argv(UpdateAction::UpgradeSelected, &["firefox"], false);
        assert_eq!(v, vec!["apt-get", "install", "-y", "firefox"]);
        let v2 = apt_argv(UpdateAction::UpgradeAll, &[], true);
        assert!(v2.contains(&"--only-upgrade".to_string()));
        assert!(v2.contains(&"-s".to_string()));
    }

    #[test]
    fn select_and_summarize() {
        let mut pkgs = vec![
            PkgEntry {
                name: "a".into(),
                installed_version: Some("1".into()),
                candidate_version: Some("2".into()),
                state: PkgState::Upgradable,
                origin: "x".into(),
                selected: false,
                security: false,
            },
            PkgEntry {
                name: "b".into(),
                installed_version: Some("1".into()),
                candidate_version: None,
                state: PkgState::Installed,
                origin: "x".into(),
                selected: false,
                security: false,
            },
        ];
        assert_eq!(select_upgradable(&mut pkgs), 1);
        assert!(pkgs[0].selected);
        assert_eq!(summarize(&pkgs)[&PkgState::Upgradable], 1);
    }
}
