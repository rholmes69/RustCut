//! HeyGen lip-sync window (right-click a clip → 🗣 HeyGen lip-sync…, or AI menu): the
//! clip's face (a clean frame or an image file) and the song under it go to HeyGen
//! Avatar IV / Avatar 6, and the singing video comes back over the clip as a take.

use crate::ai::heygen::{self, Balance, Engine, Inputs, Options, Rendered};
use crate::ai::lipsync::Placement;
use crate::ai::motion_suggest;
use crate::ai::performance_styles::{self as styles, Framing, Style};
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
    /// Performance styles (built-in and the user's), loaded when the window opens.
    styles: Vec<Style>,
    /// The chosen style's name; `None` = the built-in genres.
    style: Option<String>,
    /// The shot is a medium shot (prompts with hands in frame are allowed).
    medium: bool,
    /// "➕ From YouTube…" section.
    yt: YoutubeForm,
    /// The shot's own scene + motion prompts (its reshoot's or storyboard shot's), which
    /// the prompt starts from; empty when none were found.
    shot_prompt: String,
}

/// Making a new style from a YouTube music video.
#[derive(Default)]
struct YoutubeForm {
    open: bool,
    url: String,
    look: String,
    notes: String,
    /// The estimate was shown once (the button asks twice).
    armed: bool,
    job: Option<Task<(Style, f64, PathBuf)>>,
}

/// Loads the styles again (after a new one is saved, or when the window opens).
fn reload_styles(h: &mut HeygenUi) {
    let (list, errors) = styles::load_all();
    h.styles = list;
    if h.style.as_ref().is_some_and(|n| !h.styles.iter().any(|s| &s.name == n)) {
        h.style = None;
    }
    if !errors.is_empty() {
        h.suggest_note = Some(format!("Some style files couldn't be read: {}", errors.join("; ")));
    }
}

fn start_style_from_video(app: &mut EditorApp, ctx: &Context) {
    let Some(key) = app.ai.settings.api_key() else {
        app.notify_error(crate::ai::openrouter::NO_KEY);
        app.ai.open_settings(ctx);
        return;
    };
    let h = &mut app.heygen;
    let (url, look, notes) = (h.yt.url.clone(), h.yt.look.clone(), h.yt.notes.clone());
    let singer = if h.male { "male" } else { "female" };
    h.yt.armed = false;
    h.yt.job = Some(Task::spawn(ctx.clone(), move |_, report| {
        report(0.2, "Gemini is watching the video…");
        let client = crate::ai::openrouter::Client::new(key);
        let (mut style, cost) = styles::from_video(&client, styles::VIDEO_MODEL, &url, singer, &look, &notes)?;
        report(0.9, "Saving the style…");
        let path = styles::save_new(&mut style)?;
        Ok(Some((style, cost, path)))
    }));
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
            styles: Vec::new(),
            style: None,
            medium: false,
            yt: YoutubeForm::default(),
            shot_prompt: String::new(),
        }
    }
}

