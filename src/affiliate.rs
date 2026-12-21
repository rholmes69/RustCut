//! Affiliate products shown in a video (Amazon first): the project's product list, where each
//! product appears, tracking-ID links, the description block with the disclosure, a pinned
//! comment and the Shorts line. Everything here is free and local; RustCut never fetches or
//! scrapes Amazon pages, never shows prices (Amazon only allows prices from its own product
//! API) and never uses Amazon's product photos (the user supplies their own or the brand's).

use crate::model::{Id, Project};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Amazon's required statement wherever Associates links are posted.
pub const AMAZON_DISCLOSURE: &str = "As an Amazon Associate I earn from qualifying purchases.";
/// First line of the product list in a description; re-inserting replaces the list under it.
pub const LIST_HEADER: &str = "🛍 Featured in this video";
/// For Shorts captions: Shorts descriptions can't hold clickable links.
pub const SHORTS_LINE: &str = "🛍 Shop the look: links in the full video's description";

/// App-wide affiliate settings (kept in `prefs.json`, not in the project).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AffiliateSettings {
    /// Amazon Associates tracking ID ("aidanb-20").
    pub amazon_tag: String,
    /// The disclosure put at the top of descriptions.
    pub disclosure: String,
}

impl Default for AffiliateSettings {
    fn default() -> Self {
        Self { amazon_tag: String::new(), disclosure: AMAZON_DISCLOSURE.into() }
    }
}

impl AffiliateSettings {
    pub fn disclosure(&self) -> &str {
        let d = self.disclosure.trim();
        if d.is_empty() { AMAZON_DISCLOSURE } else { d }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Menswear,
    Womenswear,
    Drinkware,
    HomeDecor,
    Beverage,
    #[default]
    Other,
}

impl Category {
    pub const ALL: [Category; 6] = [Category::Menswear, Category::Womenswear, Category::Drinkware, Category::HomeDecor, Category::Beverage, Category::Other];

    pub fn label(self) -> &'static str {
        match self {
            Category::Menswear => "Menswear",
            Category::Womenswear => "Womenswear",
            Category::Drinkware => "Drinkware & barware",
            Category::HomeDecor => "Home décor",
            Category::Beverage => "Beverage",
            Category::Other => "Other",
        }
    }

    pub fn parse(s: &str) -> Option<Category> {
        let s = s.trim().to_lowercase().replace([' ', '-', '&'], "_");
        Category::ALL.into_iter().find(|c| {
            let id = serde_json::to_value(c).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
            id == s || c.label().to_lowercase().replace([' ', '-', '&'], "_") == s
        }).or(match s.as_str() {
            "men" | "mens" | "male" => Some(Category::Menswear),
            "women" | "womens" | "female" => Some(Category::Womenswear),
            "drinkware" | "barware" | "glassware" => Some(Category::Drinkware),
            "home" | "decor" | "home_decor" => Some(Category::HomeDecor),
            "drink" | "beverages" => Some(Category::Beverage),
            _ => None,
        })
    }

    /// How the product usually goes into a shot.
    pub fn default_mode(self) -> PlaceMode {
        match self {
            Category::Menswear | Category::Womenswear => PlaceMode::Wear,
            Category::Drinkware | Category::Beverage => PlaceMode::Hold,
            Category::HomeDecor | Category::Other => PlaceMode::Place,
        }
    }
}

/// How a product is put into a shot: worn by a character, held in hand, or placed in the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceMode {
    #[default]
    Wear,
    Hold,
    Place,
}

impl PlaceMode {
    pub fn label(self) -> &'static str {
        match self {
            PlaceMode::Wear => "Wear",
            PlaceMode::Hold => "Hold",
            PlaceMode::Place => "Place in the scene",
        }
    }

    pub fn parse(s: &str) -> Option<PlaceMode> {
        match s.trim().to_lowercase().as_str() {
            "wear" | "worn" => Some(PlaceMode::Wear),
            "hold" | "held" => Some(PlaceMode::Hold),
            "place" | "placed" | "scene" => Some(PlaceMode::Place),
            _ => None,
        }
    }
}

/// Where a product is on screen: a clip (follows it when it moves) or a fixed span.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    Clip(Id),
    Span { start: f64, end: f64 },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Product {
    pub id: Id,
    pub name: String,
    pub brand: String,
    pub category: Category,
    /// The affiliate link as it goes in the description.
    pub link: String,
    /// Amazon's product ID, when the link is an Amazon product link.
    pub asin: String,
    /// A photo of the product the user owns or the brand's own image (not Amazon's).
    pub photo: Option<PathBuf>,
    pub appearances: Vec<Appearance>,
    /// A brand paid for this placement (YouTube's paid-promotion box), not just affiliate.
    pub paid: bool,
    pub note: String,
}

impl Product {
    /// "Ivory silk shirt (Brand)".
    pub fn display_name(&self) -> String {
        let (n, b) = (self.name.trim(), self.brand.trim());
        if b.is_empty() || n.to_lowercase().contains(&b.to_lowercase()) { n.to_string() } else { format!("{n} ({b})") }
    }

    /// The timeline spans it's on screen, in order, overlaps merged; deleted clips dropped.
    pub fn spans(&self, project: &Project) -> Vec<(f64, f64)> {
        let mut v: Vec<(f64, f64)> = self
            .appearances
            .iter()
            .filter_map(|a| match a {
                Appearance::Clip(id) => project.clip(*id).map(|c| (c.start, c.end())),
                Appearance::Span { start, end } => (end > start).then_some((*start, *end)),
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<(f64, f64)> = Vec::new();
        for (s, e) in v {
            match out.last_mut() {
                Some(last) if s <= last.1 + 0.05 => last.1 = last.1.max(e),
                _ => out.push((s, e)),
            }
        }
        out
    }

    pub fn first_seen(&self, project: &Project) -> Option<f64> {
        self.spans(project).first().map(|s| s.0)
    }
}

/// The project's products and the overlay clips RustCut made for them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shop {
    pub products: Vec<Product>,
    /// "Shop the look" card clips, so they can be removed and rebuilt.
    pub card_clips: Vec<Id>,
    /// The end-card product grid clip.
    pub end_grid: Option<Id>,
}

impl Shop {
    pub fn is_empty(&self) -> bool {
        self.products.is_empty() && self.card_clips.is_empty() && self.end_grid.is_none()
    }

