//! The workspaces of one person: all saved ones, which of them are open as tabs, and how they
//! follow Core. Nothing is overwritten silently: two different edits of one workspace are a
//! conflict until the person decides.
use serde_json::{json, Value};
use zt_core::{
    layout::{
        self,
        arrangement::{Arrangement, Block, Shape, Tracks},
        clean_name, same, Ids,
    },
    market::{ChartKind, Timeframe},
};
use zt_protocol::workspaces::{DocumentRecord, DocumentWrite};

pub use zt_core::layout::NAME_LIMIT;

const UNNAMED: &str = "Unnamed Workspace";

/// Only valid in this run; `key` is the lasting name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(pub u64);

/// One workspace: its saved document and what the app reads from it.
#[derive(Clone, Debug)]
pub struct Workspace {
    /// Id of the workspace in this run.
    pub id: WorkspaceId,
    /// Lasting id, the one Core keeps it under.
    pub key: String,
    /// Of Core; 0 until it is stored there.
    pub revision: u64,
    document: Value,
    /// Holds an edit Core has not confirmed.
    pub dirty: bool,
    /// The empty one shown before anything was loaded. It is never sent.
    provisional: bool,
    /// Counts edits, to notice one made while a save was under way.
    edits: u64,

    /// Read from the document; symbol, timeframe and kind are those of the active chart.
    pub name: String,
    /// Empty while the chart follows the default symbol.
    pub symbol: String,
    /// Timeframe of the active chart.
    pub timeframe: Timeframe,
    /// Chart type of the active chart.
    pub kind: ChartKind,
    /// The charts on screen, and which of them is active.
    pub charts: Vec<Chart>,
    /// Index of the active chart.
    pub place: usize,
    /// How the charts are laid out.
    pub shape: Shape,
    /// `None` for one a person drew.
    pub preset: Option<Arrangement>,
    /// Sizes of the columns and rows the charts sit in.
    pub tracks: Tracks,
}

/// What one chart shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    /// Empty while it follows the default symbol.
    pub symbol: String,
    /// Timeframe of the chart.
    pub timeframe: Timeframe,
    /// Chart type of the chart.
    pub kind: ChartKind,
}

impl Workspace {
    /// The layout part of the document.
    pub fn layout(&self) -> &Value {
        &self.document["layout"]
    }

    fn set_document(&mut self, document: Value) {
        self.document = document;
        self.read();
    }

    fn read(&mut self) {
        self.name = self.document["name"].as_str().unwrap_or_default().into();
        let layout = &self.document["layout"];
        let timeframe = self.timeframe;
        let read = |chart: &Value| Chart {
            symbol: layout::symbol_of(chart).to_string(),
            timeframe: layout::timeframe_of(chart).unwrap_or(timeframe),
            kind: layout::kind_of(chart).unwrap_or_default(),
        };
        self.charts = layout::shown_charts(layout).into_iter().map(read).collect();
        self.shape = layout::shape_of(layout);
        self.preset = layout::preset_of(layout);
        self.tracks = layout::tracks_of(layout);
        self.place = layout::active_place(layout);
        let active = read(layout::active_chart(layout));
        (self.symbol, self.timeframe, self.kind) = (active.symbol, active.timeframe, active.kind);
    }
}

/// One record as Core sends it.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Id Core keeps it under.
    pub key: String,
    /// Core's revision of it.
    pub revision: u64,
    /// The document itself.
    pub document: Value,
}

impl Record {
    fn from_protocol(raw: DocumentRecord) -> Self {
        Self {
            key: raw.id,
            revision: raw.revision,
            document: raw.document,
        }
    }

    fn workspace(raw: DocumentRecord) -> Option<Self> {
        let record = Self::from_protocol(raw);
        let document = layout::read_workspace(&record.key, record.document)?;
        Some(Self { document, ..record })
    }

    fn template(raw: DocumentRecord) -> Option<Self> {
        let record = Self::from_protocol(raw);
        let document = layout::read_template(record.document)?;
        Some(Self { document, ..record })
    }

    fn list(body: &[u8], read: fn(DocumentRecord) -> Option<Self>) -> Option<Vec<Self>> {
        let values: Vec<Value> = serde_json::from_slice(body).ok()?;
        Some(
            values
                .into_iter()
                .filter_map(|v| serde_json::from_value::<DocumentRecord>(v).ok())
                .filter_map(read)
                .collect(),
        )
    }

