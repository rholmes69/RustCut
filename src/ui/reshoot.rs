//! "Reshoot this clip" window: rewrite the prompt for one cut on the timeline, draw a
//! new still, animate it and swap it in — only that cut changes.

use crate::ai::openrouter::Client;
use crate::ai::reshoot::{self, Source};
use crate::ai::shot_breakdown::{self as breakdown, PlannedShot};
use crate::ai::storyboard::{self, Storyboard};
use crate::ai::video_gen::{Generated, VideoModel};
use crate::app::EditorApp;
use crate::model::Id;
use crate::task::{Task, TaskState};
use crate::ui::{theme, widgets};
use egui::{Align2, Button, Color32, Context, RichText, TextEdit, Ui};

const FRAME_PRICE: f64 = 0.07;
const PLAN_PRICE: f64 = 0.01;

#[derive(Default)]
pub struct ReshootUi {
    clip: Option<Id>,
    src: Source,
    description: String,
    motion: String,
    /// The user's short idea for the scene, turned into the prompts by ✨ Regenerate.
    idea: String,
    prompt_job: Option<Task<reshoot::Prompts>>,
    lead: bool,
    keep_look: bool,
    redo_lipsync: bool,
    /// The one-shot storyboard holding the drawn still.
    sb: Option<Storyboard>,
    spent: f64,
    draw_job: Option<Task<(Storyboard, f64)>>,
    animate_job: Option<Task<Animated>>,
    /// Video models that refused the current still, and the latest reason.
    refused: Vec<String>,
    refusal: Option<String>,
    /// "Break into shots" tab.
    split: bool,
    /// An accessory photo to put on a character (empty `image` = none).
    accessory: reshoot::Accessory,
    /// Show the accessory section open (opened from "Add an accessory…").
    accessory_open: bool,
    /// The accessory the current still was drawn with, kept on while animating.
    drawn_accessory: Option<reshoot::Accessory>,
    /// The affiliate product being placed (🛍 Place a product…); the reshot clip is added
    /// to its appearances when it's swapped in.
    product: Option<Id>,
    bd: Breakdown,
}

/// The "Break into shots" state: a shot list of 1–6 s shots for the clip, drawn and
/// animated shot by shot, or made as one continuous multi-shot clip.
#[derive(Default)]
struct Breakdown {
    /// Target shot length, 1–6 s.
    target: u32,
    shots: Vec<PlannedShot>,
    /// The multi-shot prompt (all shots, timecoded) — editable.
    multishot: String,
    /// The user edited the multi-shot prompt by hand (don't rebuild it from the shots).
    multishot_edited: bool,
    /// Generate as one continuous clip instead of shot by shot.
    one_clip: bool,
    sb: Option<Storyboard>,
    generated: Vec<Option<Generated>>,
    plan_job: Option<Task<(Vec<PlannedShot>, f64)>>,
    draw_job: Option<Task<(Storyboard, f64)>>,
    animate_job: Option<Task<ShotsAnimated>>,
    failure: Option<String>,
}

/// Result of animating the shots one by one: what finished, and the shot that stopped it.
struct ShotsAnimated {
    done: Vec<(usize, Generated)>,
    failed: Option<(usize, String, String)>,
}

enum Animated {
    Done(Generated),
    /// The model refused (or failed on) the still; another model may accept it.
    Refused { model: String, reason: String },
}

/// Opens the window for `clip` (from the timeline's right-click menu).
pub fn open(app: &mut EditorApp, clip: Id) {
    let src = reshoot::find_source(&app.project, clip);
    let r = &mut app.reshoot;
    *r = ReshootUi::default();
    r.description = src.description();
    r.motion = src.motion();
    r.lead = !src.no_lead();
    r.keep_look = true;
    r.redo_lipsync = src.performance;
    r.accessory = reshoot::Accessory { wearer: reshoot::default_wearer(&src, &r.description), edit_current: true, ..Default::default() };
    r.src = src;
    r.clip = Some(clip);
    r.bd.target = 3;
}

/// Opens the window with the accessory section open (right-click → Add an accessory…).
pub fn open_accessory(app: &mut EditorApp, clip: Id) {
    open(app, clip);
    app.reshoot.accessory_open = true;
}

/// Opens the window to put an affiliate product into `clip` (right-click → Place a product…
/// or 🛍 Products → Place in a shot). With `product` = None the user picks one in the window.
pub fn open_product(app: &mut EditorApp, clip: Id, product: Option<Id>) {
    open_accessory(app, clip);
    let pick = product.or_else(|| app.project.shop.products.first().map(|p| p.id));
    if let Some(id) = pick {
        use_product(app, id);
    }
}

/// Fills the accessory section from product `id`: its photo, name and how it's shown.
fn use_product(app: &mut EditorApp, id: Id) {
    let Some(p) = app.project.shop.product(id).cloned() else { return };
    let r = &mut app.reshoot;
    r.product = Some(id);
    r.accessory.image = p.photo.clone().unwrap_or_default();
    r.accessory.what = p.name.trim().to_string();
    r.accessory.mode = p.category.default_mode();
    r.accessory.edit_current = true;
}

fn has_accessory(app: &EditorApp) -> bool {
    !app.reshoot.accessory.image.as_os_str().is_empty()
}

fn busy(app: &EditorApp) -> bool {
    let r = &app.reshoot;
    r.draw_job.is_some() || r.animate_job.is_some() || r.prompt_job.is_some() || r.bd.plan_job.is_some() || r.bd.draw_job.is_some() || r.bd.animate_job.is_some()
}

/// A small "📋" button that copies `text`; true when clicked.
fn copy_button(ui: &mut Ui, text: &str, what: &str) -> bool {
    let clicked = ui.add_enabled(!text.trim().is_empty(), Button::new("📋 Copy").small()).on_hover_text(format!("Copy the {what} to the clipboard")).clicked();
    if clicked {
        ui.ctx().copy_text(text.trim().to_string());
    }
    clicked
}

fn cast_names(app: &EditorApp) -> Vec<String> {
    app.reshoot.src.storyboard.as_ref().map(|sb| sb.cast.iter().map(|c| c.name.clone()).collect()).unwrap_or_default()
}

