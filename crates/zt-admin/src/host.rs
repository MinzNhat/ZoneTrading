//! Starts Core beside this app and asks it for things. One request is one line of JSON over a
//! connection on this machine only; the token is made for this run.
use crate::product::{host_address, Product};
use makepad_widgets::{ToUIReceiver, ToUISender};
use serde_json::{json, Value};
use std::{
    collections::hash_map::RandomState,
    fs::File,
    hash::{BuildHasher, Hasher},
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(40);
/// Core needs a few seconds; a cold disk or a virus scan a few more.
const START_WAIT: Duration = Duration::from_secs(90);
const EXIT_RESTART: i32 = 23;
const EXIT_NO_CHANNEL: i32 = 24;
/// Tells another start which process has the window.
const PROCESS_FILE: &str = "admin.pid";
const MAX_ANSWER: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostState {
    #[default]
    Starting,
    Ready,
    /// Another copy of this app already runs this host.
    Taken,
    /// The Core program is not where it should be.
    Missing,
    Ended,
}

/// What Core said, or the key of the reason it did not.
pub type Reply = Result<Value, Problem>;

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub key: String,
    pub values: Value,
}

impl Problem {
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_string(),
            values: Value::Null,
        }
    }
}

pub struct Answer {
    pub method: &'static str,
    pub params: Value,
    pub reply: Reply,
}

#[derive(Default)]
pub struct Host {
    state: HostState,
    child: Option<Child>,
    address: Option<(u16, String)>,
    began: Option<Instant>,
    /// Held while this app runs the host's data.
    lock: Option<File>,
    answers: ToUIReceiver<Answer>,
}

impl Host {
    pub fn state(&self) -> HostState {
        self.state
    }

    pub fn data_dir() -> PathBuf {
        if let Some(chosen) = std::env::var_os("ZT_ADMIN_DATA") {
            return chosen.into();
        }
        let base = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
        base.join(Product::current().name())
    }

    /// The process whose window is open already, when this start came second.
    pub fn running() -> Option<u32> {
        let text = std::fs::read_to_string(Self::data_dir().join(PROCESS_FILE)).ok()?;
        text.trim().parse().ok()
    }

    pub fn start(&mut self) {
        let data = Self::data_dir();
        if self.lock.is_none() {
            let file =
                std::fs::create_dir_all(&data).and_then(|()| File::create(data.join("admin.lock")));
            match file {
                Ok(file) if file.try_lock().is_ok() => {
                    self.lock = Some(file);
                    let own = std::process::id().to_string();
                    if std::fs::write(data.join(PROCESS_FILE), own).is_err() {
                        makepad_widgets::log!("Another start will not find this window");
                    }
                }
                _ => return self.state = HostState::Taken,
            }
        }
        let Some((port, mut command)) = free_port().zip(program()) else {
            return self.state = HostState::Missing;
        };
        let token = token();
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy().to_uppercase();
            if text.starts_with("ZONETRADING_") || text.starts_with("OPENCHARTS_") {
                command.env_remove(name);
            }
        }
        command
            .arg("--service")
            .arg("--data-dir")
            .arg(&data)
            .env("ZONETRADING_HOST_RPC", format!("{port}:{token}"))
            .env("ZONETRADING_ADMIN_PID", std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let parts = parts();
        if parts.join("web/index.html").is_file() {
            command.arg("--frontend-dir").arg(parts.join("web"));
        }
        command.env("ZONETRADING_APP_TEMPLATES", parts.join("apps"));
        if Product::current() == Product::Connector {
            command.env("ZONETRADING_MEMBER", "1");
            if let Some(address) = host_address() {
                command.env("ZONETRADING_MEMBER_SERVER", address);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(NO_WINDOW);
        }
        self.child = command.spawn().ok();
        self.began = Some(Instant::now());
        self.address = Some((port, token));
        self.state = if self.child.is_some() {
            HostState::Starting
        } else {
            HostState::Missing
        };
    }

    /// Looks whether Core still runs; starts it again when it asks for that.
    pub fn check(&mut self) {
        let Some(child) = &mut self.child else {
            return;
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.child = None;
                match status.code() {
                    Some(EXIT_RESTART | EXIT_NO_CHANNEL) => self.start(),
                    _ => self.state = HostState::Ended,
                }
            }
            _ if self.state == HostState::Starting
                && self.began.is_some_and(|began| began.elapsed() > START_WAIT) =>
            {
                let _ = child.kill();
            }
            _ => {}
        }
    }

    pub fn ask(&self, method: &'static str, params: Value) {
        let Some((port, token)) = self.address.clone() else {
            return;
        };
        let answers: ToUISender<Answer> = self.answers.sender();
        thread::spawn(move || {
            let reply = exchange(port, &token, method, &params);
            let _ = answers.send(Answer {
                method,
                params,
                reply,
            });
        });
    }

