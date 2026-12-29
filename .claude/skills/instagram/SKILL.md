---
name: instagram
description: Post a RustCut music video's Reels to Instagram - cut 9:16 Reels (15–30 s hooks) from the finished music video and lyric video with the blurred-fill Shorts layout, write captions with "link in bio" and 3–5 hashtags, check them against Instagram's limits, and publish them as Reels on the connected Professional account after the user says yes. Also covers the one-time setup (Creator/Business account, Facebook Page, Meta app) and the posting plan for growth and monetization. Use when the user asks to post, upload or share to Instagram, make Reels, or asks what to put on Instagram.
---

# Instagram Reels from a RustCut music video

RustCut posts through Meta's Instagram API with Facebook Login for Business (the only login that can upload a file straight from this PC). Code: `src/instagram.rs`, window `src/ui/instagram.rs` (File → 📸 Post to Instagram…), MCP tools `instagram_status`, `instagram_reel`, `instagram_post`.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"
```

## Rules (always)
- **Posting is public. Ask first, every time.** Show the Reel (a frame or two), the caption, the collaborators and the account, and get a clear yes for that post. Only then call `instagram_post` with `confirm: true`. A yes for one Reel is not a yes for the next.
- **Never handle the login.** The user signs in with Facebook in RustCut's window. Never type passwords, never copy tokens, never print `instagram.json`.
- Making Reel cuts and dry runs are free and local; no AI money is spent anywhere in this skill.
- No real brand names or logos in captions unless the user asks (affiliate products: follow `/affiliate-products`, disclosure included).
- Don't post the same video twice. Check `instagram_status` and ask if unsure.

## 0. One-time setup (the user does it; guide them)
`instagram_status` says whether RustCut is connected. If not, walk the user through it (the window shows the same steps):
1. **Professional account:** Instagram app → Settings → Account type and tools → Switch to professional account → Creator (best for an artist).
2. **Facebook Page:** the Instagram account must be linked to a Facebook **Page** (not a personal profile). Create one for the artist if needed (e.g. "Aidan B Music"), then link it: Accounts Center, or the Page's Settings → Linked accounts → Instagram.
3. **Meta app:** developers.facebook.com → My Apps → Create app → Business type. Add **Facebook Login for Business** and **Instagram**. In Facebook Login for Business → Settings, add `http://localhost:47615/instagram/` to Valid OAuth Redirect URIs.
4. In RustCut's Instagram window: paste the **App ID** and **App secret** (App settings → Basic), click **Sign in with Facebook**, tick the Page and the Instagram account.
5. While the Meta app is in Development mode only the app's admins can use it, which is fine for posting to your own account.

Screenshots of Aidan B.'s accounts are in `docs/social-accounts/`.

## 1. What to post (the plan)
| Video | Post it? | How |
|---|---|---|
| YouTube Shorts (already 9:16) | Yes: the main posts | As they are, 2–3 days apart |
| Full music video (16:9, 4–5 min) | Not as a Reel | A 15–30 s 9:16 teaser of the best moment, "full video on YouTube: link in bio" |
| Lyric video | Yes, in pieces | 15–20 s chorus clips (saves and shares) |
| Behind the scenes | Stories | Character sheets, before/after stills, how a shot was made |

**Links:** captions can't hold clickable links. Put the YouTube link first in the bio, and a Story link sticker on release day (pin it to a Highlight).

**Growth:** 3–5 Reels a week; hook in the first second (a face, a hook line, the most striking visual); on-screen text; 3–5 specific hashtags; Collab invite to the featured artist (e.g. Aishyla's account) so both audiences see it; reply to comments in the first hour.

**Monetization:** Instagram mostly sends people elsewhere. The money is the song in Instagram's music library (through the distributor, so others use it as a Reel sound), YouTube ads once the channel is in the Partner Program, streaming royalties, affiliate links (bio / Story sticker, disclosed) and, later, brand deals.

## 2. Pick the moments (free)
- From the project: chorus starts (`project.music[...].sections`, or the lyric clips), the hero moments in `treatment.md`, and any Shorts already cut (reuse their spans).
- Each Reel: 15–30 s, starting on the hook or the most striking frame, ending on a beat or a held moment.

## 3. Make the Reel (free)
```
instagram_reel { source: "$D/<Title> - music video (1080p).mp4", start: 112.4, duration: 20, title: "<Song>", subtitle: "AIDAN B. feat. AISHYLA" }
```
- Use the **1080p export** as the source when there is one (sharper than the 720p preview).
- Look at a frame: `ffmpeg -ss 3 -i "<output>" -frames:v 1 -vf scale=360:-2 check.jpg`, then Read it. The title must be readable and the faces clear of the text.
- A 9:16 Short already made can be posted as it is.

## 4. Caption (free)
- Line 1: artist – "Song" plus one emoji. Line 2: "Full video on YouTube: link in bio 🔗". A question to invite comments. Then 3–5 hashtags (`#rnb #newmusic #<artist> #musicvideo`).
- `social_copy` (engine local, free) can draft captions; trim them to this shape.
- Collaborators: up to 3 usernames (the featured artist), only if the user confirms the handle.
- `ai_generated: true` for AI-made footage (Meta asks for the label on realistic AI video).

## 5. Check, ask, post
1. `instagram_post { video, caption, collaborators, cover_time, dry_run: true }` → fix every `problems` item; pass on the `advice`.
2. Ask the user, in its own paragraph: "Post <file> to @<account> as a Reel with this caption?"
3. On a yes: `instagram_post { …, confirm: true }`. It uploads, waits for Instagram to process, then publishes. Nothing is public before the last step.
4. Report the permalink, the time, and the next steps (Story with a link sticker, reply to comments, pin the best Reel to the profile grid).

## Gotchas
- "No Page with an Instagram Professional account linked": step 0.1–0.2 isn't done, or the Page/Instagram wasn't ticked at sign-in.
- Error code 190: the sign-in expired or was removed; sign in again in the window.
- 100 API posts per 24 hours per account.
- Processing usually takes 1–5 minutes; a 300 MB limit applies (Reel cuts are far smaller).
