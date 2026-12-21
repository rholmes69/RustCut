//! 🛍 Products & affiliate links: the products shown in this video (Amazon first), where each
//! appears, their tracking-ID links, and the free extras built from them: "Shop the look"
//! cards, the end-card grid, the description block, a pinned comment and the Shorts caption.
//! Placing a product in a shot is the one paid step (it opens the reshoot window).

use crate::affiliate::{self, AffiliateSettings, Appearance, CardStyle, Category, Product};
use crate::app::EditorApp;
use crate::model::Id;
use crate::ui::widgets;
use egui::{Button, Context, RichText, TextEdit};

#[derive(Default)]
pub struct ProductsUi {
    pub open: bool,
    settings: AffiliateSettings,
    loaded: bool,
    new_link: String,
    new_name: String,
    new_brand: String,
    new_category: Category,
    new_photo: Option<std::path::PathBuf>,
    /// Shown under the link box after a paste (e.g. "short link kept as is").
    link_note: Option<String>,
    end_secs: f64,
}

pub fn open(app: &mut EditorApp) {
    let p = &mut app.products;
    p.open = true;
    if !p.loaded {
        p.settings = crate::prefs::load().affiliate;
        p.loaded = true;
        p.end_secs = 10.0;
    }
}

/// The saved affiliate settings (tracking ID, disclosure).
pub fn settings(app: &EditorApp) -> AffiliateSettings {
    if app.products.loaded { app.products.settings.clone() } else { crate::prefs::load().affiliate }
}

enum Action {
    Remove(Id),
    AddClip(Id),
    AddSpan(Id),
    DropAppearance(Id, usize),
    Place(Id),
    Photo(Id),
    Goto(f64),
}

fn pick_photo() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_title("A photo of the product (yours or the brand's, not Amazon's)").add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file()
}

fn copy(ui: &egui::Ui, app: &mut EditorApp, text: String, what: &str) {
    if text.trim().is_empty() {
        app.notify(format!("Nothing to copy yet: add products with links for the {what}."));
    } else {
        ui.ctx().copy_text(text);
        app.notify(format!("📋 Copied the {what}"));
    }
}

fn ensure_new_media(app: &mut EditorApp) {
    let ids: Vec<Id> = app.project.shop.card_clips.iter().copied().chain(app.project.shop.end_grid).collect();
    for id in ids {
        if let Some(m) = app.project.clip(id).and_then(|c| c.media_id()).and_then(|m| app.project.media(m)).cloned() {
            app.assets.ensure(&m);
        }
    }
}

