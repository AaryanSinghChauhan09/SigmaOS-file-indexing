#![forbid(unsafe_code)]
//! SigmaOS-file-indexing — locate/mlocate database inspector.
//!
//! Detects mlocate/plocate backend, parses the binary db header
//! (magic + version), reports index freshness vs filesystem.

use std::path::Path;

/// Locate backend kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Mlocate,
    Plocate,
    None,
}

/// Locate db magic bytes: "mlocate" or similar.
pub const MAGIC_MLOCATE: &[u8] = b"mlocate";
pub const MAGIC_PLOCATE: &[u8] = b"plocate";

/// Detect backend via PATH probe.
pub fn detect_backend() -> Backend {
    for (tool, b) in [("locate", Backend::Mlocate), ("plocate", Backend::Plocate)] {
        if std::process::Command::new(tool)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return b;
        }
    }
    Backend::None
}

/// Standard db paths per backend.
pub fn db_paths(b: Backend) -> Vec<&'static str> {
    match b {
        Backend::Mlocate => vec![
            "/var/lib/mlocate/mlocate.db",
            "/var/cache/plocate/plocate.db",
        ],
        Backend::Plocate => vec![
            "/var/lib/plocate/plocate.db",
            "/var/cache/plocate/plocate.db",
        ],
        Backend::None => vec![],
    }
}

/// Parse db header: magic + version fields (simplified).
/// Returns (magic_name, version_string) if recognized.
pub fn parse_header(data: &[u8]) -> Option<(String, String)> {
    let magic = if data.starts_with(MAGIC_MLOCATE) {
        "mlocate"
    } else if data.starts_with(MAGIC_PLOCATE) {
        "plocate"
    } else {
        return None;
    };
    // mlocate header: magic then version string like "locate db version ..."
    let text = String::from_utf8_lossy(&data[..data.len().min(256)]);
    let version = text
        .lines()
        .find(|l| l.contains("version") || l.contains("VERSION"))
        .map(|l| l.trim().to_string())
        .unwrap_or_else(|| "unknown".into());
    Some((magic.to_string(), version))
}

/// Index freshness: db mtime vs oldest dir mtime heuristic.
/// Returns age in seconds of the db file.
pub fn db_age_secs(path: &Path) -> Option<u64> {
    let md = std::fs::metadata(path).ok()?;
    let mtime = md.modified().ok()?;
    let age = std::time::SystemTime::now().duration_since(mtime).ok()?;
    Some(age.as_secs())
}

/// Run `locate <pattern>` backend.
pub fn locate(pattern: &str) -> Result<String, String> {
    for tool in ["locate", "plocate"] {
        let out = std::process::Command::new(tool).arg(pattern).output();
        if let Ok(o) = out {
            if o.status.success() {
                return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
            }
        }
    }
    Err("no locate backend available".into())
}

/// updatedb dry-run plan.
pub fn updatedb_argv() -> Vec<String> {
    vec!["updatedb".into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_parse() {
        let d = b"mlocate\0\0version 2.0 data\nrest";
        let (m, v) = parse_header(d).unwrap();
        assert_eq!(m, "mlocate");
        assert!(v.contains("version"));
        assert!(parse_header(b"garbage").is_none());
    }

    #[test]
    fn db_paths_cover_both() {
        assert!(!db_paths(Backend::Mlocate).is_empty());
        assert!(!db_paths(Backend::Plocate).is_empty());
        assert!(db_paths(Backend::None).is_empty());
    }

    #[test]
    fn db_age_missing_file() {
        assert!(db_age_secs(Path::new("/nonexistent.db")).is_none());
    }
}
