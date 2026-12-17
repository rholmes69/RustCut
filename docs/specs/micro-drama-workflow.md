# Micro-drama workflow skill: implementation plan

Status: plan for review. Nothing is built yet.

## 1. Goal

A workflow skill, `/micro-drama`, that takes a one-line idea and a genre and produces a vertical (9:16) micro-drama episode of about 60 to 90 seconds, then a series, using only RustCut's own tools: Claude for the writing, RustCut's image and video generation, ElevenLabs voices, and RustCut's lip-sync tools. It calls small task skills for each stage, the way `/music-video-production` does. No Higgsfield or OpenArt.

## 2. What the video teaches

Source: "I Found a SECRET Claude AI Side Hustle Making Millions" (YouTube `qjHb5kTsRCM`, 23 min), from its captions, plus the author's free "AI Drama Series Prompt Pack" (13 steps), which the user supplied. The skills will adapt the pack's prompts to RustCut's tools and word them as our own. The pack names Higgsfield and Seedance 2.5, so the video steps and tool names are replaced in section 3.

**The four story rules** (episodes are about one minute):
1. Open on the worst moment in the first 3 seconds. No setup.
2. One reveal per episode.
3. End on a cliffhanger, before the resolution.
4. Give the viewer a reason to care, a "save the cat" moment inside the worst moment (for example, a fired worker leaves a sticky note of passwords for her replacement).

**The production order:**
1. Find a story that already works: hidden truths, secret identity and revenge dominate. Keep the structure of hits, never copy their characters, names or plots.
2. Series bible on one page: characters, what they want, what they hide, the twist, the ending. Write a one-line summary for all 20 episodes, but fully script only 1 to 3. Check the script against the four rules.
3. Story notes after every episode: who knows the secret and who is holding it.
4. Break each episode into scenes of about 15 seconds, at most two characters per scene, 2 to 4 shots. Fewer elements break less and are cheaper to redo.
5. Character descriptions that are specific ("34-year-old woman, sharp jaw, low dark bun, gold nose ring"), then character sheets, with extra sheets for outfit changes (laid-off Elena, CEO Elena). Never use a real person's or celebrity's face.
6. Voices before video, so every line is approved before video money is spent and each character sounds the same in every episode.
7. Two or three saved locations per series that never change mid-episode.
8. A storyboard still for each shot, to catch problems cheaply.
9. The scene prompt: a timestamp for every shot, the speaker's name in front of every line, "locks" (same face, hair, outfit, nothing added), no background music, and the credit cost shown before generating.
10. Short lines. If a line must be long, cut to the listener and let the voice play over their face.
11. QA each scene: faces, hands, who is talking, the background.
12. Stitch the scenes outside the AI tool, end on "follow for part two."

**Genres the narrator names**
| Genre | Source in the video |
|---|---|
| Hidden truths | 41% of the tagged shows in the Real Short app |
| Secret identity | 37% |
| Revenge, including corporate revenge | 36%; the on-screen demo (Elena fired by her boss Derek) |
| Family and romantic conflict | the opening example: a jealous mother ruins her son's girlfriend's dress before a dinner |
| Reality-TV spoof and comedy | "Fruit Love Island", a spoof of Love Island with characters who are fruit |
| Modern-twist lifestyle and romance | structures of *Sex and the City*, *Gossip Girl*, *Bridget Jones's Diary* with new plot, characters, places and names |
| Branded micro-drama | a five-part micro-drama made for a brand ("Croc" in the captions) with Real Short |

### The prompt pack, step by step

