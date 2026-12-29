//! The "Motion control (Kling)" window: a character picture plus a video of someone
//! moving gives a video of that character doing the same moves.

use crate::ai::motion_control::{self as mc, Orientation, Request, MODELS};
use crate::ai::video_gen::{self, Generated, Placement};
use crate::app::EditorApp;
use crate::media::ffmpeg::{self, ProbeInfo};
use crate::model::{Id, MediaKind};
use crate::task::{Task, TaskState};
use crate::ui::{theme, widgets};
use egui::{Button, Context, DragValue, Grid, ProgressBar, RichText, TextEdit, Ui};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CharacterFrom {
    File,
    Playhead,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PlaceChoice {
    Library,
    Playhead,
    Replace,
}

struct Job {
    task: Task<Generated>,
    place: PlaceChoice,
    at: f64,
    target: Option<Id>,
}

pub struct MotionControlUi {
    pub open: bool,
    character_from: CharacterFrom,
    character: Option<PathBuf>,
    character_size: Option<(u32, u32)>,
    motion: Option<PathBuf>,
    motion_info: Option<ProbeInfo>,
    start: f64,
    end: f64,
    orientation: Orientation,
    model: usize,
    prompt: String,
    keep_sound: bool,
    place: PlaceChoice,
    /// The clip the window was opened from (the "Replace" target).
    target: Option<Id>,
    job: Option<Job>,
}

impl Default for MotionControlUi {
    fn default() -> Self {
        Self {
            open: false,
            character_from: CharacterFrom::File,
            character: None,
            character_size: None,
            motion: None,
            motion_info: None,
            start: 0.0,
            end: 0.0,
            orientation: Orientation::Video,
            model: 0,
            prompt: String::new(),
            keep_sound: false,
            place: PlaceChoice::Playhead,
            target: None,
            job: None,
        }
    }
}

/// Opens the window empty (AI menu).
pub fn open_new(app: &mut EditorApp) {
    app.motion_control.open = true;
    app.motion_control.target = None;
    if app.motion_control.place == PlaceChoice::Replace {
        app.motion_control.place = PlaceChoice::Playhead;
    }
}

/// Opens the window from a clip's right-click menu: a video clip becomes the motion
/// reference (its span) and the target to replace; a still becomes the character.
pub fn open_for(app: &mut EditorApp, clip: Id) {
    open_new(app);
    let Some(c) = app.project.clip(clip).cloned() else { return };
    let Some(m) = c.media_id().and_then(|m| app.project.media(m)).cloned() else { return };
    app.motion_control.target = Some(clip);
    if m.kind == MediaKind::Image {
        set_character(&mut app.motion_control, m.path.clone());
    } else if m.kind == MediaKind::Video {
        set_motion(&mut app.motion_control, m.path.clone());
        let s = &mut app.motion_control;
        s.start = c.source_in;
        s.end = (c.source_in + c.duration * c.speed).min(s.motion_info.as_ref().map_or(f64::MAX, |i| i.duration));
    }
}

fn set_character(s: &mut MotionControlUi, path: PathBuf) {
    s.character_size = mc::image_size(&path).ok();
    s.character = Some(path);
    s.character_from = CharacterFrom::File;
}

fn set_motion(s: &mut MotionControlUi, path: PathBuf) {
    s.motion_info = ffmpeg::probe(&path).ok();
    let d = s.motion_info.as_ref().map_or(0.0, |i| i.duration);
    s.start = 0.0;
    s.end = d.min(s.orientation.max_seconds());
    s.motion = Some(path);
}

/// The request as the window stands (the playhead frame is a placeholder path until Generate).
fn request(app: &EditorApp) -> Option<Request> {
    let s = &app.motion_control;
    let character = match s.character_from {
        CharacterFrom::File => s.character.clone()?,
        CharacterFrom::Playhead => playhead_frame_path(app),
    };
    let mut r = Request::new(character, s.motion.clone()?, s.start, s.end);
    r.model = MODELS[s.model].0.into();
    r.orientation = s.orientation;
    r.prompt = s.prompt.clone();
    r.keep_sound = s.keep_sound;
    Some(r)
}

fn out_dir(app: &EditorApp) -> PathBuf {
    video_gen::output_dir(app.project_path.as_deref()).join("motion control")
}

fn playhead_frame_path(app: &EditorApp) -> PathBuf {
    out_dir(app).join(format!("character-frame-{:.2}s.png", app.playhead))
}

fn start(app: &mut EditorApp, ctx: &Context) {
    let Some(key) = app.ai.settings.fal_key() else {
        app.notify_error(crate::ai::lipsync::NO_KEY);
        return;
    };
    let Some(req) = request(app) else { return };
    if app.motion_control.character_from == CharacterFrom::Playhead {
        let png = match crate::export::render_frame_png(&app.project, app.playhead, 1080) {
            Ok(p) => p,
            Err(e) => return app.notify_error(format!("Could not take the frame at the playhead: {e:#}")),
        };
        if let Err(e) = std::fs::create_dir_all(out_dir(app)).and_then(|_| std::fs::write(&req.character, png)) {
            return app.notify_error(format!("Could not save the frame: {e}"));
        }
    }
    let dir = out_dir(app);
    let task = Task::spawn(ctx.clone(), move |cancel, report| {
        let Some(path) = req.generate(&key, &dir, cancel, report)? else { return Ok(None) };
        let info = ffmpeg::probe(&path)?;
        Ok(Some(Generated { path, info, cost: Some(req.estimate()), job_id: String::new() }))
    });
    let s = &app.motion_control;
    app.motion_control.job = Some(Job { task, place: s.place, at: app.playhead, target: s.target });
}

/// Applies a finished job. Called every frame.
pub fn poll(app: &mut EditorApp) {
    let Some(state) = app.motion_control.job.as_ref().and_then(|j| j.task.take_finished()) else { return };
    let job = app.motion_control.job.take().expect("job");
    match state {
        TaskState::Done(gen) => {
            let (media, clip) = match (job.place, job.target.and_then(|t| app.project.clip(t).cloned())) {
                (PlaceChoice::Replace, Some(old)) => {
                    let (media, _) = video_gen::place_generated(&mut app.project, &gen, Placement::Library);
                    app.project.replace_media(&[old.id], media);
                    app.project.record_version(&old, old.id, "motion control");
                    (media, Some(old.id))
                }
                (PlaceChoice::Library, _) => video_gen::place_generated(&mut app.project, &gen, Placement::Library),
                _ => video_gen::place_generated(&mut app.project, &gen, Placement::At(job.at)),
            };
            app.selected_media = Some(media);
            if clip.is_some() {
                app.selection = clip;
            }
            if let Some(item) = app.project.media(media).cloned() {
                app.assets.ensure(&item);
            }
            let cost = gen.cost.unwrap_or(0.0);
            app.ai.session_cost += cost;
            let where_ = if clip.is_some() { "on the timeline" } else { "in the media library" };
            app.notify(format!("🕺 Motion control video ready, {where_} · about ${cost:.2}"));
        }
        TaskState::Failed(e) => app.notify_error(format!("Motion control failed: {e}")),
        TaskState::Cancelled | TaskState::Running { .. } => app.notify("Stopped waiting for motion control. The job may still finish and be billed on fal.ai."),
    }
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    if !app.motion_control.open {
        return;
    }
    let mut open = true;
    egui::Window::new(RichText::new("Motion control (Kling)").strong())
        .open(&mut open)
        .default_width(470.0)
        .resizable(false)
        .show(ctx, |ui| body(ui, ctx, app));
    app.motion_control.open = open;
}

fn body(ui: &mut Ui, ctx: &Context, app: &mut EditorApp) {
    ui.label(widgets::dim("Your character does the moves in a video of someone else: a dance, a walk, a gesture. Use videos you filmed or have the rights to."));
    ui.add_space(6.0);

    widgets::section_title(ui, "1 · Character");
    let s = &mut app.motion_control;
    ui.horizontal(|ui| {
        ui.radio_value(&mut s.character_from, CharacterFrom::File, "A picture");
        ui.radio_value(&mut s.character_from, CharacterFrom::Playhead, "The frame at the playhead");
    });
    if s.character_from == CharacterFrom::File {
        ui.horizontal(|ui| {
            if ui.button("Choose…").clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title("Character picture").add_filter("Pictures", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                    set_character(s, p);
                }
            }
            match (&s.character, s.character_size) {
                (Some(p), Some((w, h))) => ui.label(format!("{} · {w}×{h}", file_name(p))),
                (Some(p), None) => ui.label(file_name(p)),
                (None, _) => ui.label(widgets::dim("A character sheet's front view or a storyboard still: the whole body (or upper body) in view")),
            };
        });
    }

    ui.add_space(6.0);
    widgets::section_title(ui, "2 · Motion");
    ui.horizontal(|ui| {
        if ui.button("Choose video…").clicked() {
            if let Some(p) = rfd::FileDialog::new().set_title("Video of someone moving").add_filter("Videos", &["mp4", "mov", "webm", "m4v"]).pick_file() {
                set_motion(s, p);
            }
        }
        match (&s.motion, &s.motion_info) {
            (Some(p), Some(i)) => ui.label(format!("{} · {}×{} · {}", file_name(p), i.width, i.height, widgets::format_short(i.duration))),
            (Some(p), None) => ui.label(file_name(p)),
            (None, _) => ui.label(widgets::dim("Or right-click a clip → Motion control")),
        };
    });
    if s.motion.is_some() {
        let max = s.motion_info.as_ref().map_or(600.0, |i| i.duration);
        ui.horizontal(|ui| {
            ui.label("From");
            ui.add(DragValue::new(&mut s.start).speed(0.05).range(0.0..=max).suffix(" s").max_decimals(2));
            ui.label("to");
            ui.add(DragValue::new(&mut s.end).speed(0.05).range(0.0..=max).suffix(" s").max_decimals(2));
            ui.label(widgets::dim(format!("= {:.1} s", (s.end - s.start).max(0.0))));
        });
    }
    ui.horizontal(|ui| {
        for o in [Orientation::Video, Orientation::Image] {
            if ui.radio(s.orientation == o, o.label()).clicked() {
                s.orientation = o;
            }
        }
    });

    ui.add_space(6.0);
    widgets::section_title(ui, "3 · Scene and model");
    ui.add(TextEdit::singleline(&mut s.prompt).hint_text("The scene, not the moves: \"on a rooftop at night, city lights behind her\"").desired_width(f32::INFINITY));
    Grid::new("mc-grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Model");
        egui::ComboBox::from_id_salt("mc-model").selected_text(MODELS[s.model].1).width(260.0).show_ui(ui, |ui| {
            for (i, m) in MODELS.iter().enumerate() {
                ui.selectable_value(&mut s.model, i, format!("{} · ${:.3}/s", m.1, m.2));
            }
        });
        ui.end_row();
        ui.label("Sound");
        ui.checkbox(&mut s.keep_sound, "Keep the motion video's sound");
        ui.end_row();
        ui.label("Result");
        ui.horizontal(|ui| {
            ui.radio_value(&mut s.place, PlaceChoice::Playhead, "At the playhead");
            if s.target.is_some() {
                ui.radio_value(&mut s.place, PlaceChoice::Replace, "Replace this clip");
            }
            ui.radio_value(&mut s.place, PlaceChoice::Library, "Media library only");
        });
        ui.end_row();
    });

    ui.add_space(8.0);
    if let Some(job) = &app.motion_control.job {
        if let Some((p, stage)) = job.task.progress() {
            ui.add(ProgressBar::new(p).text(stage).show_percentage());
            if ui.button("Stop waiting").clicked() {
                job.task.cancel();
            }
        }
        return;
    }
    let Some(req) = request(app) else {
        ui.label(widgets::dim("Choose a character and a motion video to see the cost."));
        return;
    };
    let picture = match app.motion_control.character_from {
        CharacterFrom::File => app.motion_control.character_size,
        CharacterFrom::Playhead => Some(app.project.aspect.size_for(1080)),
    };
    let (errors, warnings) = req.check(picture, app.motion_control.motion_info.as_ref());
    // The playhead frame is written only on Generate, so its "not found" isn't a problem yet.
    let errors: Vec<_> = errors.into_iter().filter(|e| !(app.motion_control.character_from == CharacterFrom::Playhead && e.starts_with("character picture not found"))).collect();
    for e in &errors {
        ui.label(RichText::new(format!("✖ {e}")).color(theme::DANGER).small());
    }
    for w in &warnings {
        ui.label(RichText::new(format!("⚠ {w}")).small());
    }
    ui.horizontal(|ui| {
        let label = format!("🕺 Generate {:.1} s · about ${:.2}", req.seconds(), req.estimate());
        if ui.add_enabled(errors.is_empty(), Button::new(RichText::new(label).strong())).on_hover_text("Paid on fal.ai, per second of the span").clicked() {
            start(app, ctx);
        }
        ui.label(widgets::dim("Draft on 2.6 Standard, then run the keeper on Pro."));
    });
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