fn rebuild_multishot(app: &mut EditorApp) {
    if !app.reshoot.bd.multishot_edited {
        let cast = cast_names(app);
        app.reshoot.bd.multishot = breakdown::timecoded_prompt(&app.reshoot.bd.shots, &cast);
    }
}

fn start_plan(app: &mut EditorApp, ctx: &Context, total: f64) {
    let Some(key) = app.ai.settings.api_key() else {
        app.notify_error(crate::ai::openrouter::NO_KEY);
        app.ai.open_settings(ctx);
        return;
    };
    let lengths = breakdown::split_lengths(total, app.reshoot.bd.target);
    let (src, desc, motion) = (app.reshoot.src.clone(), app.reshoot.description.clone(), app.reshoot.motion.clone());
    let model = app.ai.settings.edit_model.clone();
    app.reshoot.bd.plan_job = Some(Task::spawn(ctx.clone(), move |_, report| {
        report(0.2, &format!("Writing {} shots…", lengths.len()));
        Ok(Some(breakdown::plan(&Client::new(key), &model, &src, &desc, &motion, &lengths)?))
    }));
}

/// Writes the scene and motion prompts from the user's short idea (≈ 1¢).
fn start_prompts(app: &mut EditorApp, ctx: &Context, seconds: f64) {
    let Some(key) = app.ai.settings.api_key() else {
        app.notify_error(crate::ai::openrouter::NO_KEY);
        app.ai.open_settings(ctx);
        return;
    };
    let r = &app.reshoot;
    let (src, idea, desc, motion) = (r.src.clone(), r.idea.clone(), r.description.clone(), r.motion.clone());
    let model = app.ai.settings.edit_model.clone();
    app.reshoot.prompt_job = Some(Task::spawn(ctx.clone(), move |_, report| {
        report(0.3, "Writing the scene and motion prompts…");
        Ok(Some(reshoot::write_prompts(&Client::new(key), &model, &src, &idea, seconds, &desc, &motion)?))
    }));
}

/// Draws the stills: shot `only`, or every shot without one (just the first in
/// one-clip mode). The first shot keeps the current look; the rest use the first
/// shot's still as their reference, so the run stays consistent.
fn start_bd_draw(app: &mut EditorApp, ctx: &Context, only: Option<usize>) {
    let Some(clip) = app.reshoot.clip else { return };
    let Some(key) = app.ai.settings.api_key() else {
        app.notify_error(crate::ai::openrouter::NO_KEY);
        app.ai.open_settings(ctx);
        return;
    };
    let r = &app.reshoot;
    let mut sb = match &r.bd.sb {
        Some(sb) if sb.shots.len() == r.bd.shots.len() => sb.clone(),
        _ => breakdown::storyboard(&app.project, &r.src, &r.bd.shots, !r.lead, &reshoot::work_dir(app.project_path.as_deref(), clip)),
    };
    for (s, p) in sb.shots.iter_mut().zip(&r.bd.shots) {
        s.description = breakdown::scene_text(p);
        s.motion = p.motion.clone();
        s.seconds = p.seconds + breakdown::LEEWAY;
    }
    let todo: Vec<usize> = match only {
        Some(i) => vec![i],
        None if r.bd.one_clip => vec![0],
        None => (0..sb.shots.len()).filter(|&i| sb.shots[i].frame.is_none()).collect(),
    };
    let look = if r.keep_look { reshoot::current_look(&app.project, clip, &sb.dir).ok() } else { None };
    let model = app.ai.settings.image_model.clone();
    app.reshoot.bd.draw_job = Some(Task::spawn(ctx.clone(), move |cancel, report| {
        let client = Client::new(key);
        std::fs::create_dir_all(&sb.dir)?;
        let models = crate::ai::image_gen::list_models(&client).unwrap_or_default();
        let mut cost = 0.0;
        for (k, &i) in todo.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            report(k as f32 / todo.len() as f32, &format!("Drawing still {} of {} (shot {})…", k + 1, todo.len(), i + 1));
            let reference = if i == 0 { look.clone() } else { sb.shots[0].frame.clone().or_else(|| look.clone()) };
            cost += storyboard::generate_frame(&client, &mut sb, i, &model, &models, reference.as_deref())?;
        }
        Ok(Some((sb, cost)))
    }));
}

fn start_bd_animate(app: &mut EditorApp, ctx: &Context, m: VideoModel) {
    let Some(key) = app.ai.settings.api_key() else { return };
    let Some(mut sb) = app.reshoot.bd.sb.clone() else { return };
    sb.resolution = app.ai.settings.video_resolution.clone();
    for (s, p) in sb.shots.iter_mut().zip(&app.reshoot.bd.shots) {
        s.motion = p.motion.clone();
        s.seconds = p.seconds + breakdown::LEEWAY;
    }
    let todo: Vec<usize> = (0..sb.shots.len()).filter(|&i| app.reshoot.bd.generated.get(i).is_none_or(Option::is_none)).collect();
    app.reshoot.bd.failure = None;
    app.reshoot.bd.animate_job = Some(Task::spawn(ctx.clone(), move |cancel, report| {
        let client = Client::new(key);
        let mut out = ShotsAnimated { done: Vec::new(), failed: None };
        for (k, &i) in todo.iter().enumerate() {
            let n = todo.len();
            let mut sub = |p: f32, s: &str| report((k as f32 + p) / n as f32, &format!("Shot {} ({} of {n}): {s}", i + 1, k + 1));
            match storyboard::animate_shot(&client, &sb, i, &m, false, cancel, &mut sub) {
                Ok(Some(g)) => out.done.push((i, g)),
                Ok(None) => break,
                Err(e) => {
                    let (model, reason) = match reshoot::refusal(&e) {
                        Some(f) => (f.model.clone(), f.reason.clone()),
                        None => (m.id.clone(), format!("{e:#}")),
                    };
                    out.failed = Some((i, model, reason));
                    break;
                }
            }
        }
        Ok(Some(out))
    }));
}

