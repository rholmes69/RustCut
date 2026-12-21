//! YouTube window (File → ▶ Upload to YouTube…, or the button after an export): everything
//! YouTube's upload form asks for, filled in from the project, checked before upload, then
//! uploaded with progress. See `crate::youtube`; the sign-in panel is `crate::ui::google`.

use crate::app::EditorApp;
use crate::google::SCOPE_YOUTUBE;
use crate::localtime::{self, LocalTime};
use crate::task::{Task, TaskState};
use crate::ui::{theme, widgets};
use crate::youtube::{self, Details, Published, Visibility};
use crate::youtube_boost::{self as boost, Step};
use egui::{Context, RichText, ScrollArea, TextEdit};
use std::path::PathBuf;

#[derive(Default)]
pub struct YouTubeUi {
    pub open: bool,
    video: Option<PathBuf>,
    details: Details,
    /// The project the details were filled in from (refilled when another project is open).
    filled_for: Option<String>,
    ai_job: Option<Task<Details>>,
    job: Option<Task<Published>>,
    /// Kept to offer a calendar entry for a scheduled premiere.
    pub last: Option<(Published, Details)>,
    error: Option<String>,
    /// The after-upload steps ticked off for `last` (see `crate::youtube_boost`).
    done: [bool; 6],
    /// The community post being edited for `last`.
    post: String,
}

impl YouTubeUi {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

/// Folders to read the artist, song and story from: the project's, then the video's (and its parent).
fn fact_dirs(app: &EditorApp) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut add = |d: Option<&std::path::Path>| {
        if let Some(d) = d {
            if !dirs.iter().any(|x| x == d) {
                dirs.push(d.to_path_buf());
            }
        }
    };
    add(app.project_path.as_deref().and_then(|p| p.parent()));
    let video = app.youtube.video.as_deref();
    add(video.and_then(|v| v.parent()));
    add(video.and_then(|v| v.parent()).and_then(|d| d.parent()));
    dirs
}

/// Opens the form for `video` (or the last export), filled in from the project.
pub fn open_for(app: &mut EditorApp, video: Option<PathBuf>) {
    let video = video.or_else(|| app.last_export.clone().filter(|p| p.is_file()));
    let y = &mut app.youtube;
    if video.is_some() {
        y.video = video;
    }
    if y.filled_for.as_deref() != Some(app.project.name.as_str()) {
        let dirs = fact_dirs(app);
        let y = &mut app.youtube;
        y.details = youtube::suggest_with(&app.project, &y.details, &dirs);
        y.filled_for = Some(app.project.name.clone());
        if !app.project.shop.products.is_empty() {
            let shop = crate::ui::products::settings(app);
            youtube::insert_products(&mut app.youtube.details, &app.project, &shop);
        }
    }
    app.youtube.open = true;
}

pub fn poll(app: &mut EditorApp) {
    if let Some(state) = app.youtube.ai_job.as_ref().and_then(|t| t.take_finished()) {
        app.youtube.ai_job = None;
        match state {
            TaskState::Done(d) => {
                // Keep anything the user changed outside title, description and tags.
                let y = &mut app.youtube;
                y.details.title = d.title;
                y.details.description = d.description;
                y.details.tags = d.tags;
                y.details.keywords = d.keywords;
            }
            TaskState::Failed(e) => app.youtube.error = Some(format!("Write with AI failed: {e}")),
            _ => {}
        }
    }
    if let Some(state) = app.youtube.job.as_ref().and_then(|t| t.take_finished()) {
        app.youtube.job = None;
        match state {
            TaskState::Done(p) => {
                app.notify(format!("Uploaded \"{}\" to YouTube > {}", p.title, p.watch_url()));
                let d = app.youtube.details.clone();
                let y = &mut app.youtube;
                y.post = boost::community_post(&d, &p.watch_url());
                // What was already done before the upload.
                y.done = [
                    d.visibility != Visibility::Public,
                    y.video.as_deref().is_some_and(boost::has_keyword_name),
                    !d.keywords.is_empty(),
                    false,
                    false,
                    false,
                ];
                y.last = Some((p, d));
            }
            TaskState::Failed(e) => {
                app.notify_error(format!("YouTube upload failed: {e}"));
                app.youtube.error = Some(e);
                app.google.reload();
            }
            _ => app.notify("Cancelled the YouTube upload"),
        }
    }
}

