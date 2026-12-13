//! The "Social assets" window: thumbnails, covers, story cards, banners, profile
//! pictures and post copy for YouTube, TikTok, Instagram, Facebook and X.
//!
//! Free by default: Ollama picks frames and writes the copy, and the pictures are
//! composed locally. A paid AI background (OpenRouter) and cloud copy are optional.

use crate::ai::image_gen::{self, Job, ThumbStyle};
use crate::ai::openrouter::Client;
use crate::ai::social_assets::{self as sa, Bg, Composed, Design, Template, PLATFORMS, PRESETS};
use crate::ai::social_copy::{self as sc, Brief, Engine, FrameScore, SocialCopy};
use crate::app::EditorApp;
use crate::media::ffmpeg;
use crate::model::Project;
use crate::task::{Task, TaskState};
use crate::ui::{theme, widgets};
use egui::{Button, Color32, Context, Grid, ProgressBar, RichText, ScrollArea, TextEdit, TextureHandle, Ui};
use std::collections::BTreeSet;
use std::path::PathBuf;

type Preview = (u32, u32, Vec<u8>);

#[derive(Clone, Debug, PartialEq)]
enum Background {
    Playhead,
    Frame(f64),
    Image(PathBuf),
    Gradient,
}

struct FramesResult {
    frames: Vec<(FrameScore, Preview)>,
    usd: f64,
    /// The vision model used; `None` = none installed (unscored candidates).
    vision: Option<String>,
}

struct Shown {
    asset: Composed,
    preview: Preview,
    tex: Option<TextureHandle>,
}

pub struct SocialAssetsUi {
    pub open: bool,
    design: Design,
    background: Background,
    use_brand: bool,
    notes: String,
    selected: BTreeSet<&'static str>,
    frames: Vec<(FrameScore, Preview, Option<TextureHandle>)>,
    frames_note: Option<String>,
    frames_job: Option<Task<FramesResult>>,
    copy: Option<SocialCopy>,
    copy_tab: &'static str,
    copy_job: Option<Task<SocialCopy>>,
    ai_bg_job: Option<Task<image_gen::Output>>,
    compose_job: Option<Task<(PathBuf, Vec<(Composed, Preview)>)>>,
    results: Vec<Shown>,
    out_dir: Option<PathBuf>,
    focused: Option<usize>,
    checks: Option<(usize, TextureHandle, TextureHandle)>,
}

impl Default for SocialAssetsUi {
    fn default() -> Self {
        Self {
            open: false,
            design: Design::default(),
            background: Background::Playhead,
            use_brand: true,
            notes: String::new(),
            selected: sa::GROUPS[0].1.iter().copied().collect(),
            frames: Vec::new(),
            frames_note: None,
            frames_job: None,
            copy: None,
            copy_tab: "YouTube",
            copy_job: None,
            ai_bg_job: None,
            compose_job: None,
            results: Vec::new(),
            out_dir: None,
            focused: None,
            checks: None,
        }
    }
}

fn texture(ctx: &Context, name: &str, p: &Preview) -> TextureHandle {
    let img = egui::ColorImage::from_rgba_unmultiplied([p.0 as usize, p.1 as usize], &p.2);
    ctx.load_texture(name, img, egui::TextureOptions::LINEAR)
}

fn preview_of(path: &std::path::Path, w: u32, h: u32, max: u32) -> Option<Preview> {
    let (pw, ph) = ffmpeg::fit_within(w, h, max, max);
    ffmpeg::extract_frame(path, 0.0, pw, ph).ok().map(|rgba| (pw, ph, rgba))
}

fn engine_is_cloud(app: &EditorApp) -> bool {
    app.ai.settings.social_engine == "cloud"
}

/// The brand kit in use (the open one, else the saved folder), if any.
fn brand_kit(app: &EditorApp) -> Option<crate::brand_kit::BrandKit> {
    app.brand_kit.kit.clone().or_else(|| crate::brand_kit::saved_folder().and_then(|f| crate::brand_kit::load(&f).ok()))
}