/// One continuous clip from the multi-shot prompt, starting on shot 1's still.
/// Uses the one-shot animate job, so the result is swapped in like a normal reshoot.
fn start_multishot(app: &mut EditorApp, ctx: &Context, m: VideoModel, total: f64) {
    let Some(key) = app.ai.settings.api_key() else { return };
    let Some(sb) = app.reshoot.bd.sb.clone() else { return };
    let Some(frame) = sb.shots.first().and_then(|s| s.frame.clone()) else { return };
    let prompt = app.reshoot.bd.multishot.clone();
    let aspect = app.project.aspect;
    let res = app.ai.settings.video_resolution.clone();
    app.reshoot.refusal = None;
    app.reshoot.animate_job = Some(Task::spawn(ctx.clone(), move |cancel, report| match breakdown::generate_multishot(&Client::new(key), &frame, &prompt, &m, total, aspect, &res, &sb.dir, cancel, report) {
        Ok(g) => Ok(g.map(Animated::Done)),
        Err(e) => match reshoot::refusal(&e) {
            Some(f) => Ok(Some(Animated::Refused { model: f.model.clone(), reason: f.reason.clone() })),
            None => Err(e),
        },
    }));
}

fn start_draw(app: &mut EditorApp, ctx: &Context) {
    let Some(clip) = app.reshoot.clip else { return };
    let Some(key) = app.ai.settings.api_key() else {
        app.notify_error(crate::ai::openrouter::NO_KEY);
        app.ai.open_settings(ctx);
        return;
    };
    let Some(c) = app.project.clip(clip) else { return };
    let dir = match &app.reshoot.sb {
        Some(sb) => sb.dir.clone(),
        None => reshoot::work_dir(app.project_path.as_deref(), clip),
    };
    let r = &app.reshoot;
    let sb = reshoot::one_shot(&app.project, &r.src, &r.description, &r.motion, c.duration, !r.lead, &dir);
    let acc = has_accessory(app).then(|| r.accessory.clone());
    let want_look = r.keep_look || acc.as_ref().is_some_and(|a| a.edit_current);
    let look = if want_look { reshoot::current_look(&app.project, clip, &dir).ok() } else { None };
    let model = app.ai.settings.image_model.clone();
    app.reshoot.drawn_accessory = acc.clone();
    app.reshoot.draw_job = Some(Task::spawn(ctx.clone(), move |_, report| {
        let mut sb = sb;
        let (_, cost) = match &acc {
            Some(a) => {
                report(0.1, if a.edit_current { "Adding the accessory to the current frame…" } else { "Redrawing the scene with the accessory…" });
                reshoot::draw_accessory(&Client::new(key), &mut sb, &model, look.as_deref(), a)?
            }
            None => {
                report(0.1, "Drawing the new still…");
                reshoot::draw(&Client::new(key), &mut sb, &model, look.as_deref())?
            }
        };
        Ok(Some((sb, cost)))
    }));
}

fn start_animate(app: &mut EditorApp, ctx: &Context, m: VideoModel) {
    let Some(key) = app.ai.settings.api_key() else { return };
    let Some(mut sb) = app.reshoot.sb.clone() else { return };
    sb.resolution = app.ai.settings.video_resolution.clone();
    // Motion may have been edited after drawing.
    sb.shots[0].motion = app.reshoot.motion.trim().to_string();
    if let Some(a) = &app.reshoot.drawn_accessory {
        sb.shots[0].motion = format!("{} {}", sb.shots[0].motion, a.motion_note()).trim().to_string();
    }
    app.reshoot.refusal = None;
    app.reshoot.animate_job = Some(Task::spawn(ctx.clone(), move |cancel, report| match reshoot::animate(&Client::new(key), &sb, &m, cancel, report) {
        Ok(g) => Ok(g.map(Animated::Done)),
        Err(e) => match reshoot::refusal(&e) {
            Some(f) => Ok(Some(Animated::Refused { model: f.model.clone(), reason: f.reason.clone() })),
            None => Err(e),
        },
    }));
}

/// Makes `id` the video model (saved, like the other model pickers).
fn set_video_model(app: &mut EditorApp, id: &str) {
    app.ai.settings.video_model = id.to_string();
    let _ = app.ai.settings.save();
}

fn poll_breakdown(app: &mut EditorApp) {
    if let Some(state) = app.reshoot.bd.plan_job.as_ref().and_then(Task::take_finished) {
        app.reshoot.bd.plan_job = None;
        match state {
            TaskState::Done((shots, cost)) => {
                let bd = &mut app.reshoot.bd;
                bd.generated = vec![None; shots.len()];
                bd.shots = shots;
                bd.sb = None;
                bd.failure = None;
                bd.multishot_edited = false;
                app.reshoot.spent += cost;
                rebuild_multishot(app);
            }
            TaskState::Failed(e) => app.notify_error(format!("Shot list: {e:#}")),
            _ => {}
        }
    }
    if let Some(state) = app.reshoot.bd.draw_job.as_ref().and_then(Task::take_finished) {
        app.reshoot.bd.draw_job = None;
        match state {
            TaskState::Done((sb, cost)) => {
                app.reshoot.spent += cost;
                let bd = &mut app.reshoot.bd;
                // A redrawn still needs animating again.
                if let Some(old) = &bd.sb {
                    for (i, (a, b)) in old.shots.iter().zip(&sb.shots).enumerate() {
                        if a.frame != b.frame {
                            if let Some(g) = bd.generated.get_mut(i) {
                                *g = None;
                            }
                        }
                    }
                }
                bd.generated.resize(sb.shots.len(), None);
                bd.sb = Some(sb);
            }
            TaskState::Failed(e) => app.notify_error(format!("Drawing the stills: {e:#}")),
            _ => {}
        }
    }
    if let Some(state) = app.reshoot.bd.animate_job.as_ref().and_then(Task::take_finished) {
        app.reshoot.bd.animate_job = None;
        let Some(clip) = app.reshoot.clip else { return };
        let TaskState::Done(out) = state else {
            if let TaskState::Failed(e) = state {
                app.notify_error(format!("Animating the shots: {e:#}"));
            }
            return;
        };
        let bd = &mut app.reshoot.bd;
        for (i, g) in out.done {
            app.reshoot.spent += g.cost.unwrap_or(0.0);
            if let Some(slot) = bd.generated.get_mut(i) {
                *slot = Some(g);
            }
        }
        if let Some((i, model, reason)) = out.failed {
            bd.failure = Some(format!("Shot {} stopped: {model}: {reason}", i + 1));
            return;
        }
        if bd.generated.iter().any(Option::is_none) {
            return; // stopped by the user; finished shots are kept
        }
        let parts: Vec<_> = bd.generated.iter().flatten().zip(&bd.shots).map(|(g, s)| (g.path.clone(), g.info.clone(), s.seconds)).collect();
        match breakdown::apply(&mut app.project, clip, &parts) {
            Ok(ids) => {
                for id in &ids {
                    if let Some(m) = app.project.clip(*id).and_then(|c| c.media_id()).and_then(|m| app.project.media(m)).cloned() {
                        app.assets.ensure(&m);
                    }
                }
                app.selection = ids.first().copied();
                let spent = app.reshoot.spent;
                let n = ids.len();
                app.reshoot = ReshootUi::default();
                app.notify(format!("🎬 Clip replaced by {n} shots (${spent:.2})"));
            }
            Err(e) => app.notify_error(format!("Placing the shots: {e:#}")),
        }
    }
}

