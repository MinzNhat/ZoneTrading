//! Files the person picks or saves. Windows and Android show the system's dialogs; the browser
//! picks with its own and stores in its downloads. Each `Files` handles one kind of file.
use makepad_widgets::makepad_platform::file_dialogs::{FileDialog, FileDialogAction};
use makepad_widgets::*;

pub enum FileEvent {
    Picked(Vec<u8>),
    /// The browser tells about its downloads itself.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Saved,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    NotSaved,
}

/// What a `Files` opens and saves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileKind {
    #[default]
    Json,
    Pine,
    Pdf,
    Image,
}

impl FileKind {
    fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Pine => "Pine Script",
            Self::Pdf => "PDF",
            Self::Image => "Image",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Pine => "pine",
            Self::Pdf => "pdf",
            Self::Image => "png",
        }
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn mime(self) -> &'static str {
        match self {
            Self::Json => "application/json",
            Self::Pine => "text/plain",
            Self::Pdf => "application/pdf",
            Self::Image => "image/png",
        }
    }

    fn ids(self) -> (LiveId, LiveId) {
        match self {
            Self::Json => (live_id!(pick_json), live_id!(save_json)),
            Self::Pine => (live_id!(pick_pine), live_id!(save_pine)),
            Self::Pdf => (live_id!(pick_pdf), live_id!(save_pdf)),
            Self::Image => (live_id!(pick_image), live_id!(save_image)),
        }
    }
}

#[derive(Default)]
pub struct Files {
    kind: FileKind,
    /// Waits for the place the person chooses.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    waiting: Vec<u8>,
}

impl Files {
    pub fn of(kind: FileKind) -> Self {
        Self {
            kind,
            waiting: Vec::new(),
        }
    }

    fn dialog(&self, id: LiveId) -> FileDialog {
        let mut filters = vec![self.kind.extension().to_string()];
        if self.kind == FileKind::Pine {
            filters.push("txt".into());
        }
        if self.kind == FileKind::Image {
            filters.extend(["jpg", "jpeg", "webp", "gif"].map(String::from));
        }
        FileDialog::new()
            .set_id(id)
            .add_filter(self.kind.label().into(), filters)
    }

    pub fn pick(&mut self, cx: &mut Cx) {
        let (pick, _) = self.kind.ids();
        cx.open_select_file_dialog(self.dialog(pick).want_bytes(true));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&mut self, cx: &mut Cx, name: String, content: Vec<u8>) {
        self.waiting = content;
        let (_, save) = self.kind.ids();
        cx.open_save_file_dialog(self.dialog(save).set_filename(name));
    }

    /// The page turns such an address into a download (`scripts/loader.js`).
    #[cfg(target_arch = "wasm32")]
    pub fn save(&mut self, cx: &mut Cx, name: String, content: Vec<u8>) {
        let escape = |bytes: &[u8]| {
            let mut text = String::with_capacity(bytes.len() + bytes.len() / 2);
            for byte in bytes {
                match byte {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                        text.push(*byte as char)
                    }
                    _ => text.push_str(&format!("%{byte:02X}")),
                }
            }
            text
        };
        let (name, content) = (escape(name.as_bytes()), escape(&content));
        let address = format!("data:{};name={name},{content}", self.kind.mime());
        cx.open_url(&address, OpenUrlInPlace::No);
    }

    pub fn poll(&mut self, actions: &Actions) -> Vec<FileEvent> {
        let (pick, _save) = self.kind.ids();
        let mut events = Vec::new();
        for action in actions {
            match action.downcast_ref::<FileDialogAction>() {
                Some(FileDialogAction::FileLoaded { id, files }) if *id == pick => {
                    let picked = files.first().map(|file| file.bytes.to_vec());
                    events.extend(picked.map(FileEvent::Picked));
                }
                #[cfg(not(target_arch = "wasm32"))]
                Some(FileDialogAction::SaveFileSelected { id, path }) if *id == _save => {
                    let mut path = path.clone();
                    if path.extension().is_none() {
                        path.set_extension(self.kind.extension());
                    }
                    let written = std::fs::write(path, std::mem::take(&mut self.waiting));
                    events.push(match written {
                        Ok(()) => FileEvent::Saved,
                        Err(_) => FileEvent::NotSaved,
                    });
                }
                _ => {}
            }
        }
        events
    }
}
