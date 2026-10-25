//! The prompt library: the AI Classifier prompts, one library for the
//! whole app ([`PromptLibrary`], held as a GPUI Global), which every window
//! and every 🔬 tab shows, so an edit in one shows in all. Which prompts
//! each AI Classifier row includes is the project's (see [`super::Prompts`]).
//!
//! The library is the app folders' `classification_prompts/` (see
//! [`crate::app_folders`]), a TOML file per prompt (see
//! [`super::prompt_file`]): the prompts load from it, and every change is
//! written to it.
//!
//! - As the library loads, each JSON prompt file in the folder, from before
//!   they were TOML, without a `.toml` of its name, is converted to one,
//!   and the JSON file goes to the Trash (see [`crate::file::convert`]).
//!   The library reads `.toml` files only.
//! - On the first launch, while there is no `classification_prompts/`, it
//!   is made and filled with the sample prompts, a copy of the server's
//!   `/api/prompts` ([`super::SAMPLE_PROMPTS`]), with the prompts added and
//!   the edits made before there were files applied once, those the outbox
//!   still holds. They are written to a folder beside it, then renamed into
//!   place, so a crash leaves all of them or none. A folder that is there,
//!   even empty, is never filled again.
//! - A prompt's edits on its page, and a prompt "Add Prompt" adds, write
//!   its file, through a [`FileWriter`]: on the background executor, to a
//!   temporary file renamed over it, at most every half second while
//!   typing, and at once as the app quits. A new prompt's file is named by
//!   a slug of its heading, as a project's is by its name
//!   ([`crate::slug`]), numbered on while another file has it in any case,
//!   and keeps its name.
//! - The folder is watched (`notify`): files added, changed or removed by
//!   other programs show up at once, in every window. A file changed while
//!   its prompt's edits wait to be written is the prompt then, and the
//!   edits go. A file that isn't a prompt, as it doesn't parse, is skipped,
//!   with the reason logged, and never written to; its prompt is gone from
//!   the library until it is one again.
//! - The prompts are newest first, as `created` has them, those made at the
//!   same time by their files' names.
//!
//! Without app folders, as in tests, the library is the sample prompts,
//! in memory. The outbox no longer gets the prompts' changes: the files are
//! their source of truth, which a server sync will compare with the
//! server's.

#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use futures::{StreamExt as _, channel::mpsc};
use gpui_kit::*;
use notify::Watcher as _;
use serde::Deserialize;

use super::{
    PROMPT_CREATE, PROMPT_EDIT, Prompt, SAMPLE_PROMPTS,
    prompt_file::{Answers, PromptFile, PromptFileGroup, slug},
};
use crate::file::{
    FileWriter,
    convert::{self, Trash},
};

/// How long a burst of changes to the folder settles before it is read
/// again.
const SETTLE: Duration = Duration::from_millis(100);

/// The AI Classifier prompts of the whole app: see the module's docs.
pub struct PromptLibrary {
    /// Newest first.
    prompts: Arc<Vec<Prompt>>,
    /// Where they are kept; none for the sample, in memory.
    folder: Option<Folder>,
}

struct Folder {
    dir: PathBuf,
    /// The prompts' files, by prompt id.
    files: HashMap<SharedString, Entry>,
    /// The files that aren't prompts, with the text found there, so each
    /// is logged once.
    skipped: HashMap<PathBuf, String>,
    watcher: Option<notify::RecommendedWatcher>,
    _tasks: Vec<Task<()>>,
}

/// A prompt's file.
struct Entry {
    path: PathBuf,
    /// The prompt as it is to be written.
    file: PromptFile,
    writer: Entity<FileWriter>,
}

/// A file found in the folder, and its text.
struct Found {
    path: PathBuf,
    text: String,
}

struct GlobalPromptLibrary(Entity<PromptLibrary>);

impl Global for GlobalPromptLibrary {}

/// A prompt as `/api/prompts` returns it, and as the outbox holds one
/// added before there were prompt files.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiPrompt {
    id: String,
    original_text: String,
    prompt_heading: Option<String>,
    #[serde(rename = "type")]
    answer_type: Option<String>,
    created_at: Option<String>,
    #[serde(default)]
    linked_to_covidence_project: bool,
}

