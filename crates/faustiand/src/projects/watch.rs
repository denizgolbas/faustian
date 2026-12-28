//! The hub sees a project's files change as it happens (dvvkc0): a status set in v2, an item
//! edited by hand or by an agent, a `git pull`. It watches with the system's file events (no
//! polling: FSEvents on macOS, inotify on Linux), and the events subscribers get
//! `projects.changed {project, items}`, the project's id and the ids of its items that changed,
//! once a burst of writes is over ([`gather`]); a page reads the project again.
//!
//! What is watched: each project the hub would read now (the home's, and those in the folders
//! the Faustian app last gave; [`super::dirs`]), its own folder and its `items` folder, each
//! without its subfolders: two watches a project. A folder that is a link is not watched, and a
//! file that is one is not told ([`super::plain`]'s rule). Only an item's `.md` and `.log.jsonl`
//! and the project's `project.json` count; a temporary file does not, and neither does a read
//! (inotify says a file was opened; the hub's own reads would else be told back to it).
//!
//! The hub's own writes (`item.setStatus`) are told this way too, and only this way: once.

use super::plain;
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// A burst is over when nothing new came for this long.
pub const QUIET: Duration = Duration::from_millis(250);
/// The longest a burst is gathered: a file written on and on is told at least this often.
pub const LONGEST: Duration = Duration::from_secs(2);

/// What the watch sends.
#[derive(Debug, PartialEq)]
pub enum Seen {
    /// A file of `project` changed: an item's (`Some(id)`), or the project's own (`None`).
    Changed {
        project: String,
        item: Option<String>,
    },
    /// The system lost events: every project may have changed.
    Lost,
    /// The system could not watch (on Linux, the inotify limit reached).
    Failed(String),
}

/// A watched folder: whose, and whether it is the project's `items` folder.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    project: String,
    items: bool,
}

type Places = BTreeMap<PathBuf, Place>;

/// What a change (`kind`) at `path` says, when it is in a watched folder and counts: the
/// project, and the item (`None`: the project's own file, or a watched folder itself made,
/// removed or renamed; a file changing in it is told by the file's name).
fn seen(places: &Places, path: &Path, kind: &EventKind) -> Option<(String, Option<String>)> {
    if let Some(p) = places.get(path) {
        let moved = matches!(
            kind,
            EventKind::Create(_)
                | EventKind::Remove(_)
                | EventKind::Modify(notify::event::ModifyKind::Name(_))
        );
        return moved.then(|| (p.project.clone(), None));
    }
    let place = places.get(path.parent()?)?;
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    if place.items {
        let id = name
            .strip_suffix(".md")
            .or_else(|| name.strip_suffix(".log.jsonl"))
            .filter(|id| !id.is_empty())?;
        Some((place.project.clone(), Some(id.to_string())))
    } else {
        (name == "project.json" || name == "items").then(|| (place.project.clone(), None))
    }
}

/// The watch of the projects' folders; it lasts as long as this does.
pub struct Watch {
    watcher: notify::RecommendedWatcher,
    /// The folders watched (as given) and whose.
    watched: Places,
    /// The same, also by the name the system gives (FSEvents says `/private/tmp`, not `/tmp`):
    /// what the system's events are matched against.
    places: Arc<Mutex<Places>>,
}

/// A watch with no folder yet ([`Watch::follow`]); what it sees goes on `tx`. Why not, when the
/// system gives no watch.
pub fn watch(tx: mpsc::UnboundedSender<Seen>) -> Result<Watch, String> {
    let places: Arc<Mutex<Places>> = Arc::default();
    let at = places.clone();
    let watcher = notify::recommended_watcher(move |e: notify::Result<Event>| match e {
        Ok(e) if e.need_rescan() => {
            let _ = tx.send(Seen::Lost);
        }
        // A file opened, read or closed unwritten: not a change.
        Ok(Event {
            kind: EventKind::Access(_),
            ..
        }) => {}
        Ok(e) => {
            let places = at.lock().unwrap_or_else(|e| e.into_inner());
            for path in &e.paths {
                if let Some((project, item)) = seen(&places, path, &e.kind) {
                    let _ = tx.send(Seen::Changed { project, item });
                }
            }
        }
        Err(e) => {
            let _ = tx.send(Seen::Failed(e.to_string()));
        }
    })
    .map_err(|e| e.to_string())?;
    Ok(Watch {
        watcher,
        watched: Places::new(),
        places,
    })
}