| Pack step | What it does | Our skill | Change for RustCut |
|---|---|---|---|
| 1. Find your story | Group 10 to 20 viral dramas by trope, pick 3 classic shows, rework each into a new premise with a 3-second hook and episode 1 cliffhanger | `/micro-drama-story` | Research the viral dramas with `/last30days` (the user can also paste a list). Keep the rule: no original characters, names or dialogue. |
| 2. Series bible | 20 episodes, max 5 characters, twist episode, a cliffhanger each, no subplot longer than 2 episodes | `/micro-drama-story` | As is. Saved to `bible.md`. |
| 3. Four-rule check | Table of pass or fail, rewrite only the broken parts | `/micro-drama-story` | As is. Runs before any money is spent. |
| 4. Story notes | Secrets, props, outfits, what happened per episode | `/micro-drama-story` | `story-notes.md`; updated after every episode (step 12). |
| 5. Scenes | 4 to 6 scenes, exactly 15 s, 2 to 4 timed shots, max 2 characters, max 2 lines of under 8 words, sound notes, cliffhanger text | `/micro-drama-scenes` | `scenes.json`, with the cost estimate for each scene. |
| 6. Character looks | Specific age, face, hair, outfit, one distinctive detail; no vague words | `/micro-drama-cast` | As is. |
| 7. Character sheets, outfit edits, props | Grey background, three views; edit keeping the face; prop photos | `/micro-drama-cast` | `generate_still` and `/outfit-swap`. Prop photos become reference images. |
| 8. Locations | Wide empty shot with the whole room visible | `/micro-drama-world` | `generate_still`, 9:16. |
| "Check everything saved" | List the saved Elements | `/micro-drama-cast` | Checks that `cast.json` has a sheet and a voice for each character, and that `world/` has each location. |
| 9. Storyboard stills | One still per shot, matching the references | `/micro-drama-scenes` | `generate_still` or `reshoot_clip` with the sheets as references; the user approves them. |
| 10. Generate scene 1 | Timed shots, speaker-tagged lines, voices, lighting, audio, locks, show the cost first | `/micro-drama-shoot` | `reference_shot` with the sheets, location and storyboard frames as `@Image` tags. Voices come from ElevenLabs lines tagged `@Audio1` rather than being described in the prompt. Cost via `dry_run`. |
| 11. Rest of the episode | Reuse the same references, voices, lighting and locks word for word, plus the finished previous scene as a reference | `/micro-drama-shoot` | Locks stored once in `scenes.json` and copied into every scene. The previous clip's last frame is passed as a reference. |
| 12. Update notes | After every episode | `/micro-drama-story` | Required step at the end of the episode. |
| 13. Post, test, paywall | Titles, captions and on-screen text for episodes 1 to 5; which episode is the last free one | `/micro-drama-shoot` and Phase 6 | `/social-assets` and `social_copy`. Writing only. |

## 3. Mapping the video's steps to RustCut

| Video step (OpenArt or Higgsfield) | RustCut equivalent | Gap |
|---|---|---|
| Claude writes the bible and scripts | Claude, guided by new story skills | New skills |
| Claude Project as "second brain" | A `story-notes.md` file in the series folder, updated after each episode | New skill |
| Character sheet in Claude, re-uploaded | `export_character_sheets`, `/character-360`, `/outfit-swap`, `generate_still` | None |
| Saved character with a voice | A character sheet image plus an ElevenLabs voice by character name (`list_voices`, `clone_voice`, `speak_line`) | A cast file that links the two |
| Saved "world" locations | A location still per place, passed as a reference image | New skill |
| Storyboard stills | `storyboard_plan`, `generate_still`, `reshoot_clip` | None |
| Scene render with Seedance and built-in lip-sync | `reference_shot` (Seedance 2.0 on fal.ai, tagged `@Image` and `@Audio`) with the `speak_line` audio; `lip_sync` (Sync lipsync-2, `face_box` for two people) as the fallback | Phase 0 check: vertical 9:16 and an audio tag on `reference_shot` |
| Cost shown before generating | `dry_run` on the tools, `cost_report` | None |
| QA of faces, hands, speaker | `lipsync_check` (mouth sheet), continuity check, `/face-fix` | None |
| Stitching and CapCut | The RustCut timeline, `auto_caption`, `set_transition`, `/transitions`, `export_video` | New skill for assembly rules |
| Posting | `/social-assets`, `social_copy` | New skill for the series routine |

## 4. Skills to build

One orchestrator and five new task skills. Existing skills stay as they are.

| Skill | Job |
|---|---|
| `/micro-drama` (orchestrator) | Asks for genre, premise, series length, budget and aspect. Runs the stages below in order. Stops for approval at each gate. Keeps a state file so a session can resume. |
| `/micro-drama-story` | Genre playbook, series bible, 20 one-line episodes, fully scripted episodes 1 to 3, the four-rule check, `story-notes.md` updates. |
| `/micro-drama-cast` | Specific character descriptions, character sheets (and outfit variants), a voice for each character, the cast file. Refuses real people's faces and celebrities. |
| `/micro-drama-world` | Two or three location reference stills per series, and a continuity note per location. |
| `/micro-drama-scenes` | Turns a script into 15-second scene cards (at most two characters, 2 to 4 shots, timecoded, speaker-tagged lines, locks), storyboard stills, an estimate, and a record of approval. |
| `/micro-drama-shoot` | Makes each approved scene: line audio, `reference_shot`, lip-sync fix if needed, QA checklist, retake handling, then rough assembly, captions, transitions, the "follow for part two" end card and export. |

