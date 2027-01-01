---
name: reshoot
description: Reshoot a single clip on a RustCut timeline from a new prompt — draw a new still (keeping the storyboard's style, cast and the shot's look), get the user's approval, animate it and swap it in for just that cut, then redo lip-sync if the clip had it. It can also break one clip into a shot list of 1–6 s shots (shot by shot, or one continuous multi-shot clip from a single timecoded prompt), with copy buttons for the scene and motion prompts. Use when the user wants to redo, regenerate, replace or fix a shot or scene.
---

# Reshoot a clip in RustCut

Only the chosen cut changes. If its storyboard shot is used for several cuts (common in music videos), the others stay as they are. To change every use of a shot, use the storyboard instead (AI → storyboard → Open saved storyboard → edit the shot → ↻ → animate), or the `/music-video` redraw stage.

## Rules
- **Ask before spending.** A still costs ≈ 7¢ and animation ≈ 14¢ for ~4 s with the default video model. Redoing a performance lip-sync costs about (clip length + 1 s) × 24¢.
- Always show the new still and get approval before animating.
- **Writing the prompts:** for the Motion field and the Break-into-shots prompts use `/video-motion-prompts`; to keep the face, outfit or a held product the same, and keep unwanted things out, add `/video-prompt-anchors`.
- Warn the user before changing a project that's open in RustCut.

## Steps (MCP)
1. **Find the clip:** `get_project`, then match by time (e.g. "the rain shot at 1:54") or by media name (`shot-16-video.mp4`).
2. **Agree on the prompt.** `reshoot_clip` pre-fills the description and motion from the storyboard shot, so ask the user what should change and write a full description: who, where, framing, action, mood. Name cast members (e.g. "Aishyla") so their reference photos are used. Leave names out for shots without them, or pass `lead: false`.
3. **Draw the still:** `reshoot_clip {clip_id, description, motion, still_only: true}` (`keep_look` defaults to true, which keeps the current wardrobe, setting and colours). It returns the still's path, its cost and the source info (`storyboard_shot`, `uses_of_shot`, `was_lip_synced`).
4. **Show the still** to the user. Redraw with an adjusted description if needed (each ≈ 7¢).
5. **Animate and replace:** `reshoot_clip {clip_id, still: "<approved still path>", motion}` → the new footage takes the cut's exact place and length, look and volume.
6. **If `was_lip_synced`:** offer to redo the lip-sync with `/lip-sync` (`performance_shot` on the new clip id), with a dry run first.
7. `save_project`, and report the total cost.

Reshoot files go in `<project folder>/RustCut AI/reshoots/clip-<id>-<n>/`, outside the storyboard folder, so re-assembling the storyboard never removes them.

## Break a clip into shots (in the app)
Right-click the clip → **🎬 Reshoot this clip (AI)…** → the **🎞 Break into shots** tab. It follows `/ai-video-realism`: most real cuts are 1–3 s, with one longer hero shot.
1. **Shot length:** pick 1, 2, 3, 4, 5 or 6 s. The clip is split into equal shots of about that length (each 1–6 s, adding up exactly to the clip).
2. **✍ Write the shot list** (≈ 1¢, the text model in AI settings): a director writes each shot's type (close-up, wide, insert…), the first frame and the motion, sized to the length (1–2 s nearly still, 3–4 s one action, 5–6 s one continuous move). No two shots in a row share a type; screens stay blank.
3. Edit any shot: the seconds (the last shot takes the rest), the type, the description, the motion. **📋 Copy** next to each scene and motion puts it on the clipboard for another tool.
4. **Multi-shot prompt:** one prompt for the whole scene, built from the list in the realism order: the opening line, the reference map (`@image1` = each cast member), one timecoded beat per shot (`0-2s: Cut to a close-up of …`), the locks (blank screens, no text) and `No Music.`. Edit it, **📋 Copy** it, or **↻ Rebuild from the shots**.
5. Choose how to generate:
   - **Shot by shot** (N stills + N videos): draw the stills (shot 1 keeps the clip's look; later shots use shot 1's still as their reference, so the people and place stay the same), click a thumbnail to redraw one, then **🎬 Animate N shots & replace the clip**. Each shot is generated 1 s longer than it plays (leeway for the edit). The clip is replaced by the shots back to back on the same track, with its transform, filter, look and volume copied.
   - **One continuous clip** (1 still + 1 video): one video from the multi-shot prompt, with the cuts inside it. Only models whose lengths cover the clip are offered; Seedance does this best, and 10–15 s per run works best.
6. A refusal stops the run but keeps the shots already done. **Stop** cancels the job.

**Ask before spending:** each button shows its estimate (stills ≈ 7¢ each; video is priced by model and length). The one-shot tab also has **📋 Copy** next to "What the new shot shows" and "Motion".

## When the MCP server doesn't have `reshoot_clip`
`rustcut-mcp.exe` predates the tool (it needs a rebuild, which isn't possible while RustCut, SonicLens or a Claude session is running it). Guide the user through the app instead: right-click the clip → **🎬 Reshoot this clip (AI)…** → type a short idea in **Describe the scene in a few words** and click **✨ Regenerate scene & motion prompts** (≈ 1¢; it writes both prompts from the idea, keeping the storyboard's style, cast and the old shot's wardrobe and setting), or edit the description and motion by hand → **🎨 Draw new still** → **🎬 Animate & replace this clip**. Tick **Redo the lip-sync performance afterwards** when it appears.

**Deliver:** after a final re-export, offer the user a Google Drive backup (video and project zip), a YouTube upload with the details filled in from the project, and a release plan on Google Calendar: see `/music-video` step 13. Ask before each; they act on the user's real accounts.
