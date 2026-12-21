//! Watches the save folders so History and the file list notice footage that
//! was moved, renamed or deleted outside Offload. Only listens: it never
//! touches a file. Removes and renames are gathered for half a second, then
//! the window hears one `offload://folder-changed`.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use notify::event::{EventKind, ModifyKind};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use tauri::{AppHandle, Emitter};

pub const FOLDER_CHANGED: &str = "offload://folder-changed";
const QUIET: Duration = Duration::from_millis(500);

/// The watcher for the current save folders; replaced when they change.
#[derive(Default)]
pub struct FolderWatch(Mutex<Option<RecommendedWatcher>>);

/// Only removals and renames matter: new files are Offload's own copies,
/// which the window already hears about.
fn matters(kind: &EventKind) -> bool {
    matches!(kind, EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)))
}

impl FolderWatch {
    /// Watch `folders` (those that exist), dropping any earlier watch.
    /// A folder that can't be watched is skipped; the app works without it.
    pub fn watch(&self, app: &AppHandle, folders: Vec<PathBuf>) {
        let (tx, rx) = mpsc::channel::<()>();
        let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                if matters(&event.kind) {
                    let _ = tx.send(());
                }
            }
        });
        let Ok(mut watcher) = watcher else {
            *self.0.lock().unwrap() = None;
            return;
        };
        for folder in folders.iter().filter(|f| f.is_dir()) {
            let _ = watcher.watch(folder, RecursiveMode::Recursive);
        }
        let app = app.clone();
        // Ends by itself when this watcher is replaced (its sender drops).
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                while rx.recv_timeout(QUIET).is_ok() {}
                let _ = app.emit(FOLDER_CHANGED, ());
            }
        });
        *self.0.lock().unwrap() = Some(watcher);
    }
}

#[cfg(test)]
mod tests {
    use notify::event::{CreateKind, DataChange, ModifyKind, RemoveKind, RenameMode};
    use notify::EventKind;

    #[test]
    fn only_removes_and_renames_wake_the_window() {
        assert!(super::matters(&EventKind::Remove(RemoveKind::File)));
        assert!(super::matters(&EventKind::Modify(ModifyKind::Name(RenameMode::Both))));
        assert!(!super::matters(&EventKind::Create(CreateKind::File)));
        assert!(!super::matters(&EventKind::Modify(ModifyKind::Data(DataChange::Content))));
    }
}