Reused as they are: `/character-360`, `/outfit-swap`, `/face-fix`, `/reshoot`, `/lip-sync`, `/ai-video-realism`, `/camera-moves`, `/transitions`, `/social-assets`.

## 5. Files in a series folder

```
<series>/
  bible.md              characters, wants, secrets, twist, ending
  episodes.md           one line for each of the 20 episodes
  story-notes.md        who knows what, after each episode
  cast.json             character -> sheet image(s), voice name, outfit sheets
  world/                location reference stills
  ep01/
    script.md
    scenes.json         scene cards: shots, timecodes, lines, locks, cost estimate, status
    stills/ clips/ audio/
    ep01.mp4
  state.json            current stage, approvals, money spent
```

## 6. Genre playbooks

Each genre gets a short section inside `/micro-drama-story` with: a typical worst moment for the 3-second hook, the kind of reveal, a cliffhanger pattern, a "save the cat" idea, casting and location limits, the visual style, and pitfalls.

- **Hidden truths:** the reveal is a document, photo or recording. Cliffhanger: someone opens it and the video stops.
- **Secret identity:** the hook shows the disguise being tested. One new person learns the truth per episode.
- **Revenge, corporate and personal:** start at the humiliation; the sticky-note kind of kindness makes her the one to root for. Keep the plan hidden until late.
- **Family and romantic conflict:** two characters, one room, one object (the wine, the ring, the letter).
- **Reality-TV spoof and comedy:** a fixed format (a villa, a contestant, an elimination), deadpan voices, absurd cast. Cheapest to produce because the settings repeat.
- **Modern-twist lifestyle and romance:** an ensemble reduced to two per scene; change the city, names, jobs and plot from any show it is inspired by.
- **Branded micro-drama:** the brand appears in the story, not in a slogan. The user must supply real brand assets and approval.

## 7. Rules built into every skill

- **Ask before spending money.** Every scene shows its estimate (Seedance fast is about 24¢ per second, best about 30¢, so a 15-second scene is about $3.60 to $4.50; stills about 7¢; ElevenLabs by character count). The orchestrator keeps a running total in `state.json` and stops at the budget the user set.
- **Scene limits from the pack:** exactly 15 seconds, 2 to 4 shots, at most 2 characters, at most 2 dialogue lines of under 8 words each. A scene that breaks a limit is split before it is shot.
- **Draw stills first.** The user approves the storyboard before any video is generated.
- **Never print API keys.**
- **Fictional faces only.** No real people, no celebrities. Copying a show's structure is fine, copying its characters, names or plots is not. Voice clones only from voices the user has rights to.
- **Do not work around a model's refusal.** If Seedance refuses a scene, use the documented fallbacks (`lip_sync_still`) or change the scene.
- **Keep it publishable:** YouTube says generic, templated or reaction-bait content earns no ad money, so every episode needs a real arc and no cruelty for its own sake. Label the series as AI-generated where the platform requires it.

## 8. Phases

**Phase 0: checks (no money, no new skills)**
- The pack uses "Seedance 2.5"; RustCut's tools use Seedance 2.0 on fal.ai. Confirm what `list_video_models` and `reference_shot` offer today, and note any quality gap.
- `list_video_models` and `reference_shot {dry_run: true}`: confirm 9:16, 15-second limit, and the `@Audio1` tag with a line made by `speak_line`.
- Check the ElevenLabs key and `list_voices`.
- Decide where series folders live (default: `Videos\MicroDramas\<series>`).
- Output: a short findings note. Any missing feature becomes a separate app change.

**Phase 1: story skills.** `/micro-drama-story` with the playbooks for all seven genres and the four-rule check. Test: write bibles and episode 1 for one premise in each genre; the check must catch a deliberately broken script.

**Phase 2: cast and world.** `/micro-drama-cast`, `/micro-drama-world`, `cast.json`. Test: two characters with two outfits each, three locations, and a voice sample for each.

