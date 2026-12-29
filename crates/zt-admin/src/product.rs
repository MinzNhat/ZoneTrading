//! One program, two products: the host's admin, and the connector a user runs beside their own
//! MT5. The connector is the same file under its own name.
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Product {
    #[default]
    Admin,
    Connector,
}

const CODE_FILE: &str = "code.txt";
pub const CODE_ENV: &str = "ZONETRADING_CONNECTOR_CODE";
pub const LANGUAGE_ENV: &str = "ZONETRADING_CONNECTOR_LANGUAGE";

impl Product {
    pub fn current() -> Self {
        let program = std::env::current_exe().unwrap_or_default();
        let name = program.file_stem().unwrap_or_default().to_string_lossy();
        if name == "zonetrading-connector" || std::env::var_os("ZT_ADMIN_MEMBER").is_some() {
            Self::Connector
        } else {
            Self::Admin
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Admin => "ZoneTrading Admin",
            Self::Connector => "ZoneTrading Connector",
        }
    }
}

/// The host this copy was downloaded from, written by Setup beside the trade app.
pub fn host_address() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    let places = [Some(folder), folder.parent()];
    let text = places
        .into_iter()
        .flatten()
        .find_map(|folder| std::fs::read_to_string(folder.join("host.txt")).ok())?;
    let line = text.trim_start_matches('\u{feff}').lines().next()?.trim();
    line.starts_with("http").then(|| line.to_string())
}

/// The language chosen in Setup, written to `lang.txt` beside the executable.
pub fn installed_language() -> Option<&'static str> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    language_in_dir(folder)
}

fn language_in_dir(folder: &Path) -> Option<&'static str> {
    let places = [Some(folder), folder.parent()];
    let text = places
        .into_iter()
        .flatten()
        .find_map(|dir| std::fs::read_to_string(dir.join("lang.txt")).ok())?;
    match text
        .trim_start_matches('\u{feff}')
        .lines()
        .next()?
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "en" => Some("en"),
        "vi" => Some("vi"),
        _ => None,
    }
}

/// A second start hands its code to the one that runs already. Codes work once, for minutes.
pub fn leave_code(data: &Path, code: &str) {
    let left =
        std::fs::create_dir_all(data).and_then(|()| std::fs::write(data.join(CODE_FILE), code));
    if left.is_err() {
        makepad_widgets::log!("The code could not be handed over");
    }
}

pub fn take_code(data: &Path) -> Option<String> {
    let path = data.join(CODE_FILE);
    let code = std::fs::read_to_string(&path).ok()?;
    std::fs::remove_file(path).ok()?;
    Some(code).filter(|code| !code.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::language_in_dir;
    use std::fs;

    #[test]
    fn reads_installed_language_from_dir_or_parent() {
        let base = std::env::temp_dir().join(format!("zt-admin-lang-{}", std::process::id()));
        let child = base.join("connector");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&child).expect("create temp dirs");

        assert_eq!(language_in_dir(&child), None);

        fs::write(base.join("lang.txt"), "\u{feff}EN\r\n").expect("write parent lang.txt");
        assert_eq!(language_in_dir(&base), Some("en"));
        assert_eq!(language_in_dir(&child), Some("en"));

        fs::write(child.join("lang.txt"), "vi\n").expect("write child lang.txt");
        assert_eq!(language_in_dir(&child), Some("vi"));

        fs::write(child.join("lang.txt"), "fr\n").expect("write unknown lang");
        assert_eq!(language_in_dir(&child), None);

        let _ = fs::remove_dir_all(&base);
    }
}