/// The design as it will be composed (background resolved, brand applied).
fn final_design(app: &EditorApp) -> Design {
    let s = &app.social;
    let mut d = s.design.clone();
    if s.use_brand {
        if let Some(kit) = brand_kit(app) {
            let (headline_font, body_font) = (d.font.clone(), d.body_font.clone());
            d.apply_brand(&kit);
            // Fonts chosen in the window win over the kit's.
            if headline_font != Design::default().font {
                d.font = headline_font;
            }
            if body_font != Design::default().body_font {
                d.body_font = body_font;
            }
        }
    }
    d.background = match &s.background {
        Background::Playhead => Bg::Frame(app.playhead),
        Background::Frame(t) => Bg::Frame(*t),
        Background::Image(p) => Bg::Image(p.clone()),
        Background::Gradient => Bg::Gradient,
    };
    d
}

fn bg_time(app: &EditorApp) -> f64 {
    match app.social.background {
        Background::Frame(t) => t,
        _ => app.playhead,
    }
}

pub fn poll(app: &mut EditorApp) {
    if let Some(state) = app.social.frames_job.as_ref().and_then(Task::take_finished) {
        app.social.frames_job = None;
        match state {
            TaskState::Done(r) => {
                app.ai.session_cost += r.usd;
                app.social.frames_note = match &r.vision {
                    Some(m) => Some(format!("Scored by {m}.")),
                    None => Some("No vision model in Ollama, so these are unscored. Install one with: ollama pull qwen3-vl:8b".into()),
                };
                if let Some((best, _)) = r.frames.first() {
                    if r.vision.is_some() {
                        app.social.background = Background::Frame(best.t);
                    }
                }
                app.social.frames = r.frames.into_iter().map(|(f, p)| (f, p, None)).collect();
            }
            TaskState::Failed(e) => app.notify_error(format!("Pick frames: {e}")),
            _ => {}
        }
    }
    if let Some(state) = app.social.copy_job.as_ref().and_then(Task::take_finished) {
        app.social.copy_job = None;
        match state {
            TaskState::Done(c) => {
                app.ai.session_cost += c.cost;
                if app.social.design.headline.trim().is_empty() {
                    if let Some(h) = c.headlines.first() {
                        app.social.design.headline = h.clone();
                    }
                }
                let dir = sa::output_dir(app.project_path.as_deref(), &app.project.name);
                let _ = sc::save_copy(&dir, &c);
                app.social.copy = Some(c);
            }
            TaskState::Failed(e) => app.notify_error(format!("Write copy: {e}")),
            _ => {}
        }
    }
    if let Some(state) = app.social.ai_bg_job.as_ref().and_then(Task::take_finished) {
        app.social.ai_bg_job = None;
        match state {
            TaskState::Done(out) => {
                app.ai.session_cost += out.cost.unwrap_or(0.0);
                let cost = out.cost.map_or(String::new(), |c| format!(" (${c:.3})"));
                app.notify(format!("🖼 AI background ready{cost}"));
                app.social.background = Background::Image(out.path);
            }
            TaskState::Failed(e) => app.notify_error(format!("AI background: {e}")),
            _ => {}
        }
    }
    if let Some(state) = app.social.compose_job.as_ref().and_then(Task::take_finished) {
        app.social.compose_job = None;
        match state {
            TaskState::Done((dir, out)) => {
                let warnings: Vec<String> = out.iter().flat_map(|(c, _)| c.warnings.clone()).collect();
                if let Some(c) = &app.social.copy {
                    let _ = sc::save_copy(&dir, c);
                }
                app.notify(format!("📣 {} social assets saved in {}{}", out.len(), dir.display(), if warnings.is_empty() { String::new() } else { format!(" ({} warnings)", warnings.len()) }));
                app.social.results = out.into_iter().map(|(asset, preview)| Shown { asset, preview, tex: None }).collect();
                app.social.out_dir = Some(dir);
                app.social.focused = None;
                app.social.checks = None;
            }
            TaskState::Failed(e) => app.notify_error(format!("Social assets: {e}")),
            _ => {}
        }
    }
}

fn start_frames(app: &mut EditorApp, ctx: &Context) {
    let project: Project = app.project.clone();
    let settings = app.ai.settings.clone();
    let which = settings.social_engine.clone();
    app.social.frames_note = None;
    app.social.frames.clear();
    app.social.frames_job = Some(Task::spawn(ctx.clone(), move |cancel, report| {
        report(0.0, "Finding a vision model…");
        let engine = Engine::for_vision(&settings, &which);
        let vision = engine.as_ref().map(|e| match e {
            Engine::Local { model, .. } | Engine::Cloud { model } => model.clone(),
        });
        let Some((scores, usd)) = sc::pick_frames(&project, engine.as_ref(), 4, cancel, report)? else { return Ok(None) };
        let mut frames = Vec::new();
        for f in scores {
            let (w, h, rgba) = crate::export::render_frame_rgba(&project, f.t, 120)?;
            frames.push((f, (w, h, rgba)));
        }
        Ok(Some(FramesResult { frames, usd, vision }))
    }));
}

