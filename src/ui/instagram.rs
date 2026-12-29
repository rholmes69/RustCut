//! Instagram window (File → 📸 Post to Instagram…): connect the account, make a 9:16 Reel cut
//! from the finished video, write the caption, check it against Instagram's limits, and post it
//! after a confirmation. See `crate::instagram`.

use crate::app::EditorApp;
use crate::instagram::{self as ig, Account, Details, Published, ReelCut, VideoFacts};
use crate::task::{Task, TaskState};
use crate::ui::{theme, widgets};
use egui::{Context, RichText, ScrollArea, TextEdit};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct InstagramUi {
    pub open: bool,
    account: Option<Account>,
    app_id: String,
    app_secret: String,
    pasted_token: String,
    sign_in: Option<Task<Account>>,
    login_url: Arc<Mutex<String>>,
    video: Option<PathBuf>,
    facts: Option<Result<VideoFacts, String>>,
    details: Details,
    cut: ReelCut,
    cut_job: Option<Task<PathBuf>>,
    job: Option<Task<Published>>,
    /// Asking "post this publicly?" before the upload starts.
    confirming: bool,
    last: Option<Published>,
    quota: Option<(u64, u64)>,
    filled_for: Option<String>,
    error: Option<String>,
}

impl InstagramUi {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    fn account(&mut self) -> &Account {
        self.account.get_or_insert_with(ig::load)
    }
    fn set_video(&mut self, p: PathBuf) {
        self.facts = Some(ig::video_facts(&p).map_err(|e| format!("{e:#}")));
        if self.cut.source.as_os_str().is_empty() || self.video.as_ref() == Some(&self.cut.source) {
            self.cut.source = p.clone();
        }
        self.video = Some(p);
    }
}

/// Opens the window for `video` (or the last export), with a caption from the project.
pub fn open_for(app: &mut EditorApp, video: Option<PathBuf>) {
    let video = video.or_else(|| app.last_export.clone().filter(|p| p.is_file()));
    if let Some(v) = video {
        app.instagram.set_video(v);
    }
    if app.instagram.filled_for.as_deref() != Some(app.project.name.as_str()) {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some(d) = app.project_path.as_deref().and_then(|p| p.parent()) {
            dirs.push(d.to_path_buf());
        }
        if let Some(d) = app.instagram.video.as_deref().and_then(|p| p.parent()) {
            dirs.push(d.to_path_buf());
        }
        let facts = crate::youtube::song_facts(&dirs);
        let lyric = app.project.name.to_ascii_lowercase().contains("lyric");
        let i = &mut app.instagram;
        i.details.caption = ig::suggest_caption(&facts.artist, &facts.song, &facts.genre, lyric);
        i.details.ai_generated = crate::youtube::uses_ai_media(&app.project);
        i.cut.title = facts.song.clone();
        i.cut.subtitle = facts.artist.to_uppercase();
        i.filled_for = Some(app.project.name.clone());
    }
    let a = ig::load();
    app.instagram.app_id = a.app_id.clone();
    app.instagram.app_secret = a.app_secret.clone();
    app.instagram.account = Some(a);
    app.instagram.open = true;
}

pub fn poll(app: &mut EditorApp) {
    let i = &mut app.instagram;
    if let Some(state) = i.sign_in.as_ref().and_then(|t| t.take_finished()) {
        i.sign_in = None;
        match state {
            TaskState::Done(a) => {
                i.account = Some(a);
                i.error = None;
            }
            TaskState::Failed(e) => i.error = Some(format!("Instagram sign-in failed: {e}")),
            _ => {}
        }
    }
    if let Some(state) = i.cut_job.as_ref().and_then(|t| t.take_finished()) {
        i.cut_job = None;
        match state {
            TaskState::Done(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                i.set_video(p);
                app.notify(format!("Made the Reel cut \"{name}\""));
            }
            TaskState::Failed(e) => i.error = Some(format!("Making the Reel failed: {e}")),
            _ => {}
        }
    }
    let i = &mut app.instagram;
    if let Some(state) = i.job.as_ref().and_then(|t| t.take_finished()) {
        i.job = None;
        match state {
            TaskState::Done(p) => {
                i.quota = i.account.as_ref().and_then(|a| a.page()).and_then(|pg| ig::publishing_limit(pg).ok());
                let msg = format!("Posted the Reel to @{} > {}", p.username, p.permalink);
                i.last = Some(p);
                app.notify(msg);
            }
            TaskState::Failed(e) => {
                i.error = Some(e.clone());
                app.notify_error(format!("Instagram post failed: {e}"));
            }
            _ => app.notify("Cancelled the Instagram post (nothing was posted)"),
        }
    }
}

