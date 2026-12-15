//! HeyGen lip-sync window (right-click a clip → 🗣 HeyGen lip-sync…, or AI menu): the
//! clip's face (a clean frame or an image file) and the song under it go to HeyGen
//! Avatar IV / Avatar 6, and the singing video comes back over the clip as a take.

use crate::ai::heygen::{self, Balance, Engine, Inputs, Options, Rendered};
use crate::ai::lipsync::Placement;
use crate::ai::motion_suggest;
use crate::app::EditorApp;
use crate::clip_export;
use crate::model::Id;
use crate::task::{Task, TaskState};
use crate::ui::widgets;
use egui::{Align2, Button, ComboBox, Context, DragValue, RichText, TextEdit};
use std::path::PathBuf;

pub struct HeygenUi {
    clip: Option<Id>,
    pub opts: Options,
    /// The audio lasts at least this long (HeyGen's web app needs 10 s).
    pub min_seconds: f64,
    /// A face image chosen from disk; `None` = a clean frame of the clip.
    image: Option<PathBuf>,
    frame_time: f64,
    placement: Placement,
    key_input: String,
    balance: Option<Result<Balance, String>>,
    balance_job: Option<Task<Balance>>,
    job: Option<Task<(Rendered, Inputs)>>,
    /// The estimate was confirmed once (the Generate button asks twice).
    armed: bool,
    /// Index into `heygen::motion_prompts(male)` for the prompt dropdowns.
    genre: usize,
    /// Male singer prompts instead of female.
    male: bool,
    /// Why the last ✨ Suggest picked its prompt.
    suggest_note: Option<String>,
}

/// The first few words of a prompt, for the closed dropdown.
fn short_prompt(p: &str) -> String {
    let s: String = p.chars().take(34).collect();
    if s.len() < p.len() { format!("{}…", s.trim_end()) } else { s }
}

impl Default for HeygenUi {
    fn default() -> Self {
        Self {
            clip: None,
            opts: Options::new(Engine::AvatarIv),
            min_seconds: clip_export::HEYGEN_MIN_SECONDS,
            image: None,
            frame_time: 0.0,
            placement: Placement::Replace,
            key_input: String::new(),
            balance: None,
            balance_job: None,
            job: None,
            armed: false,
            genre: 0,
            male: false,
            suggest_note: None,
        }
    }
}

/// Opens the window for `clip`, keeping the engine choices from last time.
pub fn open(app: &mut EditorApp, ctx: &Context, clip: Id) {
    let Some(c) = app.project.clip(clip) else {
        return;
    };
    let h = &mut app.heygen;
    if h.job.is_some() {
        return app.notify_error("A HeyGen render is still running");
    }
    h.frame_time = clip_export::frame_time(c, app.playhead);
    h.clip = Some(clip);
    h.image = None;
    h.armed = false;
    h.suggest_note = None;
    refresh_balance(app, ctx);
}

/// AI menu: opens for the selected clip.
pub fn open_selected(app: &mut EditorApp, ctx: &Context) {
    match app.selection.filter(|id| app.project.clip(*id).is_some()) {
        Some(id) => open(app, ctx, id),
        None => app.notify_error("Select the shot to lip-sync first, then choose HeyGen lip-sync (or right-click the shot)"),
    }
}

fn refresh_balance(app: &mut EditorApp, ctx: &Context) {
    let Some(key) = app.ai.settings.heygen_key() else {
        return;
    };
    if app.heygen.balance_job.is_some() {
        return;
    }
    app.heygen.balance_job = Some(Task::spawn(ctx.clone(), move |_, _| {
        heygen::balance(&key).map(Some)
    }));
}

fn out_dir(app: &EditorApp) -> PathBuf {
    match &app.project_path {
        Some(p) => p
            .parent()
            .map(|d| d.join("RustCut AI").join("heygen"))
            .unwrap_or_default(),
        None => crate::util::config_dir().join("heygen"),
    }
}

