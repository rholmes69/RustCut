//! Right-click a clip → Export from clip: the audio under it, a still of it, or both,
//! for taking the shot into another tool (e.g. a singing avatar) and bringing the
//! result back with "Replace clip…".

use crate::app::EditorApp;
use crate::clip_export::{self, AudioSpan, FrameMode};
use crate::model::Id;
use crate::task::{Task, TaskState};
use egui::Context;
use std::path::{Path, PathBuf};

pub struct ClipExportUi {
    job: Option<Task<String>>,
    /// Saving a clip's footage as a new file for the media library.
    library_job: Option<Task<PathBuf>>,
    /// The audio lasts at least this long (0 = the clip's own length). HeyGen needs 10 s.
    pub min_seconds: f64,
}

impl Default for ClipExportUi {
    fn default() -> Self {
        Self {
            job: None,
            library_job: None,
            min_seconds: clip_export::HEYGEN_MIN_SECONDS,
        }
    }
}

impl ClipExportUi {
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.library_job.is_some()
    }
}

/// The audio length row for the clip's menu: "Audio length: at least [10.0] s".
pub fn length_row(ui: &mut egui::Ui, app_min: &mut f64, clip_len: f64) {
    ui.horizontal(|ui| {
        ui.label("Audio: at least");
        ui.add(egui::DragValue::new(app_min).range(0.0..=600.0).speed(0.5).fixed_decimals(1).suffix(" s"))
            .on_hover_text("The audio starts at the clip's first frame and runs on past its end to this length.\n0 = the clip's own length. HeyGen needs at least 10 s.");
        if ui.small_button("10 s").on_hover_text("HeyGen's minimum").clicked() {
            *app_min = clip_export::HEYGEN_MIN_SECONDS;
        }
    });
    let len = clip_len.max(*app_min);
    let note = if len > clip_len + 0.05 {
        format!("{len:.1} s: the clip ({clip_len:.1} s) and the song after it")
    } else {
        format!("{len:.1} s: the clip's own length")
    };
    ui.label(crate::ui::widgets::dim(note).small());
}

/// The project's folder, else the user's Videos folder.
fn start_dir(app: &EditorApp) -> PathBuf {
    app.project_path
        .as_ref()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join("Videos"))
        })
        .unwrap_or_default()
}

fn stem(app: &EditorApp, id: Id) -> Option<String> {
    let name = app
        .project_path
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    app.project
        .clip(id)
        .map(|c| clip_export::file_stem(&name, c))
}

/// The span the audio will cover, worked out before asking where to save it.
fn span(app: &EditorApp, id: Id) -> Option<AudioSpan> {
    let c = app.project.clip(id)?;
    Some(clip_export::audio_span(
        c,
        app.project.duration(),
        app.clip_export.min_seconds,
    ))
}

/// "Saved 10.0 s of audio to …", plus how to line it up when it starts before the clip.
fn audio_note(span: &AudioSpan) -> String {
    let mut s = format!("{:.1} s of audio", span.seconds);
    if span.lead_in > 0.005 {
        s += &format!(
            " (the song ends soon after this clip, so it starts {:.2} s before the clip: trim {:.2} s off the front of the finished video)",
            span.lead_in, span.lead_in
        );
    }
    s
}

fn start(
    app: &mut EditorApp,
    ctx: &Context,
    what: &str,
    job: impl FnOnce() -> anyhow::Result<String> + Send + 'static,
) {
    if app.clip_export.busy() {
        return app.notify_error("Another clip export is still running");
    }
    app.notify(format!("Exporting {what}…"));
    app.clip_export.job = Some(Task::spawn(ctx.clone(), move |_, _| job().map(Some)));
}

pub fn export_audio(app: &mut EditorApp, ctx: &Context, id: Id) {
    let (Some(stem), Some(sp)) = (stem(app, id), span(app, id)) else {
        return;
    };
    let Some(out) = rfd::FileDialog::new()
        .set_title("Export the audio under this clip")
        .set_directory(start_dir(app))
        .set_file_name(format!("{stem} audio {:.0}s.mp3", sp.seconds))
        .add_filter("MP3", &["mp3"])
        .add_filter("WAV", &["wav"])
        .add_filter("M4A (AAC)", &["m4a"])
        .save_file()
    else {
        return;
    };
    let (project, min) = (app.project.clone(), app.clip_export.min_seconds);
    start(app, ctx, "the audio", move || {
        let span = clip_export::export_audio(&project, id, min, &out)?;
        Ok(format!("Saved {} to {}", audio_note(&span), out.display()))
    });
}