**Phase 3: scenes and shooting.** `/micro-drama-scenes`, `/micro-drama-shoot`. Test (about $15 to $25): one corporate-revenge episode of 4 to 6 scenes, lip-sync checked with `lipsync_check`, assembled and exported at 9:16.

**Phase 4: orchestrator and resume.** `/micro-drama` with `state.json`, gates, budget stop. Test: stop in the middle and resume in a new session.

**Phase 5: genre coverage.** One short pilot for each remaining genre (the spoof first, because it is the cheapest). Adjust the playbooks from what breaks.

**Phase 6: publishing.** The series routine: `/social-assets` and `social_copy` for each episode, a posting schedule, three episodes scripted ahead, and a note on the paywall and brand options from the video. Writing only; no uploading without a separate request.

## 9. Decisions and open questions

**Decided by the user**
- **Pilot budget:** $25 for the Phase 3 pilot. The orchestrator stops at that total.
- **Voices:** ElevenLabs stock voices (`list_voices`). No cloning in the first version.
- **Aspect ratios:** 9:16 and 16:9 are both supported. The aspect is chosen once per series, and every prompt, still and clip uses it. A series is not shot twice, because that doubles the cost. To get the other shape, `auto_reframe` can crop a 16:9 episode to 9:16 around the faces, so a 16:9 series should keep its characters near the centre. Vertical to wide cannot be made by cropping.

**Still open**
1. **Genre for the pilot** (section 6 lists the seven).
2. **Aspect for the pilot:** 9:16 (assumed, for TikTok, Reels and Shorts) or 16:9 (YouTube).
3. **Series folder** location, and whether to commit a series to the repo (suggest no; keep series outside it).

## 10. Phase 0 findings (2026-12-17)

Checked by reading the code and the settings file. No money was spent and no video was made. The `rustcut` MCP server was not connected in this session, so `list_video_models` and a live `dry_run` were not run; the same logic was read from `src/ai/references.rs` and `src/mcp.rs`.

| Check | Result |
|---|---|
| 9:16 | **Works, but from the project canvas.** `reference_shot` takes its aspect from the open project, not from an argument. The micro-drama project must be created or changed to 9:16 first (`new_project` or `update_project` with `aspect`). |
| Length | 4 to 15 s per shot; the 15 s scenes in the pack fit exactly. |
| Spoken lines | **Works.** `reference_shot` takes one audio file of up to 15 s, tagged `@Audio1` in the prompt, and makes the character lip-sync to it. For a scene with two speakers, build one 15 s dialogue track (line 1, silence, line 2) and name the speaker before each line in the prompt. Whether Seedance gives each line to the right mouth is tested in Phase 3. |
| Sound from the model | **None.** The request sets `generate_audio: false`, so clips come back silent. Room tone, sound effects and music (the pack's step 5 sound notes) must be added in the editor. This is a gap for `/micro-drama-shoot`. |
| Resolution | Fixed at 720p. |
| Models | Seedance 2.0 Fast (about $0.24 per second) and Seedance 2.0 best (about $0.30). The pack's "2.5" is not available in this app. |
| Cost of one 15 s scene | Fast about $3.63, best about $4.55. |
| Keys | The fal.ai key is set. **The ElevenLabs key is not usable:** the ElevenLabs field in `%APPDATA%\RustCut\ai.json` holds something that looks like a fal.ai key (with a line break inside it), and the environment variable is not set. Stock voices and `speak_line` cannot be tested until a real ElevenLabs key is entered. |
| Character voices | No character-to-voice links are saved yet (`voices` is empty), which is fine for stock voices. |
| Series folder | Default `C:\Users\rholmes\Videos\MicroDramas\<series>`. |

**Pilot budget ($25), corporate revenge, 9:16:**

| Item | Cost |
|---|---|
| 4 scenes (60 s) with Fast | about $14.50 |
| Stills: 2 character sheets, 1 outfit change, 2 locations, 4 storyboard frames per scene (about 7¢ each) | about $2.50 |
| ElevenLabs lines (about 8 short lines) | well under $1 |
| Left for retakes | about $7, or two retaken scenes |

Five scenes with Fast would be about $18 before stills and leave room for one retake, so the pilot is **4 scenes (60 s)**. The best model for a few key close-ups only if budget remains.

**Needed before Phase 3**
1. A working ElevenLabs key in AI settings.
2. Skill support for a scene sound pass (room tone, one effect, music).
