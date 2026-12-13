//! Social assets: thumbnails, covers, story cards, banners and profile pictures for
//! YouTube, TikTok, Instagram, Facebook and X, at each platform's exact size.
//!
//! Composed locally, for free: a frame of the finished edit (or an image, or a brand
//! gradient) is cover-cropped to the size, shaded where the text goes, and the
//! headline, subline, badge and logo are drawn with FFmpeg in the bundled fonts.
//! Text is always added here, never by an image model, so it is spelled exactly and
//! fitted inside each platform's safe area (clear of TikTok's buttons, Instagram's
//! story bars and the banner crop on phones).

use crate::brand_kit::BrandKit;
use crate::media::ffmpeg;
use crate::model::Project;
use crate::render::text;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// What an asset is for (decides the default template).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Kind {
    Thumbnail,
    Cover,
    Feed,
    Story,
    Banner,
    Profile,
}

/// One output size. `safe` is `[x, y, w, h]`: where text and logos may go.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AssetPreset {
    pub id: &'static str,
    pub platform: &'static str,
    pub label: &'static str,
    pub w: u32,
    pub h: u32,
    pub safe: [u32; 4],
    pub kind: Kind,
}

const fn preset(id: &'static str, platform: &'static str, label: &'static str, w: u32, h: u32, safe: [u32; 4], kind: Kind) -> AssetPreset {
    AssetPreset { id, platform, label, w, h, safe, kind }
}

/// Every size RustCut makes.
pub const PRESETS: &[AssetPreset] = &[
    // YouTube's timestamp sits bottom-right; Shorts buttons on the right and bottom.
    preset("youtube-thumbnail", "YouTube", "Thumbnail 1280×720", 1280, 720, [48, 40, 1184, 620], Kind::Thumbnail),
    preset("youtube-shorts", "YouTube", "Shorts cover 1080×1920", 1080, 1920, [60, 250, 900, 1250], Kind::Cover),
    // The banner shows whole on TVs only; every device shows the centre 1546×423.
    preset("youtube-banner", "YouTube", "Channel banner 2560×1440", 2560, 1440, [507, 508, 1546, 423], Kind::Banner),
    preset("youtube-profile", "YouTube", "Profile picture 800×800", 800, 800, [160, 160, 480, 480], Kind::Profile),
    // TikTok covers the right 15 % (buttons) and the bottom 20 % (caption).
    preset("tiktok-cover", "TikTok", "Video cover 1080×1920", 1080, 1920, [60, 150, 858, 1386], Kind::Cover),
    preset("instagram-feed", "Instagram", "Feed post 1080×1350 (4:5)", 1080, 1350, [60, 60, 960, 1230], Kind::Feed),
    preset("instagram-square", "Instagram", "Square post 1080×1080", 1080, 1080, [60, 60, 960, 960], Kind::Feed),
    // Story and Reel bars cover the top and bottom 250 px.
    preset("instagram-story", "Instagram", "Story / Reel cover 1080×1920", 1080, 1920, [60, 250, 960, 1420], Kind::Story),
    preset("instagram-profile", "Instagram", "Profile picture 320×320", 320, 320, [64, 64, 192, 192], Kind::Profile),
    preset("facebook-post", "Facebook", "Link / post image 1200×630", 1200, 630, [40, 40, 1120, 550], Kind::Feed),
    // Phones crop the cover to its centre 1640×360 band.
    preset("facebook-cover", "Facebook", "Page cover 1640×624", 1640, 624, [120, 132, 1400, 360], Kind::Banner),
    preset("facebook-story", "Facebook", "Story 1080×1920", 1080, 1920, [60, 250, 960, 1420], Kind::Story),
    preset("x-post", "X", "Post image 1600×900", 1600, 900, [50, 50, 1500, 800], Kind::Feed),
];

pub const PLATFORMS: &[&str] = &["YouTube", "TikTok", "Instagram", "Facebook", "X"];

/// Named groups for "one click" sets.
pub const GROUPS: &[(&str, &[&str])] = &[
    ("thumbnails", &["youtube-thumbnail", "youtube-shorts", "tiktok-cover", "instagram-feed", "instagram-square", "facebook-post", "x-post"]),
    ("stories", &["instagram-story", "facebook-story", "youtube-shorts", "tiktok-cover"]),
    ("banners", &["youtube-banner", "facebook-cover", "youtube-profile", "instagram-profile"]),
];

pub fn find(id: &str) -> Option<&'static AssetPreset> {
    let id = id.trim().to_lowercase();
    PRESETS.iter().find(|p| p.id == id)
}

/// Preset ids, group names ("all", "thumbnails", "stories", "banners") or platform
/// names ("instagram") → the presets, in table order, each once.
pub fn expand(names: &[String]) -> Result<Vec<&'static AssetPreset>> {
    let mut ids: Vec<&str> = Vec::new();
    for n in names {
        let key = n.trim().to_lowercase();
        if key == "all" {
            ids.extend(PRESETS.iter().map(|p| p.id));
        } else if let Some((_, g)) = GROUPS.iter().find(|(g, _)| *g == key) {
            ids.extend(g.iter().copied());
        } else if PLATFORMS.iter().any(|p| p.eq_ignore_ascii_case(&key)) {
            ids.extend(PRESETS.iter().filter(|p| p.platform.eq_ignore_ascii_case(&key)).map(|p| p.id));
        } else if let Some(p) = find(&key) {
            ids.push(p.id);
        } else {
            bail!("unknown asset \"{n}\" (use a preset id, a platform, or all / thumbnails / stories / banners)");
        }
    }
    Ok(PRESETS.iter().filter(|p| ids.contains(&p.id)).collect())
}