pub fn poll(app: &mut EditorApp, ctx: &Context) {
    poll_breakdown(app);
    if let Some(state) = app.reshoot.prompt_job.as_ref().and_then(Task::take_finished) {
        app.reshoot.prompt_job = None;
        match state {
            TaskState::Done(p) => {
                let r = &mut app.reshoot;
                r.spent += p.cost;
                r.description = p.description;
                r.motion = p.motion;
                r.lead = p.cast_in_shot;
                r.accessory.wearer = reshoot::default_wearer(&r.src, &r.description);
            }
            TaskState::Failed(e) => app.notify_error(format!("Regenerate prompts: {e}")),
            _ => {}
        }
    }
    if let Some(state) = app.reshoot.draw_job.as_ref().and_then(Task::take_finished) {
        app.reshoot.draw_job = None;
        match state {
            TaskState::Done((sb, cost)) => {
                app.reshoot.spent += cost;
                app.reshoot.sb = Some(sb);
                // A new still gets a fresh chance with every model.
                app.reshoot.refused.clear();
                app.reshoot.refusal = None;
            }
            TaskState::Failed(e) => app.notify_error(format!("Reshoot: {e}")),
            _ => {}
        }
    }
    if let Some(state) = app.reshoot.animate_job.as_ref().and_then(Task::take_finished) {
        app.reshoot.animate_job = None;
        let Some(clip) = app.reshoot.clip else { return };
        match state {
            TaskState::Done(Animated::Refused { model, reason }) => {
                if !app.reshoot.refused.contains(&model) {
                    app.reshoot.refused.push(model);
                }
                app.reshoot.refusal = Some(reason);
            }
            TaskState::Done(Animated::Done(g)) => match reshoot::apply(&mut app.project, clip, &g.path, g.info.clone()) {
                Ok(id) => {
                    if let Some(m) = app.project.clip(id).and_then(|c| c.media_id()).and_then(|m| app.project.media(m)).cloned() {
                        app.assets.ensure(&m);
                    }
                    app.selection = Some(id);
                    if let Some(pid) = app.reshoot.product {
                        crate::affiliate::add_clip_appearance(&mut app.project, pid, id);
                    }
                    let spent = app.reshoot.spent + g.cost.unwrap_or(0.0);
                    let redo = app.reshoot.redo_lipsync;
                    app.reshoot = ReshootUi::default();
                    if redo {
                        match crate::ai::performance::plan(&app.project, id, None) {
                            Ok(plan) => {
                                crate::ui::voice::open_lipsync(app, id);
                                app.ai.settings.lipsync_performance = true;
                                crate::ui::voice::start_performance(app, ctx, plan);
                                app.notify(format!("🎬 Clip reshot (${spent:.2}) — now redoing its lip-sync performance…"));
                            }
                            Err(e) => app.notify_error(format!("Clip reshot, but the lip-sync couldn't be redone: {e:#}")),
                        }
                    } else {
                        app.notify(format!("🎬 Clip reshot and replaced (${spent:.2}) — right-click it → Lip-sync Studio to make it sing or speak"));
                    }
                }
                Err(e) => app.notify_error(format!("Reshoot: {e:#}")),
            },
            TaskState::Failed(e) => app.notify_error(format!("Reshoot: {e}")),
            _ => {}
        }
    }
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    let Some(clip) = app.reshoot.clip else { return };
    let Some(c) = app.project.clip(clip).cloned() else {
        if !busy(app) {
            app.reshoot = ReshootUi::default();
        }
        return;
    };
    let mut open = true;
    egui::Window::new(RichText::new("🎬 Reshoot this clip").strong())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(if app.reshoot.split { 520.0 } else { 460.0 })
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            // Scroll when the content (still preview, accessory section…) is taller than
            // the screen, so the buttons at the bottom stay reachable.
            let max_h = (ctx.screen_rect().height() - 120.0).max(240.0);
            egui::ScrollArea::vertical().id_salt("reshoot-body").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            let is_busy = busy(app);
            ui.label(format!("{} – {}  ({:.1} s)", widgets::format_short(c.start), widgets::format_short(c.end()), c.duration));
            match (&app.reshoot.src.storyboard, app.reshoot.src.shot) {
                (Some(sb), Some(i)) => {
                    let uses = sb.uses(i);
                    let note = if uses > 1 { format!(" — used for {uses} cuts; only this one changes") } else { String::new() };
                    ui.label(widgets::dim(format!("From storyboard shot {}{note}. Its style and cast are kept.", i + 1)).small());
                }
                (Some(_), None) => {
                    ui.label(widgets::dim("Uses the project's storyboard style and cast.").small());
                }
                _ => {
                    ui.label(widgets::dim("No storyboard found for this clip — describe the shot from scratch.").small());
                }
            }
            ui.add_space(4.0);
            ui.add_enabled_ui(!is_busy, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut app.reshoot.split, false, "🎬 One shot");
                    ui.selectable_value(&mut app.reshoot.split, true, "🎞 Break into shots").on_hover_text("Rewrite this clip as a run of 1–6 s shots, each with its own camera angle, action and timing");
                });
            });
            ui.add_space(2.0);
            if app.reshoot.split {
                breakdown_ui(ui, app, c.duration, is_busy);
                return;
            }
            // A short idea → full scene and motion prompts.
            let mut regenerate = false;
            ui.add_enabled_ui(!is_busy, |ui| {
                ui.label("Describe the scene in a few words");
                let resp = ui.add(TextEdit::singleline(&mut app.reshoot.idea).desired_width(440.0).hint_text("e.g. Aidan wakes up and pulls off his VR headset, startled"));
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can = !app.reshoot.idea.trim().is_empty();
                let clicked = ui
                    .add_enabled(can, Button::new(format!("✨ Regenerate scene & motion prompts (≈ ${PLAN_PRICE:.2})")))
                    .on_hover_text("A language model writes the scene and motion prompts below from your idea, keeping the storyboard's style, cast, wardrobe and setting. You can still edit them before drawing.")
                    .on_disabled_hover_text("Type a short description of the scene first")
                    .clicked();
                regenerate = can && (clicked || enter);
            });
            if let Some(job) = &app.reshoot.prompt_job {
                let text = job.progress().map(|(_, t)| t).unwrap_or_else(|| "Writing the prompts…".into());
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(text);
                });
            }
            if regenerate {
                start_prompts(app, ctx, c.duration);
            }
            ui.add_space(4.0);
            ui.add_enabled_ui(!is_busy, |ui| {
                ui.horizontal(|ui| {
                    ui.label("What the new shot shows");
                    if copy_button(ui, &app.reshoot.description, "scene prompt") {
                        app.notify("Scene prompt copied");
                    }
                });
                egui::ScrollArea::vertical().max_height(160.0).id_salt("reshoot-description").auto_shrink([false, true]).show(ui, |ui| {
                    ui.add(TextEdit::multiline(&mut app.reshoot.description).desired_rows(4).desired_width(430.0).hint_text("e.g. Close-up of Aishyla singing in the pouring rain, neon reflections on her wet face"));
                });
                ui.horizontal(|ui| {
                    ui.label("Motion");
                    if copy_button(ui, &app.reshoot.motion, "motion prompt") {
                        app.notify("Motion prompt copied");
                    }
                });
                ui.add(TextEdit::singleline(&mut app.reshoot.motion).desired_width(440.0).hint_text("e.g. slow push-in, she tilts her head up"));
                let has_people = app.reshoot.src.storyboard.as_ref().is_some_and(|sb| sb.character.is_some() || !sb.cast.is_empty());
                if has_people {
                    ui.checkbox(&mut app.reshoot.lead, "The lead / cast appear in this shot").on_hover_text("Untick for shots of other people or places");
                }
                ui.checkbox(&mut app.reshoot.keep_look, "Keep the current shot's look (wardrobe, setting, colours)");
                accessory_ui(ui, app);
                if app.reshoot.src.performance {
                    let est = (c.duration.ceil() + 1.0) * crate::ai::performance::usd_per_second(&app.ai.settings.performance_model);
                    ui.checkbox(&mut app.reshoot.redo_lipsync, format!("Redo the lip-sync performance afterwards (≈ ${est:.2})")).on_hover_text("This clip was lip-synced; the new footage needs it again (fal.ai Seedance)");
                }
            });
            ui.separator();

            // Still preview.
            let frame = app.reshoot.sb.as_ref().and_then(|sb| sb.shots[0].frame.clone());
            if let Some(path) = &frame {
                let (rw, rh) = app.project.aspect.ratio();
                let w = 440.0_f32;
                let h = (w * rh as f32 / rw as f32).min(300.0);
                let w = h * rw as f32 / rh as f32;
                let tex = crate::ui::storyboard::thumb(app, ui, path);
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                    match tex {
                        Some(t) => ui.painter().image(t, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE),
                        None => ui.painter().rect_filled(rect, 4.0, theme::SURFACE),
                    }
                });
            }

            if let Some(job) = &app.reshoot.draw_job {
                let text = job.progress().map(|(_, t)| t).unwrap_or_else(|| "Drawing…".into());
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(text);
                });
                return;
            }
            if let Some(job) = &app.reshoot.animate_job {
                let (p, text) = job.progress().unwrap_or((0.0, "Animating…".into()));
                let mut cancel = false;
                ui.horizontal(|ui| {
                    ui.add(egui::ProgressBar::new(p).desired_width(340.0).text(text).animate(true));
                    cancel = ui.small_button("Stop").on_hover_text("Stop waiting (a submitted job may still be billed)").clicked();
                });
                if cancel {
                    job.cancel();
                }
                return;
            }

            let acc = has_accessory(app);
            let can_draw = !app.reshoot.description.trim().is_empty() || (acc && app.reshoot.accessory.edit_current);
            ui.horizontal(|ui| {
                let label = match (acc, frame.is_some()) {
                    (true, _) => format!("🕶 Draw with the accessory (≈ ${FRAME_PRICE:.2})"),
                    (false, true) => format!("↻ Redraw still (≈ ${FRAME_PRICE:.2})"),
                    (false, false) => format!("🎨 Draw new still (≈ ${FRAME_PRICE:.2})"),
                };
                if ui.add_enabled(can_draw, Button::new(label)).on_disabled_hover_text("Describe the new shot first").clicked() {
                    start_draw(app, ui.ctx());
                }
                if app.reshoot.spent > 0.0 {
                    ui.label(widgets::dim(format!("spent ${:.2}", app.reshoot.spent)));
                }
            });

            if let Some(mut sb) = app.reshoot.sb.clone().filter(|_| frame.is_some()) {
                sb.resolution = app.ai.settings.video_resolution.clone();
                crate::ui::video_gen::ensure_models(app, ui.ctx());
                let models: Vec<VideoModel> = app.video_gen.models.iter().filter(|m| m.first_frame).cloned().collect();
                let Some(m) = models.iter().find(|m| m.id == app.ai.settings.video_model).cloned().or_else(|| models.first().cloned()) else {
                    ui.spinner();
                    return;
                };
                let price = |x: &VideoModel| reshoot::estimate_animation(&sb, x).map_or("price on openrouter.ai".to_string(), |c| format!("≈ ${c:.2}"));
                ui.horizontal(|ui| {
                    ui.label("Video model");
                    egui::ComboBox::from_id_salt("reshoot-vmodel").selected_text(&m.id).width(330.0).show_ui(ui, |ui| {
                        for x in &models {
                            let refused = app.reshoot.refused.contains(&x.id);
                            let mark = if refused { "✖ " } else { "" };
                            let item = ui.selectable_label(x.id == m.id, format!("{mark}{}  ·  {}", x.id, price(x)));
                            let item = if refused { item.on_hover_text("Refused this still") } else { item };
                            if item.clicked() {
                                set_video_model(app, &x.id);
                            }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Resolution");
                    crate::ui::video_gen::resolution_picker(ui, app, "reshoot-res", |k| {
                        let mut s = sb.clone();
                        s.resolution = k.to_string();
                        reshoot::estimate_animation(&s, &m)
                    });
                });

                if let Some(reason) = app.reshoot.refusal.clone() {
                    let who = app.reshoot.refused.last().cloned().unwrap_or_default();
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("✖ {who} refused this still: {reason}")).color(theme::DANGER).small());
                    match reshoot::next_model(&sb, &models, &app.reshoot.refused).cloned() {
                        Some(next) => {
                            if ui.button(format!("↻ Try again with {} ({})", next.id, price(&next))).on_hover_text("Same still, a model with a different content filter").clicked() {
                                set_video_model(app, &next.id);
                                start_animate(app, ui.ctx(), next);
                                return;
                            }
                        }
                        None => {
                            ui.label(RichText::new("Every image-to-video model has refused this still.").color(theme::DANGER).small());
                        }
                    }
                    ui.label(widgets::dim("Or redraw the still with a changed description (e.g. more covering clothing).").small());
                    ui.add_space(4.0);
                }

                let w = ui.available_width();
                let button = ui.add(Button::new(RichText::new(format!("🎬 Animate & replace this clip ({})", price(&m))).strong().color(Color32::BLACK)).fill(theme::ACCENT).min_size(egui::vec2(w, 30.0)));
                let button = if app.reshoot.refused.contains(&m.id) { button.on_hover_text(format!("{} already refused this still", m.id)) } else { button };
                if button.clicked() {
                    start_animate(app, ui.ctx(), m);
                }
            }
            });
        });
    if !open && !busy(app) {
        app.reshoot = ReshootUi::default();
    }
}

