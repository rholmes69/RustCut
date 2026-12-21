---
name: youtube-after-upload
description: Do the six things after every YouTube upload that get a video more views, in RustCut - hold it 2–24 hours before going public, give the file a keyword name, write a keyword-optimised description, draft a community (Posts tab) post, cut 2–3 Shorts that point to it, and add an end screen and cards. Use when the user uploads or is about to upload a video to YouTube, asks how to get more views on an upload, or asks for the after-upload checklist, a community post, promo Shorts or end screens.
---

# After every YouTube upload: 6 things

From Chiamaka Okoli's "Do These 6 Things AFTER Every YouTube Upload (Get More Views)". The summary and what's evidence-backed are in `docs/guides/youtube-after-upload.md`. In the app, all six are in **File → ▶ Upload to YouTube**: the before-upload options in the form, and the checklist under **🚀 After upload** once the video is up (`src/youtube_boost.rs`).

## Rules (always)
- **Uploading, publishing and posting act on the user's real channel.** Ask before each one, and say what will be posted and where. Never post a community post or a Short yourself; draft them and let the user post.
- **Never handle the Google sign-in.** If RustCut isn't connected to YouTube, the user connects it in the upload window.
- The description writer (✨ Write with AI) costs about 1¢. Everything else here is free, except Auto reframe (about 1–2¢ a minute of video), which you quote first.
- Rename files only when the user agrees: renaming moves their file.
- Don't promise results ("monetised in 30 days" is the video's claim, not a fact).

## Before the upload

### 1. Hold it 2–24 hours (free)
Upload as **Scheduled** (or Private), not Public. In the form: Visibility → Scheduled → **Hold 2 h** or **Hold 24 h**. If they picked Public, the form shows a tip with a **Hold 2 h** button.
Why: YouTube finishes processing (HD versions) and runs its copyright checks while the video is private, so a claim shows up before anyone sees it, and the video goes public ready. This part is sound. The claim that the wait "teaches the algorithm" who to show it to is the creator's view; YouTube doesn't document it.

### 2. A keyword file name (free)
If the video file has a generic name (`export-0012.mp4`, `final_v3.mp4`, a preview name), the form shows **💡 Give the file a keyword name** with the name built from the title and tags (`aidan-b-champagne-dreams-official-music-video.mp4`) and a **Rename file** button. For the MCP route, export straight to a keyword name: `export_video {output: "<folder>/<artist>-<song>-official-music-video.mp4"}`.
Honest note: YouTube says the title, description and thumbnail are what it reads. The file name is at best a small signal (the video says it's "the secret"; that's not documented). It's free, so do it anyway.

### 3. A keyword-optimised description (≈ 1¢)
Click **↺ Fill in from project** (free: chapters from the song sections, lyrics, tags, AI disclosure, thumbnail), then **✨ Write with AI**. It first picks 5–8 keywords people would search (artist, song, genre, mood, the story's images), puts the main one in the title and the first sentence, works 3–5 into the opening lines (the first two show in search), keeps the chapters and lyrics, and adds hashtags. The keywords show under Tags (**🔑 Keywords worked in**).
Check: no invented facts (release dates, labels, credits), no keyword stuffing, under 5,000 bytes.
Without the app: MCP `social_copy {engine: "local"}` (free, Ollama) or `{engine: "cloud"}` (≈ 1¢) writes a YouTube title, description and tags too.
**Products:** if the project has affiliate products (🛍 Products), click **🛍 Products → Insert product links** in the form (MCP: `affiliate_description {description}`). It puts the Amazon disclosure on the first line and "🛍 Featured in this video" with timestamps and links after the intro. The upload is blocked without the disclosure. A paid product ticks **Includes paid promotion**. Draft the pinned comment too. See `/affiliate-products`.

## After the upload (the 🚀 checklist)
When the upload finishes, the window shows the six steps with tick boxes. Steps already done before the upload are ticked.

### 4. A community post (free)
YouTube doesn't notify every subscriber, so the Posts tab gives the video a second chance. The checklist drafts the post (the title, the description's opening line, the link, a question, 3 hashtags), editable, with **📋 Copy post** and **Open YouTube** (Your channel → Posts → Create).
- Attach the user's own photo or a still from the video, **not the thumbnail** (it doesn't fit the post well). A frame from RustCut: `render_frame {time, resolution: 1080}`, or a square or 4:5 card from `social_assets {assets: ["instagram-square"], …}`.
- Don't just paste the link: the line about the video is what makes people click.

### 5. 2–3 Shorts that point to the video (free to cut; reframe ≈ 1–2¢/min)
The checklist lists the best moments (choruses and hooks first, up to 30 s each) and a caption ("<title> 🔥 Full video: tap the link above ⬆ #shorts …") with a copy button. To make each Short in RustCut:
1. In RustCut, **Save As** "<Title> - short 1" (so the music video stays untouched) and set the canvas to 9:16 in the project settings. The MCP server can't change the canvas shape.
2. `best_section {seconds: 30, apply: true}` for the strongest chorus, or trim by hand to a moment from the list.
3. `auto_reframe` on the main clips so the singer stays in frame (quote the cost first). Add a line of text like "Full video on my channel ⬆" in the first seconds.
4. `export_video` to a keyword name (`<artist>-<song>-short-1.mp4`).
With products, the caption gets the line "🛍 Shop the look: links in the full video's description" (Shorts links aren't clickable), and the 🛍 Products window makes a "SHOP THE LOOK · LINK IN FULL VIDEO" banner for the Short.
When the user uploads each Short, they set **Related video** to the long video in YouTube Studio (the API can't). Suggest spacing them a day or two apart.

### 6. End screen and cards (free, in YouTube Studio)
The checklist checks the ending: end screens need a video of at least 25 s and use the last 5–20 s; made-for-kids videos can't have them. A last clip of 5 s or more (the HyperFrames outro end card from `/music-video-production` step 9) gives room for "next video" and "subscribe" elements without covering the action. **🛠 Open the Studio editor** opens `studio.youtube.com/video/<id>/editor`, where the user adds the end screen (Import from video, or Video + Subscribe) and a card or two (e.g. at the chorus, linking the lyric video). The API can't add these.

## Report
List what was done (with the publish time, the file name, the keywords), the post and caption drafts, the Shorts moments, the end-screen check, and the cost. Offer a calendar reminder for the publish time or the Shorts (the window's 📅 buttons, or Google Calendar with the user's OK).