fn counter(ui: &mut egui::Ui, n: usize, max: usize) {
    let color = if n > max { theme::DANGER } else { theme::TEXT_DIM };
    ui.label(RichText::new(format!("{n}/{max}")).size(11.0).color(color));
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    if !app.youtube.open {
        return;
    }
    let mut open = true;
    let mut refill = false;
    let mut to_calendar: Option<crate::calendar::Entry> = None;
    let mut pick_video = false;
    let mut renamed: Option<(PathBuf, PathBuf)> = None;
    let project = app.project.clone();
    let shop = crate::ui::products::settings(app);
    let mut open_products = false;
    let mut product_note: Option<String> = None;
    egui::Window::new(RichText::new("▶ Upload to YouTube").strong()).id(egui::Id::new("youtube")).open(&mut open).default_width(560.0).default_height(680.0).show(ctx, |ui| {
        let (y, g) = (&mut app.youtube, &mut app.google);
        if !g.can(SCOPE_YOUTUBE) {
            crate::ui::google::connect_ui(ui, ctx, g, SCOPE_YOUTUBE);
            return;
        }
        crate::ui::google::account_line(ui, ctx, g, SCOPE_YOUTUBE);

        if let Some(e) = &y.error {
            ui.colored_label(theme::DANGER, e);
        }

        // Running or finished upload.
        if let Some(job) = &y.job {
            ui.label(RichText::new(format!("Uploading \"{}\"", y.details.title)).strong());
            if let Some((p, stage)) = job.progress() {
                ui.add(egui::ProgressBar::new(p).show_percentage());
                ui.label(widgets::dim(stage));
            }
            if ui.button("Cancel upload").clicked() {
                job.cancel();
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        let mut another = false;
        if let Some((p, d)) = &y.last {
            ui.label(RichText::new(format!("✅ \"{}\" is on YouTube", p.title)).strong().color(theme::ACCENT));
            if d.visibility == Visibility::Scheduled {
                if let Ok(t) = LocalTime::parse(&d.publish_at) {
                    ui.label(format!("It goes public {}.", t.label()));
                }
            }
            ui.label(widgets::dim("YouTube is processing it now; HD versions can take a few minutes more."));
            for w in &p.warnings {
                ui.colored_label(theme::DANGER, w);
            }
            ui.horizontal(|ui| {
                if ui.button("▶ Watch").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(p.watch_url()));
                }
                if ui.button("🛠 Open in YouTube Studio").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(p.studio_url()));
                }
                if ui.button("📋 Copy link").clicked() {
                    ctx.copy_text(p.watch_url());
                }
                if ui.button("Upload another").clicked() {
                    another = true;
                }
            });
            ui.horizontal(|ui| {
                let premiere = d.visibility == Visibility::Scheduled;
                let label = if premiere { "📅 Add the premiere to my calendar" } else { "📅 Schedule posts about it" };
                if ui.button(label).on_hover_text("Opens Schedule content with this video's link filled in").clicked() {
                    to_calendar = Some(calendar_entry(p, d, &project.name));
                }
            });
            ui.separator();
            if let Some(e) = after_upload(ui, ctx, p, d, &project, &mut y.done, &mut y.post) {
                to_calendar = Some(e);
            }
        }
        if another {
            y.last = None;
        }
        if y.last.is_some() {
            return;
        }

        // Leave room under the form for the problems list and the Upload button, so the
        // button stays on screen however tall the window gets.
        let n_problems = youtube::validate(&y.details, y.video.as_deref(), localtime::now_unix()).len() + youtube::product_problems(&y.details, &project, &shop).len();
        let footer = 56.0 + 22.0 * n_problems as f32;
        let room = ctx.screen_rect().bottom() - ui.cursor().top() - footer - 24.0;
        ScrollArea::vertical().max_height(room.clamp(160.0, ctx.screen_rect().height() * 0.75)).show(ui, |ui| {
            // The file.
            ui.horizontal(|ui| {
                ui.label(RichText::new("Video").strong());
                match &y.video {
                    Some(p) => {
                        let size = std::fs::metadata(p).map(|m| crate::google::size_label(m.len())).unwrap_or_else(|_| "missing".into());
                        ui.label(format!("{} · {size}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())).on_hover_text(p.display().to_string());
                    }
                    None => {
                        ui.label(widgets::dim("none chosen"));
                    }
                }
                if ui.button("Choose…").clicked() {
                    pick_video = true;
                }
            });
            if let Some(v) = y.video.clone().filter(|v| v.is_file() && !boost::has_keyword_name(v)) {
                let ext = v.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
                let name = boost::keyword_file_name(&y.details, &ext);
                ui.horizontal_wrapped(|ui| {
                    ui.label(widgets::dim("💡 Give the file a keyword name:"));
                    ui.label(RichText::new(&name).monospace().size(11.0));
                    if ui.small_button("Rename file").on_hover_text("Renames the file on disk, in the same folder, from the title and tags (step 2 of the after-upload checklist)").clicked() {
                        match boost::rename_to_keywords(&v, &y.details) {
                            Ok(n) => {
                                y.video = Some(n.clone());
                                renamed = Some((v.clone(), n));
                            }
                            Err(e) => y.error = Some(format!("Couldn't rename the file: {e}")),
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("↺ Fill in from project").on_hover_text("Title, description with chapters and lyrics, tags, category, AI disclosure and thumbnail from the project (free)").clicked() {
                    refill = true;
                }
                let busy = y.ai_job.is_some();
                if ui
                    .add_enabled(!busy, egui::Button::new(if busy { "✨ Writing…" } else { "✨ Write with AI (≈ 1¢)" }))
                    .on_hover_text("The editor model drafts a catchier title, an opening, hashtags and search tags, keeping the chapters and lyrics")
                    .clicked()
                {
                    y.error = None;
                    let (p, d) = (project.clone(), y.details.clone());
                    y.ai_job = Some(Task::spawn(ctx.clone(), move |_, _| youtube::write_with_ai(&p, &d).map(Some)));
                }
                if busy {
                    ui.spinner();
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                }
            });
            ui.separator();

            let d = &mut y.details;
            ui.label(RichText::new("Details").strong());
            egui::Grid::new("yt-who").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label("Artist");
                ui.add(TextEdit::singleline(&mut d.artist).desired_width(f32::INFINITY).hint_text("e.g. Aidan B."));
                ui.end_row();
                ui.label("Song");
                ui.add(TextEdit::singleline(&mut d.song).desired_width(f32::INFINITY).hint_text("e.g. Champagne Dreams"));
                ui.end_row();
            });
            if d.song.trim().is_empty() {
                ui.label(widgets::dim("Add the artist and song so ✨ Write with AI writes about this video, not a generic one. ↺ Fill in from project reads them from the project folder's treatment.md or theme.txt."));
            }
            ui.horizontal(|ui| {
                ui.label("Title (required)");
                counter(ui, d.title.trim().chars().count(), youtube::TITLE_MAX);
            });
            ui.add(TextEdit::singleline(&mut d.title).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                ui.label("Description");
                counter(ui, d.description.len(), youtube::DESCRIPTION_MAX_BYTES);
            });
            ui.add(TextEdit::multiline(&mut d.description).desired_rows(8).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                ui.label("Tags (comma-separated)");
                counter(ui, youtube::tags_length(&youtube::tag_list(&d.tags)), youtube::TAGS_MAX);
            });
            ui.add(TextEdit::multiline(&mut d.tags).desired_rows(2).desired_width(f32::INFINITY));
            if !d.keywords.is_empty() {
                ui.label(widgets::dim(format!("🔑 Keywords worked in: {}", d.keywords)));
            }
            egui::Grid::new("yt-grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Category");
                let current = youtube::CATEGORIES.iter().find(|(id, _)| *id == d.category).map(|(_, n)| *n).unwrap_or("Entertainment");
                egui::ComboBox::from_id_salt("yt-cat").selected_text(current).show_ui(ui, |ui| {
                    for (id, name) in youtube::CATEGORIES {
                        ui.selectable_value(&mut d.category, id.to_string(), *name);
                    }
                });
                ui.end_row();
                ui.label("Language");
                let current = youtube::LANGUAGES.iter().find(|(id, _)| *id == d.language).map(|(_, n)| n.to_string()).unwrap_or_else(|| d.language.clone());
                egui::ComboBox::from_id_salt("yt-lang").selected_text(current).show_ui(ui, |ui| {
                    for (id, name) in youtube::LANGUAGES {
                        ui.selectable_value(&mut d.language, id.to_string(), *name);
                    }
                });
                ui.end_row();
                ui.label("Thumbnail");
                ui.horizontal(|ui| {
                    match &d.thumbnail {
                        Some(t) => {
                            ui.label(t.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).on_hover_text(t.display().to_string());
                        }
                        None => {
                            ui.label(widgets::dim("YouTube picks one"));
                        }
                    }
                    if ui.button("Choose…").on_hover_text("JPG or PNG, 1280×720 recommended, under 2 MB").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["jpg", "jpeg", "png"]).pick_file() {
                            d.thumbnail = Some(p);
                        }
                    }
                    if d.thumbnail.is_some() && ui.small_button("✕").on_hover_text("No custom thumbnail").clicked() {
                        d.thumbnail = None;
                    }
                });
                ui.end_row();
            });
            ui.separator();

            ui.label(RichText::new("Audience (required)").strong());
            ui.label("Is this video made for kids?");
            ui.horizontal(|ui| {
                if ui.radio(d.made_for_kids == Some(true), "Yes, it's made for kids").clicked() {
                    d.made_for_kids = Some(true);
                }
                if ui.radio(d.made_for_kids == Some(false), "No, it's not made for kids").clicked() {
                    d.made_for_kids = Some(false);
                }
            });
            ui.label(widgets::dim("Required by US law (COPPA). Made-for-kids videos have comments and personalised ads turned off."));
            ui.add_space(4.0);
            ui.label(RichText::new("Altered content").strong());
            ui.checkbox(&mut d.synthetic, "Contains realistic altered or synthetic content (e.g. made with AI)")
                .on_hover_text("YouTube asks creators to disclose realistic people, places or events that were made or changed with AI. Ticked automatically when the project uses RustCut's AI shots.");
            ui.checkbox(&mut d.paid_promotion, "Includes paid promotion (a brand paid for a product placement)")
                .on_hover_text("YouTube's paid product placement disclosure. Ticked automatically when a product in 🛍 Products is marked Paid. Affiliate links alone still need the disclosure line in the description.");
            if !project.shop.products.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("🛍 Products ({})", project.shop.products.len())).strong());
                    if ui.button("Insert product links").on_hover_text("Puts the disclosure at the top and \"🛍 Featured in this video\" with timestamps and links after the intro (running it again replaces the list)").clicked() {
                        let dropped = youtube::insert_products(d, &project, &shop);
                        if dropped > 0 {
                            product_note = Some(format!("{dropped} product line(s) didn't fit in YouTube's 5000-character description; shorten the description."));
                        }
                    }
                    if ui.small_button("Edit products…").clicked() {
                        open_products = true;
                    }
                });
            }
            ui.separator();

            ui.label(RichText::new("Visibility").strong());
            ui.horizontal(|ui| {
                for v in Visibility::ALL {
                    ui.radio_value(&mut d.visibility, v, v.label());
                }
            });
            if let Some(tip) = boost::hold_tip(d) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(widgets::dim(tip));
                    if ui.small_button("Hold 2 h").clicked() {
                        d.visibility = Visibility::Scheduled;
                        d.publish_at = boost::hold_publish_at(localtime::now_unix(), 2);
                    }
                });
            }
            if d.visibility == Visibility::Scheduled {
                if d.publish_at.trim().is_empty() {
                    let tomorrow = LocalTime::from_unix(localtime::now_unix()).plus_days(1);
                    d.publish_at = LocalTime { hour: 18, minute: 0, ..tomorrow }.to_input();
                }
                ui.horizontal(|ui| {
                    ui.label("Goes public at");
                    ui.add(TextEdit::singleline(&mut d.publish_at).desired_width(140.0).hint_text("2026-11-25 18:00"));
                    match LocalTime::parse(&d.publish_at) {
                        Ok(t) => ui.label(widgets::dim(format!("{} (your time)", t.label()))),
                        Err(e) => ui.colored_label(theme::DANGER, e.to_string()),
                    };
                });
                ui.horizontal(|ui| {
                    let now = LocalTime::from_unix(localtime::now_unix());
                    if ui.small_button("Hold 2 h").on_hover_text("Public in 2 hours, once YouTube has processed and checked it").clicked() {
                        d.publish_at = boost::hold_publish_at(localtime::now_unix(), 2);
                    }
                    if ui.small_button("Hold 24 h").clicked() {
                        d.publish_at = boost::hold_publish_at(localtime::now_unix(), 24);
                    }
                    if ui.small_button("Tomorrow 6 PM").clicked() {
                        d.publish_at = LocalTime { hour: 18, minute: 0, ..now.plus_days(1) }.to_input();
                    }
                    if ui.small_button("Friday 6 PM").clicked() {
                        let wd = localtime::days_from_civil(now.year, now.month, now.day).rem_euclid(7); // 1 = Friday
                        let ahead = match (1 - wd).rem_euclid(7) {
                            0 => 7,
                            n => n,
                        };
                        d.publish_at = LocalTime { hour: 18, minute: 0, ..now.plus_days(ahead) }.to_input();
                    }
                    if ui.small_button("+1 week").clicked() {
                        if let Ok(t) = LocalTime::parse(&d.publish_at) {
                            d.publish_at = t.plus_days(7).to_input();
                        }
                    }
                });
                ui.label(widgets::dim("Uploaded as Private now; YouTube makes it public at that time."));
            }
            ui.collapsing("More options", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Licence");
                    ui.radio_value(&mut d.creative_commons, false, "Standard YouTube licence");
                    ui.radio_value(&mut d.creative_commons, true, "Creative Commons – Attribution");
                });
                ui.checkbox(&mut d.embeddable, "Allow embedding on other sites");
                ui.add_enabled(d.visibility == Visibility::Public, egui::Checkbox::new(&mut d.notify_subscribers, "Notify subscribers"))
                    .on_disabled_hover_text("Only for videos published right away as Public");
                ui.checkbox(&mut d.show_likes, "Show how many viewers like this video");
            });
            ui.add_space(4.0);
            ui.label(widgets::dim(
                "Note: YouTube keeps uploads from a Google Cloud project that hasn't passed its API audit as Private. If that happens, RustCut tells you after the upload.",
            ));
        });

        ui.separator();
        let mut problems = youtube::validate(&y.details, y.video.as_deref(), localtime::now_unix());
        problems.extend(youtube::product_problems(&y.details, &project, &shop));
        for p in &problems {
            ui.colored_label(theme::DANGER, format!("• {p}"));
        }
        if ui.add_enabled(problems.is_empty(), egui::Button::new(RichText::new("⬆ Upload to YouTube").strong()).min_size(egui::vec2(ui.available_width(), 30.0))).clicked() {
            y.error = None;
            let (video, details) = (y.video.clone().unwrap(), y.details.clone());
            y.job = Some(Task::spawn(ctx.clone(), move |cancel, report| youtube::upload(&video, &details, cancel, report)));
        }
    });
    if !open {
        app.youtube.open = false;
    }
    if open_products {
        crate::ui::products::open(app);
    }
    if product_note.is_some() {
        app.youtube.error = product_note;
    }
    if let Some(entry) = to_calendar {
        crate::ui::calendar::open_with(app, entry);
    }
    if refill {
        let dirs = fact_dirs(app);
        // A fresh fill reads the artist and song again from the files.
        let keep = Details { artist: String::new(), song: String::new(), genre: String::new(), story: String::new(), ..app.youtube.details.clone() };
        app.youtube.details = youtube::suggest_with(&app.project, &keep, &dirs);
        app.youtube.filled_for = Some(app.project.name.clone());
    }
    if let Some((old, new)) = renamed {
        if app.last_export.as_deref() == Some(old.as_path()) {
            app.last_export = Some(new.clone());
        }
        app.notify(format!("Renamed the video to {}", new.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    }
    if pick_video {
        if let Some(p) = crate::ui::gdrive::pick_video(app, "Choose the video to upload to YouTube") {
            app.youtube.video = Some(p);
            // A video from another folder may say what the song is.
            if app.youtube.details.song.trim().is_empty() {
                let dirs = fact_dirs(app);
                app.youtube.details = youtube::suggest_with(&app.project, &app.youtube.details, &dirs);
            }
        }
    }
}

/// The six after-upload steps as a checklist with their actions. Returns a calendar entry
/// when the user asks for a reminder to make the video public.
fn after_upload(ui: &mut egui::Ui, ctx: &Context, p: &Published, d: &Details, project: &crate::model::Project, done: &mut [bool; 6], post: &mut String) -> Option<crate::calendar::Entry> {
    let mut entry = None;
    let n = done.iter().filter(|x| **x).count();
    egui::CollapsingHeader::new(RichText::new(format!("🚀 After upload: 6 things that get more views ({n}/6 done)")).strong())
        .id_salt("yt-after")
        .default_open(true)
        .show(ui, |ui| {
            for (i, step) in Step::ALL.into_iter().enumerate() {
                ui.add_space(4.0);
                ui.checkbox(&mut done[i], RichText::new(step.title()).strong());
                ui.indent(("yt-step", i), |ui| {
                    ui.label(widgets::dim(step.how()));
                    match step {
                        Step::Hold => {
                            match d.visibility {
                                Visibility::Scheduled => {
                                    if let Ok(t) = LocalTime::parse(&d.publish_at) {
                                        ui.label(format!("✔ Scheduled: public {}.", t.label()));
                                    }
                                }
                                Visibility::Private | Visibility::Unlisted => {
                                    ui.horizontal(|ui| {
                                        ui.label(format!("It's {} now.", d.visibility.label().to_lowercase()));
                                        if ui.small_button("📅 Remind me in 2 h to make it public").clicked() {
                                            let mut e = crate::calendar::Entry { link: p.watch_url(), project: project.name.clone(), platform: "YouTube".into(), ..Default::default() };
                                            e.title = format!("Make \"{}\" public", p.title);
                                            e.start = boost::hold_publish_at(localtime::now_unix(), 2);
                                            e.reminder = Some(0);
                                            e.notes = format!("YouTube Studio: {}", p.studio_url());
                                            entry = Some(e);
                                        }
                                    });
                                }
                                Visibility::Public => {
                                    ui.label(widgets::dim("This one went public right away. Next time choose Scheduled → Hold 2 h."));
                                }
                            }
                        }
                        Step::FileName => {
                            ui.label(widgets::dim("Rename the file before the next upload: the 💡 line under Video does it in one click."));
                        }
                        Step::Description => {
                            if d.keywords.is_empty() {
                                ui.label(widgets::dim("Use ✨ Write with AI before uploading; you can still edit the description in Studio."));
                            } else {
                                ui.label(widgets::dim(format!("Keywords: {}", d.keywords)));
                            }
                        }
                        Step::CommunityPost => {
                            ui.add(TextEdit::multiline(post).desired_rows(5).desired_width(f32::INFINITY));
                            ui.horizontal(|ui| {
                                if ui.small_button("📋 Copy post").clicked() {
                                    ctx.copy_text(post.clone());
                                }
                                if ui.small_button("Open YouTube").on_hover_text("Your channel → Posts → Create: paste the post and add your own photo or a still (not the thumbnail)").clicked() {
                                    ctx.open_url(egui::OpenUrl::new_tab("https://www.youtube.com/"));
                                }
                            });
                        }
                        Step::Shorts => {
                            let moments = boost::shorts_moments(project, 3, 30.0);
                            if moments.is_empty() {
                                ui.label(widgets::dim("Pick 2–3 moments of 15–30 s and reframe them to 9:16 (right-click a clip → Auto reframe)."));
                            } else {
                                ui.label("Best moments for Shorts:");
                                for (s, e, name) in &moments {
                                    ui.label(format!("• {} – {}  {}", youtube::timestamp(*s), youtube::timestamp(*e), name));
                                }
                            }
                            let caption = boost::shorts_caption_for(d, project);
                            ui.horizontal(|ui| {
                                ui.label(widgets::dim(format!("Caption: {}", caption.replace('\n', " "))));
                                if ui.small_button("📋").on_hover_text("Copy the caption").clicked() {
                                    ctx.copy_text(caption.clone());
                                }
                            });
                            ui.label(widgets::dim("When you upload each Short, set Related video to this video."));
                        }
                        Step::EndScreen => {
                            let c = boost::end_screen_check(project, d.made_for_kids);
                            if c.ok {
                                ui.label(format!("✔ {}", c.message));
                            } else {
                                ui.colored_label(theme::DANGER, &c.message);
                            }
                            if ui.small_button("🛠 Open the Studio editor").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(format!("https://studio.youtube.com/video/{}/editor", p.id)));
                            }
                        }
                    }
                });
            }
        });
    entry
}