/// The "🕶 Add an accessory from a photo" section of the one-shot reshoot.
fn accessory_ui(ui: &mut Ui, app: &mut EditorApp) {
    use crate::affiliate::PlaceMode;
    let cast = cast_names(app);
    egui::CollapsingHeader::new("🕶 Add an accessory or 🛍 product from a photo")
        .id_salt("reshoot-accessory")
        .default_open(app.reshoot.accessory_open)
        .show(ui, |ui| {
            ui.label(widgets::dim("Sunglasses, a shirt, champagne coupes, a vase… Put it on or in a character's hands, or in the scene, then animate with this shot's prompt.").small());
            if !app.project.shop.products.is_empty() {
                let current = app.reshoot.product.and_then(|id| app.project.shop.product(id)).map(|p| p.name.clone()).unwrap_or_else(|| "none".into());
                let mut picked = None;
                ui.horizontal(|ui| {
                    ui.label("🛍 Product");
                    egui::ComboBox::from_id_salt("reshoot-product").selected_text(current).width(220.0).show_ui(ui, |ui| {
                        if ui.selectable_label(app.reshoot.product.is_none(), "none (not a product)").clicked() {
                            picked = Some(None);
                        }
                        for p in &app.project.shop.products {
                            if ui.selectable_label(app.reshoot.product == Some(p.id), &p.name).clicked() {
                                picked = Some(Some(p.id));
                            }
                        }
                    });
                });
                match picked {
                    Some(Some(id)) => use_product(app, id),
                    Some(None) => app.reshoot.product = None,
                    None => {}
                }
            }
            ui.horizontal(|ui| {
                for m in [PlaceMode::Wear, PlaceMode::Hold, PlaceMode::Place] {
                    ui.radio_value(&mut app.reshoot.accessory.mode, m, m.label());
                }
            });
            let image = app.reshoot.accessory.image.clone();
            ui.horizontal(|ui| {
                if !image.as_os_str().is_empty() {
                    if let Some(t) = crate::ui::storyboard::thumb(app, ui, &image) {
                        ui.image((t, egui::vec2(56.0, 56.0)));
                    }
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if ui.button("📂 Choose photo…").clicked() {
                            if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                                app.reshoot.accessory.image = p;
                            }
                        }
                        if !image.as_os_str().is_empty() {
                            ui.label(widgets::dim(image.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).small());
                            if ui.small_button("✕").on_hover_text("No accessory").clicked() {
                                app.reshoot.accessory.image = Default::default();
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(match app.reshoot.accessory.mode {
                            PlaceMode::Wear => "Worn by",
                            PlaceMode::Hold => "Held by",
                            PlaceMode::Place => "Near",
                        });
                        ui.add(TextEdit::singleline(&mut app.reshoot.accessory.wearer).desired_width(120.0).hint_text("the main character"));
                        if !cast.is_empty() {
                            egui::ComboBox::from_id_salt("reshoot-acc-wearer").selected_text("cast").width(70.0).show_ui(ui, |ui| {
                                for n in &cast {
                                    if ui.selectable_label(app.reshoot.accessory.wearer == *n, n).clicked() {
                                        app.reshoot.accessory.wearer = n.clone();
                                    }
                                }
                            });
                        }
                    });
                });
            });
            ui.add(TextEdit::singleline(&mut app.reshoot.accessory.what).desired_width(420.0).hint_text("What it is, e.g. rimless gradient sunglasses with silver arms"));
            ui.radio_value(&mut app.reshoot.accessory.edit_current, true, "Edit the current frame (the scene stays as it is)");
            ui.radio_value(&mut app.reshoot.accessory.edit_current, false, "Redraw the scene from the prompt above, with it");
            ui.label(widgets::dim("Logos and text on the item are left off. Needs an image model that takes references (e.g. Gemini).").small());
        });
}

