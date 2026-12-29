//! Instagram Reels: sign-in, checks, a 9:16 Reel cut, upload and publish.
//!
//! Publishing goes through Meta's Instagram API with **Facebook Login for Business**, the only
//! login that may upload a video file straight from this PC (resumable upload to
//! `rupload.facebook.com`; the other login needs the video on a public web server). That needs:
//! an Instagram Professional (Creator or Business) account linked to a Facebook Page, and the
//! user's own Meta app (App ID and secret, like the Google client for YouTube).
//!
//! Flow: create a REELS container (`upload_type=resumable`) → send the file's bytes → wait for
//! Instagram to process it (`status_code` FINISHED) → `media_publish` → read the permalink.
//! Nothing is public until `media_publish`; a cancelled or failed run leaves only an unused
//! container, which Instagram drops after 24 hours.
//!
//! Settings and the Page access token are kept in `instagram.json` in the config folder.

use crate::google::random_token;
use crate::media::ffmpeg;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const GRAPH_VERSION: &str = "v27.0";
const GRAPH: &str = "https://graph.facebook.com";
const RUPLOAD: &str = "https://rupload.facebook.com/ig-api-upload";
/// The sign-in comes back here; add it to the Meta app's "Valid OAuth Redirect URIs".
pub const REDIRECT_PORT: u16 = 47615;
pub const REDIRECT_URI: &str = "http://localhost:47615/instagram/";
/// `ads_read` is needed when the Page is in a business portfolio (Meta Business Suite).
pub const SCOPES: &[&str] = &["instagram_basic", "instagram_content_publish", "pages_show_list", "pages_read_engagement", "business_management", "ads_read"];

pub const CAPTION_MAX: usize = 2200;
pub const HASHTAGS_MAX: usize = 30;
pub const MENTIONS_MAX: usize = 20;
pub const COLLABORATORS_MAX: usize = 3;
pub const MIN_SECS: f64 = 3.0;
pub const MAX_SECS: f64 = 15.0 * 60.0;
/// Instagram recommends Reels up to this long to people who don't follow the account.
pub const REACH_SECS: f64 = 3.0 * 60.0;
pub const MAX_BYTES: u64 = 300 * 1024 * 1024;
pub const MAX_WIDTH: u32 = 1920;

// ── account ──────────────────────────────────────────────────────────────────

/// A Facebook Page with an Instagram Professional account linked to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IgPage {
    pub page_id: String,
    pub page_name: String,
    /// The Page access token (from a long-lived user token, so it doesn't expire).
    pub page_token: String,
    pub ig_user_id: String,
    pub username: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub app_id: String,
    pub app_secret: String,
    pub pages: Vec<IgPage>,
    /// The Instagram account posts go to (`ig_user_id`).
    pub active: String,
}

impl Account {
    pub fn has_app(&self) -> bool {
        !self.app_id.trim().is_empty() && !self.app_secret.trim().is_empty()
    }
    pub fn connected(&self) -> bool {
        self.page().is_some()
    }
    /// The Instagram account posts go to.
    pub fn page(&self) -> Option<&IgPage> {
        self.pages.iter().find(|p| p.ig_user_id == self.active).or_else(|| self.pages.first())
    }
}

pub fn load() -> Account {
    load_in(&crate::util::config_dir())
}

pub fn save(a: &Account) -> Result<()> {
    save_in(&crate::util::config_dir(), a)
}

fn load_in(dir: &Path) -> Account {
    std::fs::read_to_string(dir.join("instagram.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_in(dir: &Path, a: &Account) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("instagram.json"), serde_json::to_string_pretty(a)?).context("saving instagram.json")
}

// ── Graph API calls ──────────────────────────────────────────────────────────

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(180))
        .timeout_write(Duration::from_secs(600))
        .build()
}

fn graph_url(path: &str) -> String {
    format!("{GRAPH}/{GRAPH_VERSION}/{}", path.trim_start_matches('/'))
}

/// Meta's error text from a response body (`{"error":{"message":…}}` or rupload's `debug_info`).
pub fn error_message(body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let e = &v["error"];
    if let Some(m) = e["error_user_msg"].as_str().or_else(|| e["message"].as_str()) {
        let code = e["code"].as_i64().map(|c| format!(" (code {c})")).unwrap_or_default();
        return format!("{m}{code}");
    }
    if let Some(m) = v["debug_info"]["message"].as_str() {
        return m.to_string();
    }
    let t: String = body.trim().chars().take(300).collect();
    if t.is_empty() { "no details".into() } else { t }
}

/// An error that never carries the request URL (which may hold the app secret).
fn api_error(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let msg = error_message(&body);
            if code == 401 || msg.contains("(code 190)") {
                anyhow!("Facebook refused the saved sign-in ({msg}) — sign in again")
            } else {
                anyhow!("Instagram said {code}: {msg}")
            }
        }
        ureq::Error::Transport(t) => anyhow!("network trouble reaching Instagram ({})", t.kind()),
    }
}