fn start(app: &mut EditorApp, ctx: &Context) {
    let Some(clip) = app.heygen.clip else { return };
    let Some(key) = app.ai.settings.heygen_key() else {
        return app.notify_error("Add your HeyGen API key first");
    };
    let project = app.project.clone();
    let h = &app.heygen;
    let (image, t, min, opts) = (h.image.clone(), h.frame_time, h.min_seconds, h.opts.clone());
    let dir = out_dir(app);
    let stem = format!(
        "{} {}",
        app.project_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "clip".into()),
        widgets::format_short(project.clip(clip).map_or(0.0, |c| c.start)).replace(':', "m")
    );
    app.heygen.armed = false;
    app.heygen.job = Some(Task::spawn(ctx.clone(), move |cancel, progress| {
        progress(0.01, "Preparing the face and the audio…");
        let work = crate::media::ffmpeg::work_dir("heygen")?;
        let result = (|| {
            let inputs = heygen::prepare(&project, clip, image.as_deref(), t, min, &work)?;
            // Keep the inputs next to the result, for checking or reuse in HeyGen's app.
            std::fs::create_dir_all(&dir)?;
            let out = heygen::output_path(&dir, &stem);
            let keep = |p: &PathBuf, suffix: &str| -> anyhow::Result<PathBuf> {
                let dst = out.with_file_name(format!(
                    "{}{suffix}",
                    out.file_stem().unwrap_or_default().to_string_lossy()
                ));
                std::fs::copy(p, &dst)?;
                Ok(dst)
            };
            let inputs = Inputs {
                image: keep(&inputs.image, " face.jpg")?,
                audio: keep(&inputs.audio, " audio.mp3")?,
                span: inputs.span,
            };
            Ok(
                heygen::run(&key, &inputs, &opts, &stem, &out, cancel, progress)?
                    .map(|r| (r, inputs)),
            )
        })();
        let _ = std::fs::remove_dir_all(&work);
        result
    }));
}

pub fn poll(app: &mut EditorApp, ctx: &Context) {
    if let Some(state) = app
        .heygen
        .balance_job
        .as_ref()
        .and_then(Task::take_finished)
    {
        app.heygen.balance_job = None;
        app.heygen.balance = match state {
            TaskState::Done(b) => Some(Ok(b)),
            TaskState::Failed(e) => Some(Err(e)),
            _ => None,
        };
    }
    let Some(state) = app.heygen.job.as_ref().and_then(Task::take_finished) else {
        return;
    };
    app.heygen.job = None;
    let Some(clip) = app.heygen.clip else { return };
    match state {
        TaskState::Done((r, inputs)) => {
            let cost = match r.charged {
                Some(c) => format!("${c:.2} charged"),
                None => format!("about ${:.2}", r.estimate),
            };
            match heygen::apply(&mut app.project, clip, &r, &inputs.span, app.heygen.placement) {
                Ok(id) => {
                    if let Some(m) = app.project.clip(id).and_then(|c| c.media_id()).and_then(|m| app.project.media(m)).cloned() {
                        app.assets.ensure(&m);
                    }
                    app.selection = Some(id);
                    app.heygen.clip = None;
                    app.notify(format!(
                        "🗣 HeyGen {} placed over the shot ({cost}) — muted so the song plays; earlier takes are in the clip's Takes. File: {}",
                        app.heygen.opts.engine.label(),
                        r.path.display()
                    ));
                }
                Err(e) => app.notify_error(format!("HeyGen finished ({cost}), but it couldn't be placed: {e:#}. The video is at {}", r.path.display())),
            }
            refresh_balance(app, ctx);
        }
        TaskState::Failed(e) => {
            app.notify_error(format!("HeyGen: {e}"));
            refresh_balance(app, ctx);
        }
        TaskState::Cancelled => app.notify("HeyGen: stopped waiting. A render that had already started may still finish (and be billed) at app.heygen.com"),
        _ => {}
    }
}

