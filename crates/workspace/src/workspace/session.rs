//! The session: the panes, their tabs and the tabs closed in them, kept in
//! the database as they change and brought back on the next launch, after
//! Zed's workspace persistence. Each item says how it is kept
//! ([`Item::serialize`]); the crate that owns its kind brings it back,
//! through [`register_item_deserializer`].
//!
//! Each window keeps a session of its own: the window a launch opens under
//! one key, and any other, such as a project's window, under a key named
//! for it ([`window_session_key`]), so that one never overwrites another.

use super::*;

/// The key the launch window's session is kept under, and that the others'
/// start with.
const SESSION_KEY: &str = "workspace";

/// The key a window's session is kept under: the launch window's, or with
/// `name`, that of the window `name` stands for, such as a project's.
pub fn window_session_key(name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{SESSION_KEY}:{name}"),
        None => SESSION_KEY.to_string(),
    }
}
/// Closed tabs older than this are forgotten across launches.
pub const CLOSED_ITEM_MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// The most closed tabs a pane keeps across launches.
const MAX_SAVED_CLOSED_ITEMS: usize = 50;

type DeserializeItem =
    Rc<dyn Fn(&serde_json::Value, &mut Window, &mut App) -> Task<Result<Box<dyn ItemHandle>>>>;

#[derive(Default)]
struct ItemDeserializers(HashMap<String, DeserializeItem>);

impl Global for ItemDeserializers {}

/// Makes `deserialize` what brings back the items of `kind` the session
/// kept, as Zed's `register_serializable_item`.
pub fn register_item_deserializer(
    cx: &mut App,
    kind: &str,
    deserialize: impl Fn(&serde_json::Value, &mut Window, &mut App) -> Task<Result<Box<dyn ItemHandle>>>
    + 'static,
) {
    cx.default_global::<ItemDeserializers>()
        .0
        .insert(kind.to_string(), Rc::new(deserialize));
}

/// Brings back an item the session kept, unless no crate registered its
/// kind.
pub(super) fn deserialize(
    item: &SerializedItem,
    window: &mut Window,
    cx: &mut App,
) -> Option<Task<Result<Box<dyn ItemHandle>>>> {
    let deserialize = cx
        .try_global::<ItemDeserializers>()?
        .0
        .get(&item.kind)?
        .clone();
    Some(deserialize(&item.data, window, cx))
}

/// A closed tab: the item itself, or as the last launch's session kept it.
pub(super) enum ClosedItem {
    Item(Box<dyn ItemHandle>),
    Serialized(SerializedItem),
}

pub(super) struct ClosedEntry {
    pub(super) item: ClosedItem,
    /// When it closed, in milliseconds since the Unix epoch.
    pub(super) closed_at: i64,
}

