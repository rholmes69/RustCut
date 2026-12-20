# Six things to do after every YouTube upload

A summary of Chiamaka Okoli's video "Do These 6 Things AFTER Every YouTube Upload (Get More Views)" (https://www.youtube.com/watch?v=TcWijE9xe4M, 10:19), with notes on what is documented by YouTube and what is the creator's own view, and where each step lives in RustCut.

The creator says these steps took her channel from about 20,000 to over 110,000 subscribers in 18 months, with three videos passing 300,000–600,000 views. Treat that as one channel's experience, not a guarantee. The video also promises monetisation within 30 days, which nothing here can promise.

## The six steps

| # | Step | What she says | What's documented | In RustCut |
|---|---|---|---|---|
| 1 | **The 2–24 hour rule** | Don't publish straight to Public. Leave it private or unlisted for at least 2 hours, up to 24, before making it public. | YouTube processes HD versions and runs copyright checks on private uploads, so a claim appears before the video is public; that part is sound. "The algorithm learns who to show it to" during the wait is her view. | Upload form: Visibility → Scheduled → **Hold 2 h / Hold 24 h**. A tip appears if Public is chosen. After upload, a 📅 reminder to make a private video public. |
| 2 | **File name optimisation** | Rename the file with keywords before uploading, instead of a string of numbers. She calls it her biggest secret. | YouTube says title, description and thumbnail matter. The file name is not documented as a ranking signal. Free to do, so worth it, but don't expect much. | Upload form: **💡 Give the file a keyword name → Rename file** (built from the title and tags). |
| 3 | **Optimised description** | Don't write a few lines. Have an AI tool extract the video's keywords, then write a keyword-rich description from them. | YouTube does use the title and description to understand a video; the first lines show in search. Keyword stuffing is against its spam policy. | **✨ Write with AI** now picks 5–8 keywords first, puts the main one in the title and first sentence, works 3–5 into the opening, and shows them (🔑). |
| 4 | **Community tab promotion** | YouTube no longer notifies every subscriber, so post the video on the Community (now "Posts") tab: a line about it plus the link, or your own photo (not the thumbnail) with the link in the caption. | Posts are a real way to reach subscribers in their feed. The API can't create posts. | After upload: an editable **community post** draft with 📋 Copy and Open YouTube. |
| 5 | **Leverage Shorts** | Make 2–3 Shorts from the most captivating parts, point viewers to the long video, and link it as the Short's related video. | Shorts can link a "Related video" (set in Studio when uploading the Short). | After upload: the best moments (choruses first, up to 30 s each) and a Shorts caption to copy. The skill covers cutting them with `best_section` and `auto_reframe`. |
| 6 | **End screens and cards** | Every big creator adds an end screen and cards after uploading, to keep viewers on the channel. | End screens: videos of 25 s or more, in the last 5–20 s, not on made-for-kids videos. Added in Studio; the API can't. | After upload: an end-screen check (is there a 5–20 s ending, like the outro card?) and **Open the Studio editor**. |

## How to use it
- In the app: **File → ▶ Upload to YouTube**. Steps 1–3 happen in the form before the upload; the **🚀 After upload** checklist covers all six once the video is up.
- With Claude: the `/youtube-after-upload` skill walks through the same six steps, including making the Shorts.
- Code: `src/youtube_boost.rs` (the steps, file names, posts, Shorts moments, end-screen check), `src/youtube.rs` (the keyword description), `src/ui/youtube.rs` (the window).