/// How the text is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Template {
    /// A huge 2–4 word headline with a heavy outline over a shaded side.
    Bold,
    /// Clean type on a brand-colour bar.
    Clean,
    /// Logo on top, title in the middle, a badge ("OUT NOW") at the bottom.
    Promo,
    /// Logo, name and handle inside the banner's safe band.
    Banner,
    /// A centred crop (or the logo on the brand gradient).
    Profile,
}

impl Template {
    /// The ones a user picks for thumbnails, covers, feed posts and stories.
    pub const PICKABLE: [Template; 3] = [Template::Bold, Template::Clean, Template::Promo];

    pub fn label(self) -> &'static str {
        match self {
            Template::Bold => "Bold",
            Template::Clean => "Clean",
            Template::Promo => "Promo card",
            Template::Banner => "Banner",
            Template::Profile => "Profile",
        }
    }

    pub fn parse(s: &str) -> Option<Template> {
        match s.trim().to_lowercase().as_str() {
            "bold" | "youtube" => Some(Template::Bold),
            "clean" | "minimal" => Some(Template::Clean),
            "promo" | "card" | "story" => Some(Template::Promo),
            _ => None,
        }
    }

    /// The template a preset uses: banners and profile pictures always use their own.
    pub fn for_preset(chosen: Option<Template>, p: &AssetPreset) -> Template {
        match p.kind {
            Kind::Banner => Template::Banner,
            Kind::Profile => Template::Profile,
            Kind::Story => chosen.unwrap_or(Template::Promo),
            _ => chosen.unwrap_or(Template::Bold),
        }
    }
}

/// What goes behind the text.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Bg {
    /// The finished edit at this timeline time.
    Frame(f64),
    /// A picture (a still, a paid AI background, a photo).
    Image(PathBuf),
    /// The brand colours as a gradient.
    Gradient,
}

/// Everything a set of assets shares.
#[derive(Clone, Debug, Serialize)]
pub struct Design {
    pub background: Bg,
    pub headline: String,
    pub subline: String,
    /// A short tag: "NEW MUSIC", "PREMIERES FRI 8 PM".
    pub badge: String,
    /// `None` = each preset's default.
    pub template: Option<Template>,
    pub accent: [u8; 3],
    /// The gradient's second colour.
    pub secondary: [u8; 3],
    pub text_color: [u8; 3],
    /// Headline font id (bundled), e.g. "anton".
    pub font: String,
    /// Subline, badge and handle font id.
    pub body_font: String,
    pub logo: Option<PathBuf>,
    /// Channel or artist name (banners, profile initials).
    pub name: String,
    pub handle: String,
    /// Where the crop keeps the frame (0..1; 0.5 = centre).
    pub focus: (f64, f64),
}

impl Default for Design {
    fn default() -> Self {
        Design {
            background: Bg::Frame(0.0),
            headline: String::new(),
            subline: String::new(),
            badge: String::new(),
            template: None,
            accent: [255, 196, 0],
            secondary: [20, 12, 40],
            text_color: [255, 255, 255],
            font: "anton".into(),
            body_font: "montserrat".into(),
            logo: None,
            name: String::new(),
            handle: String::new(),
            focus: (0.5, 0.4),
        }
    }
}

impl Design {
    /// Takes the kit's colours, fonts, logo, name and handle (only what it has).
    pub fn apply_brand(&mut self, kit: &BrandKit) {
        let named = |names: &[&str]| names.iter().find_map(|n| kit.color(n));
        let colors: Vec<[u8; 3]> = kit.info.colors.iter().filter_map(|c| c.rgb()).collect();
        if let Some(c) = named(&["accent", "primary", "brand"]).or_else(|| colors.first().copied()) {
            self.accent = c;
        }
        if let Some(c) = named(&["secondary", "background", "dark"]).or_else(|| colors.iter().copied().find(|c| *c != self.accent)) {
            self.secondary = c;
        }
        let mut fonts = kit.info.fonts.iter().filter_map(|f| text::parse_font(f)).filter(|f| !f.is_empty());
        if let Some(f) = fonts.next() {
            self.font = f.to_string();
        }
        if let Some(f) = fonts.next() {
            self.body_font = f.to_string();
        }
        if let Some(l) = kit.main_logo() {
            self.logo = Some(l.path.clone());
        }
        if self.name.trim().is_empty() {
            self.name = kit.display_name();
        }
        if self.handle.trim().is_empty() {
            self.handle = kit.info.handle.clone();
        }
    }
}

// ── layout (pure) ────────────────────────────────────────────────────────────

/// Text that fits a box: the size, the wrapped lines and whether it still overflows.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub px: f64,
    pub lines: Vec<String>,
    pub overflow: bool,
}

pub const LINE_HEIGHT: f64 = 1.12;

fn width_of(s: &str, font: &str, bold: bool, px: f64) -> f64 {
    text::line_width_px(s, font, bold, px).unwrap_or(s.chars().count() as f64 * px * 0.55)
}