    /// Workspaces from Core's list; ones that cannot be read are left out.
    pub fn decode_workspaces(body: &[u8]) -> Option<Vec<Self>> {
        Self::list(body, Self::workspace)
    }

    /// Templates from Core's list; ones that cannot be read are left out.
    pub fn decode_templates(body: &[u8]) -> Option<Vec<Self>> {
        Self::list(body, Self::template)
    }

    /// One workspace from Core's answer.
    pub fn decode_workspace(body: &[u8]) -> Option<Self> {
        Self::workspace(serde_json::from_slice::<DocumentRecord>(body).ok()?)
    }

    /// The record as JSON, as it is kept on the device.
    pub fn encode(&self) -> Value {
        json!({ "id": self.key, "revision": self.revision, "document": self.document })
    }

    /// What Core wants for a save.
    pub fn body(&self) -> Vec<u8> {
        serde_json::to_vec(&DocumentWrite {
            revision: self.revision,
            document: self.document.clone(),
        })
        .unwrap_or_default()
    }

    /// Name in the document; empty when it has none.
    pub fn name(&self) -> &str {
        self.document["name"].as_str().unwrap_or_default()
    }

    /// The layout part of the document.
    pub fn layout(&self) -> &Value {
        &self.document["layout"]
    }
}

/// A save under way.
#[derive(Clone, Debug)]
pub struct Save {
    /// What is sent.
    pub record: Record,
    edits: u64,
}

/// Always holds at least one open workspace, and one of them is active.
#[derive(Clone, Debug)]
pub struct Workspaces {
    all: Vec<Workspace>,
    open: Vec<WorkspaceId>,
    active: WorkspaceId,
    next_id: u64,
    ids: Ids,
    default_timeframe: Timeframe,
}

impl Workspaces {
    /// One new empty workspace; `seed` starts the ids of new charts and indicators.
    pub fn new(default_timeframe: Timeframe, seed: u64) -> Self {
        let mut workspaces = Self {
            all: Vec::new(),
            open: Vec::new(),
            active: WorkspaceId(0),
            next_id: 1,
            ids: Ids::new(seed),
            default_timeframe,
        };
        let first = workspaces.create();
        let first = workspaces.get_mut(first);
        (first.dirty, first.provisional) = (false, true);
        workspaces
    }

    /// Every saved workspace, open or not.
    pub fn all(&self) -> &[Workspace] {
        &self.all
    }

    /// The open ones in the order of their tabs.
    pub fn open(&self) -> Vec<&Workspace> {
        self.open.iter().map(|id| self.get(*id)).collect()
    }

    /// This workspace is open as a tab.
    pub fn is_open(&self, id: WorkspaceId) -> bool {
        self.open.contains(&id)
    }

    /// The workspace on screen.
    pub fn active(&self) -> &Workspace {
        self.get(self.active)
    }

    fn find(&self, id: WorkspaceId) -> Option<usize> {
        self.all.iter().position(|one| one.id == id)
    }

    /// Only for ids of `open` and `active`, which always exist.
    fn get(&self, id: WorkspaceId) -> &Workspace {
        let found = self.all.iter().find(|one| one.id == id);
        found.unwrap_or(&self.all[0])
    }

    fn get_mut(&mut self, id: WorkspaceId) -> &mut Workspace {
        let index = self.find(id).unwrap_or(0);
        &mut self.all[index]
    }

    fn insert(&mut self, record: Record) -> WorkspaceId {
        let id = WorkspaceId(self.next_id);
        self.next_id += 1;
        let mut workspace = Workspace {
            id,
            key: record.key,
            revision: record.revision,
            document: record.document,
            dirty: false,
            provisional: false,
            edits: 0,
            name: String::new(),
            symbol: String::new(),
            timeframe: self.default_timeframe,
            kind: ChartKind::default(),
            charts: Vec::new(),
            place: 0,
            shape: Shape::default(),
            preset: None,
            tracks: Shape::default().tracks().clone(),
        };
        workspace.read();
        self.all.push(workspace);
        id
    }

    fn add(&mut self, document: Value) -> WorkspaceId {
        let key = self.ids.create();
        let id = self.insert(Record {
            key,
            revision: 0,
            document,
        });
        self.get_mut(id).dirty = true;
        self.open.push(id);
        self.active = id;
        id
    }