/// Opens the window for `clip`, keeping the engine choices from last time. The length
/// starts at the clip's length, and the prompt at the scene and motion prompts the clip
/// was made from (its reshoot's, else its storyboard shot's), ready to adjust.
pub fn open(app: &mut EditorApp, ctx: &Context, clip: Id) {
    let Some(c) = app.project.clip(clip) else {
        return;
    };
    if app.heygen.job.is_some() {
        return app.notify_error("A HeyGen render is still running");
    }
    let src = crate::ai::reshoot::find_source(&app.project, clip);
    let cast: Vec<String> = src.storyboard.as_ref().map(|sb| sb.cast.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let cast: Vec<&str> = cast.iter().map(String::as_str).collect();
    let shot_prompt = heygen::prompt_from_shot(&src.description(), &src.motion(), &cast);
    let h = &mut app.heygen;
    h.frame_time = clip_export::frame_time(c, app.playhead);
    h.min_seconds = c.duration;
    h.clip = Some(clip);
    h.image = None;
    h.armed = false;
    h.suggest_note = None;
    if !shot_prompt.is_empty() {
        h.opts.motion_prompt = shot_prompt.clone();
        h.suggest_note = Some("Prompt filled in from this shot's scene and motion prompts: adjust it before generating.".into());
    }
    h.shot_prompt = shot_prompt;
    reload_styles(h);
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
    if let Some(state) = app.heygen.yt.job.as_ref().and_then(Task::take_finished) {
        app.heygen.yt.job = None;
        match state {
            TaskState::Done((style, cost, path)) => {
                let h = &mut app.heygen;
                reload_styles(h);
                h.male = style.is_male();
                h.style = Some(style.name.clone());
                h.yt.open = false;
                h.yt.url.clear();
                h.suggest_note = Some(format!("New style \"{}\": {} prompts (${cost:.2}). Check its analysis against the video before relying on it.", style.name, style.prompts.len()));
                app.notify(format!("🎭 Style \"{}\" saved (${cost:.2}): {}", style.name, path.display()));
            }
            TaskState::Failed(e) => app.notify_error(format!("New style from the video: {e}")),
            _ => {}
        }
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

/// Singer / Genre (built-in genres and performance styles) / Prompt, the shot size for
/// styles, ✨ Suggest, and the "➕ From YouTube…" form.
fn prompt_rows(ui: &mut egui::Ui, app: &mut EditorApp, c: &crate::model::Clip) {
    let h = &mut app.heygen;
    ui.horizontal(|ui| {
        ui.label("Singer");
        ComboBox::from_id_salt("heygen-singer").selected_text(if h.male { "Male" } else { "Female" }).show_ui(ui, |ui| {
            ui.selectable_value(&mut h.male, false, "Female");
            ui.selectable_value(&mut h.male, true, "Male");
        });
        // A style for the other singer doesn't apply.
        if h.style.as_ref().is_some_and(|n| h.styles.iter().any(|s| &s.name == n && s.is_male() != h.male)) {
            h.style = None;
        }
        let sets = heygen::motion_prompts(h.male);
        ui.label("Genre");
        let genre = h.genre.min(sets.len() - 1);
        let shown = h.style.clone().map(|n| format!("🎭 {n}")).unwrap_or_else(|| sets[genre].0.to_string());
        ComboBox::from_id_salt("heygen-genre").selected_text(shown).width(130.0).show_ui(ui, |ui| {
            for (i, (name, _)) in sets.iter().enumerate() {
                if ui.selectable_label(h.style.is_none() && h.genre == i, *name).clicked() {
                    h.genre = i;
                    h.style = None;
                }
            }
            let mine: Vec<&Style> = h.styles.iter().filter(|s| s.is_male() == h.male).collect();
            if !mine.is_empty() {
                ui.separator();
                for st in mine {
                    let r = ui.selectable_label(h.style.as_deref() == Some(st.name.as_str()), format!("🎭 {}", st.name));
                    let r = if st.description.is_empty() { r } else { r.on_hover_text(&st.description) };
                    if r.clicked() {
                        h.style = Some(st.name.clone());
                    }
                }
            }
        });
        ui.label("Prompt");
        let list: Vec<(String, String)> = match h.style.as_ref().and_then(|n| h.styles.iter().find(|s| &s.name == n)) {
            Some(st) => st.prompts.iter().map(|p| (format!("{} · {} · {}", p.section, p.framing.label(), p.title), p.motion.clone())).collect(),
            None => sets[genre].1.iter().map(|p| (short_prompt(p), p.to_string())).collect(),
        };
        let current = list.iter().position(|(_, m)| *m == h.opts.motion_prompt);
        let shown = current.map(|i| format!("{}. {}", i + 1, short_prompt(&list[i].0))).unwrap_or_else(|| "Pick a prompt…".into());
        ComboBox::from_id_salt("heygen-prompt").width(190.0).selected_text(shown).show_ui(ui, |ui| {
            for (i, (label, motion)) in list.iter().enumerate() {
                if ui.selectable_label(current == Some(i), format!("{}. {label}", i + 1)).on_hover_text(motion).clicked() {
                    h.opts.motion_prompt = motion.clone();
                }
            }
        });
    });
    ui.horizontal(|ui| {
        let style = app.heygen.style.clone();
        if style.is_some() {
            let h = &mut app.heygen;
            ui.label("Shot");
            ui.radio_value(&mut h.medium, false, "Close-up").on_hover_text("Chest-up or closer: prompts with raised hands or open arms are skipped");
            ui.radio_value(&mut h.medium, true, "Medium").on_hover_text("Waist up or wider: both hands in frame");
        }
        if ui.button("✨ Suggest").on_hover_text("Pick the best-fit prompt from the section and loudness under this shot, the song's tempo and its lyrics (free)").clicked() {
            let span = clip_export::audio_span(c, app.project.duration(), app.heygen.min_seconds);
            let span = (span.start, span.start + span.seconds);
            let h = &mut app.heygen;
            match style.as_ref().and_then(|n| h.styles.iter().find(|s| &s.name == n)) {
                Some(st) => {
                    let framing = if h.medium { Framing::Medium } else { Framing::CloseUp };
                    match styles::suggest(&app.project, c.id, span, st, framing) {
                        Some((pick, _)) => {
                            h.opts.motion_prompt = st.prompts[pick.prompt].motion.clone();
                            h.suggest_note = Some(pick.reason);
                        }
                        None => h.suggest_note = Some(format!("\"{}\" has no close-up prompts: switch Shot to Medium", st.name)),
                    }
                }
                None => {
                    let s = motion_suggest::suggest(&app.project, c.id, span);
                    h.genre = s.genre;
                    h.opts.motion_prompt = heygen::motion_prompts(h.male)[s.genre].1[s.prompt].to_string();
                    h.suggest_note = Some(s.reason);
                }
            }
        }
        let h = &mut app.heygen;
        if ui.small_button("➕ From YouTube…").on_hover_text("Make a new style from a music video: Gemini watches it and writes 10 prompts (paid, about 15¢)").clicked() {
            h.yt.open = !h.yt.open;
        }
        if ui.small_button("📂 Styles").on_hover_text("Open the folder with your style files").clicked() {
            match styles::ensure_user_dir() {
                Ok(d) => crate::ui::library::reveal(&d.join("README.txt")),
                Err(e) => app.notify_error(format!("Couldn't make the styles folder: {e}")),
            }
        }
    });
    if let Some(n) = &app.heygen.suggest_note {
        ui.label(widgets::dim(n).small());
    }
    youtube_form(ui, app);
}

fn youtube_form(ui: &mut egui::Ui, app: &mut EditorApp) {
    if !app.heygen.yt.open {
        return;
    }
    if let Some(job) = &app.heygen.yt.job {
        let text = job.progress().map(|(_, t)| t).unwrap_or_else(|| "Working…".into());
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(text);
        });
        return;
    }
    let mut go = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        let h = &mut app.heygen;
        ui.label(RichText::new("New style from a music video").strong());
        ui.add(TextEdit::singleline(&mut h.yt.url).desired_width(430.0).hint_text("YouTube link, e.g. https://www.youtube.com/watch?v=…"));
        ui.add(TextEdit::multiline(&mut h.yt.look).desired_rows(2).desired_width(430.0).hint_text("Your artist's look (optional), e.g. Aishyla: long dark-brown wavy hair with caramel highlights, small gold hoops…"));
        ui.add(TextEdit::singleline(&mut h.yt.notes).desired_width(430.0).hint_text("Notes for the director (optional), e.g. focus on the chorus, softer than the original"));
        let ok = styles::youtube_id(&h.yt.url).is_some();
        if !h.yt.url.trim().is_empty() && !ok {
            ui.label(RichText::new("That doesn't look like a YouTube video link.").color(crate::ui::theme::DANGER).small());
        }
        ui.label(widgets::dim(format!(
            "For a {} singer (the Singer list above). Gemini watches the video and writes 10 prompts, which are saved to your styles folder. About ${:.2} for a 4-minute video; the real charge is shown afterwards. Only the performance style is copied: the prompts never name the singer or song.",
            if h.male { "male" } else { "female" },
            styles::estimate_usd(4.0)
        )).small());
        let label = if h.yt.armed { format!("Click again to spend about ${:.2}", styles::estimate_usd(4.0)) } else { "🎭 Make the style".into() };
        if ui.add_enabled(ok, Button::new(label)).clicked() {
            if h.yt.armed { go = true } else { h.yt.armed = true }
        }
    });
    if go {
        start_style_from_video(app, ui.ctx());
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
                prompt_rows(ui, app, &c);
                let h = &mut app.heygen;
                egui::ScrollArea::vertical().max_height(110.0).id_salt("heygen-motion-prompt").auto_shrink([false, true]).show(ui, |ui| {
                    ui.add(TextEdit::multiline(&mut h.opts.motion_prompt).desired_rows(3).desired_width(450.0).hint_text("Motion prompt (optional), e.g. sings with feeling, eyes closing on the long notes"));
                });
                ui.horizontal(|ui| {
                    let n = h.opts.motion_prompt.trim().chars().count();
                    let over = h.opts.engine.is_avatar6() && n > heygen::AVATAR6_PROMPT_CHARS;
                    let count = format!("{n} characters");
                    if over {
                        ui.label(RichText::new(format!("{count}: Avatar 6 reads only the first {}", heygen::AVATAR6_PROMPT_CHARS)).small().color(egui::Color32::from_rgb(230, 170, 60)));
                    } else {
                        ui.label(widgets::dim(count).small());
                    }
                    if !h.shot_prompt.is_empty()
                        && h.opts.motion_prompt != h.shot_prompt
                        && ui.small_button("↺ Shot's prompts").on_hover_text("Put back this shot's scene and motion prompts (from its reshoot or storyboard shot)").clicked()
                    {
                        h.opts.motion_prompt = h.shot_prompt.clone();
                    }
                });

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