fn get(path: &str, token: &str, query: &[(&str, &str)]) -> Result<Value> {
    let mut req = agent().get(&graph_url(path)).set("Authorization", &format!("Bearer {token}"));
    for (k, v) in query {
        req = req.query(k, v);
    }
    Ok(req.call().map_err(api_error)?.into_json()?)
}

fn post(path: &str, token: &str, form: &[(&str, &str)]) -> Result<Value> {
    Ok(agent().post(&graph_url(path)).set("Authorization", &format!("Bearer {token}")).send_form(form).map_err(api_error)?.into_json()?)
}

// ── sign-in ──────────────────────────────────────────────────────────────────

pub fn auth_url(app_id: &str, state: &str) -> String {
    use crate::google::enc;
    format!(
        "https://www.facebook.com/{GRAPH_VERSION}/dialog/oauth?client_id={}&redirect_uri={}&state={}&response_type=code&scope={}",
        enc(app_id.trim()),
        enc(REDIRECT_URI),
        enc(state),
        enc(&SCOPES.join(","))
    )
}

/// Exchanges a token or code at `oauth/access_token` (form POST, so the secret isn't in a URL).
fn token_call(form: &[(&str, &str)]) -> Result<String> {
    let v: Value = agent().post(&graph_url("oauth/access_token")).send_form(form).map_err(api_error)?.into_json()?;
    v["access_token"].as_str().map(str::to_string).ok_or_else(|| anyhow!("Facebook didn't return an access token"))
}

/// Swaps a short-lived user token for a long-lived one (about 60 days; Page tokens made from
/// it don't expire).
fn long_lived(app_id: &str, secret: &str, short: &str) -> Result<String> {
    token_call(&[("grant_type", "fb_exchange_token"), ("client_id", app_id), ("client_secret", secret), ("fb_exchange_token", short)])
}