/// A calendar entry for an uploaded video: the premiere itself when it's scheduled, otherwise
/// a "share it" slot tomorrow evening.
pub fn calendar_entry(p: &Published, d: &Details, project: &str) -> crate::calendar::Entry {
    let mut e = crate::calendar::Entry { link: p.watch_url(), project: project.to_string(), platform: "YouTube".into(), ..Default::default() };
    match LocalTime::parse(&d.publish_at).ok().filter(|_| d.visibility == Visibility::Scheduled) {
        Some(t) => {
            e.title = format!("Premiere: {}", p.title);
            e.platform = "Release / premiere".into();
            e.start = t.to_input();
            e.reminder = Some(60);
            e.notes = "Goes public on YouTube. Share the link when it's live.".into();
        }
        None => {
            e.title = format!("Share \"{}\"", p.title);
            let now = LocalTime::from_unix(localtime::now_unix());
            e.start = LocalTime { hour: 18, minute: 0, ..now.plus_days(1) }.to_input();
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premiere_goes_on_the_calendar() {
        let p = Published { id: "abc".into(), title: "Falling Deeper".into(), status: "uploaded".into(), warnings: vec![] };
        let d = Details { visibility: Visibility::Scheduled, publish_at: "2030-05-01 18:00".into(), ..Default::default() };
        let e = calendar_entry(&p, &d, "Falling Deeper - lyric video");
        assert_eq!(e.title, "Premiere: Falling Deeper");
        assert_eq!(e.start, "2030-05-01 18:00");
        assert_eq!(e.link, "https://youtu.be/abc");
        assert!(crate::calendar::validate(&e, 1_795_000_000).is_empty());
        let e = calendar_entry(&p, &Details::default(), "x");
        assert!(e.title.starts_with("Share") && e.platform == "YouTube");
    }
}