pub fn window(ctx: &Context, app: &mut EditorApp) {
    if !app.products.open {
        return;
    }
    let mut open = true;
    let mut action: Option<Action> = None;
    let mut save_settings = false;
    let mut add = false;
    egui::Window::new(RichText::new("🛍 Products & affiliate links").strong())
        .id(egui::Id::new("products"))
        .open(&mut open)
        .default_width(620.0)
        .default_height(600.0)
        .show(ctx, |ui| {
            // ── settings ──
            ui.horizontal(|ui| {
                ui.label("Amazon tracking ID");
                let r = ui.add(TextEdit::singleline(&mut app.products.settings.amazon_tag).desired_width(140.0).hint_text("yourname-20"));
                save_settings |= r.lost_focus();
                if affiliate::valid_tag(&app.products.settings.amazon_tag) {
                    ui.label(RichText::new("✓").color(egui::Color32::from_rgb(90, 200, 120)));
                } else {
                    ui.label(widgets::dim("⚠ from Associates Central → your account (ends in -20)").small());
                }
            });
            ui.horizontal(|ui| {
                ui.label("Disclosure");
                let r = ui.add(TextEdit::singleline(&mut app.products.settings.disclosure).desired_width(440.0).hint_text(affiliate::AMAZON_DISCLOSURE));
                save_settings |= r.lost_focus();
            });
            ui.label(widgets::dim("Amazon requires the disclosure wherever its links appear; RustCut puts it at the top of the description. No prices are shown (Amazon only allows prices from its own API).").small());
            ui.separator();

            // ── add a product ──
            ui.label(RichText::new("＋ Add a product").strong());
            ui.horizontal(|ui| {
                ui.label("Link");
                let r = ui.add(TextEdit::singleline(&mut app.products.new_link).desired_width(400.0).hint_text("Amazon product page or amzn.to link"));
                if r.changed() {
                    let n = affiliate::normalize_link(&app.products.new_link, &app.products.settings.amazon_tag);
                    app.products.link_note = n.note.map(str::to_string);
                }
            });
            if let Some(n) = &app.products.link_note {
                ui.label(widgets::dim(n).small());
            }
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(TextEdit::singleline(&mut app.products.new_name).desired_width(200.0).hint_text("Ivory silk shirt"));
                ui.label("Brand");
                ui.add(TextEdit::singleline(&mut app.products.new_brand).desired_width(110.0).hint_text("optional"));
                egui::ComboBox::from_id_salt("product-new-cat").selected_text(app.products.new_category.label()).show_ui(ui, |ui| {
                    for c in Category::ALL {
                        ui.selectable_value(&mut app.products.new_category, c, c.label());
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui.button("📂 Photo…").on_hover_text("Your own photo of the product or the brand's image (Amazon's photos can't be reused)").clicked() {
                    if let Some(p) = pick_photo() {
                        app.products.new_photo = Some(p);
                    }
                }
                if let Some(p) = &app.products.new_photo {
                    ui.label(widgets::dim(p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).small());
                }
                let ok = !app.products.new_name.trim().is_empty();
                if ui.add_enabled(ok, Button::new("＋ Add")).clicked() {
                    add = true;
                }
            });
            if app.products.new_category == Category::Beverage {
                ui.label(widgets::dim("Alcohol links have strict rules (21+ audiences; YouTube limits alcohol promotion). Glassware and barware are the safer link.").small());
            }
            ui.separator();

            // ── the list ──
            let order: Vec<Id> = affiliate::in_order(&app.project).into_iter().map(|(p, _)| p.id).collect();
            if order.is_empty() {
                ui.label(widgets::dim("No products yet. Add one above, then mark where it's on screen."));
            }
            let sel = app.selection;
            let tag = app.products.settings.amazon_tag.clone();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for id in order {
                    let spans = app.project.shop.product(id).map(|p| p.spans(&app.project)).unwrap_or_default();
                    let Some(p) = app.project.shop.product_mut(id) else { continue };
                    ui.push_id(id, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(TextEdit::singleline(&mut p.name).desired_width(170.0));
                            ui.add(TextEdit::singleline(&mut p.brand).desired_width(90.0).hint_text("brand"));
                            egui::ComboBox::from_id_salt("cat").selected_text(p.category.label()).width(110.0).show_ui(ui, |ui| {
                                for c in Category::ALL {
                                    ui.selectable_value(&mut p.category, c, c.label());
                                }
                            });
                            ui.checkbox(&mut p.paid, "Paid").on_hover_text("A brand paid for this placement (ticks YouTube's paid-promotion box)");
                            if ui.small_button("✕").on_hover_text("Remove this product").clicked() {
                                action = Some(Action::Remove(id));
                            }
                        });
                        ui.horizontal(|ui| {
                            let r = ui.add(TextEdit::singleline(&mut p.link).desired_width(380.0).hint_text("link"));
                            if r.lost_focus() {
                                let n = affiliate::normalize_link(&p.link, &tag);
                                p.link = n.link;
                                p.asin = n.asin;
                            }
                            let photo = p.photo.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
                            if ui.small_button(if photo.is_some() { "🖼 Photo ✓" } else { "🖼 Photo…" }).on_hover_text(photo.unwrap_or_else(|| "Choose a photo for the card".into())).clicked() {
                                action = Some(Action::Photo(id));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(widgets::dim("On screen:").small());
                            if spans.is_empty() {
                                ui.label(widgets::dim("not marked").small());
                            }
                            for (i, a) in p.appearances.iter().enumerate() {
                                let label = match a {
                                    Appearance::Clip(c) => format!("clip {c}"),
                                    Appearance::Span { start, end } => format!("{}–{}", crate::youtube::timestamp(*start), crate::youtube::timestamp(*end)),
                                };
                                if ui.small_button(format!("{label} ✕")).on_hover_text("Remove this appearance").clicked() {
                                    action = Some(Action::DropAppearance(id, i));
                                }
                            }
                            if let Some((s, _)) = spans.first() {
                                if ui.small_button("⏵ first").on_hover_text("Jump to where it first appears").clicked() {
                                    action = Some(Action::Goto(*s));
                                }
                            }
                            if ui.add_enabled(sel.is_some(), Button::new("＋ selected clip").small()).on_hover_text("It's on screen during the selected clip (follows the clip if it moves)").clicked() {
                                action = Some(Action::AddClip(id));
                            }
                            if ui.small_button("＋ 4 s at playhead").clicked() {
                                action = Some(Action::AddSpan(id));
                            }
                            if ui
                                .add_enabled(sel.is_some(), Button::new("🎬 Place in selected shot…").small())
                                .on_hover_text("Paid: draw it into the selected clip (worn, held or in the scene), then re-animate (≈ 7¢ per still + animation)")
                                .clicked()
                            {
                                action = Some(Action::Place(id));
                            }
                        });
                    });
                    ui.separator();
                }
            });

            // ── checks ──
            let warnings = affiliate::checks(&app.project, &app.products.settings, true);
            for w in &warnings {
                ui.colored_label(crate::ui::theme::DANGER, format!("• {w}"));
            }
            if app.project.shop.any_paid() {
                ui.label(widgets::dim("A paid product ticks \"Includes paid promotion\" in the upload dialog.").small());
            }

            // ── build ──
            ui.add_space(4.0);
            let has = !app.project.shop.products.is_empty();
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(has, Button::new("🛍 Add Shop-the-look cards")).on_hover_text("A card at the lower right each time a product is on screen (free)").clicked() {
                    let style = CardStyle::saved();
                    let dir = affiliate::cards_dir(app.project_path.as_deref());
                    match affiliate::add_cards(&mut app.project, None, &style, &dir) {
                        Ok((n, w)) => {
                            ensure_new_media(app);
                            let extra = if w.is_empty() { String::new() } else { format!(" ({})", w.join("; ")) };
                            app.notify(format!("🛍 Added {n} product card(s){extra}"));
                        }
                        Err(e) => app.notify_error(format!("Product cards: {e:#}")),
                    }
                }
                ui.add(egui::DragValue::new(&mut app.products.end_secs).range(3.0..=20.0).suffix(" s"));
                if ui.add_enabled(has, Button::new("🏁 Add end-card grid")).on_hover_text("\"Featured in this video\" on the left of the last seconds; the right stays free for YouTube's end screen").clicked() {
                    let style = CardStyle::saved();
                    let dir = affiliate::cards_dir(app.project_path.as_deref());
                    let secs = app.products.end_secs;
                    match affiliate::add_end_grid(&mut app.project, &style, &dir, secs) {
                        Ok((_, w)) => {
                            ensure_new_media(app);
                            app.notify(if w.is_empty() { "🏁 Added the product grid to the end card".to_string() } else { format!("🏁 Added the end-card grid ({})", w.join("; ")) });
                        }
                        Err(e) => app.notify_error(format!("End-card grid: {e:#}")),
                    }
                }
                let n = app.project.shop.card_clips.len() + usize::from(app.project.shop.end_grid.is_some());
                if ui.add_enabled(n > 0, Button::new(format!("✕ Remove cards ({n})"))).clicked() {
                    let gone = affiliate::remove_cards(&mut app.project);
                    app.notify(format!("Removed {gone} product overlay(s)"));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("📋 Description block").on_hover_text("The disclosure and \"🛍 Featured in this video\" with timestamps and links").clicked() {
                    let s = &app.products.settings;
                    let block = affiliate::description_block(&app.project);
                    let text = if block.is_empty() { String::new() } else { format!("{}\n\n{block}", s.disclosure()) };
                    copy(ui, app, text, "description block");
                }
                if ui.button("📋 Pinned comment").on_hover_text("Post it under the video and pin it (YouTube's API can't)").clicked() {
                    let text = affiliate::pinned_comment(&app.project, &app.products.settings);
                    copy(ui, app, text, "pinned comment");
                }
                if ui.button("📋 Shorts line").clicked() {
                    copy(ui, app, affiliate::SHORTS_LINE.to_string(), "Shorts line");
                }
                if ui.button("🖼 Shorts banner…").on_hover_text("A 1080-wide \"SHOP THE LOOK · LINK IN FULL VIDEO\" strip for Shorts").clicked() {
                    let dir = affiliate::cards_dir(app.project_path.as_deref());
                    match affiliate::draw(&affiliate::banner_layout(), &CardStyle::saved(), &dir.join("shorts-banner.png")) {
                        Ok(p) => app.notify(format!("🖼 Saved {}", p.display())),
                        Err(e) => app.notify_error(format!("Shorts banner: {e:#}")),
                    }
                }
            });
            ui.label(widgets::dim("Free, except 🎬 Place in a shot (≈ 7¢ per still + animation; 480p is cheapest).").small());
        });

    if save_settings {
        let s = app.products.settings.clone();
        crate::prefs::update(|p| p.affiliate = s);
    }
    if add {
        let u = &mut app.products;
        let n = affiliate::normalize_link(&u.new_link, &u.settings.amazon_tag);
        let id = app.project.new_id();
        let product = Product {
            id,
            name: u.new_name.trim().to_string(),
            brand: u.new_brand.trim().to_string(),
            category: u.new_category,
            link: n.link,
            asin: n.asin,
            photo: u.new_photo.take(),
            ..Default::default()
        };
        app.project.shop.products.push(product);
        let u = &mut app.products;
        u.new_link.clear();
        u.new_name.clear();
        u.new_brand.clear();
        u.link_note = None;
        app.notify("🛍 Product added: now mark where it's on screen");
    }
    match action {
        Some(Action::Remove(id)) => app.project.shop.products.retain(|p| p.id != id),
        Some(Action::AddClip(id)) => {
            if let Some(c) = app.selection {
                affiliate::add_clip_appearance(&mut app.project, id, c);
            }
        }
        Some(Action::AddSpan(id)) => {
            let t = app.playhead;
            if let Some(p) = app.project.shop.product_mut(id) {
                p.appearances.push(Appearance::Span { start: t, end: t + 4.0 });
            }
        }
        Some(Action::DropAppearance(id, i)) => {
            if let Some(p) = app.project.shop.product_mut(id) {
                if i < p.appearances.len() {
                    p.appearances.remove(i);
                }
            }
        }
        Some(Action::Place(id)) => {
            if let Some(c) = app.selection {
                crate::ui::reshoot::open_product(app, c, Some(id));
            }
        }
        Some(Action::Photo(id)) => {
            if let Some(f) = pick_photo() {
                if let Some(p) = app.project.shop.product_mut(id) {
                    p.photo = Some(f);
                }
            }
        }
        Some(Action::Goto(t)) => app.seek(t),
        None => {}
    }
    if !open {
        app.products.open = false;
    }
}
