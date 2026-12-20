//! Earlier versions of a clip, for "⏪ Roll back to an earlier version…": the versions the
//! project recorded (each reshoot, lip-sync, HeyGen take or replace) plus, for edits made
//! before versions were recorded, the footage the same cut had in the project's backups
//! (`<project>.before-*.rcproj` next to it).

use crate::model::{ClipVersion, Id, MediaKind, Project, TrackKind};
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    /// Recorded in the project when the footage was swapped.
    Recorded,
    /// Found in a backup project file (its file name).
    Backup(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub path: PathBuf,
    /// The media id when the file is already in the library.
    pub media: Option<Id>,
    pub source_in: f64,
    pub speed: f64,
    pub origin: Origin,
    /// What replaced it (recorded versions), or empty.
    pub replaced_by: String,
    /// When it was replaced (recorded) or the backup was saved (Unix seconds).
    pub when: i64,
}

impl Candidate {
    pub fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    /// "replaced by a reshoot" / "from backup “… .before-dance.rcproj”".
    pub fn origin_label(&self) -> String {
        match &self.origin {
            Origin::Recorded if self.replaced_by.is_empty() => "recorded".into(),
            Origin::Recorded => format!("before the {}", self.replaced_by),
            Origin::Backup(f) => format!("from backup “{f}”"),
        }
    }
}

/// The backup project files next to `project_path`: `<stem>.<anything>.rcproj`, newest first.
pub fn backups(project_path: &Path) -> Vec<(PathBuf, i64)> {
    let Some(dir) = project_path.parent() else { return Vec::new() };
    let stem = project_path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut out: Vec<(PathBuf, i64)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p != project_path && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("rcproj")))
        .filter(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).is_some_and(|n| n.starts_with(&format!("{stem}."))))
        .map(|p| {
            let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            (p, t)
        })
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.truncate(60);
    out
}

/// The track's index counted from the bottom among tracks of its kind (0 = main video track).
fn index_from_bottom(p: &Project, track: usize) -> Option<usize> {
    let kind = p.tracks.get(track)?.kind;
    Some(p.tracks[track + 1..].iter().filter(|t| t.kind == kind).count())
}

fn track_at_from_bottom(p: &Project, kind: TrackKind, n: usize) -> Option<usize> {
    let idx: Vec<usize> = (0..p.tracks.len()).filter(|&i| p.tracks[i].kind == kind).collect();
    idx.len().checked_sub(n + 1).map(|k| idx[k])
}

/// What the cut at `clip` showed in `backup`: the clip with the same id, or the clip on the
/// matching track that covers the cut's middle (trim point moved to the cut's start).
pub fn in_backup(current: &Project, clip: Id, backup: &Project) -> Option<(PathBuf, f64, f64)> {
    let (ti, _) = current.locate(clip)?;
    let c = current.clip(clip)?;
    let kind = current.tracks[ti].kind;
    let found = backup
        .locate(clip)
        .filter(|(bt, _)| backup.tracks[*bt].kind == kind)
        .and_then(|_| backup.clip(clip))
        .filter(|b| (b.start - c.start).abs() < 0.05)
        .cloned()
        .or_else(|| {
            let bt = track_at_from_bottom(backup, kind, index_from_bottom(current, ti)?)?;
            let mid = c.start + c.duration / 2.0;
            // A clip that still exists elsewhere was moved, not replaced (e.g. the end card
            // pushed later when a scene was inserted before it).
            backup.tracks[bt].clips.iter().find(|b| b.start <= mid && b.end() >= mid && b.media_id().is_some() && current.clip(b.id).is_none()).cloned()
        })?;
    let m = backup.media(found.media_id()?)?;
    if m.kind == MediaKind::Audio && kind == TrackKind::Video {
        return None;
    }
    let source_in = (found.source_in + (c.start - found.start) * found.speed).max(0.0);
    Some((m.path.clone(), source_in, found.speed))
}