    pub fn product(&self, id: Id) -> Option<&Product> {
        self.products.iter().find(|p| p.id == id)
    }

    pub fn product_mut(&mut self, id: Id) -> Option<&mut Product> {
        self.products.iter_mut().find(|p| p.id == id)
    }

    pub fn any_paid(&self) -> bool {
        self.products.iter().any(|p| p.paid)
    }
}

/// Adds clip `clip` to product `id`'s appearances (once).
pub fn add_clip_appearance(project: &mut Project, id: Id, clip: Id) -> bool {
    let Some(p) = project.shop.product_mut(id) else { return false };
    if !p.appearances.contains(&Appearance::Clip(clip)) {
        p.appearances.push(Appearance::Clip(clip));
    }
    true
}

/// Products in the order they first appear (never-shown ones last, in list order).
pub fn in_order<'a>(project: &'a Project) -> Vec<(&'a Product, Option<f64>)> {
    let mut v: Vec<(&Product, Option<f64>)> = project.shop.products.iter().map(|p| (p, p.first_seen(project))).collect();
    v.sort_by(|a, b| match (a.1, b.1) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    v
}

// ---- Amazon links ---------------------------------------------------------------------------

fn host_and_path(url: &str) -> (String, String) {
    let u = url.trim();
    let rest = u.split_once("://").map(|(_, r)| r).unwrap_or(u);
    let (host, path) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    (host.to_lowercase().trim_start_matches("www.").to_string(), path.to_string())
}

pub fn is_amazon(url: &str) -> bool {
    let (h, _) = host_and_path(url);
    h.starts_with("amazon.") || h.contains(".amazon.") || is_amazon_short(url)
}

/// amzn.to / a.co short links (made with Amazon's SiteStripe; they carry the tag inside).
pub fn is_amazon_short(url: &str) -> bool {
    let (h, _) = host_and_path(url);
    h == "amzn.to" || h == "a.co" || h == "amzn.com"
}

/// The 10-character product ID in an Amazon product URL (`/dp/…`, `/gp/product/…`,
/// `/gp/aw/d/…`, `/exec/obidos/ASIN/…`, `/o/ASIN/…`).
pub fn parse_asin(url: &str) -> Option<String> {
    if !is_amazon(url) || is_amazon_short(url) {
        return None;
    }
    let (_, path) = host_and_path(url);
    let path = path.split(['?', '#']).next().unwrap_or("");
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let ok = |s: &str| s.len() == 10 && s.chars().all(|c| c.is_ascii_alphanumeric());
    segs.windows(2)
        .find(|w| matches!(w[0].to_lowercase().as_str(), "dp" | "product" | "d" | "asin") && ok(w[1]))
        .map(|w| w[1].to_uppercase())
}

/// An Amazon tracking ID: lowercase letters, digits and dashes, ending in "-2N" ("aidanb-20").
pub fn valid_tag(tag: &str) -> bool {
    let t = tag.trim();
    let b = t.as_bytes();
    (5..=40).contains(&t.len())
        && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && b[b.len() - 3] == b'-'
        && b[b.len() - 2] == b'2'
        && b[b.len() - 1].is_ascii_digit()
        && !t.starts_with('-')
}

/// A clean product link with the tracking ID: `https://www.amazon.com/dp/{ASIN}?tag={tag}`.
pub fn amazon_link(asin: &str, tag: &str) -> String {
    let tag = tag.trim();
    if tag.is_empty() {
        format!("https://www.amazon.com/dp/{asin}")
    } else {
        format!("https://www.amazon.com/dp/{asin}?tag={tag}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Normalized {
    pub link: String,
    pub asin: String,
    pub note: Option<&'static str>,
}

/// Tidies a pasted link: an Amazon product URL becomes a clean `/dp/` link with the tag; a
/// short link is kept as it is; any other network's link is kept as it is.
pub fn normalize_link(input: &str, tag: &str) -> Normalized {
    let link = input.trim().to_string();
    if link.is_empty() {
        return Normalized { link, asin: String::new(), note: None };
    }
    if is_amazon_short(&link) {
        return Normalized { link, asin: String::new(), note: Some("short link kept as is: make it with SiteStripe while signed in to Associates so it carries your tracking ID") };
    }
    if is_amazon(&link) {
        return match parse_asin(&link) {
            Some(asin) => {
                let note = (!valid_tag(tag)).then_some("set your Amazon tracking ID so the link earns");
                Normalized { link: amazon_link(&asin, tag), asin, note }
            }
            None => Normalized { link, asin: String::new(), note: Some("couldn't find the product ID (ASIN) in this Amazon link; use the product page's link") },
        };
    }
    Normalized { link, asin: String::new(), note: None }
}

/// Whether a link will earn: Amazon product links need `tag=`; short links and other
/// networks' links can't be checked here, so they pass.
pub fn link_has_tag(link: &str, tag: &str) -> bool {
    if !is_amazon(link) || is_amazon_short(link) {
        return true;
    }
    let tag = tag.trim();
    let q = link.split_once('?').map(|(_, q)| q).unwrap_or("");
    q.split('&').any(|kv| kv.strip_prefix("tag=").is_some_and(|v| !v.is_empty() && (tag.is_empty() || v == tag)))
}

// ---- Checks -------------------------------------------------------------------------------

/// Problems to fix before posting. `paid_ticked`: the paid-promotion box in the upload form.
pub fn checks(project: &Project, s: &AffiliateSettings, paid_ticked: bool) -> Vec<String> {
    let shop = &project.shop;
    let mut out = Vec::new();
    if shop.products.is_empty() {
        return out;
    }
    let amazon = shop.products.iter().any(|p| is_amazon(&p.link));
    if amazon && !valid_tag(&s.amazon_tag) {
        out.push("Set your Amazon tracking ID (e.g. yourname-20) in 🛍 Products.".into());
    }
    for p in &shop.products {
        let n = if p.name.trim().is_empty() { format!("Product {}", p.id) } else { p.name.trim().to_string() };
        if p.link.trim().is_empty() {
            out.push(format!("{n}: no link."));
        } else if !link_has_tag(&p.link, &s.amazon_tag) {
            out.push(format!("{n}: the Amazon link has no tracking ID (tag=…), so it won't earn."));
        }
        if p.photo.as_ref().is_none_or(|f| !f.is_file()) {
            out.push(format!("{n}: no photo (the on-screen card needs one)."));
        }
        if p.spans(project).is_empty() {
            out.push(format!("{n}: not marked anywhere on the timeline."));
        }
    }
    if shop.any_paid() && !paid_ticked {
        out.push("A brand paid for a product: tick \"Includes paid promotion\".".into());
    }
    out
}

// ---- Text ---------------------------------------------------------------------------------

/// "🛍 Featured in this video" and one line per product with a link: "0:42 Name (Brand) – link".
pub fn description_block(project: &Project) -> String {
    let lines: Vec<String> = in_order(project)
        .into_iter()
        .filter(|(p, _)| !p.link.trim().is_empty())
        .map(|(p, t)| match t {
            Some(t) => format!("{} {} – {}", crate::youtube::timestamp(t), p.display_name(), p.link.trim()),
            None => format!("{} – {}", p.display_name(), p.link.trim()),
        })
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("{LIST_HEADER}\n{}", lines.join("\n"))
}

/// Puts the disclosure in the first line and the product list after the opening paragraph,
/// replacing an earlier list and moving an earlier disclosure line, so running it again
/// changes nothing. Product lines are dropped from the end if the description would go over
/// YouTube's limit; returns how many were dropped.
pub fn apply_to_description(desc: &str, disclosure: &str, block: &str) -> (String, usize) {
    let disclosure = disclosure.trim();
    // Take out an earlier disclosure line and product list.
    let mut kept: Vec<&str> = Vec::new();
    let mut in_list = false;
    for line in desc.lines() {
        if line.trim() == LIST_HEADER {
            in_list = true;
            continue;
        }
        if in_list {
            if line.trim().is_empty() {
                in_list = false;
            } else {
                continue;
            }
        }
        if !disclosure.is_empty() && line.trim() == disclosure {
            continue;
        }
        kept.push(line);
    }
    let body = collapse_blank(&kept.join("\n"));
    let body = body.trim();
    let (intro, rest) = match body.find("\n\n") {
        Some(i) => (&body[..i], body[i + 2..].trim_start()),
        None => (body, ""),
    };
    let build = |block: &str| {
        let mut parts: Vec<&str> = Vec::new();
        if !disclosure.is_empty() {
            parts.push(disclosure);
        }
        if !intro.is_empty() {
            parts.push(intro);
        }
        if !block.is_empty() {
            parts.push(block);
        }
        if !rest.is_empty() {
            parts.push(rest);
        }
        parts.join("\n\n")
    };
    let mut lines: Vec<&str> = block.lines().collect();
    let mut dropped = 0;
    loop {
        let b = if lines.len() <= 1 { String::new() } else { lines.join("\n") };
        let out = build(&b);
        if out.len() <= crate::youtube::DESCRIPTION_MAX_BYTES || lines.len() <= 1 {
            return (out, dropped);
        }
        lines.pop();
        dropped += 1;
    }
}

fn collapse_blank(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Whether the disclosure is in the description's first two lines (above "Show more").
pub fn disclosure_on_top(desc: &str, disclosure: &str) -> bool {
    let d = disclosure.trim();
    !d.is_empty() && desc.lines().filter(|l| !l.trim().is_empty()).take(2).any(|l| l.contains(d))
}

/// A comment for the user to post and pin: the first three products and the disclosure.
pub fn pinned_comment(project: &Project, s: &AffiliateSettings) -> String {
    let lines: Vec<String> = in_order(project)
        .into_iter()
        .filter(|(p, _)| !p.link.trim().is_empty())
        .take(3)
        .map(|(p, _)| format!("• {} – {}", p.display_name(), p.link.trim()))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("Shop the look 🛍\n{}\n\n{}", lines.join("\n"), s.disclosure())
}

// ---- On-screen cards (free, FFmpeg) ---------------------------------------------------------
//
// Every card is a transparent PNG the size of the canvas with the card drawn in place, so it
// sits on an overlay track at scale 1, centred, and a small X keyframe slides it in.

use crate::ai::social_assets::{fit_text, Fit, LINE_HEIGHT};
use crate::media::ffmpeg;
use crate::render::text;
use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Stdio;

/// Colours for the cards: the panel, the accent (top rule, call to action) and the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardStyle {
    pub panel: [u8; 3],
    pub accent: [u8; 3],
    pub ink: [u8; 3],
}

impl Default for CardStyle {
    fn default() -> Self {
        Self { panel: [0x16, 0x0C, 0x10], accent: [0xD9, 0xA4, 0x41], ink: [0xF5, 0xF0, 0xE8] }
    }
}

impl CardStyle {
    /// From the brand kit: the accent is its "Gold" (else its first colour), the panel a deep
    /// shade of its "Burgundy" (else its second colour).
    pub fn from_kit(kit: Option<&crate::brand_kit::BrandKit>) -> Self {
        let mut s = Self::default();
        let Some(kit) = kit else { return s };
        let colors: Vec<[u8; 3]> = kit.info.colors.iter().filter_map(|c| c.rgb()).collect();
        if let Some(a) = kit.color("gold").or_else(|| colors.first().copied()) {
            s.accent = a;
        }
        if let Some(p) = kit.color("burgundy").or_else(|| colors.get(1).copied()) {
            s.panel = p.map(|v| (v as f32 * 0.45) as u8);
        }
        s
    }

    /// The brand kit saved in RustCut, if any.
    pub fn saved() -> Self {
        let kit = crate::brand_kit::saved_folder().and_then(|f| crate::brand_kit::load(&f).ok());
        Self::from_kit(kit.as_ref())
    }
}

fn hex(c: [u8; 3]) -> String {
    format!("0x{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

#[derive(Clone, Debug, PartialEq)]
struct Txt {
    text: String,
    font: &'static str,
    bold: bool,
    px: f64,
    x: f64,
    y: f64,
    color: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
struct Pic {
    path: PathBuf,
    x: f64,
    y: f64,
    size: f64,
}

/// A card or grid as boxes, pictures and text (pure; drawn by [`draw`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardLayout {
    pub w: u32,
    pub h: u32,
    /// x, y, w, h of the panel.
    pub panel: (f64, f64, f64, f64),
    texts: Vec<Txt>,
    pics: Vec<Pic>,
    pub warnings: Vec<String>,
}

fn has_photo(p: &Product) -> Option<PathBuf> {
    p.photo.clone().filter(|f| f.is_file())
}

fn push_fit(out: &mut Vec<Txt>, f: &Fit, font: &'static str, bold: bool, x: f64, y: f64, color: [u8; 3]) -> f64 {
    let mut y = y;
    for l in &f.lines {
        out.push(Txt { text: l.clone(), font, bold, px: f.px, x, y, color });
        y += f.px * LINE_HEIGHT;
    }
    y
}

/// The "Shop the look" card at the lower right of a `w × h` canvas.
pub fn card_layout(p: &Product, w: u32, h: u32) -> CardLayout {
    let (fw, fh) = (w as f64, h as f64);
    let short = fw.min(fh);
    let cw = (fw * 0.30).max(short * 0.5).min(fw * 0.9);
    let ch = cw * 0.34;
    let (x, y) = (fw - cw - fw * 0.035, fh * 0.80 - ch);
    let pad = ch * 0.12;
    let photo = has_photo(p);
    let mut l = CardLayout { w, h, panel: (x, y, cw, ch), ..Default::default() };
    let mut tx = x + pad;
    if let Some(path) = photo {
        let size = ch - 2.0 * pad;
        l.pics.push(Pic { path, x: x + pad, y: y + pad, size });
        tx += size + pad;
    }
    let tw = x + cw - pad - tx;
    let cta = "SHOP THE LOOK · LINK BELOW";
    let cta_fit = fit_text(cta, "montserrat", true, tw, ch * 0.16, ch * 0.11, 1);
    let brand = p.brand.trim().to_uppercase();
    let brand_px = ch * 0.10;
    let name_h = ch - 2.0 * pad - cta_fit.px * 1.6 - if brand.is_empty() { 0.0 } else { brand_px * 1.4 };
    let name = if p.name.trim().is_empty() { "Featured product".to_string() } else { p.name.trim().to_string() };
    let name_fit = fit_text(&name, "montserrat", true, tw, name_h, ch * 0.17, 2);
    if name_fit.overflow {
        l.warnings.push(format!("\"{name}\" is long for the card; shorten the product name"));
    }
    let mut ty = y + pad;
    l.texts.push(Txt { text: cta.into(), font: "montserrat", bold: true, px: cta_fit.px, x: tx, y: ty, color: [0, 0, 0] });
    ty += cta_fit.px * 1.6;
    ty = push_fit(&mut l.texts, &name_fit, "montserrat", true, tx, ty, [0, 0, 1]);
    if !brand.is_empty() {
        let bf = fit_text(&brand, "montserrat", false, tw, brand_px * 1.2, brand_px, 1);
        push_fit(&mut l.texts, &bf, "montserrat", false, tx, ty + brand_px * 0.25, [0, 0, 2]);
    }
    l
}

/// "Featured in this video": up to six products on the left 55% of the frame (YouTube's
/// end-screen elements go on the right).
pub fn grid_layout(products: &[&Product], w: u32, h: u32) -> CardLayout {
    let (fw, fh) = (w as f64, h as f64);
    let landscape = fw >= fh;
    let (px, py, pw, ph) = if landscape { (fw * 0.035, fh * 0.10, fw * 0.52, fh * 0.80) } else { (fw * 0.05, fh * 0.18, fw * 0.90, fh * 0.55) };
    let mut l = CardLayout { w, h, panel: (px, py, pw, ph), ..Default::default() };
    let pad = pw.min(ph) * 0.05;
    let title = fit_text("FEATURED IN THIS VIDEO", "montserrat", true, pw - 2.0 * pad, ph * 0.08, ph * 0.065, 1);
    let mut y = push_fit(&mut l.texts, &title, "montserrat", true, px + pad, py + pad, [0, 0, 0]);
    y += pad * 0.6;
    let foot = fit_text("Links in the description", "montserrat", false, pw - 2.0 * pad, ph * 0.06, ph * 0.045, 1);
    let foot_y = py + ph - pad - foot.px * LINE_HEIGHT;
    push_fit(&mut l.texts, &foot, "montserrat", false, px + pad, foot_y, [0, 0, 2]);
    let items: Vec<&&Product> = products.iter().take(6).collect();
    if products.len() > 6 {
        l.warnings.push(format!("only the first 6 of {} products fit the end card", products.len()));
    }
    if items.is_empty() {
        return l;
    }
    let cols = if items.len() <= 2 { items.len() } else if items.len() == 4 { 2 } else { 3 };
    let rows = items.len().div_ceil(cols);
    let gap = pad * 0.8;
    let cell_w = (pw - 2.0 * pad - gap * (cols as f64 - 1.0)) / cols as f64;
    let cell_h = (foot_y - pad * 0.5 - y - gap * (rows as f64 - 1.0)) / rows as f64;
    let name_px = (cell_h * 0.11).min(cell_w * 0.085);
    let pic = (cell_h - name_px * LINE_HEIGHT * 2.0 - pad * 0.3).min(cell_w).max(10.0);
    for (i, p) in items.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let cx = px + pad + c as f64 * (cell_w + gap);
        let cy = y + r as f64 * (cell_h + gap);
        if let Some(path) = has_photo(p) {
            l.pics.push(Pic { path, x: cx + (cell_w - pic) / 2.0, y: cy, size: pic });
        }
        let f = fit_text(p.name.trim(), "montserrat", true, cell_w, name_px * LINE_HEIGHT * 2.0, name_px, 2);
        let mut ty = cy + pic + pad * 0.3;
        for line in &f.lines {
            let lw = text::line_width_px(line, "montserrat", true, f.px).unwrap_or(cell_w);
            l.texts.push(Txt { text: line.clone(), font: "montserrat", bold: true, px: f.px, x: cx + ((cell_w - lw) / 2.0).max(0.0), y: ty, color: [0, 0, 1] });
            ty += f.px * LINE_HEIGHT;
        }
    }
    l
}

/// The "🛍 SHOP THE LOOK · LINK IN FULL VIDEO" strip for Shorts (1080 × 150).
pub fn banner_layout() -> CardLayout {
    let (w, h) = (1080u32, 150u32);
    let mut l = CardLayout { w, h, panel: (0.0, 0.0, w as f64, h as f64), ..Default::default() };
    let f = fit_text("SHOP THE LOOK · LINK IN FULL VIDEO", "montserrat", true, w as f64 * 0.88, h as f64 * 0.5, 52.0, 1);
    let tw = f.lines.first().map(|t| text::line_width_px(t, "montserrat", true, f.px).unwrap_or(0.0)).unwrap_or(0.0);
    push_fit(&mut l.texts, &f, "montserrat", true, (w as f64 - tw) / 2.0, (h as f64 - f.px) / 2.0 + f.px * 0.12, [0, 0, 0]);
    l
}

fn run_ffmpeg(args: &[String]) -> Result<()> {
    let out = ffmpeg::command(&ffmpeg::ffmpeg_bin()).args(args).stdout(Stdio::null()).stderr(Stdio::piped()).output().context("could not start ffmpeg")?;
    if !out.status.success() {
        bail!("FFmpeg failed: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(600).collect::<String>());
    }
    Ok(())
}

/// Draws a layout to a transparent PNG. Text colour markers: [0,0,0] accent, [0,0,1] ink,
/// [0,0,2] dimmed ink.
pub fn draw(l: &CardLayout, style: &CardStyle, out: &Path) -> Result<PathBuf> {
    let work = out.with_extension("work");
    std::fs::create_dir_all(&work)?;
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i"].map(String::from).to_vec();
    args.push(format!("color=c=black@0.0:s={}x{}:d=1,format=rgba", l.w, l.h));
    let (x, y, w, h) = l.panel;
    let (pw, ph) = ((w.round() as u32).max(2), (h.round() as u32).max(2));
    let bar = ((h * 0.025).max(3.0).round() as u32).max(2);
    // The panel and its accent rule are their own layers: drawbox doesn't write alpha.
    args.extend(["-f".into(), "lavfi".into(), "-i".into(), format!("color=c={}@0.88:s={pw}x{ph}:d=1,format=rgba", hex(style.panel))]);
    args.extend(["-f".into(), "lavfi".into(), "-i".into(), format!("color=c={}:s={pw}x{bar}:d=1,format=rgba", hex(style.accent))]);
    for p in &l.pics {
        args.extend(["-i".into(), p.path.to_string_lossy().into_owned()]);
    }
    let mut g: Vec<String> = Vec::new();
    let mut cur = "0:v".to_string();
    let mut n = 0usize;
    fn step(g: &mut Vec<String>, cur: &mut String, n: &mut usize, f: String) {
        *n += 1;
        let to = format!("s{n}");
        g.push(format!("[{cur}]{f}[{to}]"));
        *cur = to;
    }
    n += 1;
    g.push(format!("[{cur}][1:v]overlay=x={x:.0}:y={y:.0}:format=auto[s{n}]"));
    cur = format!("s{n}");
    n += 1;
    g.push(format!("[{cur}][2:v]overlay=x={x:.0}:y={y:.0}:format=auto[s{n}]"));
    cur = format!("s{n}");
    for (i, p) in l.pics.iter().enumerate() {
        let s = p.size.round().max(2.0) as u32;
        g.push(format!("[{}:v]scale={s}:{s}:force_original_aspect_ratio=increase,crop={s}:{s},format=rgba[p{i}]", i + 3));
        n += 1;
        let to = format!("s{n}");
        g.push(format!("[{cur}][p{i}]overlay=x={:.0}:y={:.0}:format=auto[{to}]", p.x, p.y));
        cur = to;
    }
    for (i, t) in l.texts.iter().enumerate() {
        let file = work.join(format!("text-{i}.txt"));
        std::fs::write(&file, &t.text)?;
        let color = match t.color {
            [0, 0, 0] => style.accent,
            [0, 0, 2] => style.ink.map(|v| (v as f32 * 0.75) as u8),
            _ => style.ink,
        };
        let mut o = Vec::new();
        if let Some(font) = text::font_path(t.font, t.bold) {
            o.push(format!("fontfile='{}'", ffmpeg::filter_path(&font)));
        }
        o.push(format!("textfile='{}'", ffmpeg::filter_path(&file)));
        o.push("expansion=none".into());
        o.push(format!("fontsize={:.1}", t.px));
        o.push(format!("fontcolor={}", hex(color)));
        o.push(format!("x={:.0}:y={:.0}", t.x, t.y));
        step(&mut g, &mut cur, &mut n, format!("drawtext={}", o.join(":")));
    }
    args.extend(crate::export::filter_complex_args(g.join(";"), &work)?);
    args.extend(["-map".into(), format!("[{cur}]"), "-frames:v".into(), "1".into(), "-update".into(), "1".into(), out.to_string_lossy().into_owned()]);
    let r = run_ffmpeg(&args);
    let _ = std::fs::remove_dir_all(&work);
    r?;
    Ok(out.to_path_buf())
}

/// Where cards are written: `<project folder>/RustCut AI/products/`.
pub fn cards_dir(project_path: Option<&Path>) -> PathBuf {
    project_path.and_then(Path::parent).map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir).join("RustCut AI").join("products")
}

fn slug(s: &str) -> String {
    let s: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "product".into() } else { s.chars().take(40).collect() }
}

/// Takes out the cards and the end grid RustCut added before. Returns how many clips went.
pub fn remove_cards(project: &mut Project) -> usize {
    let ids: Vec<Id> = project.shop.card_clips.drain(..).chain(project.shop.end_grid.take()).collect();
    ids.into_iter().filter(|id| project.remove_clip(*id).is_some()).count()
}

fn add_overlay(project: &mut Project, file: &Path, start: f64, len: f64, slide: bool) -> Result<Id> {
    let (_, id) = crate::motion_graphics::add_to_project(project, file, start)?;
    if let Some(c) = project.clip_mut(id) {
        c.duration = len.max(crate::model::MIN_CLIP_LEN);
        c.fade_in = 0.3;
        c.fade_out = 0.3;
        if slide {
            use crate::model::{Keyframe, Prop};
            c.keyframes.insert(Prop::X, vec![Keyframe { time: 0.0, value: 0.04, ease: Default::default() }, Keyframe { time: 0.35, value: 0.0, ease: Default::default() }]);
        }
    }
    Ok(id)
}

/// The card times for a product: from 0.5 s into each span it's on screen, up to 4 s long;
/// spans under 1.5 s are skipped.
pub fn card_times(p: &Product, project: &Project) -> Vec<(f64, f64)> {
    p.spans(project).into_iter().filter(|(s, e)| e - s >= 1.5).map(|(s, e)| (s + 0.5, (e - s - 0.5).min(4.0))).collect()
}

/// Replaces the "Shop the look" cards: one per product appearance (`only`: just these
/// products). Products without a photo get a text-only card. Returns (cards, warnings).
pub fn add_cards(project: &mut Project, only: Option<&[Id]>, style: &CardStyle, dir: &Path) -> Result<(usize, Vec<String>)> {
    for id in std::mem::take(&mut project.shop.card_clips) {
        project.remove_clip(id);
    }
    let (w, h) = project.aspect.size_for(1080);
    let products: Vec<Product> = project.shop.products.iter().filter(|p| only.is_none_or(|o| o.contains(&p.id))).cloned().collect();
    let mut warnings = Vec::new();
    let mut n = 0;
    for p in products {
        let times = card_times(&p, project);
        if times.is_empty() {
            warnings.push(format!("{}: not on screen for 1.5 s anywhere, so no card", p.name.trim()));
            continue;
        }
        let l = card_layout(&p, w, h);
        warnings.extend(l.warnings.iter().cloned());
        let file = draw(&l, style, &dir.join(format!("card-{}-{}.png", p.id, slug(&p.name))))?;
        for (start, len) in times {
            let id = add_overlay(project, &file, start, len, true)?;
            project.shop.card_clips.push(id);
            n += 1;
        }
    }
    Ok((n, warnings))
}

/// Replaces the end-card grid over the last `secs` seconds of the video.
pub fn add_end_grid(project: &mut Project, style: &CardStyle, dir: &Path, secs: f64) -> Result<(Id, Vec<String>)> {
    if let Some(id) = project.shop.end_grid.take() {
        project.remove_clip(id);
    }
    let order: Vec<Product> = in_order(project).into_iter().map(|(p, _)| p.clone()).collect();
    if order.is_empty() {
        bail!("add products in 🛍 Products first");
    }
    let refs: Vec<&Product> = order.iter().collect();
    let (w, h) = project.aspect.size_for(1080);
    let l = grid_layout(&refs, w, h);
    let file = draw(&l, style, &dir.join("end-grid.png"))?;
    let end = project.duration();
    let secs = secs.clamp(3.0, 20.0).min(end);
    let id = add_overlay(project, &file, (end - secs).max(0.0), secs, false)?;
    project.shop.end_grid = Some(id);
    Ok((id, l.warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipSource};

    fn project_with_clips() -> (Project, Id, Id) {
        let mut p = Project::default();
        let a = p.new_id();
        let b = p.new_id();
        p.tracks[0].clips.push(Clip::new(a, ClipSource::Media(99), 40.0, 6.0));
        p.tracks[0].clips.push(Clip::new(b, ClipSource::Media(99), 62.5, 4.0));
        (p, a, b)
    }

    fn product(p: &mut Project, name: &str, link: &str, app: Vec<Appearance>) -> Id {
        let id = p.new_id();
        p.shop.products.push(Product { id, name: name.into(), link: link.into(), appearances: app, ..Default::default() });
        id
    }

    #[test]
    fn parses_asins_from_amazon_urls() {
        for u in [
            "https://www.amazon.com/Crystal-Coupes-Set/dp/B07XYZ1234/ref=sr_1_3?keywords=coupe",
            "https://amazon.com/dp/b07xyz1234",
            "https://www.amazon.com/gp/product/B07XYZ1234?th=1",
            "https://www.amazon.com/gp/aw/d/B07XYZ1234",
            "http://www.amazon.com/exec/obidos/ASIN/B07XYZ1234/",
            "https://smile.amazon.com/Something/dp/B07XYZ1234#reviews",
        ] {
            assert_eq!(parse_asin(u).as_deref(), Some("B07XYZ1234"), "{u}");
        }
        assert_eq!(parse_asin("https://amzn.to/3abcDEF"), None);
        assert_eq!(parse_asin("https://www.amazon.com/s?k=coupes"), None);
        assert_eq!(parse_asin("https://example.com/dp/B07XYZ1234"), None);
    }

    #[test]
    fn tags_and_links() {
        assert!(valid_tag("aidanb-20"));
        assert!(valid_tag("ready-rock-21"));
        assert!(!valid_tag("AidanB-20"));
        assert!(!valid_tag("aidanb"));
        assert!(!valid_tag("-20"));
        assert_eq!(amazon_link("B07XYZ1234", "aidanb-20"), "https://www.amazon.com/dp/B07XYZ1234?tag=aidanb-20");

        let n = normalize_link("https://www.amazon.com/Coupes/dp/B07XYZ1234/ref=x?tag=someoneelse-20", "aidanb-20");
        assert_eq!(n.link, "https://www.amazon.com/dp/B07XYZ1234?tag=aidanb-20");
        assert_eq!(n.asin, "B07XYZ1234");
        assert!(n.note.is_none());
        assert!(normalize_link("https://www.amazon.com/dp/B07XYZ1234", "").note.is_some());
        let s = normalize_link("https://amzn.to/3abcDEF", "aidanb-20");
        assert_eq!(s.link, "https://amzn.to/3abcDEF");
        assert!(s.note.is_some());
        let o = normalize_link(" https://shop.example.com/p/123?ref=me ", "aidanb-20");
        assert_eq!((o.link.as_str(), o.note), ("https://shop.example.com/p/123?ref=me", None));

        assert!(link_has_tag("https://www.amazon.com/dp/B07XYZ1234?tag=aidanb-20", "aidanb-20"));
        assert!(!link_has_tag("https://www.amazon.com/dp/B07XYZ1234", "aidanb-20"));
        assert!(!link_has_tag("https://www.amazon.com/dp/B07XYZ1234?tag=other-20", "aidanb-20"));
        assert!(link_has_tag("https://amzn.to/3abc", "aidanb-20"));
        assert!(link_has_tag("https://shop.example.com/p/1", "aidanb-20"));
    }

    #[test]
    fn spans_follow_clips_and_merge() {
        let (mut p, a, b) = project_with_clips();
        let id = product(&mut p, "Shirt", "x", vec![Appearance::Clip(b), Appearance::Span { start: 44.0, end: 50.0 }, Appearance::Clip(a)]);
        assert_eq!(p.shop.product(id).unwrap().spans(&p), vec![(40.0, 50.0), (62.5, 66.5)]);
        p.clip_mut(a).unwrap().start = 10.0;
        assert_eq!(p.shop.product(id).unwrap().spans(&p)[0], (10.0, 16.0));
        p.remove_clip(b);
        assert_eq!(p.shop.product(id).unwrap().spans(&p), vec![(10.0, 16.0), (44.0, 50.0)]);
    }

    #[test]
    fn description_block_and_apply() {
        let (mut p, a, b) = project_with_clips();
        product(&mut p, "Crystal coupes", "https://www.amazon.com/dp/B000000002?tag=aidanb-20", vec![Appearance::Clip(b)]);
        let shirt = product(&mut p, "Ivory silk shirt", "https://www.amazon.com/dp/B000000001?tag=aidanb-20", vec![Appearance::Clip(a)]);
        p.shop.product_mut(shirt).unwrap().brand = "Maison".into();
        product(&mut p, "No link", "", vec![]);
        let block = description_block(&p);
        assert_eq!(
            block,
            "🛍 Featured in this video\n0:40 Ivory silk shirt (Maison) – https://www.amazon.com/dp/B000000001?tag=aidanb-20\n1:02 Crystal coupes – https://www.amazon.com/dp/B000000002?tag=aidanb-20"
        );

        let desc = "Aidan B. – \"Champagne Dreams\", a love song.\nSecond intro line.\n\n⏱ Chapters\n0:00 Intro\n\n#AidanB";
        let (once, dropped) = apply_to_description(desc, AMAZON_DISCLOSURE, &block);
        assert_eq!(dropped, 0);
        assert!(once.starts_with(AMAZON_DISCLOSURE));
        assert!(disclosure_on_top(&once, AMAZON_DISCLOSURE));
        assert!(!disclosure_on_top(desc, AMAZON_DISCLOSURE));
        let list_at = once.find(LIST_HEADER).unwrap();
        assert!(once.find("Second intro line").unwrap() < list_at && list_at < once.find("⏱ Chapters").unwrap());
        let (twice, _) = apply_to_description(&once, AMAZON_DISCLOSURE, &block);
        assert_eq!(once, twice, "applying again changes nothing");
        assert_eq!(twice.matches(LIST_HEADER).count(), 1);
        assert_eq!(twice.matches(AMAZON_DISCLOSURE).count(), 1);

        // Too long: product lines are dropped from the end to fit.
        let long = "x".repeat(crate::youtube::DESCRIPTION_MAX_BYTES - 200);
        let (fit, dropped) = apply_to_description(&long, AMAZON_DISCLOSURE, &block);
        assert!(fit.len() <= crate::youtube::DESCRIPTION_MAX_BYTES);
        assert!(dropped >= 1);
    }

    #[test]
    fn pinned_comment_and_checks() {
        let (mut p, a, _) = project_with_clips();
        let s = AffiliateSettings { amazon_tag: "aidanb-20".into(), ..Default::default() };
        assert!(checks(&p, &s, false).is_empty());
        assert_eq!(pinned_comment(&p, &s), "");
        let id = product(&mut p, "Coupes", "https://www.amazon.com/dp/B000000002", vec![Appearance::Clip(a)]);
        let c = pinned_comment(&p, &s);
        assert!(c.starts_with("Shop the look 🛍\n• Coupes – https://www.amazon.com/dp/B000000002"));
        assert!(c.ends_with(AMAZON_DISCLOSURE));

        let w = checks(&p, &s, false);
        assert!(w.iter().any(|m| m.contains("no tracking ID")), "{w:?}");
        assert!(w.iter().any(|m| m.contains("no photo")), "{w:?}");
        p.shop.product_mut(id).unwrap().paid = true;
        assert!(checks(&p, &s, false).iter().any(|m| m.contains("paid promotion")));
        assert!(!checks(&p, &s, true).iter().any(|m| m.contains("paid promotion")));
        let none = AffiliateSettings::default();
        assert!(checks(&p, &none, true).iter().any(|m| m.contains("tracking ID (e.g.")));
    }

    #[test]
    fn old_projects_load_and_save_without_a_shop() {
        let json = serde_json::to_string(&Project::default()).unwrap();
        assert!(!json.contains("\"shop\""), "an empty shop isn't saved");
        let p: Project = serde_json::from_str(&json).unwrap();
        assert!(p.shop.is_empty());
        let (mut p, a, _) = project_with_clips();
        product(&mut p, "Shirt", "x", vec![Appearance::Clip(a), Appearance::Span { start: 1.0, end: 2.0 }]);
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.shop, p.shop);
    }

    #[test]
    fn categories_parse_and_guess_the_mode() {
        assert_eq!(Category::parse("home decor"), Some(Category::HomeDecor));
        assert_eq!(Category::parse("Drinkware & barware"), Some(Category::Drinkware));
        assert_eq!(Category::parse("menswear"), Some(Category::Menswear));
        assert_eq!(Category::parse("female"), Some(Category::Womenswear));
        assert_eq!(Category::Drinkware.default_mode(), PlaceMode::Hold);
        assert_eq!(Category::Womenswear.default_mode(), PlaceMode::Wear);
        assert_eq!(Category::HomeDecor.default_mode(), PlaceMode::Place);
    }

    fn ffmpeg_ok() -> bool {
        ffmpeg::command(&ffmpeg::ffmpeg_bin()).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }

    /// RGBA of one pixel of a picture.
    fn pixel(path: &Path, x: u32, y: u32) -> [u8; 4] {
        let out = ffmpeg::command(&ffmpeg::ffmpeg_bin())
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-vf", &format!("crop=1:1:{x}:{y}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .output()
            .unwrap();
        [out.stdout[0], out.stdout[1], out.stdout[2], out.stdout[3]]
    }

    #[test]
    fn layouts_fit_the_canvas() {
        let p = Product { name: "Crystal champagne coupes, set of four".into(), brand: "Maison".into(), ..Default::default() };
        for (w, h) in [(1920, 1080), (1080, 1920), (1080, 1080)] {
            let l = card_layout(&p, w, h);
            let (x, y, cw, ch) = l.panel;
            assert!(x >= 0.0 && y >= 0.0 && x + cw <= w as f64 && y + ch <= h as f64, "{w}x{h}");
            assert!(l.texts.iter().all(|t| t.x >= x && t.y >= y && t.y + t.px <= y + ch + 1.0), "{w}x{h}");
            let many: Vec<Product> = (0..7).map(|i| Product { name: format!("Product {i}"), ..Default::default() }).collect();
            let refs: Vec<&Product> = many.iter().collect();
            let g = grid_layout(&refs, w, h);
            let (gx, _, gw, _) = g.panel;
            if w > h {
                assert!(gx + gw <= w as f64 * 0.56, "the right side stays clear for the end screen");
            }
            assert_eq!(g.warnings.len(), 1, "only 6 fit");
        }
    }

    #[test]
    fn draws_cards_and_rebuilds_them() {
        if !ffmpeg_ok() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustcut-affiliate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("photo.png");
        run_ffmpeg(&["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x3366CC:s=300x200:d=1", "-frames:v", "1"].map(String::from).into_iter().chain([photo.to_string_lossy().into_owned()]).collect::<Vec<_>>()).unwrap();

        let (mut p, a, b) = project_with_clips();
        let id = product(&mut p, "Ivory silk shirt", "https://www.amazon.com/dp/B000000001?tag=aidanb-20", vec![Appearance::Clip(a), Appearance::Clip(b)]);
        p.shop.product_mut(id).unwrap().photo = Some(photo.clone());
        let style = CardStyle::default();

        let l = card_layout(p.shop.product(id).unwrap(), 1920, 1080);
        let file = draw(&l, &style, &dir.join("card.png")).unwrap();
        let info = ffmpeg::probe(&file).unwrap();
        assert_eq!((info.width, info.height), (1920, 1080));
        assert_eq!(pixel(&file, 5, 5)[3], 0, "outside the card is transparent");
        let (x, y, _, ch) = l.panel;
        let ph = l.pics[0].clone();
        let inside = pixel(&file, (ph.x + ph.size / 2.0) as u32, (ph.y + ph.size / 2.0) as u32);
        assert_eq!(inside[3], 255);
        assert!(inside[2] > 150 && inside[0] < 100, "the photo is drawn: {inside:?}");
        assert!(pixel(&file, x as u32 + 2, (y + ch - 3.0) as u32)[3] > 200, "the panel is drawn");

        let (n, _) = add_cards(&mut p, None, &style, &dir).unwrap();
        assert_eq!(n, 2);
        let (n2, _) = add_cards(&mut p, None, &style, &dir).unwrap();
        assert_eq!(n2, 2);
        assert_eq!(p.shop.card_clips.len(), 2, "rebuilding replaces the cards");
        let c = p.clip(p.shop.card_clips[0]).unwrap();
        assert!((c.start - 40.5).abs() < 1e-9 && (c.duration - 4.0).abs() < 1e-9);
        let (grid, _) = add_end_grid(&mut p, &style, &dir, 10.0).unwrap();
        assert_eq!(p.shop.end_grid, Some(grid));
        assert_eq!(remove_cards(&mut p), 3);
        assert!(p.shop.card_clips.is_empty() && p.shop.end_grid.is_none());

        let banner = draw(&banner_layout(), &style, &dir.join("banner.png")).unwrap();
        assert_eq!(ffmpeg::probe(&banner).map(|i| (i.width, i.height)).unwrap(), (1080, 150));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Writes a sample card, end grid and Shorts banner to AFF_OUT (with AFF_PHOTO as the
    /// product photo) for a visual check.
    #[test]
    #[ignore]
    fn cards_preview() {
        let (Ok(out), Ok(photo)) = (std::env::var("AFF_OUT"), std::env::var("AFF_PHOTO")) else { return };
        let out = Path::new(&out);
        let style = CardStyle::saved();
        let mk = |name: &str, brand: &str| Product { name: name.into(), brand: brand.into(), photo: Some(photo.clone().into()), ..Default::default() };
        let a = mk("Crystal champagne coupes, set of 4", "Maison");
        draw(&card_layout(&a, 1920, 1080), &style, &out.join("card.png")).unwrap();
        let list = [a.clone(), mk("Ivory silk shirt", ""), mk("Gold ice bucket", "Lux"), mk("Velvet dinner jacket", "")];
        let refs: Vec<&Product> = list.iter().collect();
        draw(&grid_layout(&refs, 1920, 1080), &style, &out.join("grid.png")).unwrap();
        draw(&banner_layout(), &style, &out.join("banner.png")).unwrap();
    }
}