    pub fn answers(&mut self) -> Vec<Answer> {
        let mut found = Vec::new();
        while let Ok(answer) = self.answers.try_recv() {
            if answer.reply.is_ok() && self.state == HostState::Starting {
                self.state = HostState::Ready;
            }
            found.push(answer);
        }
        found
    }

    /// Cleanly stops the managed `ZoneTradingServer.exe` process via the existing `quit` RPC
    /// path, waiting briefly for it to exit before falling back to terminating the child.
    pub fn stop(&mut self) {
        if let Some((port, token)) = self.address.take() {
            let _ = exchange(port, &token, "quit", &json!({}));
        }
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(50));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }
        self.state = HostState::Ended;
    }
}

/// Where the Web pages and the apps to hand out are.
fn parts() -> PathBuf {
    if let Some(chosen) = std::env::var_os("ZT_ADMIN_PARTS") {
        return chosen.into();
    }
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// Splits `ZT_ADMIN_CORE` (`program|arg1|arg2...`) into executable and arguments.
fn parse_core_command(spec: &str) -> Option<(String, Vec<String>)> {
    let mut parts = spec
        .split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let program = parts.next()?.to_string();
    let args = parts.map(str::to_string).collect();
    Some((program, args))
}

/// `ZT_ADMIN_CORE` runs Core from its sources: the Python program and its arguments, split by `|`.
fn program() -> Option<Command> {
    if let Ok(chosen) = std::env::var("ZT_ADMIN_CORE") {
        let (exe, args) = parse_core_command(&chosen)?;
        let mut command = Command::new(exe);
        command.args(args);
        return Some(command);
    }
    let path = parts().join("core").join("ZoneTradingServer.exe");
    path.is_file().then(|| Command::new(path))
}

fn free_port() -> Option<u16> {
    let probe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    Some(probe.local_addr().ok()?.port())
}

/// The standard library keys its hasher from the system's random source, so without those keys
/// the values cannot be guessed.
fn token() -> String {
    (0..4u64)
        .map(|part| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u64(part);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

fn exchange(port: u16, token: &str, method: &str, params: &Value) -> Reply {
    let away = || Problem::new("host.error.unavailable");
    let request = json!({"token": token, "method": method, "params": params});
    let mut line = String::new();
    let mut talk = || -> std::io::Result<()> {
        let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        socket.set_read_timeout(Some(WAIT))?;
        socket.write_all(format!("{request}\n").as_bytes())?;
        let mut reader = BufReader::new(std::io::Read::take(socket, MAX_ANSWER));
        reader.read_line(&mut line)?;
        Ok(())
    };
    talk().map_err(|_| away())?;
    read_reply(&line).ok_or_else(away)?
}

fn read_reply(line: &str) -> Option<Reply> {
    let mut answer: Value = serde_json::from_str(line).ok()?;
    if answer["ok"].as_bool()? {
        return Some(Ok(answer["result"].take()));
    }
    Some(Err(Problem {
        key: answer["error"].as_str()?.to_string(),
        values: answer["values"].take(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_results_or_reasons() {
        let good = read_reply(r#"{"ok":true,"result":{"a":1}}"#).unwrap();
        assert_eq!(good.unwrap()["a"], 1);
        let bad = read_reply(r#"{"ok":false,"error":"mt5.select","values":{"n":2}}"#).unwrap();
        let bad = bad.unwrap_err();
        assert_eq!(
            (bad.key.as_str(), &bad.values["n"]),
            ("mt5.select", &json!(2))
        );
        assert!(read_reply("").is_none());
    }

    #[test]
    fn tokens_are_long_and_never_the_same() {
        let (one, two) = (token(), token());
        assert_eq!(one.len(), 64);
        assert_ne!(one, two);
    }

    #[test]
    fn zt_admin_core_splits_program_and_multiple_arguments() {
        let (exe, args) = parse_core_command(
            r"C:\ZoneTrading\.venv\Scripts\python.exe|-m|zonetrading_core.desktop",
        )
        .expect("valid command");
        assert_eq!(exe, r"C:\ZoneTrading\.venv\Scripts\python.exe");
        assert_eq!(args, vec!["-m", "zonetrading_core.desktop"]);

        let (only_exe, empty_args) =
            parse_core_command("ZoneTradingServer.exe").expect("single executable");
        assert_eq!(only_exe, "ZoneTradingServer.exe");
        assert!(empty_args.is_empty());

        assert!(parse_core_command("").is_none());
        assert!(parse_core_command("   |  ").is_none());
    }
}