/// Every earlier version of `clip`: recorded ones (newest first), then ones found in backups
/// (newest backup first), without the footage it shows now and without repeats.
pub fn candidates(project: &Project, project_path: Option<&Path>, clip: Id) -> Vec<Candidate> {
    let Some(c) = project.clip(clip) else { return Vec::new() };
    let current = c.media_id().and_then(|m| project.media(m)).map(|m| m.path.clone());
    let mut out: Vec<Candidate> = Vec::new();
    let seen = |path: &Path, out: &[Candidate]| current.as_deref() == Some(path) || out.iter().any(|x| x.path == path);
    for v in project.versions_for(clip) {
        let Some(m) = project.media(v.media) else { continue };
        if seen(&m.path, &out) {
            continue;
        }
        out.push(Candidate { path: m.path.clone(), media: Some(m.id), source_in: v.source_in, speed: v.speed, origin: Origin::Recorded, replaced_by: v.replaced_by.clone(), when: v.at });
    }
    if let Some(pp) = project_path {
        for (bp, when) in backups(pp) {
            let Ok(b) = Project::load(&bp) else { continue };
            let Some((path, source_in, speed)) = in_backup(project, clip, &b) else { continue };
            if !path.is_file() || seen(&path, &out) {
                continue;
            }
            let media = project.media.iter().find(|m| m.path == path).map(|m| m.id);
            let name = bp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(Candidate { path, media, source_in, speed, origin: Origin::Backup(name), replaced_by: String::new(), when });
        }
    }
    out
}

