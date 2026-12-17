# Using /music-video-director on the Thirsty for U v3 project

The skill writes prompts. Writing them costs nothing beyond Claude usage. **Drawing and animating in RustCut costs money.**

## 1. Get your files ready
- **Character reference:** `C:\Users\rholmes\Videos\ThirstyForU_v3\reference\aishyla-sheet.png`
- **Lyrics:** have them ready to paste. The project folder has no lyrics file.
- **Reference performance (optional):** a video file of a performance you like, saved on your PC. A link alone isn't enough for the performance analysis.

## 2. Open the project
In RustCut, open `thirsty-for-u-v3.rcproj`, then use **File → Save As** to make a test copy, so your current cut stays safe.

## 3. Start a new Claude Code session in `d:\RustCut`
This makes sure the skill is loaded.

## 4. Ask for the song map first
```
/music-video-director Project: C:\Users\rholmes\Videos\ThirstyForU_v3\thirsty-for-u-v3.rcproj
Give me the song section timing table for "Thirsty for U (ATL Remix)".
Here are the lyrics: <paste lyrics>
```
The song is about 3:41. Check the start and end times by ear before going on.

## 5. Analyze the reference (skip if you have none)
```
Analyze D:\refs\reference.mp4 from 00:01:00 to 00:01:15. Describe the mouth, eyes, head and hand movements.
```
Change the path and times to yours. Borrow the performance style, not that singer's look.

## 6. Ask for prompts, one section at a time
```
Write 3 prompts for chorus 1 for Aishyla, using reference\aishyla-sheet.png.
Match the length of each cut on my timeline. Keep the wardrobe and lighting of the existing chorus shots.
```

## 7. Try one prompt in RustCut
1. Right-click the clip you want to replace and choose **🎬 Reshoot this clip (AI)…**
2. Paste **What the new shot shows** into the description box.
3. Paste **Motion control** into the motion box.
4. Click **🎨 Draw new still**.
5. Check that it looks like Aishyla. If not, ask Claude to revise the prompt.
6. Click **🎬 Animate & replace this clip**.

## 8. Lip-sync if she's singing
These prompts don't make her mouth match the song. For singing shots, use `/lipsync-clips` or `/singing-scene` and include the director prompt. Ask for a cost estimate first.

**Start with one shot.** Check the face, wardrobe and movement before you make the rest of the section.