fn start_copy(app: &mut EditorApp, ctx: &Context) {
    let d = final_design(app);
    let brief = Brief::from_project(&app.project, &app.social.notes, &d.name, &d.handle, &d.headline);
    let engine = Engine::for_text(&app.ai.settings, &app.ai.settings.social_engine);
    app.social.copy_job = Some(Task::spawn(ctx.clone(), move |_, report| {
        report(0.1, &format!("Writing with {}…", engine.label()));
        sc::write_copy(&engine, &brief).map(Some)
    }));
}

fn start_ai_background(app: &mut EditorApp, ctx: &Context) {
    let Some(key) = app.ai.settings.api_key() else {
        app.notify_error(crate::ai::openrouter::NO_KEY);
        app.ai.open_settings(ctx);
        return;
    };
    // One picture, cropped to every size: 16:9 when a landscape asset is selected.
    let landscape = app.social.selected.iter().filter_map(|id| sa::find(id)).any(|p| p.w > p.h);
    let aspect = if landscape { (16, 9) } else { (9, 16) };
    let job = Job::Thumbnail { time: bg_time(app), headline: String::new(), style: ThumbStyle::Dramatic, extra: app.social.notes.clone(), aspect: Some(aspect) };
    let project = app.project.clone();
    let dir = crate::ai::video_gen::output_dir(app.project_path.as_deref());
    let model = app.ai.settings.image_model.clone();
    app.social.ai_bg_job = Some(Task::spawn(ctx.clone(), move |_, report| {
        report(0.1, "Generating the background…");
        image_gen::run(&Client::new(key), &project, &job, &model, &dir).map(Some)
    }));
}

fn start_compose(app: &mut EditorApp, ctx: &Context) {
    let design = final_design(app);
    let presets: Vec<&'static sa::AssetPreset> = PRESETS.iter().filter(|p| app.social.selected.contains(p.id)).collect();
    let project = app.project.clone();
    let dir = sa::output_dir(app.project_path.as_deref(), &app.project.name);
    app.social.compose_job = Some(Task::spawn(ctx.clone(), move |_, report| {
        let out = sa::compose_all(&project, &design, &presets, &dir, report)?;
        let shown = out
            .into_iter()
            .map(|c| {
                let p = preview_of(&c.path, c.w, c.h, 240).unwrap_or((1, 1, vec![0, 0, 0, 255]));
                (c, p)
            })
            .collect();
        Ok(Some((dir, shown)))
    }));
}

fn go_button(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let w = ui.available_width();
    ui.add_enabled(enabled, Button::new(RichText::new(text).strong().color(Color32::BLACK)).fill(theme::ACCENT).min_size(egui::vec2(w, 30.0))).clicked()
}

fn progress(ui: &mut Ui, p: Option<(f32, String)>) {
    if let Some((f, stage)) = p {
        ui.add(ProgressBar::new(f).text(stage).animate(true));
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).strong().color(theme::ACCENT));
}

fn engine_row(ui: &mut Ui, app: &mut EditorApp) {
    ui.horizontal(|ui| {
        ui.label("AI helper");
        let mut cloud = engine_is_cloud(app);
        let before = cloud;
        ui.selectable_value(&mut cloud, false, "🦙 Ollama (free)");
        ui.selectable_value(&mut cloud, true, "☁ Cloud (≈ 1¢)");
        if cloud != before {
            app.ai.settings.social_engine = if cloud { "cloud".into() } else { "local".into() };
            let _ = app.ai.settings.save();
        }
        if !cloud {
            if app.local.models.is_empty() {
                let ctx = ui.ctx().clone();
                crate::ui::local_ai::refresh_models(app, &ctx);
            }
            let current = app.ai.settings.local_model.clone();
            egui::ComboBox::from_id_salt("social-local-model").selected_text(&current).width(180.0).show_ui(ui, |ui| {
                for m in app.local.models.clone() {
                    if m.ends_with(":cloud") || m.contains("embed") {
                        continue;
                    }
                    if ui.selectable_label(m == current, &m).clicked() {
                        app.ai.settings.local_model = m;
                        let _ = app.ai.settings.save();
                    }
                }
            });
        }
    });
}

