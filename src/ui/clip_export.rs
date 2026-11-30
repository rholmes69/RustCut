//! Right-click a clip → Export from clip: the audio under it, a still of it, or both,
//! for taking the shot into another tool (e.g. a singing avatar) and bringing the
//! result back with "Replace clip…".

use crate::app::EditorApp;
use crate::clip_export::{self, FrameMode};
use crate::model::Id;
use crate::task::{Task, TaskState};
use egui::Context;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct ClipExportUi {
    job: Option<Task<String>>,
}

impl ClipExportUi {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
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
    let Some(stem) = stem(app, id) else { return };
    let Some(out) = rfd::FileDialog::new()
        .set_title("Export the audio under this clip")
        .set_directory(start_dir(app))
        .set_file_name(format!("{stem} audio.mp3"))
        .add_filter("MP3", &["mp3"])
        .add_filter("WAV", &["wav"])
        .add_filter("M4A (AAC)", &["m4a"])
        .save_file()
    else {
        return;
    };
    let project = app.project.clone();
    start(app, ctx, "the audio", move || {
        let len = clip_export::export_audio(&project, id, &out)?;
        Ok(format!("Saved {len:.1} s of audio to {}", out.display()))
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
    let Some(stem) = stem(app, id) else { return };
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
    let project = app.project.clone();
    start(app, ctx, "the audio and the still", move || {
        let audio = dir.join(format!("{stem} audio.mp3"));
        let still = dir.join(format!("{stem} frame.png"));
        let len = clip_export::export_audio(&project, id, &audio)?;
        clip_export::export_frame(&project, id, t, FrameMode::Clean, &still)?;
        Ok(format!(
            "Saved {len:.1} s of audio and a still to {}. Bring the finished video back with right-click → Replace clip…",
            dir.display()
        ))
    });
}

pub fn poll(app: &mut EditorApp) {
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