/// The Pages the user manages that have an Instagram Professional account linked.
pub fn pages_from(v: &Value) -> Vec<IgPage> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let ig = &p["instagram_business_account"];
            let ig_user_id = ig["id"].as_str()?.to_string();
            Some(IgPage {
                page_id: p["id"].as_str().unwrap_or_default().to_string(),
                page_name: p["name"].as_str().unwrap_or_default().to_string(),
                page_token: p["access_token"].as_str().unwrap_or_default().to_string(),
                ig_user_id,
                username: ig["username"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

const NO_PAGES: &str = "this Facebook account has no Page with an Instagram Professional account linked. In Instagram: Settings → Account type and tools → Switch to professional account (Creator or Business); then link it to a Facebook Page (Accounts Center, or the Page's Settings → Linked accounts), and sign in again ticking that Page and Instagram account";

/// Finds the Instagram accounts a long-lived user token can post to, and saves them.
fn connect_with(app_id: &str, secret: &str, user_token: &str) -> Result<Account> {
    let v = get("me/accounts", user_token, &[("fields", "id,name,access_token,instagram_business_account{id,username}"), ("limit", "100")])?;
    let pages = pages_from(&v);
    if pages.is_empty() {
        bail!("{NO_PAGES}");
    }
    let mut a = load();
    let keep = a.active.clone();
    a.app_id = app_id.trim().to_string();
    a.app_secret = secret.trim().to_string();
    a.active = pages.iter().find(|p| p.ig_user_id == keep).unwrap_or(&pages[0]).ig_user_id.clone();
    a.pages = pages;
    save(&a)?;
    Ok(a)
}

/// Signs in with Facebook in the browser (`open_url` opens the login page).
pub fn sign_in(app_id: &str, secret: &str, open_url: &dyn Fn(&str), cancel: &AtomicBool) -> Result<Account> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .with_context(|| format!("port {REDIRECT_PORT} is in use — close the other sign-in and try again"))?;
    let state = random_token(24);
    open_url(&auth_url(app_id, &state));
    let code = crate::google::wait_for_code(&listener, &state, cancel, "Facebook")?;
    let short = token_call(&[("client_id", app_id.trim()), ("client_secret", secret.trim()), ("redirect_uri", REDIRECT_URI), ("code", code.as_str())])?;
    let user = long_lived(app_id.trim(), secret.trim(), &short)?;
    connect_with(app_id, secret, &user)
}

/// Connects with a user access token pasted from Meta's Graph API Explorer (with the same
/// permissions), instead of the browser sign-in.
pub fn connect_with_token(app_id: &str, secret: &str, token: &str) -> Result<Account> {
    let token = token.trim();
    if token.is_empty() {
        bail!("paste an access token first");
    }
    let user = if app_id.trim().is_empty() || secret.trim().is_empty() { token.to_string() } else { long_lived(app_id.trim(), secret.trim(), token).unwrap_or_else(|_| token.to_string()) };
    connect_with(app_id, secret, &user)
}

/// Forgets the Instagram sign-in (the App ID and secret stay).
pub fn sign_out() -> Result<Account> {
    let mut a = load();
    a.pages.clear();
    a.active.clear();
    save(&a)?;
    Ok(a)
}

/// Posts used of the 24-hour API publishing limit, e.g. (2, 100).
pub fn publishing_limit(page: &IgPage) -> Result<(u64, u64)> {
    let v = get(&format!("{}/content_publishing_limit", page.ig_user_id), &page.page_token, &[("fields", "quota_usage,config")])?;
    let d = &v["data"][0];
    Ok((d["quota_usage"].as_u64().unwrap_or(0), d["config"]["quota_total"].as_u64().unwrap_or(100)))
}

// ── the post ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    pub caption: String,
    /// Up to 3 usernames, comma-separated; each gets an invite to co-author the Reel.
    pub collaborators: String,
    /// The cover frame, seconds into the video.
    pub cover_secs: f64,
    /// Label the Reel as made with AI.
    pub ai_generated: bool,
}

impl Default for Details {
    fn default() -> Self {
        Self { caption: String::new(), collaborators: String::new(), cover_secs: 0.0, ai_generated: true }
    }
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

/// How many `#tags` (or `@mentions`, with `mark = '@'`) the caption has.
pub fn count_marks(caption: &str, mark: char) -> usize {
    let chars: Vec<char> = caption.chars().collect();
    (0..chars.len()).filter(|&i| chars[i] == mark && (i == 0 || !is_tag_char(chars[i - 1])) && chars.get(i + 1).is_some_and(|c| is_tag_char(*c))).count()
}

/// "@a, b c" → ["a", "b", "c"].
pub fn collaborator_list(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for u in s.split(|c: char| c == ',' || c.is_whitespace()) {
        let u = u.trim().trim_start_matches('@').to_ascii_lowercase();
        if !u.is_empty() && !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

fn valid_username(u: &str) -> bool {
    !u.is_empty() && u.len() <= 30 && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

/// What Instagram needs to know about the video file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoFacts {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub bytes: u64,
    pub ext: String,
    pub has_audio: bool,
}

pub fn video_facts(path: &Path) -> Result<VideoFacts> {
    let bytes = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?.len();
    let info = ffmpeg::probe(path)?;
    Ok(VideoFacts {
        duration: info.duration,
        width: info.width,
        height: info.height,
        fps: info.fps,
        bytes,
        ext: path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase(),
        has_audio: info.has_audio,
    })
}

/// Blocking problems, then advice, for posting `video` with `d`.
pub fn validate(d: &Details, video: Option<&VideoFacts>) -> (Vec<String>, Vec<String>) {
    let (mut bad, mut warn) = (Vec::new(), Vec::new());
    let n = d.caption.chars().count();
    if n > CAPTION_MAX {
        bad.push(format!("The caption is {n} characters; Instagram allows {CAPTION_MAX}."));
    }
    let tags = count_marks(&d.caption, '#');
    if tags > HASHTAGS_MAX {
        bad.push(format!("The caption has {tags} hashtags; Instagram allows {HASHTAGS_MAX}."));
    }
    let mentions = count_marks(&d.caption, '@');
    if mentions > MENTIONS_MAX {
        bad.push(format!("The caption has {mentions} @mentions; Instagram allows {MENTIONS_MAX}."));
    }
    let collabs = collaborator_list(&d.collaborators);
    if collabs.len() > COLLABORATORS_MAX {
        bad.push(format!("Instagram allows {COLLABORATORS_MAX} collaborators, not {}.", collabs.len()));
    }
    if let Some(u) = collabs.iter().find(|u| !valid_username(u)) {
        bad.push(format!("\"{u}\" isn't an Instagram username (letters, numbers, _ and . only)."));
    }
    if d.caption.trim().is_empty() {
        warn.push("No caption: add a line about the song, a call to action and 3–5 hashtags.".into());
    } else if tags == 0 {
        warn.push("No hashtags: 3–5 specific ones (#rnb #newmusic) help people find the Reel.".into());
    } else if tags > 8 {
        warn.push(format!("{tags} hashtags: 3–5 specific ones work better than many."));
    }
    let lower = d.caption.to_ascii_lowercase();
    if lower.contains("http://") || lower.contains("https://") || lower.contains("youtu.be/") || lower.contains("www.") {
        warn.push("Links in Instagram captions can't be clicked: write \"link in bio\" and put the link in your bio or a Story link sticker.".into());
    }
    let Some(v) = video else {
        bad.push("Choose a video.".into());
        return (bad, warn);
    };
    if v.ext != "mp4" && v.ext != "mov" {
        bad.push(format!("Instagram takes MP4 or MOV, not .{}.", v.ext));
    }
    if v.duration < MIN_SECS {
        bad.push(format!("The video is {:.1} s; Reels must be at least {MIN_SECS:.0} s.", v.duration));
    }
    if v.duration > MAX_SECS {
        bad.push(format!("The video is {}; Reels can be at most 15 minutes.", crate::youtube::timestamp(v.duration)));
    } else if v.duration > REACH_SECS {
        warn.push(format!("At {} this is longer than 3 minutes: Instagram rarely shows long Reels to people who don't follow you. Post a 15–60 s cut instead (Make a 9:16 Reel).", crate::youtube::timestamp(v.duration)));
    }
    if v.bytes > MAX_BYTES {
        bad.push(format!("The file is {}; Instagram takes up to 300 MB. Make a Reel cut, or export at 720p.", crate::google::size_label(v.bytes)));
    }
    if v.width > MAX_WIDTH {
        bad.push(format!("The video is {} px wide; Instagram takes up to {MAX_WIDTH}.", v.width));
    }
    if v.width > 0 && v.height > 0 {
        let aspect = v.width as f64 / v.height as f64;
        if (aspect - 9.0 / 16.0).abs() > 0.02 {
            warn.push(format!("The video is {}×{}, not 9:16: Instagram shows it small with bars. Make a 9:16 Reel to fill the screen.", v.width, v.height));
        }
    }
    if v.fps > 0.0 && !(23.0..=60.5).contains(&v.fps) {
        bad.push(format!("The video is {:.0} fps; Instagram takes 23–60 fps.", v.fps));
    }
    if !v.has_audio {
        warn.push("The video has no sound.".into());
    }
    if d.cover_secs < 0.0 || (v.duration > 0.0 && d.cover_secs > v.duration) {
        bad.push(format!("The cover time {:.1} s is outside the video.", d.cover_secs));
    }
    (bad, warn)
}

/// The container request for a resumable Reel upload.
pub fn container_params(d: &Details) -> Vec<(&'static str, String)> {
    let mut p = vec![("media_type", "REELS".to_string()), ("upload_type", "resumable".to_string())];
    if !d.caption.trim().is_empty() {
        p.push(("caption", d.caption.trim().to_string()));
    }
    let collabs = collaborator_list(&d.collaborators);
    if !collabs.is_empty() {
        p.push(("collaborators", serde_json::to_string(&collabs).unwrap_or_default()));
    }
    if d.cover_secs > 0.0 {
        p.push(("thumb_offset", format!("{}", (d.cover_secs * 1000.0).round() as u64)));
    }
    if d.ai_generated {
        p.push(("is_ai_generated", "true".into()));
    }
    p
}

/// A starting caption: the song, where the full video is, and a few hashtags.
pub fn suggest_caption(artist: &str, song: &str, genre: &str, lyric: bool) -> String {
    let what = if lyric { "lyric video" } else { "music video" };
    let mut head = match (artist.trim(), song.trim()) {
        ("", "") => format!("New {what} 🎶"),
        ("", s) => format!("\"{s}\" 🎶"),
        (a, "") => format!("New from {a} 🎶"),
        (a, s) => format!("{a} – \"{s}\" 🎶"),
    };
    head.push_str(&format!("\nFull {what} on YouTube: link in bio 🔗\n\nWhich line hits hardest? 👇\n\n"));
    let mut tags = vec!["#newmusic".to_string()];
    let g = genre.to_ascii_lowercase();
    if g.contains("r&b") || g.contains("rnb") || g.contains("soul") {
        tags.insert(0, "#rnb".into());
        tags.push("#rnbmusic".into());
    } else if !g.trim().is_empty() {
        let first: String = g.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or_default().to_string();
        if !first.is_empty() {
            tags.insert(0, format!("#{first}"));
        }
    }
    let a: String = artist.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    if !a.is_empty() {
        tags.push(format!("#{a}"));
    }
    if lyric {
        tags.push("#lyrics".into());
    }
    tags.push("#musicvideo".into());
    head + &tags.join(" ")
}

// ── uploading ────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Published {
    pub media_id: String,
    pub permalink: String,
    pub username: String,
}

/// Reads a file, reporting bytes read and stopping when cancelled.
struct Counted<'a> {
    file: std::fs::File,
    done: u64,
    cancel: &'a AtomicBool,
    progress: &'a mut dyn FnMut(u64),
}

impl Read for Counted<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = self.file.read(buf)?;
        self.done += n as u64;
        (self.progress)(self.done);
        Ok(n)
    }
}