impl Watch {
    /// Watches each of `projects` (id, folder): its folder and its `items` folder, each without
    /// subfolders and only when it is a folder itself, not a link; the folders of a project not
    /// there any more are watched no more. The first one the system would not watch, which is
    /// tried again the next time.
    pub fn follow(&mut self, projects: &[(String, PathBuf)]) -> Option<String> {
        let mut want = Places::new();
        for (id, dir) in projects {
            if !plain::is_dir(dir) {
                continue;
            }
            let place = |items| Place {
                project: id.clone(),
                items,
            };
            want.insert(dir.clone(), place(false));
            let items = dir.join("items");
            if plain::is_dir(&items) {
                want.insert(items, place(true));
            }
        }
        let gone: Vec<PathBuf> = self
            .watched
            .keys()
            .filter(|d| !want.contains_key(*d))
            .cloned()
            .collect();
        for d in gone {
            let _ = self.watcher.unwatch(&d);
            self.watched.remove(&d);
        }
        let mut failed = None;
        for (dir, place) in want {
            if self.watched.get(&dir) == Some(&place) {
                continue;
            }
            match self.watcher.watch(&dir, RecursiveMode::NonRecursive) {
                Ok(()) => {
                    self.watched.insert(dir, place);
                }
                Err(e) => {
                    failed.get_or_insert(format!("{}: {e}", dir.display()));
                }
            }
        }
        let mut places = Places::new();
        for (dir, place) in &self.watched {
            if let Ok(real) = std::fs::canonicalize(dir) {
                places.insert(real, place.clone());
            }
            places.insert(dir.clone(), place.clone());
        }
        *self.places.lock().unwrap_or_else(|e| e.into_inner()) = places;
        failed
    }

    /// The projects watched, by id.
    pub fn projects(&self) -> BTreeSet<String> {
        self.watched.values().map(|p| p.project.clone()).collect()
    }

    /// The folders watched.
    pub fn watched(&self) -> BTreeSet<PathBuf> {
        self.watched.keys().cloned().collect()
    }
}

/// What a burst said: per project, the items that changed, or `None` to read it all (its own
/// file changed); `lost`: every project may have; `failed`: why the system stopped watching.
#[derive(Debug, Default, PartialEq)]
pub struct Burst {
    pub projects: BTreeMap<String, Option<BTreeSet<String>>>,
    pub lost: bool,
    pub failed: Option<String>,
}

impl Burst {
    fn add(&mut self, s: Seen) {
        match s {
            Seen::Changed {
                project,
                item: Some(id),
            } => {
                let items = self
                    .projects
                    .entry(project)
                    .or_insert_with(|| Some(BTreeSet::new()));
                if let Some(items) = items {
                    items.insert(id);
                }
            }
            Seen::Changed {
                project,
                item: None,
            } => {
                self.projects.insert(project, None);
            }
            Seen::Lost => self.lost = true,
            Seen::Failed(e) => {
                self.failed.get_or_insert(e);
            }
        }
    }
}

