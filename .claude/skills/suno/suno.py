"""Read a saved suno.com song page and write the song's details and lyrics.

    python -I suno.py info <page.html> <song-id> <out-dir>

Writes <out-dir>/suno-song.json (title, artist, tags, model, duration, cover URL,
lyrics), lyrics-raw.txt (exactly as on Suno) and lyrics.txt (cleaned for RustCut:
[Section] headers kept, [cues] like [anthemic] removed; (parentheses) are sung, so kept).
Prints a short summary. Reads only the public page; it never fetches audio.
"""
import json
import re
import sys

SECTION_WORDS = (
    "intro", "verse", "pre-chorus", "prechorus", "pre chorus", "post-chorus", "chorus",
    "hook", "refrain", "bridge", "outro", "interlude", "break", "drop", "breakdown",
    "instrumental", "solo", "coda", "build", "rap", "spoken", "ad-lib", "adlib", "end",
)


def page_text(html):
    """Joins the page's Next.js data chunks into one decoded string."""
    chunks = re.findall(r'self\.__next_f\.push\(\[1,"(.*?)"\]\)</script>', html, re.S)
    out = []
    for c in chunks:
        try:
            out.append(json.loads('"' + c + '"'))
        except ValueError:
            pass
    return "".join(out)


def resolve(text, value):
    """Long strings are stored as a reference ("$ad") to a text row "ad:T<hex bytes>,<text>"."""
    if not isinstance(value, str):
        return value
    m = re.fullmatch(r"\$([0-9a-f]+)", value)
    if not m:
        return value
    row = re.search(r"(?:^|\n)" + m.group(1) + r":T([0-9a-f]+),", text)
    if not row:
        return value
    size = int(row.group(1), 16)  # length in UTF-8 bytes
    return text[row.end():].encode("utf-8")[:size].decode("utf-8", errors="replace")


def find_song(text, song_id):
    """The JSON object for this song (the one with its id and a metadata block)."""
    dec = json.JSONDecoder()
    needle = '"id":"%s"' % song_id
    pos = text.find(needle)
    while pos != -1:
        start = pos
        for _ in range(4000):  # walk back to the enclosing '{'
            start = text.rfind("{", 0, start)
            if start == -1:
                break
            try:
                obj, _end = dec.raw_decode(text, start)
            except ValueError:
                continue
            if isinstance(obj, dict) and obj.get("id") == song_id and "metadata" in obj:
                return obj
        pos = text.find(needle, pos + 1)
    return None


def section_name(line):
    """'(Verse1)' -> 'Verse 1', '[Chorus - Haunting hook]' -> 'Chorus'; None if not a section."""
    m = re.fullmatch(r"\s*[\[(]\s*([^\])]+?)\s*[\])]\s*", line)
    if not m:
        return None
    inner = m.group(1)
    head = re.split(r"\s+[-–:|]\s+|[–:|,]\s*", inner, maxsplit=1)[0].strip()
    low = head.lower()
    # The section word may follow a cue ("whisper intro"); take the earliest match.
    best = None
    for w in SECTION_WORDS:
        m = re.search(r"(?<![a-z])" + re.escape(w) + r"(?![a-z])", low)
        if m is None and w in ("verse", "rap", "end"):
            m = re.search(r"(?<![a-z])" + w + r"(?=\d)", low)  # "Verse1"
        if m and (best is None or m.start() < best[1] or (m.start() == best[1] and len(w) > len(best[0]))):
            best = (w, m.start())
    if best is None:
        return None
    word, at = best
    if word in ("prechorus", "pre chorus"):
        name = "Pre-Chorus"
    else:
        name = "-".join(p.capitalize() for p in word.split("-"))
    rest = head[at + len(word):].strip()
    num = re.match(r"\d+", rest)
    return f"{name} {num.group(0)}" if num else name


def clean_lyrics(raw):
    lines = []
    for line in raw.replace("\r", "").split("\n"):
        s = line.strip()
        if not s:
            if lines and lines[-1] != "":
                lines.append("")
            continue
        sec = section_name(s)
        if sec:
            if lines and lines[-1] != "":
                lines.append("")
            lines.append(f"[{sec}]")
            continue
        if re.fullmatch(r"(\s*\[[^\]]*\]\s*)+", s):
            continue  # a line of Suno cues only: [anthemic] [echo]. (Parentheses are sung.)
        s = re.sub(r"\[[^\]]*\]", "", s)  # inline [cues]
        s = re.sub(r"\s{2,}", " ", s).strip()
        if s:
            lines.append(s)
    while lines and lines[-1] == "":
        lines.pop()
    while lines and lines[0] == "":
        lines.pop(0)
    return "\n".join(lines) + "\n"


def info(page, song_id, out_dir):
    html = open(page, encoding="utf-8", errors="replace").read()
    text = page_text(html)
    song = find_song(text, song_id)
    if song is None:
        sys.exit(f"No data for song {song_id} in {page}. Is the link private, or the id wrong?")
    song = {k: resolve(text, v) for k, v in song.items()}
    meta = {k: resolve(text, v) for k, v in (song.get("metadata") or {}).items()}
    raw = meta.get("prompt") or ""
    details = {
        "id": song_id,
        "url": f"https://suno.com/song/{song_id}",
        "title": song.get("title") or "",
        "artist": song.get("display_name") or "",
        "handle": song.get("handle") or "",
        "tags": meta.get("tags") or "",
        "duration": meta.get("duration"),
        "model": song.get("major_model_version") or song.get("model_name") or "",
        "is_public": song.get("is_public"),
        "cover": song.get("image_large_url") or song.get("image_url") or "",
        "created_at": song.get("created_at") or "",
        "lyrics": raw,
    }
    with open(f"{out_dir}/suno-song.json", "w", encoding="utf-8") as f:
        json.dump(details, f, indent=2, ensure_ascii=False)
    with open(f"{out_dir}/lyrics-raw.txt", "w", encoding="utf-8") as f:
        f.write(raw.strip() + "\n")
    cleaned = clean_lyrics(raw)
    with open(f"{out_dir}/lyrics.txt", "w", encoding="utf-8") as f:
        f.write(cleaned)
    sections = [l for l in cleaned.splitlines() if l.startswith("[")]
    sung = [l for l in cleaned.splitlines() if l and not l.startswith("[")]
    dur = details["duration"]
    print(f"title:    {details['title']}")
    print(f"artist:   {details['artist']} (@{details['handle']})")
    print(f"length:   {int(dur // 60)}:{int(dur % 60):02d}" if isinstance(dur, (int, float)) else "length:   ?")
    print(f"model:    {details['model']}")
    print(f"tags:     {details['tags'][:160]}")
    print(f"lyrics:   {len(sung)} sung lines, sections: {', '.join(s[1:-1] for s in sections) or 'none'}")
    print(f"cover:    {details['cover']}")


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "info":
        sys.stdout.reconfigure(encoding="utf-8")
        info(sys.argv[2], sys.argv[3], sys.argv[4])
    else:
        sys.exit(__doc__)