/// How many bytes of an interrupted upload Instagram already has.
fn bytes_received(container: &str, token: &str) -> u64 {
    get(container, token, &[("fields", "video_status")]).ok().and_then(|v| v["video_status"]["uploading_phase"]["bytes_transferred"].as_u64()).unwrap_or(0)
}

/// Sends the file's bytes to the container, resuming after network trouble.
fn send_file(video: &Path, size: u64, container: &str, uri: &str, token: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<()> {
    let mut offset = 0u64;
    for attempt in 0..5 {
        let mut file = std::fs::File::open(video)?;
        file.seek(SeekFrom::Start(offset))?;
        let body = Counted { file, done: offset, cancel, progress: &mut *progress };
        let r = agent()
            .post(uri)
            .set("Authorization", &format!("OAuth {token}"))
            .set("offset", &offset.to_string())
            .set("file_size", &size.to_string())
            .set("Content-Type", "application/octet-stream")
            .set("Content-Length", &(size - offset).to_string())
            .send(body);
        match r {
            Ok(resp) => {
                let v: Value = resp.into_json().unwrap_or(Value::Null);
                if v["success"].as_bool() == Some(true) {
                    return Ok(());
                }
                bail!("Instagram didn't take the upload: {}", error_message(&v.to_string()));
            }
            Err(_) if cancel.load(Ordering::Relaxed) => bail!("cancelled"),
            Err(ureq::Error::Status(code, resp)) if code < 500 && code != 429 => {
                bail!("Instagram refused the upload ({code}): {}", error_message(&resp.into_string().unwrap_or_default()));
            }
            Err(e) => {
                if attempt == 4 {
                    return Err(api_error(e));
                }
                std::thread::sleep(Duration::from_secs(2 << attempt));
                offset = bytes_received(container, token).min(size);
            }
        }
    }
    bail!("the upload kept failing — try again later")
}

/// Waits for Instagram to finish processing the container.
fn wait_until_ready(container: &str, token: &str, cancel: &AtomicBool, report: &mut dyn FnMut(f32, &str)) -> Result<bool> {
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let v = get(container, token, &[("fields", "status_code,status")])?;
        match v["status_code"].as_str().unwrap_or("") {
            "FINISHED" | "PUBLISHED" => return Ok(true),
            "ERROR" => bail!("Instagram couldn't process the video: {}", v["status"].as_str().unwrap_or("no details")),
            "EXPIRED" => bail!("the upload expired before it was published — post it again"),
            _ => {}
        }
        let waited = started.elapsed().as_secs();
        if waited > 30 * 60 {
            bail!("Instagram is still processing the video after 30 minutes — try again later");
        }
        report((0.9 + 0.08 * (waited as f32 / 300.0).min(1.0)).min(0.98), &format!("Instagram is processing the video ({waited} s)…"));
        for _ in 0..20 {
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// Uploads `video` as a Reel with `d` and publishes it. `Ok(None)` when cancelled (nothing is
/// posted before the final step).
pub fn publish(video: &Path, d: &Details, cancel: &AtomicBool, report: &mut dyn FnMut(f32, &str)) -> Result<Option<Published>> {
    let facts = video_facts(video)?;
    let (bad, _) = validate(d, Some(&facts));
    if !bad.is_empty() {
        bail!("{}", bad.join(" "));
    }
    let account = load();
    let page = account.page().cloned().ok_or_else(|| anyhow!("connect Instagram first (File → 📸 Post to Instagram…)"))?;
    let token = page.page_token.as_str();
    report(0.01, "Creating the Reel on Instagram…");
    let params = container_params(d);
    let form: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let v = post(&format!("{}/media", page.ig_user_id), token, &form)?;
    let container = v["id"].as_str().ok_or_else(|| anyhow!("Instagram didn't return an upload id"))?.to_string();
    let uri = v["uri"].as_str().map(str::to_string).unwrap_or_else(|| format!("{RUPLOAD}/{GRAPH_VERSION}/{container}"));
    let size = facts.bytes;
    let mut progress = |n: u64| {
        let f = if size > 0 { n as f32 / size as f32 } else { 1.0 };
        report(0.02 + 0.86 * f, &format!("Uploading {} of {}", crate::google::size_label(n), crate::google::size_label(size)));
    };
    match send_file(video, size, &container, &uri, token, cancel, &mut progress) {
        Ok(()) => {}
        Err(_) if cancel.load(Ordering::Relaxed) => return Ok(None),
        Err(e) => return Err(e),
    }
    if !wait_until_ready(&container, token, cancel, report)? || cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    report(0.99, "Publishing…");
    let v = post(&format!("{}/media_publish", page.ig_user_id), token, &[("creation_id", container.as_str())])?;
    let media_id = v["id"].as_str().ok_or_else(|| anyhow!("Instagram didn't return the post's id"))?.to_string();
    let permalink = get(&media_id, token, &[("fields", "permalink")]).ok().and_then(|v| v["permalink"].as_str().map(str::to_string)).unwrap_or_else(|| format!("https://www.instagram.com/{}/", page.username));
    report(1.0, "Done");
    Ok(Some(Published { media_id, permalink, username: page.username }))
}

// ── a 9:16 Reel cut ──────────────────────────────────────────────────────────

/// A vertical Reel cut from a span of a finished video: a blurred, darkened fill behind the
/// video, with optional title lines above and a footer below (the Shorts layout).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReelCut {
    pub source: PathBuf,
    pub start: f64,
    pub length: f64,
    pub output: PathBuf,
    pub title: String,
    pub subtitle: String,
    pub footer: String,
    /// #RRGGBB for the subtitle.
    pub accent: String,
}

impl Default for ReelCut {
    fn default() -> Self {
        Self {
            source: PathBuf::new(),
            start: 0.0,
            length: 20.0,
            output: PathBuf::new(),
            title: String::new(),
            subtitle: String::new(),
            footer: "Full video: link in bio".into(),
            accent: "#E0284F".into(),
        }
    }
}

/// `<source stem> - instagram reel <m-ss>.mp4` next to the source.
pub fn default_output(source: &Path, start: f64) -> PathBuf {
    let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    let s = start.max(0.0) as u64;
    source.with_file_name(format!("{stem} - instagram reel {}-{:02}.mp4", s / 60, s % 60))
}

fn font(names: &[&str]) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = if cfg!(windows) {
        vec![std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:/Windows")).join("Fonts")]
    } else {
        vec![PathBuf::from("/usr/share/fonts/truetype/dejavu"), PathBuf::from("/Library/Fonts"), PathBuf::from("/System/Library/Fonts/Supplemental")]
    };
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// A font size that keeps `text` inside about 1000 px.
pub fn fit_size(text: &str, base: u32) -> u32 {
    let n = text.chars().count().max(1) as f64;
    (base as f64).min(1000.0 / (0.58 * n)).max(28.0).round() as u32
}

fn hex_color(c: &str) -> String {
    let h = c.trim().trim_start_matches('#');
    if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) { format!("0x{h}") } else { "0xE0284F".into() }
}

/// The text layer for one line (`textfile` avoids escaping the words).
fn drawtext(file: &Path, font: Option<&Path>, size: u32, color: &str, y: u32) -> String {
    let font = font.map(|f| format!("fontfile='{}':", ffmpeg::filter_path(f))).unwrap_or_default();
    format!("drawtext={font}textfile='{}':fontsize={size}:fontcolor={color}:x=(w-text_w)/2:y={y}:shadowcolor=black@0.6:shadowx=2:shadowy=2", ffmpeg::filter_path(file))
}

/// FFmpeg arguments for `cut`; `texts` are the files holding the title, subtitle and footer.
pub fn reel_args(cut: &ReelCut, texts: [Option<&Path>; 3], vertical_source: bool) -> Vec<String> {
    let len = cut.length;
    let mut chain = if vertical_source {
        "[0:v]scale=1080:1920:force_original_aspect_ratio=decrease,pad=1080:1920:(ow-iw)/2:(oh-ih)/2,setsar=1".to_string()
    } else {
        "[0:v]split=2[b][f];[b]scale=-2:1920,crop=1080:1920,boxblur=30:2,eq=brightness=-0.18[bg];[f]scale=1080:-2[fg];[bg][fg]overlay=(W-w)/2:(H-h)/2,setsar=1".to_string()
    };
    let serif = font(&["georgiab.ttf", "DejaVuSerif-Bold.ttf", "Georgia Bold.ttf"]);
    let sans = font(&["arialbd.ttf", "DejaVuSans-Bold.ttf", "Arial Bold.ttf"]);
    let layers = [
        (texts[0], &cut.title, serif.as_deref(), 96, "white".to_string(), 330),
        (texts[1], &cut.subtitle, sans.as_deref(), 44, hex_color(&cut.accent), 460),
        (texts[2], &cut.footer, sans.as_deref(), 40, "white@0.85".to_string(), 1440),
    ];
    for (file, text, f, base, color, y) in layers {
        if let Some(file) = file {
            chain.push(',');
            chain.push_str(&drawtext(file, f, fit_size(text, base), &color, y));
        }
    }
    let out_fade = (len - 0.5).max(0.0);
    chain.push_str(&format!(",fps=30,fade=t=in:st=0:d=0.3,fade=t=out:st={out_fade:.3}:d=0.5,format=yuv420p[v]"));
    let audio = format!("[0:a]afade=t=in:st=0:d=0.3,afade=t=out:st={out_fade:.3}:d=0.5[a]");
    vec![
        "-hide_banner".into(),
        "-y".into(),
        "-ss".into(),
        format!("{:.3}", cut.start.max(0.0)),
        "-t".into(),
        format!("{len:.3}"),
        "-i".into(),
        cut.source.to_string_lossy().into_owned(),
        "-filter_complex".into(),
        format!("{chain};{audio}"),
        "-map".into(),
        "[v]".into(),
        "-map".into(),
        "[a]".into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "medium".into(),
        "-crf".into(),
        "19".into(),
        "-maxrate".into(),
        "20M".into(),
        "-bufsize".into(),
        "40M".into(),
        "-profile:v".into(),
        "high".into(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "192k".into(),
        "-ar".into(),
        "48000".into(),
        "-movflags".into(),
        "+faststart".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        cut.output.to_string_lossy().into_owned(),
    ]
}

/// Renders `cut`. `Ok(false)` when cancelled.
pub fn make_reel(cut: &ReelCut, cancel: &AtomicBool, progress: &mut dyn FnMut(f32)) -> Result<bool> {
    let info = ffmpeg::probe(&cut.source)?;
    if !info.has_audio {
        bail!("the source video has no sound");
    }
    if cut.length < MIN_SECS {
        bail!("a Reel must be at least {MIN_SECS:.0} s");
    }
    if cut.start < 0.0 || cut.start + 0.5 > info.duration {
        bail!("the start ({:.1} s) is outside the video ({:.1} s)", cut.start, info.duration);
    }
    let mut cut = cut.clone();
    cut.length = cut.length.min(info.duration - cut.start);
    if cut.output.as_os_str().is_empty() {
        cut.output = default_output(&cut.source, cut.start);
    }
    let work = ffmpeg::work_dir("ig-reel")?;
    let mut files: [Option<PathBuf>; 3] = [None, None, None];
    for (i, t) in [&cut.title, &cut.subtitle, &cut.footer].into_iter().enumerate() {
        if !t.trim().is_empty() {
            let p = work.join(format!("text{i}.txt"));
            std::fs::write(&p, t.trim())?;
            files[i] = Some(p);
        }
    }
    let vertical = info.height > 0 && (info.width as f64 / info.height as f64) < 0.7;
    let args = reel_args(&cut, [files[0].as_deref(), files[1].as_deref(), files[2].as_deref()], vertical);
    let r = ffmpeg::run_with_progress(&args, cut.length, cancel, |p| progress(p));
    let _ = std::fs::remove_dir_all(&work);
    if !r? {
        let _ = std::fs::remove_file(&cut.output);
        return Ok(false);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reel(duration: f64, w: u32, h: u32) -> VideoFacts {
        VideoFacts { duration, width: w, height: h, fps: 30.0, bytes: 20_000_000, ext: "mp4".into(), has_audio: true }
    }

    #[test]
    fn counts_tags_and_mentions() {
        assert_eq!(count_marks("#rnb #newmusic love#notatag # alone", '#'), 2);
        assert_eq!(count_marks("feat. @aishyla and me@home, @x", '@'), 2);
        assert_eq!(collaborator_list("@Aishyla, crystal.v  aishyla"), vec!["aishyla", "crystal.v"]);
    }

    #[test]
    fn validation() {
        let d = Details { caption: "New song #rnb #newmusic".into(), ..Default::default() };
        let (bad, warn) = validate(&d, Some(&reel(20.0, 1080, 1920)));
        assert!(bad.is_empty(), "{bad:?}");
        assert!(warn.is_empty(), "{warn:?}");
        // A landscape full video: allowed, with advice.
        let (bad, warn) = validate(&d, Some(&reel(250.0, 1280, 720)));
        assert!(bad.is_empty());
        assert!(warn.iter().any(|w| w.contains("9:16")));
        assert!(warn.iter().any(|w| w.contains("3 minutes")));
        // Hard limits.
        let long = Details { caption: format!("{} https://youtu.be/x", "#a ".repeat(31)), collaborators: "a,b,c,d".into(), cover_secs: 99.0, ai_generated: true };
        let mut v = reel(2.0, 2160, 3840);
        v.bytes = 400 * 1024 * 1024;
        v.ext = "mkv".into();
        let (bad, warn) = validate(&long, Some(&v));
        for want in ["hashtags", "collaborators", "MP4", "at least", "300 MB", "wide", "cover"] {
            assert!(bad.iter().any(|b| b.contains(want)), "missing {want}: {bad:?}");
        }
        assert!(warn.iter().any(|w| w.contains("link in bio")));
        let (bad, _) = validate(&d, None);
        assert_eq!(bad, vec!["Choose a video."]);
    }

    #[test]
    fn container_request() {
        let d = Details { caption: " Hi #rnb ".into(), collaborators: "@aishyla".into(), cover_secs: 2.5, ai_generated: true };
        let p = container_params(&d);
        let get = |k: &str| p.iter().find(|(x, _)| *x == k).map(|(_, v)| v.as_str());
        assert_eq!(get("media_type"), Some("REELS"));
        assert_eq!(get("upload_type"), Some("resumable"));
        assert_eq!(get("caption"), Some("Hi #rnb"));
        assert_eq!(get("collaborators"), Some("[\"aishyla\"]"));
        assert_eq!(get("thumb_offset"), Some("2500"));
        assert_eq!(get("is_ai_generated"), Some("true"));
        let p = container_params(&Details { ai_generated: false, ..Default::default() });
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn sign_in_pieces() {
        let u = auth_url("123", "st");
        assert!(u.starts_with("https://www.facebook.com/v27.0/dialog/oauth?client_id=123"));
        assert!(u.contains("redirect_uri=http%3A%2F%2Flocalhost%3A47615%2Finstagram%2F"));
        assert!(u.contains("instagram_content_publish"));
        let v = serde_json::json!({ "data": [
            { "id": "1", "name": "No IG", "access_token": "t1" },
            { "id": "2", "name": "Aidan B Music", "access_token": "t2", "instagram_business_account": { "id": "178", "username": "aidan_bmusic" } }
        ]});
        let pages = pages_from(&v);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].username, "aidan_bmusic");
        assert_eq!(pages[0].page_token, "t2");
        assert_eq!(error_message(r#"{"error":{"message":"Invalid OAuth access token.","code":190}}"#), "Invalid OAuth access token. (code 190)");
        assert_eq!(error_message(r#"{"debug_info":{"retriable":false,"type":"ProcessingFailedError","message":"bad file"}}"#), "bad file");
    }

    #[test]
    fn account_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("rc-ig-{}", std::process::id()));
        let mut a = Account { app_id: "1".into(), app_secret: "s".into(), ..Default::default() };
        assert!(!a.connected());
        a.pages.push(IgPage { ig_user_id: "9".into(), username: "x".into(), ..Default::default() });
        save_in(&dir, &a).unwrap();
        let b = load_in(&dir);
        assert_eq!(a, b);
        assert_eq!(b.page().unwrap().username, "x");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn captions_and_cuts() {
        let c = suggest_caption("Aidan B.", "Forever With U", "Gothic R&B", false);
        assert!(c.starts_with("Aidan B. – \"Forever With U\""));
        assert!(c.contains("link in bio"));
        assert!(c.contains("#rnb") && c.contains("#aidanb"));
        let (bad, warn) = validate(&Details { caption: c, ..Default::default() }, Some(&reel(20.0, 1080, 1920)));
        assert!(bad.is_empty() && warn.is_empty(), "{bad:?} {warn:?}");
        assert_eq!(default_output(Path::new("C:/v/song.mp4"), 112.4), PathBuf::from("C:/v/song - instagram reel 1-52.mp4"));
        assert_eq!(fit_size("Forever With U", 96), 96);
        assert!(fit_size("A really very long song title for a reel", 96) < 50);
        let cut = ReelCut { source: "in.mp4".into(), output: "out.mp4".into(), length: 20.0, title: "T".into(), ..Default::default() };
        let args = reel_args(&cut, [Some(Path::new("t.txt")), None, None], false);
        let f = &args[args.iter().position(|a| a == "-filter_complex").unwrap() + 1];
        assert!(f.contains("boxblur") && f.contains("textfile='t.txt'") && f.contains("fade=t=out:st=19.500"));
        assert_eq!(args.last().unwrap(), "out.mp4");
        let args = reel_args(&cut, [None, None, None], true);
        assert!(!args.iter().any(|a| a.contains("boxblur") || a.contains("drawtext")));
    }

    /// Manual: renders a real Reel cut. `IG_SRC=<video> cargo test --lib instagram_reel_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn instagram_reel_live() {
        let src = PathBuf::from(std::env::var("IG_SRC").expect("IG_SRC"));
        let out = std::env::temp_dir().join("rc-ig-reel-live.mp4");
        let cut = ReelCut { source: src, start: 10.0, length: 6.0, output: out.clone(), title: "Forever With U".into(), subtitle: "AIDAN B.".into(), ..Default::default() };
        assert!(make_reel(&cut, &AtomicBool::new(false), &mut |_| {}).unwrap());
        let f = video_facts(&out).unwrap();
        println!("{f:?}");
        assert_eq!((f.width, f.height), (1080, 1920));
        let (bad, _) = validate(&Details { caption: "x #a".into(), ..Default::default() }, Some(&f));
        assert!(bad.is_empty(), "{bad:?}");
    }
}