fn counter(ui: &mut egui::Ui, label: &str, n: usize, max: usize) {
    let color = if n > max { theme::DANGER } else { theme::TEXT_DIM };
    ui.label(RichText::new(format!("{label} {n}/{max}")).size(11.0).color(color));
}

fn connect_ui(ui: &mut egui::Ui, ctx: &Context, i: &mut InstagramUi) {
    ui.label(RichText::new("Connect Instagram").strong());
    ui.label(widgets::dim(
        "RustCut posts through Meta's Instagram API. One-time setup:\n\
         1. In the Instagram app: Settings → Account type and tools → Switch to professional account (Creator or Business).\n\
         2. Link it to a Facebook Page (not a personal profile): Accounts Center → Accounts, or the Page's Settings → Linked accounts.\n\
         3. At developers.facebook.com → My Apps → Create app → \"Other\" → Business. Add the products Facebook Login for Business and Instagram.\n\
         4. In Facebook Login for Business → Settings, add the redirect URI below to \"Valid OAuth Redirect URIs\".\n\
         5. Copy the App ID and App secret (App settings → Basic) here, then Sign in with Facebook and tick your Page and Instagram account.",
    ));
    ui.horizontal(|ui| {
        ui.label("Redirect URI:");
        ui.monospace(ig::REDIRECT_URI);
        if ui.small_button("📋").on_hover_text("Copy").clicked() {
            ctx.copy_text(ig::REDIRECT_URI.into());
        }
    });
    egui::Grid::new("ig-app").num_columns(2).show(ui, |ui| {
        ui.label("App ID");
        ui.add(TextEdit::singleline(&mut i.app_id).desired_width(280.0));
        ui.end_row();
        ui.label("App secret");
        ui.add(TextEdit::singleline(&mut i.app_secret).password(true).desired_width(280.0));
        ui.end_row();
    });
    if let Some(task) = &i.sign_in {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Finish signing in in your browser…");
            if ui.button("Cancel").clicked() {
                task.cancel();
            }
        });
        let url = i.login_url.lock().unwrap().clone();
        if !url.is_empty() && ui.link("Browser didn't open? Open the Facebook login page").clicked() {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        return;
    }
    let ready = !i.app_id.trim().is_empty() && !i.app_secret.trim().is_empty();
    if ui.add_enabled(ready, egui::Button::new(RichText::new("Sign in with Facebook").strong())).clicked() {
        let (id, secret) = (i.app_id.trim().to_string(), i.app_secret.trim().to_string());
        let slot = i.login_url.clone();
        let browser = ctx.clone();
        i.error = None;
        i.sign_in = Some(Task::spawn(ctx.clone(), move |cancel, _| {
            let open = |url: &str| {
                *slot.lock().unwrap() = url.to_string();
                browser.open_url(egui::OpenUrl::new_tab(url));
                browser.request_repaint();
            };
            ig::sign_in(&id, &secret, &open, cancel).map(Some)
        }));
    }
    ui.collapsing("Or paste an access token (Graph API Explorer)", |ui| {
        ui.label(widgets::dim("A user token with instagram_basic, instagram_content_publish, pages_show_list, pages_read_engagement, business_management and ads_read. With the App ID and secret above it is swapped for a long-lived one."));
        ui.add(TextEdit::singleline(&mut i.pasted_token).password(true).desired_width(f32::INFINITY));
        if ui.add_enabled(!i.pasted_token.trim().is_empty(), egui::Button::new("Connect with this token")).clicked() {
            let (id, secret, token) = (i.app_id.clone(), i.app_secret.clone(), std::mem::take(&mut i.pasted_token));
            i.error = None;
            i.sign_in = Some(Task::spawn(ctx.clone(), move |_, _| ig::connect_with_token(&id, &secret, &token).map(Some)));
        }
    });
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    if !app.instagram.open {
        return;
    }
    let mut open = true;
    let mut pick_video = false;
    let mut use_export = false;
    let last_export = app.last_export.clone();
    egui::Window::new(RichText::new("📸 Post to Instagram").strong()).id(egui::Id::new("instagram")).open(&mut open).default_width(560.0).default_height(700.0).show(ctx, |ui| {
        let i = &mut app.instagram;
        if let Some(e) = &i.error {
            ui.colored_label(theme::DANGER, e);
        }
        if !i.account().connected() {
            connect_ui(ui, ctx, i);
            return;
        }
        let account = i.account().clone();
        let page = account.page().cloned().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(format!("Posting as @{}", page.username));
            ui.label(widgets::dim(format!("(Page: {})", page.page_name)));
            if account.pages.len() > 1 {
                egui::ComboBox::from_id_salt("ig-page").selected_text(format!("@{}", page.username)).show_ui(ui, |ui| {
                    for p in &account.pages {
                        if ui.selectable_label(p.ig_user_id == page.ig_user_id, format!("@{} ({})", p.username, p.page_name)).clicked() {
                            let mut a = account.clone();
                            a.active = p.ig_user_id.clone();
                            let _ = ig::save(&a);
                            i.account = Some(a);
                        }
                    }
                });
            }
            if ui.small_button("Sign out").clicked() {
                i.account = ig::sign_out().ok();
            }
        });
        if let Some((used, total)) = i.quota {
            ui.label(widgets::dim(format!("{used} of {total} API posts used in the last 24 hours.")));
        }
        ui.separator();

        if let Some(job) = &i.job {
            ui.label(RichText::new("Posting the Reel…").strong());
            if let Some((p, stage)) = job.progress() {
                ui.add(egui::ProgressBar::new(p).show_percentage());
                ui.label(widgets::dim(stage));
            }
            ui.label(widgets::dim("Nothing is public until the last step; cancelling before then posts nothing."));
            if ui.button("Cancel").clicked() {
                job.cancel();
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        if let Some(p) = &i.last {
            ui.label(RichText::new(format!("✅ The Reel is on @{}", p.username)).strong().color(theme::ACCENT));
            let mut another = false;
            ui.horizontal(|ui| {
                if ui.button("Open on Instagram").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(p.permalink.clone()));
                }
                if ui.button("📋 Copy link").clicked() {
                    ctx.copy_text(p.permalink.clone());
                }
                if ui.button("Post another").clicked() {
                    another = true;
                }
            });
            ui.label(widgets::dim("Next: share it to your Story with a link sticker to the YouTube video, and reply to comments in the first hour."));
            if another {
                i.last = None;
            }
            return;
        }

        ScrollArea::vertical().show(ui, |ui| {
            widgets::section_title(ui, "Video");
            ui.horizontal(|ui| {
                let name = i.video.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "none".into());
                ui.label(name);
                if ui.button("Choose…").clicked() {
                    pick_video = true;
                }
                if last_export.is_some() && ui.button("Use last export").clicked() {
                    use_export = true;
                }
            });
            if let Some(Ok(f)) = &i.facts {
                ui.label(widgets::dim(format!("{}×{}, {}, {:.0} fps, {}", f.width, f.height, crate::youtube::timestamp(f.duration), f.fps, crate::google::size_label(f.bytes))));
            } else if let Some(Err(e)) = &i.facts {
                ui.colored_label(theme::DANGER, e);
            }

            ui.add_space(6.0);
            ui.collapsing("✂ Make a 9:16 Reel from part of a video (free)", |ui| {
                ui.label(widgets::dim("Blurred fill behind the video, title on top, footer below — the Shorts layout. Pick the hook: a chorus, the best visual moment."));
                ui.horizontal(|ui| {
                    let src = i.cut.source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "same as the video".into());
                    ui.label(format!("From: {src}"));
                });
                egui::Grid::new("ig-cut").num_columns(2).show(ui, |ui| {
                    ui.label("Start (s)");
                    ui.add(egui::DragValue::new(&mut i.cut.start).speed(0.1).range(0.0..=36000.0));
                    ui.end_row();
                    ui.label("Length (s)");
                    ui.add(egui::DragValue::new(&mut i.cut.length).speed(0.1).range(3.0..=180.0));
                    ui.end_row();
                    ui.label("Title");
                    ui.text_edit_singleline(&mut i.cut.title);
                    ui.end_row();
                    ui.label("Subtitle");
                    ui.text_edit_singleline(&mut i.cut.subtitle);
                    ui.end_row();
                    ui.label("Footer");
                    ui.text_edit_singleline(&mut i.cut.footer);
                    ui.end_row();
                });
                if let Some(job) = &i.cut_job {
                    if let Some((p, _)) = job.progress() {
                        ui.add(egui::ProgressBar::new(p).show_percentage());
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                } else if ui.add_enabled(i.cut.source.is_file(), egui::Button::new("Make the Reel")).clicked() {
                    let mut cut = i.cut.clone();
                    cut.output = ig::default_output(&cut.source, cut.start);
                    i.error = None;
                    i.cut_job = Some(Task::spawn(ctx.clone(), move |cancel, report| {
                        let done = ig::make_reel(&cut, cancel, &mut |p| report(p, "Rendering…"))?;
                        Ok(done.then_some(cut.output))
                    }));
                }
            });

            ui.add_space(6.0);
            widgets::section_title(ui, "Caption");
            ui.add(TextEdit::multiline(&mut i.details.caption).desired_rows(7).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                counter(ui, "characters", i.details.caption.chars().count(), ig::CAPTION_MAX);
                counter(ui, "hashtags", ig::count_marks(&i.details.caption, '#'), ig::HASHTAGS_MAX);
                counter(ui, "mentions", ig::count_marks(&i.details.caption, '@'), ig::MENTIONS_MAX);
            });
            egui::Grid::new("ig-opts").num_columns(2).show(ui, |ui| {
                ui.label("Collaborators").on_hover_text("Up to 3 usernames. Each gets an invite; once accepted, the Reel shows on their profile and to their followers too.");
                ui.add(TextEdit::singleline(&mut i.details.collaborators).hint_text("@username, …"));
                ui.end_row();
                ui.label("Cover frame (s)");
                ui.add(egui::DragValue::new(&mut i.details.cover_secs).speed(0.1).range(0.0..=900.0));
                ui.end_row();
            });
            ui.checkbox(&mut i.details.ai_generated, "Label as made with AI").on_hover_text("Meta asks for this label on realistic AI-made video");

            let facts = i.facts.as_ref().and_then(|f| f.as_ref().ok());
            let (bad, warn) = ig::validate(&i.details, facts);
            for b in &bad {
                ui.colored_label(theme::DANGER, format!("✖ {b}"));
            }
            for w in &warn {
                ui.label(widgets::dim(format!("💡 {w}")));
            }
            ui.add_space(8.0);
            if i.confirming {
                ui.label(RichText::new(format!("Post this Reel publicly to @{} now?", page.username)).strong());
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Yes, post it").strong()).clicked() {
                        i.confirming = false;
                        let (video, details) = (i.video.clone().unwrap_or_default(), i.details.clone());
                        i.error = None;
                        i.job = Some(Task::spawn(ctx.clone(), move |cancel, report| ig::publish(&video, &details, cancel, report)));
                    }
                    if ui.button("Not yet").clicked() {
                        i.confirming = false;
                    }
                });
            } else if ui.add_enabled(bad.is_empty(), egui::Button::new(RichText::new("📸 Post Reel…").strong())).clicked() {
                i.confirming = true;
            }
        });
    });
    if pick_video {
        if let Some(p) = crate::ui::gdrive::pick_video(app, "Choose the video to post to Instagram") {
            app.instagram.set_video(p);
        }
    }
    if use_export {
        if let Some(p) = last_export {
            app.instagram.set_video(p);
        }
    }
    if !open && !app.instagram.busy() {
        app.instagram.open = false;
        app.instagram.confirming = false;
    }
}