pub fn export_frame(app: &mut EditorApp, ctx: &Context, id: Id, mode: FrameMode) {
    let Some(stem) = stem(app, id) else { return };
    let Some(t) = app
        .project
        .clip(id)
        .map(|c| clip_export::frame_time(c, app.playhead))
    else {
        return;
    };
    let kind = if mode == FrameMode::Clean {
        "frame"
    } else {
        "frame as shown"
    };
    let Some(out) = rfd::FileDialog::new()
        .set_title("Export a still of this clip")
        .set_directory(start_dir(app))
        .set_file_name(format!(
            "{stem} {kind} at {}.png",
            crate::ui::widgets::format_time(t).replace(':', "m")
        ))
        .add_filter("PNG", &["png"])
        .add_filter("JPEG", &["jpg", "jpeg"])
        .save_file()
    else {
        return;
    };
    let project = app.project.clone();
    start(app, ctx, "the still", move || {
        clip_export::export_frame(&project, id, t, mode, &out)?;
        Ok(format!("Saved the still to {}", out.display()))
    });
}

/// The audio (MP3) and a clean still (PNG) into one folder.
pub fn export_both(app: &mut EditorApp, ctx: &Context, id: Id) {
    let (Some(stem), Some(sp)) = (stem(app, id), span(app, id)) else {
        return;
    };
    let Some(t) = app
        .project
        .clip(id)
        .map(|c| clip_export::frame_time(c, app.playhead))
    else {
        return;
    };
    let Some(dir) = rfd::FileDialog::new()
        .set_title("Folder for the audio and the still")
        .set_directory(start_dir(app))
        .pick_folder()
    else {
        return;
    };
    let (project, min) = (app.project.clone(), app.clip_export.min_seconds);
    start(app, ctx, "the audio and the still", move || {
        let audio = dir.join(format!("{stem} audio {:.0}s.mp3", sp.seconds));
        let still = dir.join(format!("{stem} frame.png"));
        let span = clip_export::export_audio(&project, id, min, &audio)?;
        clip_export::export_frame(&project, id, t, FrameMode::Clean, &still)?;
        Ok(format!(
            "Saved {} and a still to {}. Bring the finished video back with right-click → Replace clip…",
            audio_note(&span),
            dir.display()
        ))
    });
}

/// Right-click → Add to media library: saves the clip's own footage (its trimmed span,
/// at its speed) as a new MP4 in "<project folder>/RustCut AI/clips/" and imports it.
pub fn add_to_library(app: &mut EditorApp, ctx: &Context, id: Id) {
    if app.clip_export.busy() {
        return app.notify_error("Another clip export is still running");
    }
    let Some(stem) = stem(app, id) else { return };
    let media_dir = app
        .project
        .clip(id)
        .and_then(|c| c.media_id())
        .and_then(|m| app.project.media(m))
        .and_then(|m| m.path.parent().map(Path::to_path_buf));
    let base = app
        .project_path
        .as_ref()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or(media_dir)
        .unwrap_or_else(|| start_dir(app));
    let dir = base.join("RustCut AI").join("clips");
    let project = app.project.clone();
    app.notify("Adding the clip to the media library…");
    app.clip_export.library_job = Some(Task::spawn(ctx.clone(), move |_, _| {
        std::fs::create_dir_all(&dir)?;
        let out = unique_path(&dir, &stem, "mp4");
        clip_export::export_segment(&project, id, &out)?;
        Ok(Some(out))
    }));
}

/// "<stem>.mp4", or "<stem> (2).mp4" and so on if that exists.
fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    p
}

pub fn poll(app: &mut EditorApp) {
    if let Some(state) = app.clip_export.library_job.as_ref().and_then(|j| j.take_finished()) {
        app.clip_export.library_job = None;
        match state {
            TaskState::Done(path) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                app.import_paths(vec![path]);
                app.notify(format!("Added \"{name}\" to the media library"));
            }
            TaskState::Failed(e) => app.notify_error(format!("Add to media library: {e}")),
            _ => {}
        }
    }
    let Some(state) = app.clip_export.job.as_ref().and_then(|j| j.take_finished()) else {
        return;
    };
    app.clip_export.job = None;
    match state {
        TaskState::Done(msg) => app.notify(msg),
        TaskState::Failed(e) => app.notify_error(format!("Export from clip: {e}")),
        _ => {}
    }
}
