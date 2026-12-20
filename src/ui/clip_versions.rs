//! "⏪ Roll back to an earlier version…" (the clip's right-click menu): the footage this cut
//! had before each reshoot, lip-sync, HeyGen take or replace, plus what the project's
//! backups show in the same spot. Picking one swaps it back in; Ctrl+Z undoes it.

use crate::app::EditorApp;
use crate::clip_versions::{self, Candidate};
use crate::localtime::LocalTime;
use crate::model::Id;
use crate::ui::{theme, widgets};
use egui::{Align2, Button, Color32, Context, RichText, Sense};

#[derive(Default)]
pub struct VersionsUi {
    clip: Option<Id>,
    list: Vec<Candidate>,
}

/// Opens the window for `clip`, looking through its recorded versions and the backups.
pub fn open(app: &mut EditorApp, clip: Id) {
    let list = clip_versions::candidates(&app.project, app.project_path.as_deref(), clip);
    for c in &list {
        if let Some(m) = c.media.and_then(|m| app.project.media(m)).cloned() {
            app.assets.ensure(&m);
        }
    }
    app.clip_versions = VersionsUi { clip: Some(clip), list };
}

fn thumb(ui: &mut egui::Ui, app: &EditorApp, media: Option<Id>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 54.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, theme::SURFACE);
    match media.and_then(|m| app.assets.thumbs.get(&m)) {
        Some(tex) => {
            let ts = tex.size_vec2();
            let (ta, ra) = (ts.x / ts.y, rect.width() / rect.height());
            let uv = if ta > ra {
                let w = ra / ta;
                egui::Rect::from_min_max(egui::pos2((1.0 - w) / 2.0, 0.0), egui::pos2((1.0 + w) / 2.0, 1.0))
            } else {
                let h = ta / ra;
                egui::Rect::from_min_max(egui::pos2(0.0, (1.0 - h) / 2.0), egui::pos2(1.0, (1.0 + h) / 2.0))
            };
            painter.image(tex.id(), rect.shrink(1.0), uv, Color32::WHITE);
        }
        None => {
            painter.text(rect.center(), Align2::CENTER_CENTER, "🎞", egui::FontId::proportional(22.0), theme::TEXT_DIM);
        }
    }
}

fn play(path: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    let Some(clip) = app.clip_versions.clip else { return };
    let Some(c) = app.project.clip(clip).cloned() else {
        app.clip_versions = VersionsUi::default();
        return;
    };
    let now = c.media_id().and_then(|m| app.project.media(m)).cloned();
    let mut open = true;
    let mut pick: Option<usize> = None;
    egui::Window::new(RichText::new("⏪ Roll back to an earlier version").strong())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(560.0)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(format!("{} – {}  ({:.1} s)", widgets::format_short(c.start), widgets::format_short(c.end()), c.duration));
            ui.horizontal(|ui| {
                thumb(ui, app, now.as_ref().map(|m| m.id));
                ui.vertical(|ui| {
                    ui.label(RichText::new("Now").strong());
                    ui.label(now.as_ref().map(|m| m.name.clone()).unwrap_or_default());
                });
            });
            ui.separator();
            if app.clip_versions.list.is_empty() {
                ui.label(widgets::dim(
                    "No earlier versions of this clip. RustCut records one each time you reshoot, lip-sync, use a HeyGen take or replace a clip; for older edits it looks in the project's .before-….rcproj backups.",
                ));
                return;
            }
            ui.label(widgets::dim("The cut keeps its place, length, look and transition; only the footage changes. Ctrl+Z undoes it.").small());
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                for (i, v) in app.clip_versions.list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        thumb(ui, app, v.media);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(v.name()).strong()).on_hover_text(v.path.display().to_string());
                            let when = if v.when > 0 { format!(" · {}", LocalTime::from_unix(v.when).label()) } else { String::new() };
                            ui.label(widgets::dim(format!("{}{when}", v.origin_label())).small());
                            ui.horizontal(|ui| {
                                if ui.add(Button::new(RichText::new("⏪ Use this version").color(Color32::BLACK)).fill(theme::ACCENT)).clicked() {
                                    pick = Some(i);
                                }
                                if ui.small_button("▶ Play file").on_hover_text("Opens the file in your video player").clicked() {
                                    play(&v.path);
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            });
        });
    if let Some(i) = pick {
        let cand = app.clip_versions.list[i].clone();
        match clip_versions::restore(&mut app.project, clip, &cand) {
            Ok(()) => {
                if let Some(m) = app.project.clip(clip).and_then(|c| c.media_id()).and_then(|m| app.project.media(m)).cloned() {
                    app.assets.ensure(&m);
                }
                app.selection = Some(clip);
                app.notify(format!("⏪ Rolled back to “{}”. Ctrl+Z undoes it.", cand.name()));
                app.clip_versions = VersionsUi::default();
                return;
            }
            Err(e) => app.notify_error(format!("Roll back: {e}")),
        }
    }
    if !open {
        app.clip_versions = VersionsUi::default();
    }
}
