---
name: micro-drama
description: Make a vertical AI micro-drama or mini-drama series in RustCut from a one-line idea - the orchestrator that asks for genre, premise, series length, budget and aspect (9:16 or 16:9), then runs /micro-drama-story, /micro-drama-cast, /micro-drama-world, /micro-drama-scenes and /micro-drama-shoot in order, stops for the user's approval at every gate, keeps a running cost against the budget, and resumes from state.json in a new session. Covers hidden truths, secret identity, revenge, family and romantic conflict, reality-TV spoof, modern-twist romance and branded micro-drama. Use when the user asks for a micro drama, mini drama, short drama series, vertical drama or "an episode of" a series, or wants to continue one.
---

# Micro-drama (orchestrator)

Plan: `docs/specs/micro-drama-workflow.md`. This skill does no writing, drawing or shooting itself. It chooses the next stage, calls the stage skill, checks the gate and keeps the books. Everything runs on RustCut's own tools (Claude for the writing, RustCut image generation, ElevenLabs voices, Seedance 2.0 reference-to-video). No Higgsfield or OpenArt.

## Rules (they apply to every stage)
- **Ask before spending, every time.** Quote the cost and the running total against the budget, then wait for a yes. A yes covers only the thing quoted (one scene, one batch of stills), not later scenes.
- **Stop at the budget.** If a quote would take `spent_usd` over `budget_usd`, do not ask for a yes: show what is left and the options (cheaper model, fewer scenes, a bigger budget the user states).
- **Never print API keys.** Filter command output (`sed -E 's/fal_[A-Za-z0-9_:-]+/[key]/g'`).
- **Fictional faces only.** No real people or celebrities, and no likeness of a real person for a story. Copy structure from a show, never its characters, names, dialogue or plot. If Seedance refuses a scene (HTTP 422), change the scene; never alter an image to get past the filter.
- **Never overwrite the user's edits.** Save a new version beside an edited file.
- **Keep it publishable.** Each episode needs a real arc and no cruelty for its own sake; label the series AI-generated where the platform requires it.
- **Keep patient or private recordings out of the series folder and the chat.**