fn background_section(ui: &mut Ui, app: &mut EditorApp) {
    section(ui, "1  Background");
    ui.horizontal_wrapped(|ui| {
        let s = &mut app.social;
        if ui.selectable_label(s.background == Background::Playhead, "Frame at playhead").clicked() {
            s.background = Background::Playhead;
        }
        if ui.selectable_label(s.background == Background::Gradient, "Brand gradient").clicked() {
            s.background = Background::Gradient;
        }
        if ui.button("Choose image…").clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                s.background = Background::Image(p);
            }
        }
    });
    let busy = app.social.frames_job.is_some();
    ui.horizontal(|ui| {
        let label = if engine_is_cloud(app) { "🔎 Pick best frames (cloud, ≈ 1¢)" } else { "🔎 Pick best frames (Ollama, free)" };
        if ui.add_enabled(!busy && !app.project.tracks.is_empty(), Button::new(label)).on_hover_text("A vision model scores frames of your edit as thumbnail backgrounds").clicked() {
            let ctx = ui.ctx().clone();
            start_frames(app, &ctx);
        }
        let ai_busy = app.social.ai_bg_job.is_some();
        if ui
            .add_enabled(!ai_busy, Button::new("🎨 AI background (paid, ≈ 7–14¢)"))
            .on_hover_text(format!("Redraws the chosen frame as a dramatic, text-free picture with {}. Text is still added here.", app.ai.settings.image_model))
            .clicked()
        {
            let ctx = ui.ctx().clone();
            start_ai_background(app, &ctx);
        }
    });
    progress(ui, app.social.frames_job.as_ref().and_then(Task::progress));
    progress(ui, app.social.ai_bg_job.as_ref().and_then(Task::progress));
    if let Some(n) = &app.social.frames_note {
        ui.label(widgets::dim(n).small());
    }
    if !app.social.frames.is_empty() {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            let current = app.social.background.clone();
            for i in 0..app.social.frames.len() {
                let (f, p, tex) = &mut app.social.frames[i];
                let tex = tex.get_or_insert_with(|| texture(&ctx, &format!("social-frame-{i}"), p));
                let chosen = current == Background::Frame(f.t);
                let size = tex.size_vec2();
                let r = ui.add(egui::ImageButton::new((tex.id(), size)).selected(chosen));
                let tip = if f.reason.is_empty() { widgets::format_time(f.t) } else { format!("{} · {:.1}/10 · {}", widgets::format_time(f.t), f.score, f.reason) };
                if r.on_hover_text(tip).clicked() {
                    app.social.background = Background::Frame(f.t);
                }
            }
        });
    }
    let now = match &app.social.background {
        Background::Playhead => format!("Using the frame at {}", widgets::format_time(app.playhead)),
        Background::Frame(t) => format!("Using the frame at {}", widgets::format_time(*t)),
        Background::Image(p) => format!("Using {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        Background::Gradient => "Using the brand colours as a gradient".into(),
    };
    ui.label(widgets::dim(now).small());
}

