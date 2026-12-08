//! Find a project's character sheets and reference photos and copy them to a folder
//! (File → Export character sheets…), named after the person.
//!
//! Sources, in order:
//! - the cast of every storyboard the project uses (`storyboard.json`: `cast[]` and the
//!   lead `character`), with the names given there;
//! - image files next to the project whose name has "character sheet" or "reference" in
//!   it, or ends in "-sheet" after a cast member's name. Contact sheets and comparison
//!   images (`broll-sheet.jpg`, `sheet vs reference.jpg`, `both sheets.jpg`) are left out.
//!
//! The same picture found twice (the same file, or an identical copy in another folder)
//! is kept once. Whatever else a file name says besides the person and the kind becomes
//! a variant, so outfits stay told apart: `aishyla-jogging-character-sheet.png` →
//! "Aishyla - character sheet (jogging).png".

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
    /// What else the file name says, e.g. an outfit ("jogging", "church look") or "v2".
    pub variant: Option<String>,
}

/// Words that mark the kind of picture rather than the person or the outfit.
const KIND_WORDS: [&str; 6] = ["character", "sheet", "reference", "ref", "photo", "sheets"];
/// Words that mark a contact sheet or a comparison, not a character sheet.
const META_WORDS: [&str; 10] = ["vs", "versus", "both", "compare", "comparison", "contact", "preview", "broll", "redraw", "grid"];

/// A file stem's words: "aishyla-jogging-character-sheet" → [aishyla, jogging, character, sheet].
fn words(stem: &str) -> Vec<String> {
    stem.split([' ', '-', '_', '.']).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// How many leading words spell (the start of) the person's name: "aidan" for "Aidan B.",
/// "pastor holmes" for "Pastor Holmes". 0 if the first word isn't part of it.
fn name_words(ws: &[String], person_key: &str) -> usize {
    let mut acc = String::new();
    let mut n = 0;
    for w in ws {
        let next = format!("{acc}{}", key(w));
        if person_key.is_empty() || !person_key.starts_with(&next) {
            break;
        }
        acc = next;
        n += 1;
    }
    n
}

/// The variant a file name gives beyond the person and the kind words.
fn variant_of(ws: &[String], person_key: &str) -> Option<String> {
    let skip = name_words(ws, person_key);
    let rest: Vec<&str> = ws[skip..].iter().map(String::as_str).filter(|w| !KIND_WORDS.contains(w)).collect();
    (!rest.is_empty()).then(|| rest.join(" "))
}

/// A cheap content fingerprint (size + hash) for spotting identical copies.
fn fingerprint(p: &Path) -> Option<(u64, u64)> {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(p).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    Some((bytes.len() as u64, h.finish()))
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
    let mut prints: Vec<(u64, u64)> = Vec::new();
    let mut push = |out: &mut Vec<Sheet>, s: Sheet| {
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if !s.path.is_file() || out.iter().any(|o| canon(&o.path) == canon(&s.path)) {
            return;
        }
        // An identical copy (e.g. the v1 folder's sheet reused by v2) counts once.
        if let Some(fp) = fingerprint(&s.path) {
            if prints.contains(&fp) {
                return;
            }
            prints.push(fp);
        }
        out.push(s);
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
                    variant: variant_of(&words(&base_stem(&c.photo)), &key(&c.name)),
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
                    variant: variant_of(&words(&base_stem(lead)), &key(&name)),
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
            let ws = words(&base_stem(&p));
            if ws.iter().any(|w| META_WORDS.contains(&w.as_str())) {
                continue;
            }
            let has = |a: &str, b: &str| ws.windows(2).any(|w| w[0] == a && w[1] == b);
            let kind = if ws.iter().any(|w| w == "reference" || w == "ref") {
                Kind::Reference
            } else if has("character", "sheet") {
                Kind::Sheet
            } else if ws.last().is_some_and(|w| w == "sheet") && cast_keys.iter().any(|k| name_words(&ws, k) > 0) {
                Kind::Sheet
            } else {
                continue;
            };
            // A known person (the cast's spelling, "Aidan B."), else the words before the
            // first kind word ("nia character sheet" → "Nia").
            let known: Vec<String> = out.iter().map(|o| o.name.clone()).collect();
            let person = known.iter().map(|n| (n, name_words(&ws, &key(n)))).filter(|(_, k)| *k > 0).max_by_key(|(_, k)| *k).map(|(n, _)| n.clone());
            let name = match person {
                Some(n) => n,
                None => {
                    let cut = ws.iter().position(|w| KIND_WORDS.contains(&w.as_str())).unwrap_or(ws.len());
                    if cut == 0 {
                        continue;
                    }
                    title_case(&ws[..cut].join(" "))
                }
            };
            push(
                &mut out,
                Sheet {
                    variant: variant_of(&ws, &key(&name)),
                    name,
                    path: p,
                    kind,
                },
            );
        }
    }
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.kind.cmp(&b.kind))
            .then(a.variant.cmp(&b.variant))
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