    /// Opens a new empty workspace and makes it active.
    pub fn create(&mut self) -> WorkspaceId {
        let document = layout::new_workspace(UNNAMED, self.default_timeframe, &mut self.ids);
        self.add(document)
    }

    /// Opens a template, or a copy of any other layout, as a workspace of its own.
    pub fn create_with(&mut self, name: &str, layout: &Value) -> WorkspaceId {
        let name = match clean_name(name).as_str() {
            "" => UNNAMED.to_string(),
            name => name.to_string(),
        };
        let document = layout::with_layout(&name, layout.clone(), &mut self.ids);
        self.add(document)
    }

    /// Opens a copy of the active workspace and makes it active.
    pub fn duplicate(&mut self) -> WorkspaceId {
        let (name, layout) = (
            copy_name(&self.active().name),
            self.active().layout().clone(),
        );
        self.create_with(&name, &layout)
    }

    /// Edits the document of one workspace; `change` says whether it did.
    fn edit(&mut self, id: WorkspaceId, change: impl FnOnce(&mut Value) -> bool) -> bool {
        let Some(index) = self.find(id) else {
            return false;
        };
        let one = &mut self.all[index];
        let changed = change(&mut one.document);
        if changed {
            one.dirty = true;
            one.provisional = false;
            one.edits += 1;
            one.read();
        }
        changed
    }

    /// Opens a symbol on the active chart. `false` when nothing changed.
    pub fn set_symbol(&mut self, symbol: &str) -> bool {
        self.edit(self.active, |document| {
            layout::set_symbol(&mut document["layout"], symbol)
        })
    }

    /// A guest's drawings belong to the chart at this place.
    pub fn set_drawings(&mut self, place: usize, drawings: Vec<Value>) -> bool {
        self.edit(self.active, |document| {
            layout::set_drawings(&mut document["layout"], place, drawings)
        })
    }

    /// Sets the indicators of the chart at `place` in the active workspace. `false` when nothing changed.
    pub fn set_indicators(&mut self, place: usize, indicators: Vec<Value>) -> bool {
        self.edit(self.active, |document| {
            layout::set_indicators(&mut document["layout"], place, indicators)
        })
    }

    /// Sets the timeframe of the active chart. `false` when nothing changed.
    pub fn set_timeframe(&mut self, timeframe: Timeframe) -> bool {
        self.edit(self.active, |document| {
            layout::set_timeframe(&mut document["layout"], timeframe)
        })
    }

    /// Sets the chart type of the active chart. `false` when nothing changed.
    pub fn set_kind(&mut self, kind: ChartKind) -> bool {
        self.edit(self.active, |document| {
            layout::set_kind(&mut document["layout"], kind)
        })
    }

    /// The next edits of symbol, timeframe and kind are for the chart at this place.
    pub fn activate(&mut self, place: usize) -> bool {
        self.edit(self.active, |document| {
            layout::activate(&mut document["layout"], place)
        })
    }

    /// Lays the charts of the active workspace out in this arrangement. `false` when nothing changed.
    pub fn set_arrangement(&mut self, arrangement: Arrangement) -> bool {
        let mut ids = self.ids.clone();
        let changed = self.edit(self.active, |document| {
            layout::set_arrangement(&mut document["layout"], arrangement, &mut ids)
        });
        self.ids = ids;
        changed
    }

    /// Blocks drawn on the board, each with the place its chart had before, if it had one.
    pub fn set_drawn(&mut self, blocks: &[(Block, Option<usize>)]) -> bool {
        let mut ids = self.ids.clone();
        let changed = self.edit(self.active, |document| {
            layout::set_drawn(&mut document["layout"], blocks, &mut ids)
        });
        self.ids = ids;
        changed
    }

    /// Swaps two charts of the active workspace by their places. `false` when nothing changed.
    pub fn swap_charts(&mut self, from: usize, to: usize) -> bool {
        self.edit(self.active, |document| {
            layout::swap_charts(&mut document["layout"], from, to)
        })
    }

    /// Sets the sizes of the columns and rows. `false` when nothing changed.
    pub fn set_tracks(&mut self, tracks: &Tracks) -> bool {
        self.edit(self.active, |document| {
            layout::set_tracks(&mut document["layout"], tracks)
        })
    }

    /// The active workspace keeps its name and takes over the charts of a template.
    pub fn apply_layout(&mut self, layout: &Value) -> bool {
        let id = self.ids.create();
        self.edit(self.active, |document| {
            document["layout"] = layout.clone();
            document["layout"]["id"] = id.into();
            true
        })
    }