/// Rolls `clip` back to `cand` (importing its file first when it isn't in the library).
pub fn restore(project: &mut Project, clip: Id, cand: &Candidate) -> Result<()> {
    let c = project.clip(clip).cloned().ok_or_else(|| anyhow!("the clip was removed"))?;
    let media = match cand.media.filter(|&m| project.media(m).is_some()) {
        Some(m) => m,
        None => {
            if !cand.path.is_file() {
                bail!("{} no longer exists", cand.path.display());
            }
            let info = crate::media::ffmpeg::probe(&cand.path)?;
            project.add_media(info.into_media_item(cand.path.clone()))
        }
    };
    let v = ClipVersion { media, source_in: cand.source_in, speed: cand.speed, duration: c.duration, replaced_by: String::new(), at: 0 };
    if !project.rollback(clip, &v) {
        bail!("that footage can't go on this clip");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MediaItem, MediaKind};

    fn media(p: &mut Project, id: Id, path: &str) {
        p.media.push(MediaItem { id, path: PathBuf::from(path), name: path.into(), kind: MediaKind::Video, duration: 10.0, width: 1280, height: 720, fps: 24.0, has_audio: false });
    }

    fn project() -> (Project, Id) {
        let mut p = Project::default();
        media(&mut p, 1, "C:/v/original.mp4");
        media(&mut p, 2, "C:/v/reshoot.mp4");
        media(&mut p, 3, "C:/v/lipsync.mp4");
        let mut c = p.new_media_clip(1, 4.0).unwrap();
        c.start = 4.0;
        c.duration = 3.0;
        c.source_in = 1.5;
        let id = c.id;
        let t = p.main_track();
        p.tracks[t].clips.push(c);
        (p, id)
    }

    #[test]
    fn records_and_rolls_back() {
        let (mut p, id) = project();
        assert_eq!(p.replace_media(&[id], 2).0, 1);
        assert_eq!(p.replace_media(&[id], 3).0, 1);
        let v = p.versions_for(id);
        assert_eq!(v.iter().map(|x| x.media).collect::<Vec<_>>(), vec![2, 1], "newest first");
        assert_eq!(v[1].source_in, 1.5);
        assert_eq!(v[0].replaced_by, "replace");
        // Back to the original, from its trim point; the lip-sync take becomes a version.
        assert!(p.rollback(id, &v[1]));
        let c = p.clip(id).unwrap();
        assert_eq!((c.media_id(), c.source_in, c.start, c.duration), (Some(1), 1.5, 4.0, 3.0));
        let after: Vec<Id> = p.versions_for(id).iter().map(|x| x.media).collect();
        assert_eq!(after, vec![3, 2]);
        assert_eq!(p.versions_for(id)[0].replaced_by, "rollback");
        let cands = candidates(&p, None, id);
        assert_eq!(cands.iter().map(Candidate::name).collect::<Vec<_>>(), vec!["lipsync.mp4", "reshoot.mp4"]);
        assert_eq!(cands[0].origin_label(), "before the rollback");
    }

    #[test]
    fn a_reshoot_keeps_the_history_under_the_new_id() {
        let (mut p, id) = project();
        p.replace_media(&[id], 2);
        let old = p.remove_clip(id).unwrap();
        let mut n = p.new_media_clip(3, 4.0).unwrap();
        n.start = 4.0;
        n.duration = 3.0;
        let new_id = n.id;
        let t = p.main_track();
        p.tracks[t].clips.push(n);
        p.record_version(&old, new_id, "reshoot");
        assert!(p.versions.get(&id).is_none());
        assert_eq!(p.versions_for(new_id).iter().map(|x| x.media).collect::<Vec<_>>(), vec![2, 1]);
    }

    #[test]
    fn finds_the_cut_in_a_backup() {
        let (mut p, id) = project();
        let backup = p.clone();
        // The cut was later reshot (new id, new media) and split: it now starts at 5.0.
        let old = p.remove_clip(id).unwrap();
        media(&mut p, 9, "C:/v/new.mp4");
        let mut n = p.new_media_clip(9, 5.0).unwrap();
        n.start = 5.0;
        n.duration = 2.0;
        let new_id = n.id;
        let t = p.main_track();
        p.tracks[t].clips.push(n);
        drop(old);
        let (path, source_in, speed) = in_backup(&p, new_id, &backup).unwrap();
        // A clip that was only moved isn't an earlier version of what's there now.
        let mut moved = backup.clone();
        let t = moved.main_track();
        moved.tracks[t].clips[0].id = new_id + 100;
        let mut cur = p.clone();
        let mut kept = moved.tracks[t].clips[0].clone();
        kept.start = 20.0;
        let t2 = cur.main_track();
        cur.tracks[t2].clips.push(kept);
        assert!(in_backup(&cur, new_id, &moved).is_none());
        assert_eq!(path, PathBuf::from("C:/v/original.mp4"));
        assert!((source_in - 2.5).abs() < 1e-9, "1.5 + (5.0 - 4.0)");
        assert_eq!(speed, 1.0);
    }

    #[test]
    fn lists_backups_of_this_project_only() {
        let dir = std::env::temp_dir().join(format!("rc-versions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["Song v2.rcproj", "Song v2.before-dance.rcproj", "Song v2.before-mrh.rcproj", "Song.before-broll.rcproj", "Other.rcproj"] {
            std::fs::write(dir.join(f), "{}").unwrap();
        }
        let mut names: Vec<String> = backups(&dir.join("Song v2.rcproj")).into_iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, vec!["Song v2.before-dance.rcproj", "Song v2.before-mrh.rcproj"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Free, read-only: `CV_PROJECT=<.rcproj> CV_CLIPS="486,471"` lists each clip's earlier versions.
    #[test]
    #[ignore]
    fn versions_live() {
        let path = PathBuf::from(std::env::var("CV_PROJECT").expect("CV_PROJECT"));
        let p = Project::load(&path).unwrap();
        for id in std::env::var("CV_CLIPS").unwrap_or_default().split(',').filter_map(|x| x.trim().parse::<Id>().ok()) {
            let now = p.clip(id).and_then(|c| c.media_id()).and_then(|m| p.media(m)).map(|m| m.name.clone()).unwrap_or_default();
            println!("clip {id} (now {now}):");
            for c in candidates(&p, Some(&path), id) {
                println!("  {}  in {:.2} x{:.2}  {}  in library: {}", c.path.display(), c.source_in, c.speed, c.origin_label(), c.media.is_some());
            }
        }
    }
}
