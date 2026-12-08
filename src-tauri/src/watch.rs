//! Watches the open repository and tells the UI to refresh.
//!
//! Commits, checkouts and edits made outside the app must show up without a
//! manual Refresh. Events are debounced so a `git commit` (which touches the
//! index, refs and logs) produces one refresh, not dozens.
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// A filesystem event storm is collapsed into one refresh after this quiet gap.
const QUIET: Duration = Duration::from_millis(600);
const POLL: Duration = Duration::from_millis(200);

#[derive(Default)]
pub struct RepoWatcher {
    current: Mutex<Option<notify::RecommendedWatcher>>,
}

/// Restarts the watcher for `root`; the previous one is dropped, which also
/// ends its forwarding thread.
pub fn start(app: &AppHandle, root: &str) -> Result<(), String> {
    let state = app.state::<RepoWatcher>();
    {
        let mut slot = state.current.lock().map_err(|e| e.to_string())?;
        *slot = None;
    }

    let (tx, rx) = channel();
    let mut watcher = notify::recommended_watcher(move |result| {
        let _ = tx.send(result);
    })
    .map_err(|e| e.to_string())?;
    watcher
        .watch(Path::new(root), RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;

    {
        let mut slot = state.current.lock().map_err(|e| e.to_string())?;
        *slot = Some(watcher);
    }

    let app = app.clone();
    let root = root.to_string();
    std::thread::spawn(move || {
        let mut pending: Option<Instant> = None;
        loop {
            match rx.recv_timeout(POLL) {
                Ok(Ok(event)) => {
                    if relevant(&event) {
                        pending = Some(Instant::now());
                    }
                }
                Ok(Err(_)) => {}
                Err(RecvTimeoutError::Timeout) => {
                    if pending.is_some_and(|at| at.elapsed() >= QUIET) {
                        pending = None;
                        let _ = app.emit("repo-changed", &root);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    Ok(())
}

pub fn stop(app: &AppHandle) {
    if let Ok(mut slot) = app.state::<RepoWatcher>().current.lock() {
        *slot = None;
    }
}

/// Drops build output and git object churn; refs, HEAD and the index still fire.
fn relevant(event: &Event) -> bool {
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }
    event.paths.iter().any(|path| {
        if path.components().any(|part| {
            matches!(
                part.as_os_str().to_str(),
                Some("node_modules") | Some("target")
            )
        }) {
            return false;
        }
        let text = path.to_string_lossy();
        !text.contains("/.git/objects/") && !text.contains("\\.git\\objects\\")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, ModifyKind};

    fn event(kind: EventKind, path: &str) -> Event {
        Event::new(kind).add_path(path.into())
    }

    #[test]
    fn ignores_build_output_and_git_objects() {
        let modify = EventKind::Modify(ModifyKind::Any);
        assert!(!relevant(&event(modify, "/repo/node_modules/a.js")));
        assert!(!relevant(&event(modify, "/repo/target/debug/app")));
        assert!(!relevant(&event(modify, "/repo/.git/objects/ab/cdef")));
    }

    #[test]
    fn keeps_worktree_refs_and_access_is_ignored() {
        let modify = EventKind::Modify(ModifyKind::Any);
        assert!(relevant(&event(modify, "/repo/src/app.js")));
        assert!(relevant(&event(modify, "/repo/.git/index")));
        assert!(relevant(&event(
            EventKind::Create(CreateKind::File),
            "/repo/README.md"
        )));
        assert!(!relevant(&event(
            EventKind::Access(notify::event::AccessKind::Read),
            "/repo/src/app.js"
        )));
    }
}
