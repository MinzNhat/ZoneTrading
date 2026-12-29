// Included by the build scripts of the Windows programs: their icon and the words Windows shows
// for them (name, maker, version), compiled with the resource compiler of the Windows SDK. Without
// that compiler the program is built as before, only plain; nothing else depends on it.

use std::{env, fs, path::PathBuf, process::Command};

fn resource_compiler() -> Option<PathBuf> {
    if let Some(chosen) = env::var_os("RC") {
        return Some(PathBuf::from(chosen));
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(&kits)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join(r"x64\rc.exe").is_file())
        .collect();
    versions.sort();
    Some(versions.pop()?.join(r"x64\rc.exe"))
}

fn quoted(text: &str) -> String {
    text.replace('"', "\"\"")
}

/// Compiles and links the Windows icon and version resource when building with MSVC.
pub fn windows_resource(product: &str, description: &str, icon: &str) {
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-env-changed=RC");
    let windows = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !windows || !msvc {
        return;
    }
    let Some(compiler) = resource_compiler() else {
        println!("cargo:warning=No Windows resource compiler: the program has no icon.");
        return;
    };
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let mut parts: Vec<u16> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    let numbers = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("set by Cargo");
    let icon = PathBuf::from(manifest).join(icon);
    let icon = icon.display().to_string().replace('\\', "\\\\");
    let year = "2026";
    let script = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "ZoneTrading"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{product}"
      VALUE "LegalCopyright", "(c) {year} ZoneTrading"
      VALUE "ProductName", "{product}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#,
        description = quoted(description),
        product = quoted(product),
    );
    let out = PathBuf::from(env::var("OUT_DIR").expect("set by Cargo"));
    let source = out.join("program.rc");
    let compiled = out.join("program.res");
    fs::write(&source, script).expect("the build folder can be written");
    let done = Command::new(&compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&compiled)
        .arg(&source)
        .status();
    match done {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", compiled.display());
        }
        _ => println!("cargo:warning=The Windows resources failed: the program has no icon."),
    }
}