fn text_section(ui: &mut Ui, app: &mut EditorApp) {
    section(ui, "2  Text");
    engine_row(ui, app);
    ui.add(TextEdit::singleline(&mut app.social.notes).hint_text("Notes for the AI: what the video is, a premiere date, the vibe…").desired_width(f32::INFINITY));
    let busy = app.social.copy_job.is_some();
    if ui.add_enabled(!busy, Button::new("✍ Write headlines and captions")).clicked() {
        let ctx = ui.ctx().clone();
        start_copy(app, &ctx);
    }
    progress(ui, app.social.copy_job.as_ref().and_then(Task::progress));
    if let Some(c) = &app.social.copy {
        let heads = c.headlines.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(widgets::dim("Headlines:").small());
            for h in heads {
                if ui.selectable_label(app.social.design.headline == h, &h).clicked() {
                    app.social.design.headline = h;
                }
            }
        });
    }
    let d = &mut app.social.design;
    Grid::new("social-text").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Headline");
        ui.add(TextEdit::singleline(&mut d.headline).hint_text("2–4 words, e.g. GOLD OR RED?").desired_width(320.0));
        ui.end_row();
        ui.label("Subline");
        ui.add(TextEdit::singleline(&mut d.subline).hint_text("e.g. Desire, the music video").desired_width(320.0));
        ui.end_row();
        ui.label("Badge");
        ui.add(TextEdit::singleline(&mut d.badge).hint_text("e.g. NEW MUSIC, PREMIERES FRI 8 PM").desired_width(320.0));
        ui.end_row();
        ui.label("Name / handle");
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut d.name).hint_text("banner name").desired_width(150.0));
            ui.add(TextEdit::singleline(&mut d.handle).hint_text("@handle").desired_width(160.0));
        });
        ui.end_row();
        ui.label("Template");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut d.template, None, "Auto");
            for t in Template::PICKABLE {
                ui.selectable_value(&mut d.template, Some(t), t.label());
            }
        });
        ui.end_row();
        ui.label("Fonts");
        ui.horizontal(|ui| {
            for (salt, font) in [("social-font", &mut d.font), ("social-body-font", &mut d.body_font)] {
                egui::ComboBox::from_id_salt(salt).selected_text(crate::render::text::font_name(font)).width(140.0).show_ui(ui, |ui| {
                    for f in crate::render::text::FONTS {
                        ui.selectable_value(font, f.id.to_string(), f.name);
                    }
                });
            }
        });
        ui.end_row();
        ui.label("Colours");
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut d.accent).on_hover_text("Accent (subline, badge, bars)");
            ui.color_edit_button_srgb(&mut d.secondary).on_hover_text("Gradient background");
            ui.color_edit_button_srgb(&mut d.text_color).on_hover_text("Headline");
        });
        ui.end_row();
        ui.label("Logo");
        ui.horizontal(|ui| {
            let name = d.logo.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "none".into());
            ui.label(widgets::dim(name).small());
            if ui.small_button("Choose…").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                    d.logo = Some(p);
                }
            }
            if d.logo.is_some() && ui.small_button("✕").clicked() {
                d.logo = None;
            }
        });
        ui.end_row();
    });
    let kit = brand_kit(app);
    ui.horizontal(|ui| {
        ui.add_enabled(kit.is_some(), egui::Checkbox::new(&mut app.social.use_brand, "Use the brand kit"));
        match &kit {
            Some(k) => ui.label(widgets::dim(format!("{}: colours, fonts, logo, name, handle", k.display_name())).small()),
            None => ui.label(widgets::dim("No brand kit set (Brand kit window)").small()),
        };
    });
}

fn assets_section(ui: &mut Ui, app: &mut EditorApp) {
    section(ui, "3  Assets");
    ui.horizontal_wrapped(|ui| {
        for (name, ids) in sa::GROUPS {
            if ui.small_button(format!("+ {name}")).clicked() {
                app.social.selected.extend(ids.iter().copied());
            }
        }
        if ui.small_button("All").clicked() {
            app.social.selected = PRESETS.iter().map(|p| p.id).collect();
        }
        if ui.small_button("None").clicked() {
            app.social.selected.clear();
        }
    });
    Grid::new("social-assets").num_columns(2).spacing([10.0, 2.0]).show(ui, |ui| {
        for platform in PLATFORMS {
            ui.label(RichText::new(*platform).strong());
            ui.horizontal_wrapped(|ui| {
                for p in PRESETS.iter().filter(|p| p.platform == *platform) {
                    let mut on = app.social.selected.contains(p.id);
                    if ui.checkbox(&mut on, p.label).changed() {
                        if on {
                            app.social.selected.insert(p.id);
                        } else {
                            app.social.selected.remove(p.id);
                        }
                    }
                }
            });
            ui.end_row();
        }
    });
}

