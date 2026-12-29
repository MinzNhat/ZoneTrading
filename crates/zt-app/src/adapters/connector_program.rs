//! The connector program that the Windows app carries beside itself.
use std::path::PathBuf;

fn path() -> Option<PathBuf> {
    if !cfg!(target_os = "windows") {
        return None;
    }
    let program = std::env::current_exe().ok()?;
    let connector = program
        .parent()?
        .join("connector")
        .join("zonetrading-connector.exe");
    connector.is_file().then_some(connector)
}

pub fn is_here() -> bool {
    path().is_some()
}

/// Opens its window with the code filled in. A computer that is connected already shows its
/// state instead. The code is passed unseen by other programs, not on the command line.
pub fn open(code: Option<&str>, language: &str) -> bool {
    path().is_some_and(|program| {
        let mut command = std::process::Command::new(program);
        if let Some(code) = code {
            command.env("ZONETRADING_CONNECTOR_CODE", code);
        }
        command
            .env("ZONETRADING_CONNECTOR_LANGUAGE", language)
            .spawn()
            .is_ok()
    })
}
