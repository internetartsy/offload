//! Property tests: rules that must hold for any input, not just the examples
//! in the unit tests. proptest tries hundreds of inputs per rule and shrinks a
//! failure to the smallest one. Everything stays in the system temp folder.

use std::path::PathBuf;

use offload_core::camera::job::safe_name;
use offload_core::camera::saved::saved_clip;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    /// A camera's file name can never reach outside the save folder or
    /// become a hidden file, whatever it holds.
    #[test]
    fn a_saved_name_stays_a_plain_file_name(name in any::<String>()) {
        let safe = safe_name(&name);
        prop_assert!(!safe.is_empty());
        prop_assert!(!safe.contains('/') && !safe.contains('\\'));
        prop_assert!(!safe.starts_with('.'));
        prop_assert!(safe != "." && safe != "..");
        prop_assert!(safe.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')));
        prop_assert!(safe.chars().count() <= 200 || safe.starts_with("camera-file-"));
    }

    /// Names that look like a path keep only their last part.
    #[test]
    fn folders_in_a_name_are_dropped(dirs in prop::collection::vec("[a-z]{1,8}", 1..5), file in "[A-Za-z0-9]{1,12}\\.MP4") {
        let name = format!("{}/{file}", dirs.join("/"));
        prop_assert_eq!(safe_name(&name), file.clone());
        let windows = format!("C:\\{}\\{file}", dirs.join("\\"));
        prop_assert_eq!(safe_name(&windows), file);
    }

    /// Opening a clip only ever opens something inside a save folder, however
    /// the path is spelt (`..`, `.`, links back out).
    #[test]
    fn opening_a_clip_never_leaves_the_save_folders(parts in prop::collection::vec(prop::sample::select(vec!["..", ".", "Offload", "2026-12-20", "A001.MP4", "outside.MP4", "x"]), 1..7)) {
        let (root, save) = tree();
        let mut path = root.clone();
        for p in &parts {
            path.push(p);
        }
        if let Ok(real) = saved_clip(std::slice::from_ref(&save), &path) {
            let save = std::fs::canonicalize(&save).unwrap();
            prop_assert!(real.starts_with(&save) && real != save, "{} opened {}", path.display(), real.display());
        }
    }
}

/// One small tree per test run: root/Offload/2026-12-20/A001.MP4 inside the
/// save folder, root/outside.MP4 next to it.
fn tree() -> (PathBuf, PathBuf) {
    static TREE: std::sync::OnceLock<(PathBuf, PathBuf)> = std::sync::OnceLock::new();
    TREE.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("offload-props-{}", std::process::id()));
        let save = root.join("Offload");
        std::fs::create_dir_all(save.join("2026-12-20")).unwrap();
        std::fs::write(save.join("2026-12-20").join("A001.MP4"), b"clip").unwrap();
        std::fs::write(root.join("outside.MP4"), b"not a saved clip").unwrap();
        (root, save)
    })
    .clone()
}