    /// Returns false for an empty name, an unknown workspace or an unchanged name.
    pub fn rename(&mut self, id: WorkspaceId, name: &str) -> bool {
        let name = clean_name(name);
        self.edit(id, |document| {
            if name.is_empty() || document["name"] == name.as_str() {
                return false;
            }
            if document["layout"]["name"] == document["name"] {
                document["layout"]["name"] = name.as_str().into();
            }
            document["name"] = name.into();
            true
        })
    }

    /// Opens it when it is not open yet. Returns whether the active workspace changed.
    pub fn select(&mut self, id: WorkspaceId) -> bool {
        if self.find(id).is_none() || id == self.active {
            return false;
        }
        if !self.is_open(id) {
            self.open.push(id);
        }
        self.active = id;
        true
    }

    /// Moves to the neighbouring tab and wraps around, like the arrow keys in the tab row.
    pub fn step(&mut self, offset: isize) {
        let count = self.open.len() as isize;
        let at = self.open.iter().position(|id| *id == self.active);
        let at = at.unwrap_or_default() as isize;
        self.active = self.open[(at + offset).rem_euclid(count) as usize];
    }

    /// Takes the tab away; the workspace stays saved. Closing the only tab opens a fresh one,
    /// closing the active one shows the last.
    pub fn close(&mut self, id: WorkspaceId) {
        self.open.retain(|one| *one != id);
        // An untouched empty one leaves nothing behind.
        self.all.retain(|one| one.id != id || !one.provisional);
        self.settle();
    }

    /// Forgets the edits of one that is about to be deleted: nothing of it is sent again.
    pub fn drop_edits(&mut self, id: WorkspaceId) {
        if let Some(one) = self.all.iter_mut().find(|one| one.id == id) {
            one.dirty = false;
        }
    }

    /// Deletes it for good.
    pub fn remove(&mut self, id: WorkspaceId) {
        self.all.retain(|one| one.id != id);
        self.open_another();
        self.settle();
    }

    /// When every open one is gone, the first saved one takes their place.
    fn open_another(&mut self) {
        if self.open.iter().all(|id| self.find(*id).is_none()) {
            self.open = self.all.first().map(|one| one.id).into_iter().collect();
        }
    }

    /// Repairs what a removal left: at least one open tab, one of them active.
    fn settle(&mut self) {
        let all = &self.all;
        self.open.retain(|id| all.iter().any(|one| one.id == *id));
        match self.open.last() {
            Some(last) if !self.open.contains(&self.active) => self.active = *last,
            Some(_) => {}
            None => {
                self.create();
            }
        }
    }

    /// Some workspace holds an edit Core has not confirmed.
    pub fn has_unsaved(&self) -> bool {
        self.all.iter().any(|one| one.dirty)
    }

    /// The next save to send, if any workspace holds an edit.
    pub fn next_save(&self) -> Option<Save> {
        let one = self.all.iter().find(|one| one.dirty)?;
        Some(Save {
            record: Record {
                key: one.key.clone(),
                revision: one.revision,
                document: one.document.clone(),
            },
            edits: one.edits,
        })
    }

    /// Core stored it. An edit made meanwhile stays and goes on top of the new revision.
    pub fn saved(&mut self, save: &Save, answer: Record) {
        if let Some(one) = self.all.iter_mut().find(|one| one.key == answer.key) {
            one.revision = answer.revision;
            if one.edits == save.edits {
                one.dirty = false;
                one.set_document(answer.document);
            }
        }
    }

    /// Takes over what Core holds. Returns whether an own edit collides with a newer one.
    pub fn merge(&mut self, remote: Vec<Record>) -> bool {
        let mut conflict = false;
        let keys: Vec<String> = remote.iter().map(|record| record.key.clone()).collect();
        for record in remote {
            let Some(one) = self.all.iter_mut().find(|one| one.key == record.key) else {
                self.insert(record);
                continue;
            };
            let equal = same(&one.document, &record.document);
            if one.dirty && !equal {
                conflict |= one.revision != record.revision;
                continue;
            }
            (one.dirty, one.provisional) = (false, false);
            one.revision = record.revision;
            if !equal {
                one.set_document(record.document);
            }
        }
        self.all.retain(|one| {
            let stays = keys.contains(&one.key);
            // Deleted elsewhere while it was edited here: the person decides.
            conflict |= !stays && one.dirty && one.revision > 0;
            stays || one.dirty
        });
        let active = self.active;
        self.open_another();
        self.settle();
        if self.find(active).is_none() {
            self.active = self.open[0];
        }
        conflict
    }

