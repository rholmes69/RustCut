//! Find a project's character sheets and reference photos and copy them to a folder
//! (File → Export character sheets…), named after the person.
//!
//! Sources, in order:
//! - the cast of every storyboard the project uses (`storyboard.json`: `cast[]` and the
//!   lead `character`), with the names given there;
//! - image files next to the project named `<name>-character-sheet`, `<name>-reference`
//!   (or with spaces), or `<name>-sheet` when `<name>` is in a storyboard's cast, so
//!   contact sheets like `broll-sheet.jpg` are left out.

use crate::ai::storyboard::Storyboard;
use crate::model::Project;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Sheet,
    Reference,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Sheet => "character sheet",
            Kind::Reference => "reference photo",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
}

const IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

fn is_image(p: &Path) -> bool {
    p.extension()
        .is_some_and(|x| IMAGE_EXTS.contains(&x.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// "aidan-b" → "Aidan B".
fn title_case(s: &str) -> String {
    s.split([' ', '-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A stem without a trailing copy number: "aishyla-sheet (2)" → "aishyla-sheet".
fn base_stem(p: &Path) -> String {
    let s = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match s.rfind(" (") {
        Some(i)
            if s.ends_with(')') && s[i + 2..s.len() - 1].chars().all(|c| c.is_ascii_digit()) =>
        {
            s[..i].to_string()
        }
        _ => s,
    }
}

/// The key a cast name is matched on: "Aidan B." → "aidanb".
fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Storyboard folders the project uses: those of its media, and any `*/storyboard.json`
/// one level under the project folder.
fn storyboard_dirs(project: &Project, project_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut add = |d: &Path| {
        if d.join("storyboard.json").is_file() && !dirs.iter().any(|x| x == d) {
            dirs.push(d.to_path_buf());
        }
    };
    for m in &project.media {
        if let Some(d) = m.path.parent() {
            add(d);
        }
    }
    if let Some(Ok(rd)) = project_dir.map(std::fs::read_dir) {
        for e in rd.flatten() {
            if e.path().is_dir() {
                add(&e.path());
            }
        }
    }
    dirs
}

/// Every character sheet and reference photo for the project, de-duplicated by file.
pub fn find(project: &Project, project_dir: Option<&Path>) -> Vec<Sheet> {
    let mut out: Vec<Sheet> = Vec::new();
    let push = |out: &mut Vec<Sheet>, s: Sheet| {
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if s.path.is_file() && !out.iter().any(|o| canon(&o.path) == canon(&s.path)) {
            out.push(s);
        }
    };
    let kind_of = |p: &Path| {
        if base_stem(p).ends_with("reference") {
            Kind::Reference
        } else {
            Kind::Sheet
        }
    };
    let mut cast_keys: Vec<String> = Vec::new();
    for d in storyboard_dirs(project, project_dir) {
        let Ok(sb) = Storyboard::load(&d.join("storyboard.json")) else {
            continue;
        };
        for c in &sb.cast {
            cast_keys.push(key(&c.name));
            push(
                &mut out,
                Sheet {
                    name: c.name.trim().to_string(),
                    path: c.photo.clone(),
                    kind: kind_of(&c.photo),
                },
            );
        }
        if let Some(lead) = &sb.character {
            // The lead's name: the cast member with this photo, else from the file name.
            let name = sb
                .cast
                .iter()
                .find(|c| c.photo == *lead)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| {
                    let s = base_stem(lead);
                    title_case(
                        ["-character-sheet", "-reference", "-sheet"]
                            .iter()
                            .find_map(|x| s.strip_suffix(x))
                            .unwrap_or("Lead"),
                    )
                });
            push(
                &mut out,
                Sheet {
                    name,
                    path: lead.clone(),
                    kind: kind_of(lead),
                },
            );
        }
    }
    if let Some(Ok(rd)) = project_dir.map(std::fs::read_dir) {
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && is_image(p))
            .collect();
        files.sort();
        for p in files {
            let s = base_stem(&p);
            let found = [
                ("-character-sheet", Kind::Sheet),
                (" character sheet", Kind::Sheet),
                ("-reference", Kind::Reference),
                (" reference", Kind::Reference),
            ]
            .iter()
            .find_map(|(suf, k)| s.strip_suffix(suf).map(|n| (n.to_string(), *k)))
            .or_else(|| {
                s.strip_suffix("-sheet")
                    .filter(|n| cast_keys.contains(&key(n)))
                    .map(|n| (n.to_string(), Kind::Sheet))
            });
            if let Some((n, kind)) = found.filter(|(n, _)| !n.trim().is_empty()) {
                // Use the cast's spelling of the name when it matches ("Aidan B.").
                let name = out
                    .iter()
                    .find(|o| key(&o.name) == key(&n))
                    .map(|o| o.name.clone())
                    .unwrap_or_else(|| title_case(&n));
                push(
                    &mut out,
                    Sheet {
                        name,
                        path: p,
                        kind,
                    },
                );
            }
        }
    }
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.kind.cmp(&b.kind))
    });
    out
}

/// A name safe inside a Windows file name ("<name> - character sheet.png"): "a/b" → "a-b".
fn safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    s.trim().to_string()
}