/// A window's panes as the session keeps them.
#[derive(Debug, Serialize, Deserialize)]
pub struct SerializedWorkspace {
    pub center: SerializedMember,
    /// The active pane's place among the panes, in the order `center`
    /// lists them.
    pub active_pane: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SerializedMember {
    Pane(SerializedPane),
    Axis {
        /// Side by side, or else one above another.
        horizontal: bool,
        members: Vec<SerializedMember>,
        flexes: Vec<f32>,
    },
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SerializedPane {
    pub items: Vec<SerializedTab>,
    /// The active tab's place in `items`, or `None` for a tab the session
    /// doesn't keep, such as the 🔬 tab, which the pane then shows.
    pub active: Option<usize>,
    /// The tabs closed in the pane, oldest first.
    pub closed: Vec<SerializedClosed>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SerializedTab {
    pub item: SerializedItem,
    pub pinned: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SerializedClosed {
    pub item: SerializedItem,
    pub closed_at: i64,
}

impl SerializedWorkspace {
    /// Every item the session keeps, in its panes' order: the open ones,
    /// and with `closed` the closed ones too.
    pub fn items(&self, closed: bool) -> Vec<SerializedItem> {
        fn collect(member: &SerializedMember, closed: bool, items: &mut Vec<SerializedItem>) {
            match member {
                SerializedMember::Pane(pane) => {
                    items.extend(pane.items.iter().map(|tab| tab.item.clone()));
                    if closed {
                        items.extend(pane.closed.iter().map(|closed| closed.item.clone()));
                    }
                }
                SerializedMember::Axis { members, .. } => {
                    for member in members {
                        collect(member, closed, items);
                    }
                }
            }
        }
        let mut items = Vec::new();
        collect(&self.center, closed, &mut items);
        items
    }
}

impl Workspace {
    /// The panes and tabs as the session keeps them.
    pub fn serialize(&self, cx: &App) -> SerializedWorkspace {
        let panes = self.center.panes();
        SerializedWorkspace {
            center: self.serialize_member(&self.center.root, cx),
            active_pane: panes
                .iter()
                .position(|pane| **pane == self.active_pane)
                .unwrap_or(0),
        }
    }

    fn serialize_member(&self, member: &Member, cx: &App) -> SerializedMember {
        match member {
            Member::Pane(pane) => SerializedMember::Pane(self.serialize_pane(pane, cx)),
            Member::Axis(axis) => SerializedMember::Axis {
                horizontal: axis.axis == Axis::Horizontal,
                members: axis
                    .members
                    .iter()
                    .map(|member| self.serialize_member(member, cx))
                    .collect(),
                flexes: axis.flexes(),
            },
        }
    }

    fn serialize_pane(&self, pane: &Entity<Pane>, cx: &App) -> SerializedPane {
        let pane_ref = pane.read(cx);
        let mut serialized = SerializedPane::default();
        for (ix, item) in pane_ref.items().enumerate() {
            if let Some(kept) = item.serialize(cx) {
                if ix == pane_ref.active_item_index() {
                    serialized.active = Some(serialized.items.len());
                }
                serialized.items.push(SerializedTab {
                    item: kept,
                    pinned: pane_ref.is_tab_pinned(ix),
                });
            }
        }
        let cutoff = db::now_millis() - CLOSED_ITEM_MAX_AGE_MS;
        let closed = self.closed_items.get(&pane.entity_id());
        serialized.closed = closed
            .into_iter()
            .flatten()
            .filter(|entry| entry.closed_at >= cutoff)
            .filter_map(|entry| {
                let item = match &entry.item {
                    ClosedItem::Item(item) => item.serialize(cx)?,
                    ClosedItem::Serialized(item) => item.clone(),
                };
                Some(SerializedClosed {
                    item,
                    closed_at: entry.closed_at,
                })
            })
            .collect();
        let excess = serialized
            .closed
            .len()
            .saturating_sub(MAX_SAVED_CLOSED_ITEMS);
        serialized.closed.drain(..excess);
        serialized
    }

    /// Every item the session keeps, open or closed, so their owners can
    /// keep what those need and let go of the rest.
    pub fn session_items(&self, cx: &App) -> Vec<SerializedItem> {
        self.serialize(cx).items(true)
    }

    /// The key the workspace keeps its session under: the launch window's,
    /// unless [`Self::set_session_key`] gave it another.
    pub fn session_key(&self) -> &str {
        &self.session_key
    }

    /// Keeps the session under `key` (see [`window_session_key`]) rather
    /// than the launch window's. Set it before [`Self::restore_session`].
    pub fn set_session_key(&mut self, key: String) {
        self.session_key = key;
    }

    /// Keeps the session under `key` from now on, as a window that comes
    /// to stand for something else does, such as the launch window once its
    /// project has a file: keeps it there at once. What `key` held is
    /// replaced, and the old key's session is left as it was.
    pub fn move_session(&mut self, key: String, cx: &App) {
        self.session_key = key;
        self.save_session(cx);
    }

    /// Keeps the session in the database, once it has been restored.
    pub(super) fn save_session(&self, cx: &App) {
        if !self.keeps_session {
            return;
        }
        let Some(db) = Db::global(cx) else {
            return;
        };
        match serde_json::to_string(&self.serialize(cx)) {
            Ok(json) => db.put_session(&self.session_key, json),
            Err(err) => eprintln!("forska: couldn't keep the session: {err}"),
        }
    }

    /// The launch window's session the last launch kept, if any.
    pub fn saved_session(cx: &App) -> Option<SerializedWorkspace> {
        Self::saved_session_for(SESSION_KEY, cx)
    }

    /// The session kept under `key`, if any.
    pub fn saved_session_for(key: &str, cx: &App) -> Option<SerializedWorkspace> {
        let json = Db::global(cx)?.session(key)?;
        serde_json::from_str(&json)
            .inspect_err(|err| eprintln!("forska: couldn't read the last session: {err}"))
            .ok()
    }

    /// Every window's session kept, the launch window's and the others',
    /// by key, whether or not their windows are open.
    pub fn saved_sessions(cx: &App) -> Vec<(String, SerializedWorkspace)> {
        let Some(db) = Db::global(cx) else {
            return Vec::new();
        };
        let separator = window_session_key(Some(""));
        db.sessions_with_prefix(SESSION_KEY)
            .into_iter()
            .filter(|(key, _)| key == SESSION_KEY || key.starts_with(&separator))
            .filter_map(|(key, json)| Some((key, serde_json::from_str(&json).ok()?)))
            .collect()
    }

    /// Brings back `session`'s panes and tabs, after what the active pane
    /// already holds, then keeps the session from here on. With no session,
    /// just starts keeping it.
    pub fn restore_session(
        &mut self,
        session: Option<SerializedWorkspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let Some(session) = session else {
            self.keeps_session = true;
            self.save_session(cx);
            return Task::ready(());
        };
        let first = self.active_pane.clone();
        let mut panes = Vec::new();
        let mut first_unused = Some(first.clone());
        self.center.root =
            self.build_member(session.center, &mut first_unused, &mut panes, window, cx);
        cx.notify();
        let active_pane = session.active_pane;
        cx.spawn_in(window, async move |this, cx| {
            let all: Vec<Entity<Pane>> = panes.iter().map(|(pane, _)| pane.clone()).collect();
            for (pane, serialized) in panes {
                restore_pane(&this, &pane, serialized, cx).await;
            }
            this.update_in(cx, |this, window, cx| {
                // Panes left empty, their tabs gone, go too.
                for pane in all.iter().skip(1) {
                    if pane.read(cx).items_len() == 0 {
                        this.remove_pane(pane.clone(), None, window, cx);
                    }
                }
                let active = all
                    .get(active_pane)
                    .filter(|pane| this.panes.contains(pane))
                    .cloned();
                if let Some(active) = active {
                    this.set_active_pane(&active, cx);
                }
                this.focus_active_pane(window, cx);
                this.keeps_session = true;
                this.save_session(cx);
            })
            .ok();
        })
    }

    /// The pane tree `member` describes: the first pane is the one the
    /// workspace has, the others new. Collects each pane with its tabs.
    fn build_member(
        &mut self,
        member: SerializedMember,
        first_unused: &mut Option<Entity<Pane>>,
        panes: &mut Vec<(Entity<Pane>, SerializedPane)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Member {
        match member {
            SerializedMember::Pane(serialized) => {
                let pane = match first_unused.take() {
                    Some(pane) => pane,
                    None => self.add_pane(window, cx),
                };
                panes.push((pane.clone(), serialized));
                Member::Pane(pane)
            }
            SerializedMember::Axis {
                horizontal,
                members,
                flexes,
            } => {
                let members: Vec<Member> = members
                    .into_iter()
                    .map(|member| self.build_member(member, first_unused, panes, window, cx))
                    .collect();
                let axis = if horizontal {
                    Axis::Horizontal
                } else {
                    Axis::Vertical
                };
                let axis = PaneAxis::new(axis, members);
                axis.set_flexes(flexes);
                Member::Axis(axis)
            }
        }
    }
}

/// Brings back a pane's tabs, in order, and the tabs closed in it.
async fn restore_pane(
    workspace: &WeakEntity<Workspace>,
    pane: &Entity<Pane>,
    serialized: SerializedPane,
    cx: &mut AsyncWindowContext,
) {
    let mut active = None;
    for (ix, tab) in serialized.items.into_iter().enumerate() {
        let Ok(Some(open)) = cx.update(|window, cx| deserialize(&tab.item, window, cx)) else {
            continue;
        };
        match open.await {
            Ok(item) => {
                let item_id = item.item_id();
                pane.update_in(cx, |pane, window, cx| {
                    let end = pane.items_len();
                    pane.add_item(item, false, false, Some(end), window, cx);
                    if tab.pinned {
                        pane.pin_item(item_id, window, cx);
                    }
                })
                .ok();
                if serialized.active == Some(ix) {
                    active = Some(item_id);
                }
            }
            Err(err) => eprintln!("forska: couldn't bring back a tab: {err}"),
        }
    }
    pane.update_in(cx, |pane, window, cx| {
        let ix = active
            .and_then(|id| pane.index_for_item_id(id))
            .unwrap_or(0);
        pane.activate_item(ix, false, false, window, cx);
    })
    .ok();
    let closed: Vec<ClosedEntry> = serialized
        .closed
        .into_iter()
        .map(|closed| ClosedEntry {
            item: ClosedItem::Serialized(closed.item),
            closed_at: closed.closed_at,
        })
        .collect();
    workspace
        .update(cx, |workspace, _| {
            let stack = workspace.closed_items.entry(pane.entity_id()).or_default();
            let mut merged = closed;
            merged.append(stack);
            *stack = merged;
        })
        .ok();
}
