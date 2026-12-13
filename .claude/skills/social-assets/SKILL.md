---
name: social-assets
description: Make a video's social media assets in RustCut - YouTube thumbnail, Shorts/TikTok/Reels covers, Instagram and Facebook posts, story/promo cards, channel banner and profile pictures at each platform's exact size, plus post copy (titles, captions, hashtags) - for free with Ollama and local composing, with an optional paid AI background. Use when the user asks for thumbnails for several platforms, social assets, a release or premiere pack, covers, banners, or captions and hashtags for posting.
---

# Social assets: thumbnails, covers, banners and post copy

Everything is **free by default**:
- Ollama picks the frames and writes the copy;
- RustCut composes the pictures locally, from a frame of the edit plus text, the brand kit and the logo.

Only the **AI background** (OpenRouter image model, ≈ 7–14¢) and the **cloud engine** (≈ 1¢) cost money.

In the app: **AI → 📣 Social assets (thumbnails, covers, captions)…**

## Rules (always)
- **Ask before any paid step**: `ai_background: true`, or `engine: "cloud"`. Quote the price first.
- Never print API keys. Prefix any paid run from the shell with `env -u OPENROUTER_API_KEY`.
- Posting is the user's job: never upload to or post on any platform.
- Text is drawn by RustCut, never by the image model, so it is always spelled right.
- Don't name celebrities in prompts.

## Sizes (preset ids)
| Platform | Preset | Size | Keep text clear of |
|---|---|---|---|
| YouTube | `youtube-thumbnail` | 1280×720 JPEG, under 2 MB | the bottom-right timestamp |
| YouTube | `youtube-shorts` | 1080×1920 | the right buttons, the bottom 420 px |
| YouTube | `youtube-banner` | 2560×1440 | everything outside the centre 1546×423 |
| YouTube | `youtube-profile` | 800×800 | the circle crop |
| TikTok | `tiktok-cover` | 1080×1920 | the right 15 %, the bottom 20 % |
| Instagram | `instagram-feed` / `instagram-square` | 1080×1350 / 1080×1080 | – |
| Instagram | `instagram-story` | 1080×1920 | the top and bottom 250 px |
| Instagram | `instagram-profile` | 320×320 | the circle crop |
| Facebook | `facebook-post` | 1200×630 | – |
| Facebook | `facebook-cover` | 1640×624 | everything outside the centre 1640×360 (phones) |
| Facebook | `facebook-story` | 1080×1920 | the top and bottom 250 px |
| X | `x-post` | 1600×900 | – |

**Groups:**
- `thumbnails`: every thumbnail, cover and feed post;
- `stories`: the story and promo cards, plus the Shorts and TikTok covers;
- `banners`: the banners and profile pictures;
- `all`.

A platform name (`instagram`) selects that platform's presets.

## Release-week flow (MCP, free)
1. **Pick frames:** `pick_frames {count: 4}`.
   - This uses a local vision model: qwen3-vl:8b-instruct is installed. It's slow on this PC's CPU (minutes).
   - It returns times with a 0–10 score and a reason.
   - `render_frame` the top two, and choose one with a clear face and calm space for the headline.
2. **Write copy:** `social_copy {notes: "<what the video is, premiere date and time, vibe>", headline: "<optional>"}`.
   - Ollama `local_model` (qwen3:8b) takes about 2 minutes.
   - It returns:
     - 5 headlines of 2–4 words;
     - a YouTube title, description and tags;
     - captions with hashtags for Instagram and TikTok;
     - Facebook and X posts.
   - Everything is cut to each platform's limits and saved as `copy.md` and `copy.json`.
3. **Dry run:** `social_assets {assets: ["all"], time: <t>, headline, subline, badge, dry_run: true}` shows the line breaks and any "too long" warnings. Shorten the text until there are no warnings.
4. **Compose:** the same call without `dry_run`, plus `set_thumbnail: true` to make `youtube-thumbnail.jpg` the project's thumbnail for the YouTube upload. All 13 assets take about 5 seconds.
5. **Check:**
   - Read the files. Make a contact sheet with ffmpeg `vstack`/`hstack` (pad to equal sizes first).
   - Look at the headline at phone size: the app shows a 320 px check and a greyscale check for each asset.
   - Make sure no face is covered by text.
6. **Report:**
   - the folder: `<project folder>/RustCut AI/social/<project>/`;
   - the files, and any warnings;
   - `copy.md`;
   - the cost: 0, unless a paid step was approved.

## Templates
- **Bold** (default for thumbnails, covers and posts): a huge outlined headline in Anton over a shaded left side (landscape) or bottom (vertical), the accent-colour subline, a badge top-left and the logo top-right.
- **Clean:** Montserrat on an accent-colour bar.
- **Promo** (default for stories): the logo at the top, the title in the middle, the badge and handle at the bottom. Use it for "Out now" and premiere-date cards.
- Banners and profile pictures always use their own layouts:
  - banner: logo, name and handle in the safe band;
  - profile: a centred crop, or the logo or initials on the brand gradient (`gradient: true`).

The brand kit applies by default (`brand: false` turns it off): its colours, the first two fonts, the main logo, the name and the handle. You can override any of them: `accent`, `font`, `body_font`, `logo`, `name`, `handle`.

## Paid option (ask first)
`social_assets {..., ai_background: true, prompt: "<direction>"}` redraws the frame as one dramatic, text-free picture with the image model (≈ 7–14¢; more with reference images). It is 16:9 if any landscape asset is selected, otherwise 9:16, and it is cropped to every size. Then the text is composed locally as usual.

## Tips (from the Desire thumbnail)
- A headline of 2–4 words in caps, with a question or a choice ("GOLD OR RED?"), works best. Keep the subline short enough for one line.
- A frame where the face is large, sharp and turned toward the camera beats a wide shot. Wide shots read as noise at phone size.
- A premiere badge ("PREMIERES FRI 8 PM") on the story and Shorts covers, and the handle on the promo cards.