/// `first` and what follows it until nothing new comes for [`QUIET`] (at most [`LONGEST`] from
/// the first): a status written (its file, then its log) is one burst, and so is a `git pull`.
pub async fn gather(first: Seen, rx: &mut mpsc::UnboundedReceiver<Seen>) -> Burst {
    let mut burst = Burst::default();
    burst.add(first);
    let end = tokio::time::Instant::now() + LONGEST;
    loop {
        let until = (tokio::time::Instant::now() + QUIET).min(end);
        match tokio::time::timeout_at(until, rx.recv()).await {
            Ok(Some(s)) => burst.add(s),
            _ => return burst,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        let place = |items| Place {
            project: "p1".into(),
            items,
        };
        Places::from([
            (PathBuf::from("/r/.faustian/project"), place(false)),
            (PathBuf::from("/r/.faustian/project/items"), place(true)),
        ])
    }

    #[test]
    fn an_items_file_or_the_projects_own_counts_and_nothing_else() {
        let p = places();
        let any = EventKind::Any;
        let at = |s: &str| seen(&p, Path::new(s), &any);
        let item = |id: &str| Some(("p1".to_string(), Some(id.to_string())));
        assert_eq!(at("/r/.faustian/project/items/a1b2c3.md"), item("a1b2c3"));
        assert_eq!(
            at("/r/.faustian/project/items/a1b2c3.log.jsonl"),
            item("a1b2c3")
        );
        let whole = Some(("p1".to_string(), None));
        assert_eq!(at("/r/.faustian/project/project.json"), whole);
        // The items folder made, removed or renamed: read it all; only written in, not.
        let items = Path::new("/r/.faustian/project/items");
        let made = EventKind::Create(notify::event::CreateKind::Folder);
        assert_eq!(seen(&p, items, &made), whole);
        assert_eq!(seen(&p, items, &any), None);
        for no in [
            // The hub's temporary file before its rename.
            "/r/.faustian/project/items/a1b2c3.md.123.tmp",
            "/r/.faustian/project/items/.md",
            "/r/.faustian/project/notes.txt",
            "/r/.faustian/project/items/sub/a1b2c3.md",
            "/r/src/main.rs",
        ] {
            assert_eq!(at(no), None, "{no}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_item_that_is_a_link_is_not_told() {
        let dir = tempfile::tempdir().unwrap();
        let items = dir.path().join("items");
        std::fs::create_dir(&items).unwrap();
        std::fs::write(dir.path().join("x.md"), "").unwrap();
        std::os::unix::fs::symlink(dir.path().join("x.md"), items.join("x.md")).unwrap();
        let p = Places::from([(
            items.clone(),
            Place {
                project: "p1".into(),
                items: true,
            },
        )]);
        let any = EventKind::Any;
        assert_eq!(seen(&p, &items.join("x.md"), &any), None);
        // Gone (deleted): told, it is a change.
        assert!(seen(&p, &items.join("y.md"), &any).is_some());
    }

    #[tokio::test]
    async fn a_burst_is_gathered_into_one_per_project() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let changed = |project: &str, item: Option<&str>| Seen::Changed {
            project: project.into(),
            item: item.map(String::from),
        };
        for s in [
            changed("p1", Some("b")),
            changed("p1", Some("a")),
            changed("p1", Some("a")),
            changed("p2", Some("c")),
            changed("p2", None),
            changed("p2", Some("d")),
            Seen::Failed("limit".into()),
        ] {
            tx.send(s).unwrap();
        }
        let first = rx.recv().await.unwrap();
        let burst = gather(first, &mut rx).await;
        assert_eq!(
            burst,
            Burst {
                projects: BTreeMap::from([
                    ("p1".into(), Some(BTreeSet::from(["a".into(), "b".into()]))),
                    ("p2".into(), None),
                ]),
                lost: false,
                failed: Some("limit".into()),
            }
        );
    }

    /// The system's events, from a real watch: a project's folder and its items folder, made
    /// before; a write is seen, and a project no longer followed is not watched. FSEvents may
    /// tell the folders' making too, from just before the watch began, as "read it all" (a
    /// watched folder made), in the burst of the first write or before it: a write is then
    /// told again until a burst of its own names the item.
    #[tokio::test]
    async fn the_watch_sees_an_item_written_and_forgets_a_project() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join(".faustian/project");
        std::fs::create_dir_all(project.join("items")).unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut w = watch(tx).unwrap();
        assert_eq!(w.follow(&[("p1".into(), project.clone())]), None);
        assert_eq!(
            w.watched(),
            BTreeSet::from([project.clone(), project.join("items")])
        );
        let mut said = Vec::new();
        for n in 0..5 {
            std::fs::write(project.join("items/a1b2c3.md"), format!("x{n}")).unwrap();
            let first = tokio::time::timeout(Duration::from_secs(10), rx.recv())
                .await
                .expect("seen within 10 s")
                .unwrap();
            let burst = gather(first, &mut rx).await;
            let p1 = burst.projects.get("p1").cloned();
            said.push(p1.clone());
            match p1 {
                Some(None) => continue,
                Some(Some(items)) => {
                    assert_eq!(items, BTreeSet::from(["a1b2c3".to_string()]));
                    break;
                }
                None => panic!("p1 not told: {burst:?}"),
            }
        }
        assert!(
            said.iter().any(|p| matches!(p, Some(Some(_)))),
            "the item never named: {said:?}"
        );
        assert_eq!(w.follow(&[]), None);
        assert!(w.watched().is_empty() && w.projects().is_empty());
    }
}
