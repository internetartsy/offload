//! FilmCraft, the open-source editor from ArtCraft, opens media files it is
//! started with (`filmcraft [options] [project.fcproj | media files…]`) as a
//! new project, so Send hands it the save folder's clips directly; no import
//! file is written. The clips stay where they are (root `CLAUDE.md` rule 3).
//!
//! FilmCraft is still in development, and this is not yet tried in a real
//! copy of it.

use std::path::{Path, PathBuf};

/// The most characters of clip paths one launch carries. Windows caps a
/// whole command line at 32,767; this keeps well under it everywhere.
pub const MOST_CHARS: usize = 30_000;

/// The folders an install might be found in, by platform.
#[derive(Debug, Default, Clone)]
pub struct Roots {
    /// The person's home folder (`~/Applications` on a Mac).
    pub home: Option<PathBuf>,
    /// `%LOCALAPPDATA%` on Windows, where FilmCraft installs for one account.
    pub local_app_data: Option<PathBuf>,
    /// `%ProgramFiles%` on Windows, for an install for everyone.
    pub program_files: Option<PathBuf>,
}

/// Where FilmCraft's own installers put the app, in the order Send tries
/// them: the app's executable inside `FilmCraft.app` on a Mac,
/// `Programs\ArtCraft\FilmCraft\filmcraft.exe` on Windows, and the `.deb` /
/// `.rpm` package's `/usr/bin/filmcraft` on Linux.
pub fn candidates(os: &str, roots: &Roots) -> Vec<PathBuf> {
    match os {
        "macos" => {
            let mut out = vec![PathBuf::from("/Applications/FilmCraft.app/Contents/MacOS/FilmCraft")];
            if let Some(home) = &roots.home {
                out.push(home.join("Applications/FilmCraft.app/Contents/MacOS/FilmCraft"));
            }
            out
        }
        "windows" => [&roots.local_app_data, &roots.program_files]
            .into_iter()
            .zip([&["Programs", "ArtCraft", "FilmCraft"][..], &["ArtCraft", "FilmCraft"][..]])
            .filter_map(|(root, parts)| root.as_ref().map(|r| parts.iter().fold(r.clone(), |p, part| p.join(part)).join("filmcraft.exe")))
            .collect(),
        "linux" => vec![PathBuf::from("/usr/bin/filmcraft")],
        _ => Vec::new(),
    }
}

/// The launch arguments for `clips` (oldest first, as
/// [`super::fcpxml::clips_in`] lists them): `--`, so no clip name is read as
/// an option, then the newest clips that fit in [`MOST_CHARS`], still oldest
/// first. Returns the arguments and how many clips they carry.
pub fn launch_args(clips: &[PathBuf]) -> (Vec<std::ffi::OsString>, usize) {
    let mut chars = 0;
    // +3: the space between arguments and the quotes Windows may add.
    let fit = clips
        .iter()
        .rev()
        .take_while(|clip| {
            chars += clip.as_os_str().len() + 3;
            chars <= MOST_CHARS
        })
        .count();
    let mut args = vec![std::ffi::OsString::from("--")];
    args.extend(clips[clips.len() - fit..].iter().map(|c| c.clone().into_os_string()));
    (args, fit)
}

/// The first of [`candidates`] that is installed.
pub fn find(os: &str, roots: &Roots) -> Option<PathBuf> {
    candidates(os, roots).into_iter().find(|p| Path::new(p).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filmcraft_is_looked_for_where_its_installers_put_it() {
        let mac = candidates("macos", &Roots { home: Some("/Users/me".into()), ..Default::default() });
        assert_eq!(mac[0], PathBuf::from("/Applications/FilmCraft.app/Contents/MacOS/FilmCraft"));
        assert_eq!(mac[1], PathBuf::from("/Users/me/Applications/FilmCraft.app/Contents/MacOS/FilmCraft"));

        let roots = Roots { local_app_data: Some("L".into()), program_files: Some("P".into()), ..Default::default() };
        let win = candidates("windows", &roots);
        assert_eq!(win, vec![Path::new("L").join("Programs").join("ArtCraft").join("FilmCraft").join("filmcraft.exe"), Path::new("P").join("ArtCraft").join("FilmCraft").join("filmcraft.exe")]);
        assert!(candidates("windows", &Roots::default()).is_empty());

        assert_eq!(candidates("linux", &Roots::default()), vec![PathBuf::from("/usr/bin/filmcraft")]);
        assert!(candidates("ios", &Roots::default()).is_empty());
    }

    #[test]
    fn clips_follow_a_double_dash_and_stop_before_the_command_line_is_too_long() {
        let clips: Vec<PathBuf> = (0..2_000).map(|i| PathBuf::from(format!("/Movies/Offload/4K/-DJI_{i:04}.MP4"))).collect();
        let (args, n) = launch_args(&clips);
        assert_eq!(args[0], "--");
        assert_eq!(args.last().unwrap(), "/Movies/Offload/4K/-DJI_1999.MP4");
        assert!(args[1] < args[2]);
        assert!(n > 100 && n < clips.len(), "{n}");
        assert_eq!(args.len(), n + 1);
        let total: usize = args[1..].iter().map(|a| a.len() + 3).sum();
        assert!(total <= MOST_CHARS);

        let (args, n) = launch_args(&[]);
        assert_eq!((args.len(), n), (1, 0));
    }
}