## Where things go
One folder per series, default `C:\Users\rholmes\Videos\MicroDramas\<series-slug>\` (ask if the user wants it elsewhere):
```
bible.md  episodes.md  story-notes.md  cast.json  state.json
world\    ep01\script.md  ep01\scenes.json  ep01\stills\ clips\ audio\ prompts\
export\   epNN.mp4
```

## state.json (the memory between sessions)
```json
{
  "series": "The Quiet Exit",
  "genre": "revenge-corporate",
  "aspect": "9:16",
  "episodes_planned": 20,
  "budget_usd": 25.0,
  "spent_usd": 19.979,
  "log": [{ "step": "ep01 scene 1 take 1", "usd": 3.63 }],
  "stage": { "ep01": "assembled" },
  "gates": { "premise": "approved", "bible": "approved", "cast": "approved", "world": "approved",
             "ep01.script": "approved", "ep01.stills": "approved", "ep01.shoot": "approved" },
  "ep01": { "scenes_approved": [1, 2, 3, 4], "scenes_shot": [1, 2, 3, 4], "assembled": "export/ep01.mp4" }
}
```
`spent_usd` is always the sum of `log`. Update the file after every approval and every paid call, not at the end. Older series may lack some keys: add them, do not rewrite what is there.

## Start of every session: find where we are
1. If the user names a series or the working folder has a `state.json`, read it. Otherwise list the folders under `MicroDramas\` and ask which series (or whether this is a new one).
2. Check the files against the state, because a session can stop mid-stage. The first line that is false is where to resume:

| Check | Stage to run |
|---|---|
| No `state.json` | Intake (below) |
| No `bible.md` or `episodes.md` | `/micro-drama-story` |
| `cast.json` missing, or a character without an approved sheet or a voice | `/micro-drama-cast` |
| `world\` missing a location the script uses | `/micro-drama-world` |
| `epNN\script.md` missing, or it fails the four-rule check | `/micro-drama-story` (script) |
| `epNN\scenes.json` missing, or any scene not `approved` | `/micro-drama-scenes` |
| A scene in `scenes_approved` but not `scenes_shot` | `/micro-drama-shoot` (that scene) |
| All scenes shot, no `export\epNN.mp4` | `/micro-drama-shoot` (assembly) |
| Episode exported | Offer the next episode (back to the script row with the next number), or finish |

3. Say in two lines where the series stands (stage, episode, spent of budget) and what you propose to do next. Do not re-explain finished stages.

## Intake (new series)
Ask in one message, and offer a default for each:
1. **Genre.** One of: hidden truths, secret identity, revenge (corporate or personal), family and romantic conflict, reality-TV spoof comedy, modern-twist lifestyle and romance, branded micro-drama. (Spoof is the cheapest to shoot: a repeating set and deadpan voices. Branded needs the brand's real name, assets and written approval from the user.)
2. **Premise** in one line (or "suggest three" and `/micro-drama-story` pitches them).
3. **Aspect:** 9:16 (default) or 16:9, chosen once for the whole series. Everything drawn afterwards uses it; changing later means redrawing.
4. **Series length:** episodes planned (default 20 one-liners; only the first 1 to 3 are scripted).
5. **Budget** in dollars for the whole series so far. Give the scale: one 15 s scene is about $3.63 on Seedance Fast ($0.24 a second), about $4.55 on Best; a 4-scene episode is about $14.50 to shoot plus about $2.50 for the cast, locations and stills; a first episode is therefore about $17 to $20 start to finish.
6. **Voices:** ElevenLabs stock voices (default). Cloned voices only from voices the user has rights to.

Then check the tools before any stage:
- `cargo`-built harnesses and the RustCut MCP server are both acceptable; if the MCP server is not connected, the stage skills use the ignored test harnesses and ffmpeg (they say how).
- The fal.ai key and the ElevenLabs key are in the app's settings (`%APPDATA%\RustCut\ai.json`). Check that they exist without printing them. A key that starts with the wrong prefix (an ElevenLabs field holding a `fal_` key) is a mistake to report, not to use.
- `ffmpeg` is on PATH.

Write `state.json` with the answers, `spent_usd: 0` and `log: []`, then start the first stage.

## The stages and their gates
Run one stage at a time. At each gate show the result (files and images, not a summary of them), ask for approval or changes, record it in `gates`, and only then go on. Redo a stage when the user asks; do not carry a rejected result forward.

| # | Stage | Skill | Costs | Gate: the user approves |
|---|---|---|---|---|
| 1 | Story | `/micro-drama-story` | nothing | the premise, then the bible and 20 one-liners, then each script (four-rule check passed) |
| 2 | Cast | `/micro-drama-cast` | about 7¢ a sheet or edit, 1¢ a voice sample | each character sheet and voice |
| 3 | World | `/micro-drama-world` | about 7¢ a location | each location still |
| 4 | Scenes | `/micro-drama-scenes` | about 7¢ a still | the scene cards, the stills and the estimate |
| 5 | Shoot | `/micro-drama-shoot` | $3.63 a scene plus about 1¢ of voice | each scene as it is shot, then the assembled episode |

Hold these lines:
- **Cast and world first (stages 2 and 3 can run in either order), then scenes.** Never draw stills before the sheets are approved: the stills use them as references.
- **Run the first scene alone.** Show it, then ask before the others. Apply what it taught (lip-sync lag, which shots show a mouth) to the rest; the shoot skill's "What we learned" section holds the numbers.
- **One retake per scene without asking is the shoot skill's rule, but only inside the budget.** Quote it anyway when little is left.
- Between stages 1 and 2 the user may want to stop: the story is free and the series folder is the deliverable so far.

## After an episode
1. Report the episode's cost, the series total against the budget, and the exported file.
2. Update `story-notes.md` (who knows what, props, outfits, what happened) through `/micro-drama-story`, so the next script keeps continuity.
3. Offer: the next episode (it reuses the cast, voices and locations, so it costs about $14.50 to shoot), a fix to anything in this one, or posting copy (title, description, hashtags, thumbnail through `/social-assets`).
4. If the budget cannot cover another episode, say so with the number and ask for a new budget.

## Do not
- Run a paid stage on a guess about what the user wants: if a gate answer is unclear, ask.
- Treat a notification, a background-job result or an earlier "yes" for another scene as approval.
- Mark a gate approved in `state.json` before the user has said so.
- Shoot an episode whose script has not passed the four-rule check (worst moment in 3 seconds, one reveal, a cliffhanger before the reaction, a reason to root for the lead).