fn results_section(ui: &mut Ui, app: &mut EditorApp) {
    if app.social.results.is_empty() {
        return;
    }
    section(ui, "Results");
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        for i in 0..app.social.results.len() {
            let s = &mut app.social.results[i];
            let tex = s.tex.get_or_insert_with(|| texture(&ctx, &format!("social-result-{i}"), &s.preview));
            let size = tex.size_vec2() * (110.0 / tex.size_vec2().y.max(1.0));
            let warn = !s.asset.warnings.is_empty();
            let tip = format!("{} {}\n{} KB{}", s.asset.platform, s.asset.label, s.asset.bytes / 1024, if warn { format!("\n⚠ {}", s.asset.warnings.join("\n⚠ ")) } else { String::new() });
            let r = ui.add(egui::ImageButton::new((tex.id(), size)).selected(app.social.focused == Some(i))).on_hover_text(tip);
            if r.clicked() {
                app.social.focused = Some(i);
                app.social.checks = None;
            }
        }
    });
    if let Some(i) = app.social.focused.filter(|i| *i < app.social.results.len()) {
        let path = app.social.results[i].asset.path.clone();
        if app.social.checks.as_ref().map(|c| c.0) != Some(i) {
            if let Ok((small, grey)) = sa::checks(&path) {
                app.social.checks = Some((i, texture(&ctx, "social-check", &small), texture(&ctx, "social-grey", &grey)));
            }
        }
        let s = &app.social.results[i];
        let is_youtube = s.asset.id == "youtube-thumbnail";
        ui.label(RichText::new(format!("{} {}", s.asset.platform, s.asset.label)).strong());
        for w in &s.asset.warnings {
            ui.label(RichText::new(format!("⚠ {w}")).color(theme::DANGER).small());
        }
        if let Some((_, small, grey)) = &app.social.checks {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(widgets::dim("Phone size").small());
                    ui.image((small.id(), small.size_vec2()));
                });
                ui.vertical(|ui| {
                    ui.label(widgets::dim("Greyscale (contrast check)").small());
                    ui.image((grey.id(), grey.size_vec2()));
                });
            });
        }
        ui.horizontal(|ui| {
            if ui.button("📂 Show in folder").clicked() {
                crate::ui::library::reveal(&path);
            }
            if is_youtube && ui.button("Use as the YouTube thumbnail").on_hover_text("Uploaded with the video from File → Upload to YouTube").clicked() {
                app.project.thumbnail = Some(path.clone());
                app.notify("🖼 YouTube thumbnail set");
            }
        });
    }
}

fn copy_section(ui: &mut Ui, app: &mut EditorApp) {
    let Some(c) = app.social.copy.clone() else { return };
    section(ui, "Post copy");
    ui.horizontal(|ui| {
        for p in PLATFORMS {
            ui.selectable_value(&mut app.social.copy_tab, p, *p);
        }
    });
    let mut text = sc::platform_text(&c, app.social.copy_tab);
    ui.add(TextEdit::multiline(&mut text).desired_rows(5).desired_width(f32::INFINITY).interactive(true));
    ui.horizontal(|ui| {
        if ui.button("📋 Copy").clicked() {
            ui.ctx().copy_text(text.clone());
            app.notify(format!("{} copy copied", app.social.copy_tab));
        }
        if c.cost > 0.0 {
            ui.label(widgets::dim(format!("cost ${:.3}", c.cost)).small());
        }
    });
    for w in &c.warnings {
        ui.label(widgets::dim(format!("⚠ {w}")).small());
    }
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    if !app.social.open {
        return;
    }
    let mut open = true;
    egui::Window::new(RichText::new("📣 Social assets").strong())
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(640.0)
        .default_height(720.0)
        .show(ctx, |ui| {
            ui.label(widgets::dim("Thumbnails, covers, story cards, banners and captions for YouTube, TikTok, Instagram, Facebook and X, at each platform's exact size.").small());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                background_section(ui, app);
                ui.separator();
                text_section(ui, app);
                ui.separator();
                assets_section(ui, app);
                ui.add_space(8.0);
                let n = app.social.selected.len();
                let busy = app.social.compose_job.is_some();
                let paid = matches!(app.social.background, Background::Image(_)) || engine_is_cloud(app);
                let label = format!("📣  Generate {n} asset{}  ({})", if n == 1 { "" } else { "s" }, if paid { "composing is free" } else { "free" });
                if go_button(ui, &label, n > 0 && !busy) {
                    let ctx = ui.ctx().clone();
                    start_compose(app, &ctx);
                }
                progress(ui, app.social.compose_job.as_ref().and_then(Task::progress));
                if let Some(dir) = app.social.out_dir.clone() {
                    ui.horizontal(|ui| {
                        ui.label(widgets::dim(dir.display().to_string()).small());
                        if ui.small_button("📂 Open folder").clicked() {
                            let _ = std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg(&dir).spawn();
                        }
                    });
                }
                results_section(ui, app);
                copy_section(ui, app);
                if app.ai.session_cost > 0.0 {
                    ui.add_space(4.0);
                    ui.label(widgets::dim(format!("Spent this session: ${:.3}", app.ai.session_cost)).small());
                }
            });
        });
    if !open {
        app.social.open = false;
    }
}