    /// The workspaces someone changed: not the untouched starter.
    pub fn changed(&self) -> impl Iterator<Item = &Workspace> {
        self.all.iter().filter(|one| !one.provisional)
    }

    /// Copies a guest's workspaces into this account as new ones, open beside its own. Only the
    /// ones the guest actually changed: the untouched starter is left out. Answers how many.
    pub fn adopt(&mut self, guest: &Workspaces) -> usize {
        let mut count = 0;
        for one in guest.changed() {
            let id = self.create_with(&one.name, one.layout());
            if !self.open.contains(&id) {
                self.open.push(id);
            }
            count += 1;
        }
        count
    }

    /// Keeps every colliding edit as a copy, then takes over what Core holds.
    pub fn keep_copies(&mut self, remote: Vec<Record>) {
        let colliding: Vec<WorkspaceId> = self
            .all
            .iter()
            .filter(|one| {
                let record = remote.iter().find(|record| record.key == one.key);
                one.dirty
                    && match record {
                        Some(record) => record.revision != one.revision,
                        None => one.revision > 0,
                    }
            })
            .map(|one| one.id)
            .collect();
        for id in colliding {
            let key = self.ids.create();
            let layout = self.ids.create();
            let one = self.get_mut(id);
            one.key = key.clone();
            one.revision = 0;
            one.edits += 1;
            if one.document.get("id").is_some() {
                one.document["id"] = key.into();
            }
            one.document["layout"]["id"] = layout.into();
            one.document["name"] = copy_name(&one.name).into();
            one.read();
        }
        self.merge(remote);
    }

    /// For this device: everything, with what is open.
    pub fn encode(&self) -> Value {
        let key = |id: &WorkspaceId| self.get(*id).key.clone();
        let items = self.all.iter().map(|one| {
            json!({
                "id": one.key,
                "revision": one.revision,
                "document": one.document,
                "dirty": one.dirty,
                "provisional": one.provisional,
            })
        });
        json!({
            "activeId": key(&self.active),
            "openIds": self.open.iter().map(key).collect::<Vec<_>>(),
            "items": items.collect::<Vec<_>>(),
        })
    }

    /// The workspaces as [`Workspaces::encode`] kept them on this device; `None` when they cannot be read.
    pub fn decode(stored: &Value, default_timeframe: Timeframe, seed: u64) -> Option<Self> {
        let mut read = Self {
            all: Vec::new(),
            open: Vec::new(),
            active: WorkspaceId(0),
            next_id: 1,
            ids: Ids::new(seed),
            default_timeframe,
        };
        for value in stored.get("items")?.as_array()? {
            let flag = |name| value.get(name).and_then(Value::as_bool) == Some(true);
            if let Ok(raw) = serde_json::from_value::<DocumentRecord>(value.clone()) {
                if let Some(record) = Record::workspace(raw) {
                    let id = read.insert(record);
                    let one = read.get_mut(id);
                    (one.dirty, one.provisional) = (flag("dirty"), flag("provisional"));
                }
            }
        }
        let first = read.all.first()?.id;
        let id = |key: &Value| {
            let found = read.all.iter().find(|one| *key == one.key.as_str());
            found.map(|one| one.id)
        };
        let active = stored.get("activeId").and_then(id).unwrap_or(first);
        let open = stored.get("openIds").and_then(Value::as_array);
        let mut open: Vec<_> = open.into_iter().flatten().filter_map(id).collect();
        if !open.contains(&active) {
            open.push(active);
        }
        (read.active, read.open) = (active, open);
        Some(read)
    }
}

fn copy_name(name: &str) -> String {
    clean_name(&format!("{name} copy"))
}

/// Lower case without Vietnamese marks: "Phiên Á" becomes "phien a".
pub fn plain(text: &str) -> String {
    let base = |mark: char| match mark {
        'à'..='å' | 'ă' | 'ạ'..='ặ' => 'a',
        'è'..='ë' | 'ẹ'..='ệ' => 'e',
        'ì'..='ï' | 'ĩ' | 'ỉ' | 'ị' => 'i',
        'ò'..='ö' | 'ơ' | 'ọ'..='ợ' => 'o',
        'ù'..='ü' | 'ũ' | 'ư' | 'ụ'..='ự' => 'u',
        'ý' | 'ÿ' | 'ỳ'..='ỹ' => 'y',
        'đ' => 'd',
        other => other,
    };
    let marks = '\u{300}'..='\u{36f}';
    let lower = text.trim().to_lowercase();
    let kept = lower.chars().filter(|one| !marks.contains(one));
    kept.map(base).collect()
}