/// The "Break into shots" tab: shot length, the shot list (each with Copy buttons),
/// the multi-shot prompt, then generation shot by shot or as one continuous clip.
fn breakdown_ui(ui: &mut Ui, app: &mut EditorApp, total: f64, is_busy: bool) {
    let ctx = ui.ctx().clone();
    ui.add_enabled_ui(!is_busy, |ui| {
        ui.horizontal(|ui| {
            ui.label("Shot length");
            for s in 1..=6u32 {
                ui.selectable_value(&mut app.reshoot.bd.target, s, format!("{s} s"));
            }
        });
        let lengths = breakdown::split_lengths(total, app.reshoot.bd.target);
        ui.label(widgets::dim(format!("{} shots of about {:.1} s for this {:.1} s clip. Short shots (1–2 s) suit inserts and reactions; 5–6 s suit one continuous move.", lengths.len(), lengths[0], total)).small());
        ui.checkbox(&mut app.reshoot.keep_look, "Keep the current shot's look (wardrobe, setting, colours)");
        let label = if app.reshoot.bd.shots.is_empty() { format!("✍ Write the shot list (≈ ${PLAN_PRICE:.2})") } else { format!("↻ Rewrite the shot list (≈ ${PLAN_PRICE:.2})") };
        if ui.button(label).on_hover_text("A language model writes each shot's type, first frame and one move, from this clip's description and the storyboard's style and cast").clicked() {
            start_plan(app, &ctx, total);
        }
    });
    if let Some(job) = &app.reshoot.bd.plan_job {
        let text = job.progress().map(|(_, t)| t).unwrap_or_else(|| "Writing the shot list…".into());
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(text);
        });
        return;
    }
    if app.reshoot.bd.shots.is_empty() {
        return;
    }
    ui.separator();

    // The shot list.
    let mut changed = false;
    let mut redraw: Option<usize> = None;
    egui::ScrollArea::vertical().max_height(330.0).id_salt("reshoot-shots").show(ui, |ui| {
        let mut t = 0.0;
        let n = app.reshoot.bd.shots.len();
        for i in 0..n {
            let frame = app.reshoot.bd.sb.as_ref().and_then(|sb| sb.shots.get(i)).and_then(|s| s.frame.clone());
            let made = app.reshoot.bd.generated.get(i).is_some_and(Option::is_some);
            ui.add_enabled_ui(!is_busy, |ui| {
                ui.horizontal(|ui| {
                    let s = &mut app.reshoot.bd.shots[i];
                    ui.label(RichText::new(format!("Shot {}", i + 1)).strong());
                    ui.label(widgets::dim(format!("{}–{} s", widgets::format_short(t), widgets::format_short(t + s.seconds))).small());
                    if i + 1 < n {
                        changed |= ui.add(egui::DragValue::new(&mut s.seconds).range(breakdown::MIN_SHOT..=breakdown::MAX_SHOT).speed(0.05).fixed_decimals(1).suffix(" s")).on_hover_text("1–6 s; the last shot takes up the rest of the clip").changed();
                    } else {
                        ui.label(widgets::dim(format!("{:.1} s", s.seconds)).small());
                    }
                    changed |= ui.add(TextEdit::singleline(&mut s.size).desired_width(130.0).hint_text("shot type")).changed();
                    if made {
                        ui.label(RichText::new("✔ animated").color(theme::ACCENT).small());
                    }
                });
                ui.horizontal(|ui| {
                    if let Some(path) = &frame {
                        let tex = crate::ui::storyboard::thumb(app, ui, path);
                        let (rw, rh) = app.project.aspect.ratio();
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(96.0, 96.0 * rh as f32 / rw as f32), egui::Sense::click());
                        match tex {
                            Some(tx) => ui.painter().image(tx, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE),
                            None => ui.painter().rect_filled(rect, 4.0, theme::SURFACE),
                        };
                        if resp.on_hover_text(format!("Redraw shot {}'s still (≈ ${FRAME_PRICE:.2})", i + 1)).clicked() {
                            redraw = Some(i);
                        }
                    }
                    ui.vertical(|ui| {
                        let w = if frame.is_some() { 360.0 } else { 470.0 };
                        let s = &mut app.reshoot.bd.shots[i];
                        changed |= ui.add(TextEdit::multiline(&mut s.description).desired_rows(2).desired_width(w).hint_text("the first frame")).changed();
                        changed |= ui.add(TextEdit::singleline(&mut s.motion).desired_width(w).hint_text("one camera move and one action")).changed();
                        ui.horizontal(|ui| {
                            let scene = breakdown::scene_text(&app.reshoot.bd.shots[i]);
                            let motion = app.reshoot.bd.shots[i].motion.clone();
                            if copy_button(ui, &scene, "scene prompt") {
                                app.notify(format!("Shot {} scene prompt copied", i + 1));
                            }
                            ui.label(widgets::dim("scene").small());
                            if copy_button(ui, &motion, "motion prompt") {
                                app.notify(format!("Shot {} motion prompt copied", i + 1));
                            }
                            ui.label(widgets::dim("motion").small());
                        });
                    });
                });
            });
            t += app.reshoot.bd.shots[i].seconds;
            ui.add_space(4.0);
        }
    });
    if changed {
        if !breakdown::fit_to(&mut app.reshoot.bd.shots, total) {
            ui.label(RichText::new("The last shot is outside 1–6 s: shorten or lengthen the others.").color(theme::DANGER).small());
        }
        rebuild_multishot(app);
    }
    if let Some(i) = redraw {
        start_bd_draw(app, &ctx, Some(i));
        return;
    }

    // The multi-shot prompt.
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Multi-shot prompt").strong()).on_hover_text("One prompt for the whole run: every shot with its camera angle, action and timing, for one continuous scene");
        if copy_button(ui, &app.reshoot.bd.multishot, "multi-shot prompt") {
            app.notify("Multi-shot prompt copied");
        }
        if app.reshoot.bd.multishot_edited && ui.small_button("↻ Rebuild from the shots").clicked() {
            app.reshoot.bd.multishot_edited = false;
            rebuild_multishot(app);
        }
    });
    ui.add_enabled_ui(!is_busy, |ui| {
        egui::ScrollArea::vertical().max_height(180.0).id_salt("reshoot-multishot").auto_shrink([false, true]).show(ui, |ui| {
            if ui.add(TextEdit::multiline(&mut app.reshoot.bd.multishot).desired_rows(5).desired_width(490.0).font(egui::TextStyle::Monospace)).changed() {
                app.reshoot.bd.multishot_edited = true;
            }
        });
    });

    // Progress of a running job.
    for (job, what) in [(app.reshoot.bd.draw_job.as_ref().map(|j| (j.progress(), true)), "Drawing…"), (app.reshoot.bd.animate_job.as_ref().map(|j| (j.progress(), true)), "Animating…"), (app.reshoot.animate_job.as_ref().map(|j| (j.progress(), true)), "Generating…")] {
        if let Some((p, _)) = job {
            let (f, text) = p.unwrap_or((0.0, what.into()));
            ui.add(egui::ProgressBar::new(f).desired_width(500.0).text(text).animate(true));
        }
    }
    if is_busy {
        let stop = ui.small_button("Stop").on_hover_text("Stop after the current step (a submitted job may still be billed)").clicked();
        if stop {
            for j in [app.reshoot.bd.draw_job.as_ref().map(|j| j as &dyn Cancel), app.reshoot.bd.animate_job.as_ref().map(|j| j as &dyn Cancel), app.reshoot.animate_job.as_ref().map(|j| j as &dyn Cancel)].into_iter().flatten() {
                j.stop();
            }
        }
        return;
    }

    // Generate.
    ui.separator();
    let n = app.reshoot.bd.shots.len();
    ui.horizontal(|ui| {
        ui.radio_value(&mut app.reshoot.bd.one_clip, false, format!("Shot by shot ({n} stills + {n} videos)")).on_hover_text("Each shot is drawn and animated on its own: the most control, each cut lands exactly");
        ui.radio_value(&mut app.reshoot.bd.one_clip, true, "One continuous clip (1 still + 1 video)").on_hover_text("The multi-shot prompt makes the whole run in one video, starting on shot 1's still: cheaper and flows as one scene, but the model times the cuts");
    });
    if let Some(f) = &app.reshoot.bd.failure {
        ui.label(RichText::new(format!("✖ {f}")).color(theme::DANGER).small());
        ui.label(widgets::dim("Finished shots are kept. Pick another model and animate again, or redraw that shot's still.").small());
    }
    if let Some(reason) = &app.reshoot.refusal {
        let who = app.reshoot.refused.last().cloned().unwrap_or_default();
        ui.label(RichText::new(format!("✖ {who} refused: {reason}")).color(theme::DANGER).small());
    }
    let one_clip = app.reshoot.bd.one_clip;
    let sb = app.reshoot.bd.sb.clone();
    let need: Vec<usize> = match &sb {
        Some(sb) if one_clip => if sb.shots[0].frame.is_some() { vec![] } else { vec![0] },
        Some(sb) => (0..sb.shots.len()).filter(|&i| sb.shots[i].frame.is_none()).collect(),
        None => if one_clip { vec![0] } else { (0..n).collect() },
    };
    let ok_lengths = app.reshoot.bd.shots.iter().all(|s| s.seconds >= breakdown::MIN_SHOT.min(total) - 1e-6 && s.seconds <= breakdown::MAX_SHOT + 1e-6);
    if !need.is_empty() {
        let label = if need.len() == 1 { format!("🎨 Draw shot {}'s still (≈ ${FRAME_PRICE:.2})", need[0] + 1) } else { format!("🎨 Draw {} stills (≈ ${:.2})", need.len(), FRAME_PRICE * need.len() as f64) };
        if ui.add_enabled(ok_lengths, Button::new(label)).clicked() {
            start_bd_draw(app, &ctx, None);
        }
        if app.reshoot.spent > 0.0 {
            ui.label(widgets::dim(format!("spent ${:.2}", app.reshoot.spent)));
        }
        return;
    }
    let Some(mut sb) = sb else { return };
    sb.resolution = app.ai.settings.video_resolution.clone();
    crate::ui::video_gen::ensure_models(app, &ctx);
    let all: Vec<VideoModel> = app.video_gen.models.iter().filter(|m| m.first_frame).cloned().collect();
    let models = if one_clip { breakdown::multishot_models(&all, total) } else { all };
    if models.is_empty() {
        ui.spinner();
        return;
    }
    let m = models.iter().find(|m| m.id == app.ai.settings.video_model).cloned().unwrap_or_else(|| models[0].clone());
    let todo: Vec<usize> = (0..n).filter(|&i| app.reshoot.bd.generated.get(i).is_none_or(Option::is_none)).collect();
    let aspect = app.project.aspect;
    let cost = |x: &VideoModel, res: &str| -> Option<f64> {
        if one_clip {
            breakdown::estimate_multishot(x, total, aspect, res)
        } else {
            let mut s = sb.clone();
            s.resolution = res.to_string();
            storyboard::estimate_video_cost(&s, &todo, x, false).map(|(c, _)| c)
        }
    };
    let price = |x: &VideoModel| -> String { cost(x, &sb.resolution).map_or("price on openrouter.ai".into(), |c| format!("≈ ${c:.2}")) };
    ui.horizontal(|ui| {
        ui.label("Video model");
        egui::ComboBox::from_id_salt("reshoot-bd-vmodel").selected_text(&m.id).width(360.0).show_ui(ui, |ui| {
            for x in &models {
                if ui.selectable_label(x.id == m.id, format!("{}  ·  {}", x.id, price(x))).clicked() {
                    set_video_model(app, &x.id);
                }
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label("Resolution");
        crate::ui::video_gen::resolution_picker(ui, app, "reshoot-bd-res", |k| cost(&m, k));
    });
    if one_clip {
        ui.label(widgets::dim(format!("Only models that can make {:.0} s in one clip are listed. Multi-shot prompts work best on Seedance; keep a run to 10–15 s.", total.ceil())).small());
    }
    let w = ui.available_width();
    let label = if one_clip { format!("🎬 Generate one {:.0} s clip & replace ({})", total.ceil(), price(&m)) } else { format!("🎬 Animate {} shot{} & replace the clip ({})", todo.len(), if todo.len() == 1 { "" } else { "s" }, price(&m)) };
    if ui.add_enabled(ok_lengths, Button::new(RichText::new(label).strong().color(Color32::BLACK)).fill(theme::ACCENT).min_size(egui::vec2(w, 30.0))).clicked() {
        if one_clip {
            start_multishot(app, &ctx, m, total);
        } else {
            start_bd_animate(app, &ctx, m);
        }
    }
    if app.reshoot.spent > 0.0 {
        ui.label(widgets::dim(format!("spent ${:.2}", app.reshoot.spent)));
    }
}

/// Lets the Stop button cancel any of the window's jobs.
trait Cancel {
    fn stop(&self);
}
impl<T: Send + 'static> Cancel for Task<T> {
    fn stop(&self) {
        self.cancel();
    }
}