fn wrap(text: &str, font: &str, bold: bool, px: f64, max_w: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if width_of(&format!("{l} {word}"), font, bold, px) <= max_w => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// Shrinks the text from `max_px` (to a third of it at most) and wraps it to at most
/// `max_lines` inside `max_w × max_h`. If even the smallest size doesn't fit, it
/// returns that size with `overflow` set: never cut off silently.
pub fn fit_text(text: &str, font: &str, bold: bool, max_w: f64, max_h: f64, max_px: f64, max_lines: usize) -> Fit {
    let min_px = (max_px / 3.0).max(12.0);
    let mut px = max_px.max(min_px);
    loop {
        let lines = wrap(text, font, bold, px, max_w);
        let ok = lines.len() <= max_lines.max(1)
            && lines.len() as f64 * px * LINE_HEIGHT <= max_h + 0.5
            && lines.iter().all(|l| width_of(l, font, bold, px) <= max_w + 0.5);
        if ok || px <= min_px {
            return Fit { px, lines, overflow: !ok };
        }
        px = (px * 0.92).max(min_px);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shade {
    None,
    /// Dark on the left, fading to clear (landscape headlines).
    Left(f64),
    /// Dark at the bottom, fading up (vertical headlines).
    Bottom(f64),
    /// An even darkening.
    Full(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextDraw {
    pub text: String,
    pub font: String,
    pub bold: bool,
    pub px: f64,
    pub x: f64,
    pub y: f64,
    pub color: [u8; 3],
    /// Outline width in px.
    pub outline: Option<f64>,
    pub shadow: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RectDraw {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub color: [u8; 3],
    pub alpha: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LogoX {
    Left(f64),
    Right(f64),
    Center,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogoDraw {
    pub h: f64,
    pub x: LogoX,
    pub y: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub shade: Option<Shade>,
    pub rects: Vec<RectDraw>,
    pub texts: Vec<TextDraw>,
    pub logo: Option<LogoDraw>,
    pub warnings: Vec<String>,
}

fn luminance(c: [u8; 3]) -> f64 {
    (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64) / 255.0
}

/// Black or white, whichever reads on `bg`.
pub fn ink_on(bg: [u8; 3]) -> [u8; 3] {
    if luminance(bg) > 0.6 { [12, 12, 16] } else { [255, 255, 255] }
}

/// Lines of `fit`, left-aligned at `x` (or centred in `[x, x+w]`), from `top`.
fn push_lines(l: &mut Layout, fit: &Fit, font: &str, bold: bool, x: f64, w: Option<f64>, top: f64, color: [u8; 3], outline: bool, shadow: bool) -> f64 {
    let lh = fit.px * LINE_HEIGHT;
    for (i, line) in fit.lines.iter().enumerate() {
        let lw = width_of(line, font, bold, fit.px);
        let lx = match w {
            Some(w) => x + (w - lw) / 2.0,
            None => x,
        };
        l.texts.push(TextDraw {
            text: line.clone(),
            font: font.to_string(),
            bold,
            px: fit.px,
            x: lx,
            y: top + i as f64 * lh,
            color,
            outline: outline.then(|| text::outline_width(fit.px) * 1.6),
            shadow,
        });
    }
    fit.lines.len() as f64 * lh
}

fn bold_font(font: &str) -> bool {
    text::find_font(font).is_some_and(|f| f.has_bold())
}

/// A badge box with text, top-left at (`x`, `y`) or centred on `cx`. Returns its height.
fn push_badge(l: &mut Layout, d: &Design, x: Option<f64>, cx: f64, y: f64, px: f64, max_w: f64) -> f64 {
    let badge = d.badge.trim().to_uppercase();
    if badge.is_empty() {
        return 0.0;
    }
    let bold = bold_font(&d.body_font);
    let fit = fit_text(&badge, &d.body_font, bold, max_w - px, px * 1.3, px, 1);
    let tw = width_of(&fit.lines.join(" "), &d.body_font, bold, fit.px);
    let (pad_x, pad_y) = (fit.px * 0.55, fit.px * 0.35);
    let (bw, bh) = (tw + pad_x * 2.0, fit.px * LINE_HEIGHT + pad_y * 2.0);
    let bx = x.unwrap_or(cx - bw / 2.0);
    l.rects.push(RectDraw { x: bx, y, w: bw, h: bh, color: d.accent, alpha: 0.95 });
    push_lines(l, &fit, &d.body_font, bold, bx + pad_x, None, y + pad_y, ink_on(d.accent), false, false);
    if fit.overflow {
        l.warnings.push("the badge is too long to fit".into());
    }
    bh
}

/// Where everything goes on `p` (pure: no FFmpeg). `logo_aspect` is width / height.
pub fn layout(d: &Design, p: &AssetPreset, logo_aspect: Option<f64>) -> Layout {
    let mut l = Layout::default();
    let [sx, sy, sw, sh] = p.safe.map(|v| v as f64);
    let (w, h) = (p.w as f64, p.h as f64);
    let short = w.min(h);
    let landscape = w > h * 1.2;
    let head_bold = bold_font(&d.font);
    let body_bold = bold_font(&d.body_font);
    let headline = d.headline.trim();
    let subline = d.subline.trim();
    let has_logo = d.logo.is_some() && logo_aspect.is_some();
    let overflow = |l: &mut Layout, f: &Fit, what: &str| {
        if f.overflow {
            l.warnings.push(format!("{}: the {what} is too long; shorten it", p.label));
        }
    };

    match Template::for_preset(d.template, p) {
        Template::Bold | Template::Clean => {
            let clean = Template::for_preset(d.template, p) == Template::Clean;
            let text_w = if landscape { sw * 0.6 } else { sw };
            let centered = !landscape;
            let head = if clean { headline.to_string() } else { headline.to_uppercase() };
            let (font, bold) = if clean { (d.body_font.as_str(), body_bold) } else { (d.font.as_str(), head_bold) };
            let max_px = if landscape { sh * 0.3 } else { sw * 0.2 };
            let hf = fit_text(&head, font, bold, text_w, if landscape { sh * 0.66 } else { sh * 0.4 }, max_px, if landscape { 3 } else { 3 });
            overflow(&mut l, &hf, "headline");
            let sub_px = (hf.px * 0.36).max(short * 0.03);
            // One line if it fits at three-quarters size or more; two lines otherwise.
            let sub_w = if landscape { sw * 0.8 } else { sw };
            let sf = fit_text(subline, &d.body_font, body_bold, sub_w, sub_px * 1.2, sub_px, 1);
            let sf = if sf.overflow || sf.px < sub_px * 0.75 { fit_text(subline, &d.body_font, body_bold, sub_w, sub_px * 2.4, sub_px, 2) } else { sf };
            overflow(&mut l, &sf, "subline");
            let head_h = if head.is_empty() { 0.0 } else { hf.lines.len() as f64 * hf.px * LINE_HEIGHT };
            let sub_h = if subline.is_empty() { 0.0 } else { sf.lines.len() as f64 * sf.px * LINE_HEIGHT + hf.px * 0.2 };
            let block = head_h + sub_h;
            let pad = short * 0.035;
            if clean {
                // A colour bar across the bottom of the safe area holds the headline.
                if block > 0.0 {
                    let bar_h = block + pad * 2.0;
                    let bar_y = sy + sh - bar_h;
                    l.rects.push(RectDraw { x: 0.0, y: bar_y, w, h: bar_h, color: d.accent, alpha: 0.92 });
                    let ink = ink_on(d.accent);
                    let mut y = bar_y + pad;
                    y += push_lines(&mut l, &hf, font, bold, sx, Some(sw), y, ink, false, false);
                    if !subline.is_empty() {
                        push_lines(&mut l, &sf, &d.body_font, body_bold, sx, Some(sw), y + hf.px * 0.2, ink, false, false);
                    }
                }
            } else if block > 0.0 {
                l.shade = Some(if landscape { Shade::Left(0.78) } else { Shade::Bottom(0.82) });
                // Landscape: centred on the safe area's height, on the left; vertical:
                // at the bottom of the safe area, centred.
                let top = if landscape { (sy + (sh - block) / 2.0 + sh * 0.06).min(sy + sh - block).max(sy) } else { sy + sh - block };
                let x = sx;
                let cw = centered.then_some(sw);
                let used = push_lines(&mut l, &hf, font, bold, x, cw, top, d.text_color, true, true);
                if !subline.is_empty() {
                    push_lines(&mut l, &sf, &d.body_font, body_bold, x, cw, top + used + hf.px * 0.2, d.accent, true, true);
                }
            }
            push_badge(&mut l, d, Some(sx), 0.0, sy, short * 0.045, sw * 0.5);
            if has_logo {
                l.logo = Some(LogoDraw { h: short * 0.12, x: LogoX::Right(w - sx - sw), y: sy });
            }
        }
        Template::Promo => {
            l.shade = Some(Shade::Full(0.45));
            let mut top = sy;
            if has_logo {
                let lh = short * 0.14;
                l.logo = Some(LogoDraw { h: lh, x: LogoX::Center, y: sy });
                top += lh;
            }
            let badge_px = short * 0.05;
            let badge_h = if d.badge.trim().is_empty() { 0.0 } else { badge_px * LINE_HEIGHT + badge_px * 0.7 };
            let handle_px = short * 0.035;
            let handle = d.handle.trim();
            let handle_h = if handle.is_empty() { 0.0 } else { handle_px * 1.6 };
            let bottom = sy + sh - badge_h - handle_h;
            let room = (bottom - top).max(1.0);
            let hf = fit_text(&headline.to_uppercase(), &d.font, head_bold, sw * 0.94, room * 0.7, short * 0.17, 3);
            overflow(&mut l, &hf, "headline");
            let sub_px = (hf.px * 0.36).max(short * 0.03);
            let sf = fit_text(subline, &d.body_font, body_bold, sw * 0.94, room * 0.25, sub_px, 2);
            overflow(&mut l, &sf, "subline");
            let head_h = if headline.is_empty() { 0.0 } else { hf.lines.len() as f64 * hf.px * LINE_HEIGHT };
            let sub_h = if subline.is_empty() { 0.0 } else { sf.lines.len() as f64 * sf.px * LINE_HEIGHT + hf.px * 0.25 };
            let y = top + (room - head_h - sub_h) / 2.0;
            let used = push_lines(&mut l, &hf, &d.font, head_bold, sx, Some(sw), y, d.text_color, true, true);
            if !subline.is_empty() {
                push_lines(&mut l, &sf, &d.body_font, body_bold, sx, Some(sw), y + used + hf.px * 0.25, d.accent, true, true);
            }
            let by = sy + sh - badge_h - handle_h;
            push_badge(&mut l, d, None, sx + sw / 2.0, by, badge_px, sw);
            if !handle.is_empty() {
                let f = fit_text(handle, &d.body_font, body_bold, sw, handle_px * 1.3, handle_px, 1);
                push_lines(&mut l, &f, &d.body_font, body_bold, sx, Some(sw), sy + sh - handle_px * 1.25, d.text_color, true, false);
            }
        }
        Template::Banner => {
            l.shade = Some(Shade::Full(0.35));
            let name = if headline.is_empty() { d.name.trim() } else { headline };
            let second = if subline.is_empty() { d.handle.trim() } else { subline };
            let mut tx = sx;
            let mut tw = sw;
            if has_logo {
                let lh = sh * 0.72;
                let lw = lh * logo_aspect.unwrap_or(1.0);
                l.logo = Some(LogoDraw { h: lh, x: LogoX::Left(sx), y: sy + (sh - lh) / 2.0 });
                tx = sx + lw + sh * 0.15;
                tw = (sx + sw - tx).max(sw * 0.3);
            }
            let hf = fit_text(&name.to_uppercase(), &d.font, head_bold, tw, sh * 0.6, sh * 0.42, 1);
            overflow(&mut l, &hf, "name");
            let sf = fit_text(second, &d.body_font, body_bold, tw, sh * 0.22, sh * 0.16, 1);
            let head_h = if name.is_empty() { 0.0 } else { hf.px * LINE_HEIGHT };
            let sub_h = if second.is_empty() { 0.0 } else { sf.px * LINE_HEIGHT + hf.px * 0.1 };
            let y = sy + (sh - head_h - sub_h) / 2.0;
            let cw = (!has_logo).then_some(sw);
            let used = push_lines(&mut l, &hf, &d.font, head_bold, tx, cw, y, d.text_color, true, true);
            if !second.is_empty() {
                push_lines(&mut l, &sf, &d.body_font, body_bold, tx, cw, y + used + hf.px * 0.1, d.accent, true, false);
            }
        }
        Template::Profile => {
            if d.background == Bg::Gradient {
                if has_logo {
                    let lh = sh * 1.1;
                    l.logo = Some(LogoDraw { h: lh, x: LogoX::Center, y: (h - lh) / 2.0 });
                } else {
                    let initials: String = d.name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).take(2).collect::<String>().to_uppercase();
                    let f = fit_text(&initials, &d.font, head_bold, sw, sh, sh * 0.8, 1);
                    let th = f.px * LINE_HEIGHT;
                    push_lines(&mut l, &f, &d.font, head_bold, sx, Some(sw), (h - th) / 2.0, d.text_color, false, true);
                }
            }
        }
    }
    l
}

// ── FFmpeg ───────────────────────────────────────────────────────────────────

fn hex(c: [u8; 3]) -> String {
    format!("0x{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn shade_filter(s: &Shade, w: u32, h: u32, from: &str, to: &str) -> String {
    let geq = |a: String| format!("color=c=black:s={w}x{h}:d=1,format=rgba,geq=r=0:g=0:b=0:a='{a}'[sh];[{from}][sh]overlay=format=auto[{to}]");
    match s {
        Shade::None => format!("[{from}]null[{to}]"),
        Shade::Full(a) => format!("[{from}]drawbox=x=0:y=0:w=iw:h=ih:color=black@{a:.2}:t=fill[{to}]"),
        Shade::Left(a) => geq(format!("255*{a:.2}*pow(clip(1-X/(W*0.72),0,1),0.9)")),
        Shade::Bottom(a) => geq(format!("255*{a:.2}*pow(clip((Y-H*0.3)/(H*0.7),0,1),0.9)")),
    }
}

/// The filter graph for a layout. Input 0 is the background, input 1 the logo.
fn filter_graph(l: &Layout, p: &AssetPreset, focus: (f64, f64), work: &Path, tag: &str) -> Result<String> {
    let (w, h) = (p.w, p.h);
    let (fx, fy) = (focus.0.clamp(0.0, 1.0), focus.1.clamp(0.0, 1.0));
    let mut g = vec![format!(
        "[0:v]scale={w}:{h}:force_original_aspect_ratio=increase:flags=lanczos,crop={w}:{h}:'(iw-ow)*{fx:.3}':'(ih-oh)*{fy:.3}',setsar=1,format=rgba[c0]"
    )];
    let mut cur = "c0".to_string();
    let mut n = 0;
    let mut next = |cur: &mut String, f: String, g: &mut Vec<String>| {
        n += 1;
        let to = format!("c{n}");
        g.push(f.replace("{FROM}", cur).replace("{TO}", &to));
        *cur = to;
    };
    if let Some(s) = &l.shade {
        next(&mut cur, shade_filter(s, w, h, "{FROM}", "{TO}"), &mut g);
    }
    for r in &l.rects {
        next(&mut cur, format!("[{{FROM}}]drawbox=x={:.0}:y={:.0}:w={:.0}:h={:.0}:color={}@{:.2}:t=fill[{{TO}}]", r.x, r.y, r.w, r.h, hex(r.color), r.alpha), &mut g);
    }
    for (i, t) in l.texts.iter().enumerate() {
        let file = work.join(format!("{tag}-text-{i}.txt"));
        std::fs::write(&file, &t.text)?;
        let mut o = Vec::new();
        if let Some(font) = text::font_path(&t.font, t.bold) {
            o.push(format!("fontfile='{}'", ffmpeg::filter_path(&font)));
        }
        o.push(format!("textfile='{}'", ffmpeg::filter_path(&file)));
        o.push("expansion=none".into());
        o.push(format!("fontsize={:.1}", t.px));
        o.push(format!("fontcolor={}", hex(t.color)));
        o.push(format!("x={:.0}", t.x));
        // drawtext's y is the top of the line box (the font's ascent above the baseline).
        o.push(format!("y={:.0}", t.y));
        if let Some(ow) = t.outline {
            o.push(format!("borderw={ow:.1}"));
            o.push("bordercolor=black@0.9".into());
        }
        if t.shadow {
            let s = (t.px * 0.05).max(2.0);
            o.push(format!("shadowx={s:.0}:shadowy={s:.0}:shadowcolor=black@0.55"));
        }
        next(&mut cur, format!("[{{FROM}}]drawtext={}[{{TO}}]", o.join(":")), &mut g);
    }
    if let Some(logo) = &l.logo {
        let x = match logo.x {
            LogoX::Left(m) => format!("{m:.0}"),
            LogoX::Right(m) => format!("main_w-overlay_w-{m:.0}"),
            LogoX::Center => "(main_w-overlay_w)/2".into(),
        };
        g.push(format!("[1:v]scale=-2:{:.0}:flags=lanczos,format=rgba[logo]", logo.h.max(2.0)));
        next(&mut cur, format!("[{{FROM}}][logo]overlay=x='{x}':y={:.0}:format=auto[{{TO}}]", logo.y), &mut g);
    }
    next(&mut cur, "[{FROM}]format=rgb24[{TO}]".to_string(), &mut g);
    Ok(format!("{}|{cur}", g.join(";")))
}

/// One finished asset.
#[derive(Clone, Debug, Serialize)]
pub struct Composed {
    pub id: String,
    pub platform: String,
    pub label: String,
    pub path: PathBuf,
    pub w: u32,
    pub h: u32,
    pub bytes: u64,
    pub warnings: Vec<String>,
}

/// YouTube refuses thumbnails over 2 MB.
pub const YOUTUBE_MAX_BYTES: u64 = 2 * 1024 * 1024;

fn file_name(p: &AssetPreset) -> String {
    if p.id == "youtube-thumbnail" { format!("{}.jpg", p.id) } else { format!("{}.png", p.id) }
}

/// The background as FFmpeg input arguments.
fn bg_args(bg: &Bg, frame: Option<&Path>, d: &Design, p: &AssetPreset) -> Vec<String> {
    match (bg, frame) {
        (Bg::Image(path), _) => vec!["-i".into(), path.to_string_lossy().into_owned()],
        (Bg::Frame(_), Some(f)) => vec!["-i".into(), f.to_string_lossy().into_owned()],
        _ => {
            let (a, b) = (hex(d.accent), hex(d.secondary));
            vec![
                "-f".into(),
                "lavfi".into(),
                "-i".into(),
                format!("gradients=s={}x{}:c0={b}:c1={b}:c2={a}:n=3:x0=0:y0=0:x1={}:y1={}:d=1:speed=0", p.w, p.h, p.w, p.h),
            ]
        }
    }
}

fn run_ffmpeg(args: &[String]) -> Result<()> {
    let out = ffmpeg::command(&ffmpeg::ffmpeg_bin()).args(args).stdout(Stdio::null()).stderr(Stdio::piped()).output().context("could not start ffmpeg")?;
    if !out.status.success() {
        bail!("FFmpeg failed: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(600).collect::<String>());
    }
    Ok(())
}

/// Composes one preset. `frame` is the rendered frame for `Bg::Frame`.
pub fn compose_one(d: &Design, p: &AssetPreset, frame: Option<&Path>, logo_aspect: Option<f64>, dir: &Path, work: &Path) -> Result<Composed> {
    let l = layout(d, p, logo_aspect);
    let graph = filter_graph(&l, p, d.focus, work, p.id)?;
    let (graph, label) = graph.rsplit_once('|').map(|(g, l)| (g.to_string(), l.to_string())).unwrap_or_default();
    let out = dir.join(file_name(p));
    let mut base: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into(), "-y".into()];
    base.extend(bg_args(&d.background, frame, d, p));
    if let (Some(logo), Some(_)) = (&d.logo, &l.logo) {
        base.extend(["-i".into(), logo.to_string_lossy().into_owned()]);
    }
    base.extend(crate::export::filter_complex_args(graph, work)?);
    base.extend(["-map".into(), format!("[{label}]"), "-frames:v".into(), "1".into(), "-update".into(), "1".into()]);
    if out.extension().is_some_and(|e| e == "jpg") {
        // Step the quality down until it is under YouTube's 2 MB.
        for q in [2, 3, 5, 8, 12] {
            let mut a = base.clone();
            a.extend(["-q:v".into(), q.to_string(), out.to_string_lossy().into_owned()]);
            run_ffmpeg(&a)?;
            if std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0) <= YOUTUBE_MAX_BYTES {
                break;
            }
        }
    } else {
        let mut a = base;
        a.push(out.to_string_lossy().into_owned());
        run_ffmpeg(&a)?;
    }
    let bytes = std::fs::metadata(&out).map(|m| m.len()).with_context(|| format!("FFmpeg wrote no {}", out.display()))?;
    let mut warnings = l.warnings;
    if p.id == "youtube-thumbnail" && bytes > YOUTUBE_MAX_BYTES {
        warnings.push("the YouTube thumbnail is still over 2 MB".into());
    }
    Ok(Composed { id: p.id.into(), platform: p.platform.into(), label: p.label.into(), path: out, w: p.w, h: p.h, bytes, warnings })
}

/// Width / height of a picture (for laying out logos).
pub fn image_aspect(path: &Path) -> Option<f64> {
    let info = ffmpeg::probe(path).ok()?;
    let (w, h) = (info.width, info.height);
    (w > 0 && h > 0).then(|| w as f64 / h as f64)
}

/// Composes every preset in `presets` into `dir` (free; FFmpeg only).
pub fn compose_all(project: &Project, d: &Design, presets: &[&AssetPreset], dir: &Path, progress: &mut dyn FnMut(f32, &str)) -> Result<Vec<Composed>> {
    if presets.is_empty() {
        bail!("choose at least one asset");
    }
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let work = ffmpeg::work_dir("social")?;
    let result = (|| -> Result<Vec<Composed>> {
        let frame = match &d.background {
            Bg::Frame(t) => {
                progress(0.0, "Rendering the frame…");
                let png = crate::export::render_frame_png(project, t.clamp(0.0, project.duration().max(0.0)), 1080)?;
                let f = work.join("frame.png");
                std::fs::write(&f, png)?;
                Some(f)
            }
            Bg::Image(p) if !p.exists() => bail!("the background image is missing: {}", p.display()),
            _ => None,
        };
        let logo_aspect = d.logo.as_deref().filter(|p| p.exists()).and_then(image_aspect);
        let mut design = d.clone();
        if logo_aspect.is_none() {
            design.logo = None;
        }
        let mut out = Vec::new();
        for (i, p) in presets.iter().enumerate() {
            progress(i as f32 / presets.len() as f32, &format!("Composing {} {}…", p.platform, p.label));
            out.push(compose_one(&design, p, frame.as_deref(), logo_aspect, dir, &work)?);
        }
        progress(1.0, "Done");
        Ok(out)
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// The phone-size (320 px wide) check and its greyscale twin, as RGBA for previews:
/// `((w, h, rgba), (w, h, rgba))`. Text that doesn't read here won't read in a feed.
pub fn checks(path: &Path) -> Result<((u32, u32, Vec<u8>), (u32, u32, Vec<u8>))> {
    let info = ffmpeg::probe(path)?;
    let (w, h) = (info.width.max(2), info.height.max(2));
    let (pw, ph) = ffmpeg::fit_within(w, h, 320, 320 * h.max(1) / w.max(1));
    let small = ffmpeg::extract_frame(path, 0.0, pw, ph)?;
    let grey = small
        .chunks_exact(4)
        .flat_map(|px| {
            let y = (0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64).round() as u8;
            [y, y, y, px[3]]
        })
        .collect();
    Ok(((pw, ph, small), (pw, ph, grey)))
}

/// `<project folder>/RustCut AI/social/<project name>/`.
pub fn output_dir(project_path: Option<&Path>, project_name: &str) -> PathBuf {
    super::video_gen::output_dir(project_path).join("social").join(super::video_gen::slug(if project_name.trim().is_empty() { "project" } else { project_name }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_sane() {
        let mut ids: Vec<_> = PRESETS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PRESETS.len(), "ids are unique");
        for p in PRESETS {
            assert!(p.w % 2 == 0 && p.h % 2 == 0, "{} has even dimensions", p.id);
            let [x, y, w, h] = p.safe;
            assert!(w > 0 && h > 0 && x + w <= p.w && y + h <= p.h, "{} safe area is inside", p.id);
            assert!(PLATFORMS.contains(&p.platform));
        }
        for (_, g) in GROUPS {
            assert!(g.iter().all(|id| find(id).is_some()));
        }
        // The banner's safe band is the centre 1546×423.
        let b = find("youtube-banner").unwrap();
        assert_eq!((b.safe[0] * 2 + b.safe[2], b.safe[2], b.safe[3]), (2560, 1546, 423));
        // TikTok keeps the right 15 % and the bottom 20 % clear.
        let t = find("tiktok-cover").unwrap();
        assert!(t.safe[0] + t.safe[2] <= 1080 - 162 && t.safe[1] + t.safe[3] <= 1920 - 384);
    }

    #[test]
    fn expands_groups_platforms_and_ids() {
        assert_eq!(expand(&["all".into()]).unwrap().len(), PRESETS.len());
        let ig = expand(&["Instagram".into()]).unwrap();
        assert!(ig.iter().all(|p| p.platform == "Instagram") && ig.len() == 4);
        let mix = expand(&["thumbnails".into(), "youtube-thumbnail".into(), "banners".into()]).unwrap();
        assert_eq!(mix.iter().filter(|p| p.id == "youtube-thumbnail").count(), 1);
        assert!(mix.iter().any(|p| p.id == "facebook-cover"));
        assert!(expand(&["myspace".into()]).is_err());
    }

    #[test]
    fn text_shrinks_then_wraps_then_warns() {
        let big = fit_text("GOLD OR RED", "anton", false, 2000.0, 400.0, 200.0, 2);
        assert_eq!((big.px, big.lines.len(), big.overflow), (200.0, 1, false));
        let narrow = fit_text("GOLD OR RED", "anton", false, 420.0, 600.0, 200.0, 2);
        assert!(!narrow.overflow && narrow.lines.len() == 2, "{narrow:?}");
        for l in &narrow.lines {
            assert!(width_of(l, "anton", false, narrow.px) <= 420.5);
        }
        let too_long = fit_text("THIS HEADLINE IS FAR TOO LONG FOR A TINY BOX ANYWHERE", "anton", false, 120.0, 40.0, 60.0, 1);
        assert!(too_long.overflow && too_long.px >= 12.0);
    }

    #[test]
    fn templates_follow_the_preset() {
        let thumb = find("youtube-thumbnail").unwrap();
        assert_eq!(Template::for_preset(None, thumb), Template::Bold);
        assert_eq!(Template::for_preset(Some(Template::Clean), thumb), Template::Clean);
        assert_eq!(Template::for_preset(Some(Template::Bold), find("youtube-banner").unwrap()), Template::Banner);
        assert_eq!(Template::for_preset(None, find("instagram-story").unwrap()), Template::Promo);
        assert_eq!(Template::parse("Minimal"), Some(Template::Clean));
    }

    #[test]
    fn layouts_stay_inside_the_safe_area() {
        let d = Design { headline: "Gold or red?".into(), subline: "Desire, the music video".into(), badge: "Premieres Fri 8 PM".into(), logo: Some("logo.png".into()), handle: "@aidanb".into(), name: "Aidan B.".into(), ..Default::default() };
        for p in PRESETS {
            let l = layout(&d, p, Some(2.0));
            let [sx, sy, sw, sh] = p.safe.map(|v| v as f64);
            assert!(l.warnings.is_empty(), "{}: {:?}", p.id, l.warnings);
            for t in &l.texts {
                let w = width_of(&t.text, &t.font, t.bold, t.px);
                assert!(t.x >= sx - 1.0 && t.x + w <= sx + sw + 1.0, "{} text x {:?}", p.id, t);
                assert!(t.y >= sy - 1.0 && t.y + t.px * LINE_HEIGHT <= sy + sh + 2.0, "{} text y {:?}", p.id, t);
            }
            if p.kind != Kind::Profile {
                assert!(l.logo.is_some(), "{} has the logo", p.id);
            }
        }
        // The headline is upper-cased for Bold; the YouTube one gets a left shade.
        let l = layout(&d, find("youtube-thumbnail").unwrap(), None);
        assert_eq!(l.shade, Some(Shade::Left(0.78)));
        assert!(l.texts[0].text.starts_with("GOLD"));
        assert!(l.logo.is_none(), "no logo without its size");
    }

    #[test]
    fn profile_shows_initials_on_the_gradient() {
        let d = Design { background: Bg::Gradient, name: "Aidan B.".into(), ..Default::default() };
        let l = layout(&d, find("youtube-profile").unwrap(), None);
        assert_eq!(l.texts.len(), 1);
        assert_eq!(l.texts[0].text, "AB");
        let framed = Design { name: "Aidan B.".into(), ..Default::default() };
        assert!(layout(&framed, find("youtube-profile").unwrap(), None).texts.is_empty());
    }

    #[test]
    fn brand_kit_sets_colours_fonts_and_names() {
        let kit = BrandKit {
            root: "kit".into(),
            info: crate::brand_kit::BrandInfo {
                name: "Ready Rock Media".into(),
                handle: "@readyrock".into(),
                colors: vec![
                    crate::brand_kit::BrandColor { name: "Primary".into(), hex: "#FF5FD2".into() },
                    crate::brand_kit::BrandColor { name: "Dark".into(), hex: "#04050C".into() },
                ],
                fonts: vec!["Bebas Neue".into(), "Poppins".into()],
                logo: None,
            },
            logos: vec![],
            groups: vec![],
            warnings: vec![],
        };
        let mut d = Design::default();
        d.apply_brand(&kit);
        assert_eq!((d.accent, d.secondary), ([0xFF, 0x5F, 0xD2], [4, 5, 12]));
        assert_eq!((d.font.as_str(), d.body_font.as_str()), ("bebas-neue", "poppins"));
        assert_eq!((d.name.as_str(), d.handle.as_str()), ("Ready Rock Media", "@readyrock"));
        assert_eq!(ink_on([255, 230, 0]), [12, 12, 16]);
        assert_eq!(ink_on([20, 20, 60]), [255, 255, 255]);
    }

    #[test]
    fn composes_real_files_at_exact_sizes() {
        if !ffmpeg::is_available() {
            eprintln!("skipped: ffmpeg not found");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rc-social-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let d = Design { background: Bg::Gradient, headline: "Gold or red?".into(), subline: "Desire".into(), badge: "New music".into(), name: "Aidan B.".into(), ..Default::default() };
        let presets: Vec<_> = ["youtube-thumbnail", "instagram-story", "youtube-banner", "youtube-profile"].iter().map(|i| find(i).unwrap()).collect();
        let out = compose_all(&Project::default(), &d, &presets, &dir, &mut |_, _| {}).unwrap();
        for c in &out {
            let info = ffmpeg::probe(&c.path).unwrap();
            assert_eq!((info.width, info.height), (c.w, c.h), "{}", c.id);
        }
        assert!(out[0].path.extension().unwrap() == "jpg" && out[0].bytes <= YOUTUBE_MAX_BYTES);
        let ((w, _, small), (_, _, grey)) = checks(&out[0].path).unwrap();
        assert_eq!(w, 320);
        assert_eq!(small.len(), grey.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Composes every preset from a real project (free). Run with:
    /// `SOCIAL_PROJECT=<.rcproj> SOCIAL_T=<seconds> SOCIAL_OUT=<dir> cargo test --lib social_compose_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn social_compose_live() {
        let project = Project::load(Path::new(&std::env::var("SOCIAL_PROJECT").unwrap())).unwrap();
        let t: f64 = std::env::var("SOCIAL_T").ok().and_then(|v| v.parse().ok()).unwrap_or(30.0);
        let out = PathBuf::from(std::env::var("SOCIAL_OUT").unwrap());
        let mut d = Design {
            background: Bg::Frame(t),
            headline: std::env::var("SOCIAL_HEADLINE").unwrap_or_else(|_| "Gold or red?".into()),
            subline: "Desire - the music video".into(),
            badge: "Premieres Fri 8 PM".into(),
            name: "Aidan B.".into(),
            handle: "@aidanb".into(),
            ..Default::default()
        };
        if let Ok(logo) = std::env::var("SOCIAL_LOGO") {
            d.logo = Some(logo.into());
        }
        let all: Vec<_> = PRESETS.iter().collect();
        let t0 = std::time::Instant::now();
        for c in compose_all(&project, &d, &all, &out, &mut |_, m| println!("{m}")).unwrap() {
            println!("{} {}x{} {} KB {:?}", c.path.display(), c.w, c.h, c.bytes / 1024, c.warnings);
        }
        println!("{:.1}s", t0.elapsed().as_secs_f64());
    }
}