/// How well a workspace answers a search, best first: the name begins with it, a word does, the
/// name holds it, its symbol does.
pub fn name_rank(name: &str, symbol: &str, text: &str) -> Option<u8> {
    let (name, text) = (plain(name), plain(text));
    let ends = |one: char| one.is_whitespace() || "-_/·.".contains(one);
    match () {
        _ if name.starts_with(&text) => Some(0),
        _ if name.split(ends).any(|word| word.starts_with(&text)) => Some(1),
        _ if name.contains(&text) => Some(2),
        _ if plain(symbol).contains(&text) => Some(3),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn timeframe(name: &str) -> Timeframe {
        Timeframe::parse(name).unwrap()
    }

    fn three() -> (Workspaces, [WorkspaceId; 3]) {
        let mut tabs = Workspaces::new(timeframe("5m"), 1);
        let first = tabs.active().id;
        let ids = [first, tabs.create(), tabs.create()];
        (tabs, ids)
    }

    /// One workspace, saved at revision 1.
    fn saved() -> (Workspaces, Record) {
        let mut tabs = Workspaces::new(timeframe("5m"), 1);
        tabs.set_timeframe(timeframe("1h"));
        let save = tabs.next_save().unwrap();
        let record = Record {
            revision: 1,
            ..save.record.clone()
        };
        tabs.saved(&save, record.clone());
        assert!(!tabs.has_unsaved());
        (tabs, record)
    }

    #[test]
    fn closing_keeps_a_sensible_active_tab() {
        let (mut tabs, ids) = three();
        assert_eq!(tabs.active().id, ids[2]);
        let last = tabs.create();
        tabs.select(ids[1]);
        tabs.close(ids[2]);
        assert_eq!(tabs.active().id, ids[1]);
        tabs.close(ids[1]);
        assert_eq!(tabs.active().id, last);
        // It is only closed, not gone.
        assert!(tabs.select(ids[1]));
        assert_eq!(tabs.open().len(), 3);
        for id in [ids[0], ids[1], last] {
            tabs.close(id);
        }
        assert_eq!(tabs.open().len(), 1);
        assert!(![ids[0], ids[1], last].contains(&tabs.active().id));
    }

    #[test]
    fn deleting_the_open_one_shows_a_saved_one() {
        let (mut tabs, ids) = three();
        tabs.close(ids[0]);
        tabs.close(ids[1]);
        tabs.remove(ids[2]);
        // The first one was never touched, so closing it left nothing.
        assert_eq!(tabs.active().id, ids[1]);
        assert_eq!(tabs.all().len(), 1);
        tabs.remove(ids[1]);
        assert_eq!(tabs.open().len(), 1);
    }

    #[test]
    fn names_are_trimmed_and_bounded() {
        let (mut tabs, ids) = three();
        assert!(tabs.rename(ids[0], "  Vàng buổi sáng  "));
        assert_eq!(tabs.open()[0].name, "Vàng buổi sáng");
        assert_eq!(tabs.open()[0].layout()["name"], "Vàng buổi sáng");
        assert!(!tabs.rename(ids[0], "Vàng buổi sáng"));
        assert!(!tabs.rename(ids[0], "   "));
        assert!(tabs.rename(ids[0], &"ế".repeat(150)));
        assert_eq!(tabs.open()[0].name.chars().count(), NAME_LIMIT);
    }

    #[test]
    fn a_copy_keeps_the_chart_and_becomes_active() {
        let (mut tabs, ids) = three();
        tabs.select(ids[0]);
        tabs.set_timeframe(timeframe("1h"));
        tabs.set_symbol("binance:BTCUSDT");
        let copy = tabs.duplicate();
        assert_eq!(tabs.active().id, copy);
        assert_eq!(tabs.active().timeframe, timeframe("1h"));
        assert_eq!(tabs.active().symbol, "binance:BTCUSDT");
        assert_eq!(tabs.active().name, "Unnamed Workspace copy");
    }

    #[test]
    fn stepping_wraps_around() {
        let (mut tabs, ids) = three();
        tabs.step(1);
        assert_eq!(tabs.active().id, ids[0]);
        tabs.step(-1);
        assert_eq!(tabs.active().id, ids[2]);
        assert!(!tabs.select(ids[2]));
    }

    #[test]
    fn names_are_found_without_marks() {
        assert_eq!(plain(" Phiên Á Đêm ƯỚC "), "phien a dem uoc");
        assert_eq!(name_rank("Phiên Á", "XAUUSD", "phien"), Some(0));
        assert_eq!(name_rank("Vàng phiên Á", "XAUUSD", "phien"), Some(1));
        assert_eq!(name_rank("Vàng", "XAUUSD", "ang"), Some(2));
        assert_eq!(name_rank("Vàng", "XAUUSD", "xau"), Some(3));
        assert_eq!(name_rank("Vàng", "XAUUSD", "btc"), None);
    }

    #[test]
    fn this_device_brings_everything_back() {
        let (mut tabs, ids) = three();
        tabs.rename(ids[1], "Two");
        tabs.close(ids[2]);
        tabs.select(ids[1]);
        let read = Workspaces::decode(&tabs.encode(), timeframe("5m"), 9).unwrap();
        assert_eq!(read.encode(), tabs.encode());
        assert_eq!(read.active().name, "Two");
        assert!(Workspaces::decode(&json!({ "items": [] }), timeframe("5m"), 9).is_none());
    }

    #[test]
    fn an_untouched_first_tab_gives_way_to_saved_ones() {
        let (_, record) = saved();
        let mut tabs = Workspaces::new(timeframe("5m"), 2);
        assert!(!tabs.has_unsaved());
        assert!(!tabs.merge(vec![record.clone()]));
        assert_eq!(tabs.all().len(), 1);
        assert_eq!(tabs.active().key, record.key);

        // With nothing in Core, there is one to save.
        let mut tabs = Workspaces::new(timeframe("5m"), 2);
        assert!(!tabs.merge(Vec::new()));
        assert!(tabs.has_unsaved());
    }

    #[test]
    fn an_edit_during_a_save_goes_on_top() {
        let (mut tabs, _) = saved();
        tabs.set_timeframe(timeframe("4h"));
        let save = tabs.next_save().unwrap();
        tabs.set_symbol("binance:BTCUSDT");
        let answer = Record {
            revision: 2,
            ..save.record.clone()
        };
        tabs.saved(&save, answer);
        let next = tabs.next_save().unwrap();
        assert_eq!(next.record.revision, 2);
        assert_eq!(tabs.active().symbol, "binance:BTCUSDT");
    }

    #[test]
    fn changes_from_elsewhere_arrive_unless_they_collide() {
        let (mut tabs, record) = saved();
        let mut newer = record.clone();
        newer.revision = 2;
        layout::set_timeframe(&mut newer.document["layout"], timeframe("4h"));
        assert!(!tabs.merge(vec![newer.clone()]));
        assert_eq!(tabs.active().timeframe, timeframe("4h"));

        tabs.set_symbol("binance:BTCUSDT");
        assert!(!tabs.merge(vec![newer.clone()]));
        newer.revision = 3;
        layout::set_timeframe(&mut newer.document["layout"], timeframe("1d"));
        assert!(tabs.merge(vec![newer.clone()]));
        assert_eq!(tabs.active().symbol, "binance:BTCUSDT");

        tabs.keep_copies(vec![newer]);
        assert_eq!(tabs.all().len(), 2);
        assert_eq!(tabs.active().name, "Unnamed Workspace copy");
        assert_eq!(tabs.active().symbol, "binance:BTCUSDT");
        let theirs = tabs.all().iter().find(|one| one.key == record.key);
        assert_eq!(theirs.unwrap().timeframe, timeframe("1d"));
        assert_eq!(tabs.next_save().unwrap().record.revision, 0);
    }

    #[test]
    fn a_workspace_deleted_elsewhere_leaves_unless_it_was_edited() {
        let (mut tabs, record) = saved();
        assert!(!tabs.merge(Vec::new()));
        assert_ne!(tabs.active().key, record.key);

        let (mut tabs, record) = saved();
        tabs.set_timeframe(timeframe("4h"));
        assert!(tabs.merge(Vec::new()));
        assert_eq!(tabs.active().key, record.key);
    }
}