#[derive(Deserialize)]
struct ApiPrompts {
    data: Vec<ApiPrompt>,
}

impl PromptFile {
    fn of_api(prompt: ApiPrompt) -> Self {
        let answer_type = prompt.answer_type.filter(|t| !t.trim().is_empty());
        Self {
            version: super::prompt_file::PROMPT_FILE_VERSION,
            id: Some(prompt.id),
            heading: prompt.prompt_heading.unwrap_or_default().trim().to_string(),
            group: match prompt.linked_to_covidence_project {
                true => PromptFileGroup::SystematicReviews,
                false => PromptFileGroup::Prompts,
            },
            created: prompt.created_at,
            answers: Answers::of_answer_type(answer_type.as_deref()),
            text: prompt.original_text.replace("\r\n", "\n"),
        }
    }
}

/// The sample prompts, newest first.
fn sample_files() -> Vec<PromptFile> {
    let prompts: ApiPrompts =
        serde_json::from_str(SAMPLE_PROMPTS).expect("the sample prompts parse");
    prompts.data.into_iter().map(PromptFile::of_api).collect()
}

/// What the first launch fills the folder with: the sample prompts, with
/// the prompts added and the edits made before there were prompt files,
/// those the outbox still holds, applied over them.
fn first_files(db: Option<&db::Db>) -> Vec<PromptFile> {
    let mut files = sample_files();
    let Some(db) = db else {
        return files;
    };
    for mutation in db.pending_mutations(PROMPT_CREATE) {
        let Ok(prompt) = serde_json::from_str::<ApiPrompt>(&mutation.payload) else {
            continue;
        };
        if !files
            .iter()
            .any(|file| file.id() == Some(prompt.id.as_str()))
        {
            files.insert(0, PromptFile::of_api(prompt));
        }
    }
    for mutation in db.pending_mutations(PROMPT_EDIT) {
        let Ok(edit) = serde_json::from_str::<serde_json::Value>(&mutation.payload) else {
            continue;
        };
        let field = |name: &str| edit.get(name).and_then(|value| value.as_str());
        let Some(file) = files
            .iter_mut()
            .find(|file| file.id() == Some(mutation.key.as_str()))
        else {
            continue;
        };
        file.heading = field("prompt_heading")
            .unwrap_or_default()
            .trim()
            .to_string();
        let answer_type = field("type").filter(|t| !t.trim().is_empty());
        file.answers = Answers::of_answer_type(answer_type);
        file.text = field("original_text")
            .unwrap_or_default()
            .replace("\r\n", "\n");
    }
    files
}

/// Whether `path` is a prompt file's: a `.toml` file that isn't hidden, as
/// the temporary files writes go through are.
fn is_prompt_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| !name.starts_with('.') && name.ends_with(".toml"))
}

/// The prompt files in `dir`, by name, with their text.
fn read_folder(dir: &Path) -> io::Result<Vec<Found>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if !is_prompt_file(&path) || !path.is_file() {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => found.push(Found { path, text }),
            Err(err) => eprintln!("forska: skipped the prompt file {}: {err}", path.display()),
        }
    }
    found.sort_by(|a, b| a.path.file_name().cmp(&b.path.file_name()));
    Ok(found)
}

/// Writes `files`, each a name and its text, into a new folder at `dir`:
/// into a folder beside it, then renamed into place.
fn write_first_files(dir: &Path, files: &[(String, String)]) -> io::Result<()> {
    let parent = dir
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the folder has no parent"))?;
    std::fs::create_dir_all(parent)?;
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let staging = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir(&staging)?;
    for (name, text) in files {
        editor::atomic_write(&staging.join(name), text.as_bytes())?;
    }
    std::fs::rename(&staging, dir).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&staging);
    })?;
    #[cfg(unix)]
    std::fs::File::open(parent)?.sync_all()?;
    Ok(())
}

impl PromptLibrary {
    /// The sample prompts, in memory, newest first.
    pub fn sample() -> Self {
        let prompts = sample_files()
            .into_iter()
            .map(|file| {
                let id = file.id().unwrap_or_default().to_string();
                file.prompt(id.into())
            })
            .collect();
        Self {
            prompts: Arc::new(prompts),
            folder: None,
        }
    }