/// Copies the sheets into `dir` as "<Name> - character sheet (<variant>).png" (a number is
/// added if two would still share a name). Returns the files written.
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
        let base = match &s.variant {
            Some(v) => format!("{} - {} ({})", safe(&s.name), s.kind.label(), safe(v)),
            None => format!("{} - {}", safe(&s.name), s.kind.label()),
        };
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
            // Distinct contents: identical files count once.
            std::fs::write(root.join(f), f.as_bytes()).unwrap();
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

    /// Bond Money v2: outfits keep their names, comparison images are skipped, and the v1
    /// folder's copy of a sheet (same picture) isn't exported twice.
    #[test]
    fn outfits_copies_and_comparisons() {
        let root = std::env::temp_dir().join(format!("rustcut-test-sheets-v2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (v1, sbdir) = (root.join("v1"), root.join("music-video-bond-money"));
        std::fs::create_dir_all(&v1).unwrap();
        std::fs::create_dir_all(&sbdir).unwrap();
        for f in [
            "aishyla-jogging-character-sheet.png",
            "aishyla-character-sheet.png",
            "aishyla-character-sheet-v1.png",
            "aishyla-new-reference.png",
            "pastor-holmes-character-sheet.png",
            "sheet vs reference.jpg",
            "both sheets.jpg",
            "preview-sheet.jpg",
        ] {
            std::fs::write(root.join(f), f.as_bytes()).unwrap();
        }
        // The storyboard's cast: a look photo, and the pastor's sheet in the v1 folder,
        // byte-for-byte the same as the copy next to the project.
        std::fs::write(v1.join("aishyla-church-look.png"), b"church").unwrap();
        std::fs::write(v1.join("pastor-holmes-character-sheet.png"), b"pastor-holmes-character-sheet.png").unwrap();
        let cast = vec![
            CastMember { name: "Aishyla".into(), photo: v1.join("aishyla-church-look.png") },
            CastMember { name: "Pastor Holmes".into(), photo: v1.join("pastor-holmes-character-sheet.png") },
        ];
        let sb = serde_json::json!({ "brief": "", "aspect": "Landscape", "title": "Bond Money", "style": "", "script": "", "music": "", "shots": [], "cast": cast });
        std::fs::write(sbdir.join("storyboard.json"), sb.to_string()).unwrap();
        let found = find(&Project::default(), Some(&root));
        let names: Vec<String> = export(&found, &root.join("export"))
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "Aishyla - character sheet.png",
                "Aishyla - character sheet (church look).png",
                "Aishyla - character sheet (jogging).png",
                "Aishyla - character sheet (v1).png",
                "Aishyla - reference photo (new).png",
                "Pastor Holmes - character sheet.png",
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn variants_from_file_names() {
        let v = |stem: &str, who: &str| variant_of(&words(stem), &key(who));
        assert_eq!(v("aishyla-jogging-character-sheet", "Aishyla").as_deref(), Some("jogging"));
        assert_eq!(v("aishyla-church-look", "Aishyla").as_deref(), Some("church look"));
        assert_eq!(v("aidan-character-sheet", "Aidan B."), None);
        assert_eq!(v("aishyla-sheet", "Aishyla"), None);
        assert_eq!(v("aishyla-white-tank-character-sheet", "Aishyla").as_deref(), Some("white tank"));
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
