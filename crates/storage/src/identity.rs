//! Application identity: many processes (chrome.exe x 20) map to one row,
//! keyed by the lower-cased image path. Same exe name in different folders
//! (e.g. two Python installs) stays separate on purpose.

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AppIdentity {
    pub identity_key: String,
    pub exe_name: String,
    pub exe_path: Option<String>,
    pub display_name: String,
    pub is_tunnel: bool,
}

impl AppIdentity {
    pub const UNRESOLVED: &'static str = "unresolved";

    /// From a full image path; `None` => protected/exited process.
    pub fn from_image_path(path: Option<&str>, is_tunnel: bool) -> Self {
        match path {
            Some(p) if !p.is_empty() => {
                let exe = p.rsplit(['\\', '/']).next().unwrap_or(p).to_string();
                let stem = exe
                    .strip_suffix(".exe")
                    .or_else(|| exe.strip_suffix(".EXE"))
                    .unwrap_or(&exe);
                Self {
                    identity_key: p.to_lowercase(),
                    display_name: stem.to_string(),
                    exe_name: exe.clone(),
                    exe_path: Some(p.to_string()),
                    is_tunnel,
                }
            }
            _ => Self::unresolved(),
        }
    }

    /// Bucket for traffic/connections whose process could not be identified
    /// (PID 0 TIME_WAIT rows, processes that exited, protected services).
    pub fn unresolved() -> Self {
        Self {
            identity_key: Self::UNRESOLVED.into(),
            exe_name: String::new(),
            exe_path: None,
            display_name: "Unresolved process".into(),
            is_tunnel: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_path_case_insensitively() {
        let a = AppIdentity::from_image_path(
            Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            false,
        );
        let b = AppIdentity::from_image_path(
            Some(r"c:\program files\google\chrome\application\CHROME.EXE"),
            false,
        );
        assert_eq!(a.identity_key, b.identity_key);
        assert_eq!(a.display_name, "chrome");
        assert_eq!(b.display_name, "CHROME");
    }

    #[test]
    fn missing_path_is_unresolved() {
        assert_eq!(
            AppIdentity::from_image_path(None, false).identity_key,
            "unresolved"
        );
        assert_eq!(
            AppIdentity::from_image_path(Some(""), false).identity_key,
            "unresolved"
        );
    }
}