fn key_section(ui: &mut egui::Ui, app: &mut EditorApp, ctx: &Context) {
    ui.horizontal(|ui| {
        ui.label("HeyGen API key");
        match (
            heygen::env_key().is_some(),
            app.ai
                .settings
                .heygen_key
                .as_deref()
                .is_some_and(|k| !k.trim().is_empty()),
        ) {
            (true, _) => {
                ui.label(widgets::dim("from HEYGEN_API_KEY"));
            }
            (false, true) => {
                ui.label(widgets::dim("saved ✓"));
                if ui.small_button("Remove").clicked() {
                    app.ai.settings.heygen_key = None;
                    let _ = app.ai.settings.save();
                    app.heygen.balance = None;
                }
            }
            (false, false) => {
                ui.add(
                    TextEdit::singleline(&mut app.heygen.key_input)
                        .password(true)
                        .hint_text("paste from app.heygen.com → API")
                        .desired_width(220.0),
                );
                if ui
                    .add_enabled(!app.heygen.key_input.trim().is_empty(), Button::new("Save"))
                    .clicked()
                {
                    app.ai.settings.heygen_key = Some(app.heygen.key_input.trim().to_string());
                    app.heygen.key_input.clear();
                    match app.ai.settings.save() {
                        Ok(()) => refresh_balance(app, ctx),
                        Err(e) => app.notify_error(format!("Could not save the key: {e:#}")),
                    }
                }
            }
        }
    });
    if app.ai.settings.heygen_key().is_some() {
        ui.horizontal(|ui| {
            let text = match &app.heygen.balance {
                _ if app.heygen.balance_job.is_some() => "Wallet: checking…".to_string(),
                Some(Ok(Balance { usd: Some(u), .. })) => format!("Wallet: ${u:.2} left"),
                Some(Ok(b)) => format!(
                    "Billing: {} (no USD wallet to show)",
                    if b.billing.is_empty() {
                        "unknown"
                    } else {
                        &b.billing
                    }
                ),
                Some(Err(e)) => format!("Wallet: {}", e.chars().take(140).collect::<String>()),
                None => "Wallet: –".to_string(),
            };
            ui.label(widgets::dim(text).small());
            if ui
                .small_button("↻")
                .on_hover_text("Check the balance again")
                .clicked()
            {
                refresh_balance(app, ctx);
            }
        });
    }
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    let Some(clip) = app.heygen.clip else { return };
    let Some(c) = app.project.clip(clip).cloned() else {
        if app.heygen.job.is_none() {
            app.heygen.clip = None;
        }
        return;
    };
    let mut open = true;
    egui::Window::new(RichText::new("🗣 HeyGen lip-sync").strong())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(470.0)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let busy = app.heygen.job.is_some();
            ui.label(format!("Shot {} – {}  ({:.1} s)", widgets::format_short(c.start), widgets::format_short(c.end()), c.duration));
            ui.label(widgets::dim("HeyGen animates the face to the song under this shot; the result goes back over the shot, muted, as a take.").small());
            ui.add_space(4.0);
            key_section(ui, app, ctx);
            ui.separator();
            ui.add_enabled_ui(!busy, |ui| {
                let h = &mut app.heygen;
                ui.label(RichText::new("Face").strong());
                ui.horizontal(|ui| {
                    if ui.radio(h.image.is_none(), "Clean frame of the shot at").clicked() {
                        h.image = None;
                    }
                    let (lo, hi) = (c.start, (c.end() - 0.01).max(c.start));
                    ui.add_enabled(h.image.is_none(), DragValue::new(&mut h.frame_time).range(lo..=hi).speed(0.05).custom_formatter(|v, _| widgets::format_time(v)));
                });
                ui.horizontal(|ui| {
                    if ui.radio(h.image.is_some(), "Image file").clicked() || ui.small_button("Choose…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg"]).pick_file() {
                            h.image = Some(p);
                        }
                    }
                    if let Some(p) = &h.image {
                        ui.label(widgets::dim(p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).small());
                    }
                });
                ui.label(widgets::dim("Use a frame where the face is large, sharp and facing the camera.").small());

                ui.add_space(4.0);
                ui.label(RichText::new("Audio").strong());
                ui.horizontal(|ui| {
                    ui.label("At least");
                    ui.add(DragValue::new(&mut h.min_seconds).range(0.0..=600.0).speed(0.5).fixed_decimals(1).suffix(" s"));
                    if ui.small_button("10 s").clicked() {
                        h.min_seconds = clip_export::HEYGEN_MIN_SECONDS;
                    }
                });
                let span = clip_export::audio_span(&c, app.project.duration(), h.min_seconds);
                let mut note = format!("{:.1} s of the song from the start of the shot", span.seconds);
                if span.lead_in > 0.005 {
                    note = format!("{:.1} s, starting {:.1} s before the shot (the song ends soon after it); lined up automatically", span.seconds, span.lead_in);
                }
                ui.label(widgets::dim(note).small());

                ui.add_space(4.0);
                ui.label(RichText::new("HeyGen").strong());
                ui.horizontal(|ui| {
                    ui.label("Engine");
                    ComboBox::from_id_salt("heygen-engine").selected_text(h.opts.engine.label()).show_ui(ui, |ui| {
                        for e in Engine::ALL {
                            if ui.selectable_value(&mut h.opts.engine, e, e.label()).changed() {
                                h.opts.normalize();
                            }
                        }
                    });
                    ui.label("Resolution");
                    ComboBox::from_id_salt("heygen-res").selected_text(h.opts.resolution.clone()).show_ui(ui, |ui| {
                        for r in h.opts.engine.resolutions() {
                            ui.selectable_value(&mut h.opts.resolution, r.to_string(), *r);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(if h.opts.engine.is_avatar6() { "Motion" } else { "Expressiveness" });
                    ComboBox::from_id_salt("heygen-expr").selected_text(h.opts.expressiveness.clone()).show_ui(ui, |ui| {
                        for x in h.opts.engine.expressiveness() {
                            ui.selectable_value(&mut h.opts.expressiveness, x.to_string(), *x);
                        }
                    });
                    if h.opts.engine.is_avatar6() {
                        ui.checkbox(&mut h.opts.fast, "Fast tier (2× price)");
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Singer");
                    ComboBox::from_id_salt("heygen-singer").selected_text(if h.male { "Male" } else { "Female" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut h.male, false, "Female");
                        ui.selectable_value(&mut h.male, true, "Male");
                    });
                    let sets = heygen::motion_prompts(h.male);
                    ui.label("Genre");
                    let genre = h.genre.min(sets.len() - 1);
                    ComboBox::from_id_salt("heygen-genre").selected_text(sets[genre].0).show_ui(ui, |ui| {
                        for (i, (name, _)) in sets.iter().enumerate() {
                            ui.selectable_value(&mut h.genre, i, *name);
                        }
                    });
                    ui.label("Prompt");
                    let prompts = &sets[h.genre.min(sets.len() - 1)].1;
                    let current = prompts.iter().position(|p| *p == h.opts.motion_prompt);
                    let shown = current.map(|i| format!("{}. {}", i + 1, short_prompt(prompts[i]))).unwrap_or_else(|| "Pick a prompt…".into());
                    ComboBox::from_id_salt("heygen-prompt").width(200.0).selected_text(shown).show_ui(ui, |ui| {
                        for (i, p) in prompts.iter().enumerate() {
                            if ui.selectable_label(current == Some(i), format!("{}. {p}", i + 1)).clicked() {
                                h.opts.motion_prompt = p.to_string();
                            }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if ui.button("✨ Suggest").on_hover_text("Pick the best-fit genre and prompt from the song's tempo, the section and loudness under this shot, and its lyrics (free)").clicked() {
                        let span = clip_export::audio_span(&c, app.project.duration(), app.heygen.min_seconds);
                        let s = motion_suggest::suggest(&app.project, c.id, (span.start, span.start + span.seconds));
                        let h = &mut app.heygen;
                        h.genre = s.genre;
                        h.opts.motion_prompt = heygen::motion_prompts(h.male)[s.genre].1[s.prompt].to_string();
                        h.suggest_note = Some(s.reason);
                    }
                    if let Some(n) = &app.heygen.suggest_note {
                        ui.label(widgets::dim(n).small());
                    }
                });
                let h = &mut app.heygen;
                ui.add(TextEdit::singleline(&mut h.opts.motion_prompt).desired_width(450.0).hint_text("Motion prompt (optional), e.g. sings with feeling, eyes closing on the long notes"));

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Place the result");
                    ui.radio_value(&mut h.placement, Placement::Replace, "Replace the shot");
                    ui.radio_value(&mut h.placement, Placement::Above, "On the track above");
                });
            });

            ui.separator();
            let span = clip_export::audio_span(&c, app.project.duration(), app.heygen.min_seconds);
            let est = app.heygen.opts.estimate(span.seconds);
            if let Some(job) = &app.heygen.job {
                if let Some((p, stage)) = job.progress() {
                    ui.add(egui::ProgressBar::new(p).text(stage).desired_width(450.0));
                }
                if ui.button("Stop waiting").on_hover_text("A render HeyGen already started keeps going and is billed").clicked() {
                    job.cancel();
                }
            } else {
                ui.label(format!(
                    "Estimate: about ${est:.2} ({:.1} s × ${:.3}/s, {}). The real charge is read from your wallet afterwards.",
                    span.seconds,
                    app.heygen.opts.engine.usd_per_second(app.heygen.opts.fast),
                    app.heygen.opts.engine.label()
                ));
                let has_key = app.ai.settings.heygen_key().is_some();
                let label = if app.heygen.armed { format!("Confirm: spend about ${est:.2}") } else { format!("🗣 Generate with HeyGen (~${est:.2})…") };
                if ui.add_enabled(has_key, Button::new(RichText::new(label).strong())).clicked() {
                    if app.heygen.armed {
                        start(app, ctx);
                    } else {
                        app.heygen.armed = true;
                    }
                }
            }
        });
    if !open {
        if let Some(job) = &app.heygen.job {
            job.cancel();
        }
        app.heygen.clip = None;
        app.heygen.armed = false;
    }
}