/// Copies the sheets into `dir` as "<Name> - character sheet.png" (a number is added when a
/// person has more than one of a kind). Returns the files written.
pub fn export(sheets: &[Sheet], dir: &Path) -> Result<Vec<PathBuf>> {
    if sheets.is_empty() {
        bail!("no character sheets found for this project");
    }
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut written: Vec<PathBuf> = Vec::new();
    for s in sheets {
        let ext = s
            .path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_else(|| "png".into());
        let base = format!("{} - {}", safe(&s.name), s.kind.label());
        let mut out = dir.join(format!("{base}.{ext}"));
        let mut n = 2;
        while written.contains(&out) {
            out = dir.join(format!("{base} {n}.{ext}"));
            n += 1;
        }
        std::fs::copy(&s.path, &out).with_context(|| format!("copying {}", s.path.display()))?;
        written.push(out);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::storyboard::CastMember;

    #[test]
    fn finds_cast_and_named_files_but_not_contact_sheets() {
        let root = std::env::temp_dir().join(format!("rustcut-test-sheets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sbdir = root.join("music-video-post");
        std::fs::create_dir_all(&sbdir).unwrap();
        for f in [
            "aishyla-sheet.png",
            "aidan-character-sheet.png",
            "aishyla-reference.png",
            "broll-sheet.jpg",
            "contact-sheet.jpg",
            "nia character sheet (2).jpg",
            "notes.txt",
        ] {
            std::fs::write(root.join(f), b"img").unwrap();
        }
        // A minimal storyboard, as a music-video plan writes it.
        let cast = vec![
            CastMember {
                name: "Aishyla".into(),
                photo: root.join("aishyla-sheet.png"),
            },
            CastMember {
                name: "Aidan B.".into(),
                photo: root.join("aidan-character-sheet.png"),
            },
        ];
        let sb = serde_json::json!({
            "brief": "", "aspect": "Landscape", "title": "Post", "style": "", "script": "", "music": "", "shots": [],
            "character": root.join("aishyla-sheet.png"), "cast": cast,
        });
        std::fs::write(sbdir.join("storyboard.json"), sb.to_string()).unwrap();
        assert!(
            Storyboard::load(&sbdir.join("storyboard.json")).is_ok(),
            "test storyboard must parse"
        );
        let found = find(&Project::default(), Some(&root));
        let got: Vec<(String, Kind, String)> = found
            .iter()
            .map(|s| {
                (
                    s.name.clone(),
                    s.kind,
                    s.path.file_name().unwrap().to_string_lossy().into_owned(),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    "Aidan B.".into(),
                    Kind::Sheet,
                    "aidan-character-sheet.png".into()
                ),
                ("Aishyla".into(), Kind::Sheet, "aishyla-sheet.png".into()),
                (
                    "Aishyla".into(),
                    Kind::Reference,
                    "aishyla-reference.png".into()
                ),
                (
                    "Nia".into(),
                    Kind::Sheet,
                    "nia character sheet (2).jpg".into()
                ),
            ]
        );
        let out = root.join("export");
        let files = export(&found, &out).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "Aidan B. - character sheet.png",
                "Aishyla - character sheet.png",
                "Aishyla - reference photo.png",
                "Nia - character sheet.jpg"
            ]
        );
        assert!(files.iter().all(|p| p.is_file()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn numbers_repeats_and_cleans_names() {
        assert_eq!(
            base_stem(Path::new("aishyla-sheet (2).png")),
            "aishyla-sheet"
        );
        assert_eq!(base_stem(Path::new("a (b).png")), "a (b)");
        assert_eq!(safe("Aidan B."), "Aidan B.");
        assert_eq!(safe("a/b:c"), "a-b-c");
        assert_eq!(title_case("aidan-b"), "Aidan B");
        assert!(export(&[], Path::new(".")).is_err());
    }
}