    /// The library kept in `dir`: its prompt files, its JSON ones converted
    /// first, or on the first launch, while there is no `dir`, the sample
    /// prompts and the outbox's, which fill it. It is watched from then on.
    pub fn open(dir: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            prompts: Arc::default(),
            folder: Some(Folder {
                dir: dir.clone(),
                files: HashMap::new(),
                skipped: HashMap::new(),
                watcher: None,
                _tasks: Vec::new(),
            }),
        };
        if dir.exists() {
            convert::convert_folder(&dir, PromptFile::convert_json, &Trash::global(cx));
            match read_folder(&dir) {
                Ok(found) => this.take_found(found, cx),
                Err(err) => eprintln!("forska: couldn't read {}: {err}", dir.display()),
            }
            this.watch(cx);
        } else {
            this.fill(first_files(db::Db::global(cx).as_ref()), cx);
        }
        this
    }

    /// Opens the library kept in `dir` ([`Self::open`]) and makes it the
    /// app's.
    pub fn open_global(dir: PathBuf, cx: &mut App) {
        let library = cx.new(|cx| Self::open(dir, cx));
        Self::set_global(library, cx);
    }

    /// The app's library; the sample prompts, in memory, while it has
    /// none.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(library) = cx.try_global::<GlobalPromptLibrary>() {
            return library.0.clone();
        }
        let library = cx.new(|_| Self::sample());
        Self::set_global(library.clone(), cx);
        library
    }

    pub fn set_global(library: Entity<Self>, cx: &mut App) {
        cx.set_global(GlobalPromptLibrary(library));
    }

    /// The prompts, newest first.
    pub fn prompts(&self) -> &Arc<Vec<Prompt>> {
        &self.prompts
    }

    /// The prompt whose id is `id`.
    pub fn prompt(&self, id: &str) -> Option<&Prompt> {
        self.prompts.iter().find(|prompt| prompt.id == id)
    }

    /// The folder the prompts are kept in, if they are.
    pub fn dir(&self) -> Option<&Path> {
        self.folder.as_ref().map(|folder| folder.dir.as_path())
    }

    /// The file the prompt `id` is kept in.
    pub fn path(&self, id: &str) -> Option<&Path> {
        let folder = self.folder.as_ref()?;
        Some(folder.files.get(id)?.path.as_path())
    }

    /// Whether every prompt's file holds it.
    pub fn is_written(&self, cx: &App) -> bool {
        self.folder.as_ref().is_none_or(|folder| {
            folder
                .files
                .values()
                .all(|entry| entry.writer.read(cx).is_written())
        })
    }

    /// Changes a prompt's heading, answers and text, as its page does while
    /// they are typed, and writes its file. An empty heading is none, and
    /// empty answers any text.
    pub fn edit(
        &mut self,
        id: &str,
        heading: &str,
        answer_type: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        let present = |value: &str| {
            let value = value.trim();
            (!value.is_empty()).then(|| SharedString::from(value.to_string()))
        };
        let Some(ix) = self.prompts.iter().position(|prompt| prompt.id == id) else {
            return;
        };
        let old = &self.prompts[ix];
        let edited = Prompt {
            heading: present(heading),
            answer_type: present(answer_type),
            text: text.to_string().into(),
            ..old.clone()
        };
        let entry = self
            .folder
            .as_mut()
            .and_then(|folder| folder.files.get_mut(id));
        let mut file = match &entry {
            Some(entry) => entry.file.clone(),
            None => PromptFile::of_prompt(old, None),
        };
        file.update(&edited);
        let prompt = Prompt {
            created: old.created.clone(),
            ..file.prompt(old.id.clone())
        };
        if prompt == *old {
            return;
        }
        if let Some(entry) = entry {
            let toml = file.to_toml();
            entry.file = file;
            entry.writer.update(cx, |writer, cx| writer.set(toml, cx));
        }
        Arc::make_mut(&mut self.prompts)[ix] = prompt;
        cx.notify();
    }

    /// Adds `prompt`, made at `created`, first, as the newest, and writes
    /// its file, named by a slug of its heading.
    pub fn add(&mut self, prompt: Prompt, created: String, cx: &mut Context<Self>) {
        let file = PromptFile::of_prompt(&prompt, Some(created));
        let prompt = file.prompt(prompt.id);
        if let Some(folder) = &mut self.folder {
            let path = folder.new_path(&slug(&prompt));
            let toml = file.to_toml();
            let writer = cx.new(|cx| {
                let mut writer = FileWriter::new(path.clone(), None, cx);
                writer.set(toml, cx);
                writer
            });
            let entry = Entry { path, file, writer };
            folder.files.insert(prompt.id.clone(), entry);
        }
        Arc::make_mut(&mut self.prompts).insert(0, prompt);
        cx.notify();
    }

    /// Reads the folder again, and takes in what other programs changed.
    pub fn reread(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let Some(dir) = self.dir().map(Path::to_path_buf) else {
            return Task::ready(());
        };
        let read = cx.background_spawn(async move {
            match read_folder(&dir) {
                // The folder is gone, and every file in it.
                Err(err) if err.kind() == io::ErrorKind::NotFound => Some(Vec::new()),
                Err(err) => {
                    eprintln!("forska: couldn't read {}: {err}", dir.display());
                    None
                }
                Ok(found) => Some(found),
            }
        });
        cx.spawn(async move |this, cx| {
            if let Some(found) = read.await {
                this.update(cx, |this, cx| this.take_found(found, cx)).ok();
            }
        })
    }

    /// Fills the new folder with `files`, which are the library's at once,
    /// and watches it once they are there.
    fn fill(&mut self, files: Vec<PromptFile>, cx: &mut Context<Self>) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        let mut written = Vec::new();
        for file in files {
            let Some(id) = file.id().map(|id| SharedString::from(id.to_string())) else {
                continue;
            };
            let path = folder.new_path(&slug(&file.prompt(id.clone())));
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let toml = file.to_toml();
            written.push((name.to_string(), toml.clone()));
            let writer = cx.new(|cx| FileWriter::new(path.clone(), Some(toml), cx));
            folder.files.insert(id, Entry { path, file, writer });
        }
        let dir = folder.dir.clone();
        let write = cx.background_spawn({
            let dir = dir.clone();
            async move { write_first_files(&dir, &written) }
        });
        folder._tasks.push(cx.spawn(async move |this, cx| {
            if let Err(err) = write.await {
                eprintln!("forska: couldn't fill {}: {err}", dir.display());
            }
            this.update(cx, |this, cx| {
                this.watch(cx);
                this.reread(cx)
            })
            .ok();
        }));
        self.sort(cx);
    }

    /// Watches the folder, reading it again shortly after each change to
    /// it.
    fn watch(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        let (changed, mut changes) = mpsc::unbounded::<()>();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            // Not for the temporary files the writes go through alone.
            let ours = event.as_ref().is_ok_and(|event| {
                !event.paths.is_empty()
                    && event.paths.iter().all(|path| {
                        path.file_name()
                            .is_some_and(|name| name.to_string_lossy().starts_with('.'))
                    })
            });
            if !ours {
                changed.unbounded_send(()).ok();
            }
        });
        let watcher = watcher.and_then(|mut watcher| {
            watcher.watch(&folder.dir, notify::RecursiveMode::NonRecursive)?;
            Ok(watcher)
        });
        match watcher {
            Ok(watcher) => folder.watcher = Some(watcher),
            Err(err) => {
                eprintln!("forska: couldn't watch {}: {err}", folder.dir.display());
                return;
            }
        }
        folder._tasks.push(cx.spawn(async move |this, cx| {
            while changes.next().await.is_some() {
                cx.background_executor().timer(SETTLE).await;
                while changes.try_recv().is_ok() {}
                let Ok(reread) = this.update(cx, |this, cx| this.reread(cx)) else {
                    break;
                };
                reread.await;
            }
        }));
    }

    /// Takes in the prompt files `found` in the folder: see the module's
    /// docs.
    fn take_found(&mut self, found: Vec<Found>, cx: &mut Context<Self>) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        let mut valid = Vec::new();
        for Found { path, text } in found {
            match PromptFile::parse(&text) {
                Ok(file) => {
                    folder.skipped.remove(&path);
                    valid.push((path, text, file));
                }
                Err(reason) => {
                    if folder.skipped.get(&path) != Some(&text) {
                        eprintln!(
                            "forska: skipped the prompt file {}: {reason}",
                            path.display()
                        );
                        folder.skipped.insert(path, text);
                    }
                }
            }
        }
        // A file the library has, whose id was taken out, keeps it.
        let mut written_back = HashSet::new();
        for (ix, (path, _, file)) in valid.iter_mut().enumerate() {
            if file.id().is_none()
                && let Some((id, _)) = folder.files.iter().find(|(_, entry)| entry.path == *path)
            {
                file.id = Some(id.to_string());
                written_back.insert(ix);
            }
        }
        // An id stays with the file the library has it in, then goes to
        // the first file by name; the others get new ones.
        let mut owners: HashMap<String, usize> = HashMap::new();
        for (ix, (path, _, file)) in valid.iter().enumerate() {
            if let Some(id) = file.id()
                && folder
                    .files
                    .get(id)
                    .is_some_and(|entry| entry.path == *path)
            {
                owners.insert(id.to_string(), ix);
            }
        }
        let mut seen = HashSet::new();
        for (ix, (path, text, mut file)) in valid.into_iter().enumerate() {
            let owned = file
                .id()
                .filter(|id| *owners.entry(id.to_string()).or_insert(ix) == ix)
                .map(|id| SharedString::from(id.to_string()));
            let write_id = owned.is_none() || written_back.contains(&ix);
            let id = owned.unwrap_or_else(|| uuid::Uuid::now_v7().to_string().into());
            file.id = Some(id.to_string());
            seen.insert(id.clone());
            let entry = match folder.files.get_mut(&id) {
                Some(entry) if entry.path == path => {
                    if entry.writer.read(cx).holds(&text) {
                        continue;
                    }
                    // Changed by another program: the file's is the prompt.
                    entry.file = file;
                    entry.writer.update(cx, |writer, _| writer.reset(text));
                    entry
                }
                _ => {
                    let writer = cx.new(|cx| FileWriter::new(path.clone(), Some(text), cx));
                    let entry = Entry { path, file, writer };
                    folder.files.insert(id.clone(), entry);
                    folder.files.get_mut(&id).expect("just added")
                }
            };
            if write_id {
                let toml = entry.file.to_toml();
                entry.writer.update(cx, |writer, cx| writer.set(toml, cx));
            }
        }
        // The prompts whose files are gone, unless they are still to be
        // written, and those whose files aren't prompts any more.
        let skipped = &folder.skipped;
        folder.files.retain(|id, entry| {
            seen.contains(id)
                || (!skipped.contains_key(&entry.path) && !entry.writer.read(cx).is_written())
        });
        self.sort(cx);
    }

    /// Lists the prompts of the files newest first, those made at the same
    /// time by their files' names.
    fn sort(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = &self.folder else {
            return;
        };
        let mut entries: Vec<_> = folder.files.iter().collect();
        entries.sort_by(|(_, a), (_, b)| {
            let name = |entry: &Entry| entry.path.file_name().map(ToOwned::to_owned);
            (b.file.created_at().cmp(&a.file.created_at())).then_with(|| name(a).cmp(&name(b)))
        });
        let prompts: Vec<Prompt> = entries
            .into_iter()
            .map(|(id, entry)| entry.file.prompt(id.clone()))
            .collect();
        if *self.prompts != prompts {
            self.prompts = Arc::new(prompts);
            cx.notify();
        }
    }
}

impl Folder {
    /// A path for a new prompt file named `slug`, or `slug-2` and so on
    /// while that is taken, in any case ([`crate::slug::free_path`]).
    fn new_path(&self, slug: &str) -> PathBuf {
        crate::slug::free_path(&self.dir, slug, "toml", None, |path| {
            let same = |other: &Path| other.as_os_str().eq_ignore_ascii_case(path.as_os_str());
            self.skipped.keys().any(|skipped| same(skipped))
                || self.files.values().any(|entry| same(&entry.path))
        })
    }
}
