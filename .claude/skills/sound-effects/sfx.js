// Generates sound effects with ElevenLabs (sound-generation API) for a RustCut project.
//
//   node sfx.js <sounds.json> <out dir> [ai.json]
//
// sounds.json: [{ "file": "glass-shatter.mp3", "seconds": 3, "text": "…" }, …]
//   seconds: 0.5–22. text: what the sound is, ending with "no voices, no music"
//   unless a voice is the point (a growl, a hiss).
// ai.json defaults to %APPDATA%/RustCut/ai.json. The key is read from it and never printed;
// error text is scrubbed of anything that looks like a key.
// After each file it prints a peak-level timeline (dB every 50 ms) so you can see where
// the hit is, and any cost header ElevenLabs sends. At the end it prints the account's
// credit counter. That counter updates late (often minutes), so "moved 0" doesn't mean the
// sounds were free: every generation is paid from the plan's credits.
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

const [, , soundsFile, outDir, aiArg] = process.argv;
if (!soundsFile || !outDir) {
  console.error("usage: node sfx.js <sounds.json> <out dir> [ai.json]");
  process.exit(2);
}
const aiJson = aiArg || path.join(process.env.APPDATA || "", "RustCut", "ai.json");
const key = JSON.parse(fs.readFileSync(aiJson, "utf8")).elevenlabs_key;
if (!key) { console.error("no ElevenLabs key in", aiJson); process.exit(1); }
const H = { "xi-api-key": key, "Content-Type": "application/json" };
const scrub = (t) => String(t).replace(/sk_[A-Za-z0-9]+/g, "[key]");

const sounds = JSON.parse(fs.readFileSync(soundsFile, "utf8"));

async function counter() {
  const r = await fetch("https://api.elevenlabs.io/v1/user/subscription", { headers: H });
  if (!r.ok) return null;
  const j = await r.json();
  return { used: j.character_count, limit: j.character_limit };
}

// Any response header that reports what the request cost (names vary by endpoint).
const costHeaders = (r) => [...r.headers].filter(([k]) => /cost|credit|character/i.test(k)).map(([k, v]) => `${k}: ${v}`);

function peaks(file) {
  // Peak level per 50 ms (2205 samples at 44.1 kHz). Needs ffmpeg on PATH.
  // ffmpeg prints the metadata on stderr.
  const r = spawnSync("ffmpeg", ["-hide_banner", "-i", file, "-af",
    "asetnsamples=2205,astats=metadata=1:reset=1,ametadata=print:key=lavfi.astats.Overall.Peak_level",
    "-f", "null", "-"], { encoding: "utf8" });
  return (r.stderr || "") + (r.stdout || "");
}

function summarise(log) {
  const t = [...log.matchAll(/pts_time:([0-9.]+)/g)].map((m) => +m[1]);
  const p = [...log.matchAll(/Peak_level=([-0-9.inf]+)/g)].map((m) => parseFloat(m[1]));
  const rows = t.map((x, i) => [x, p[i]]).filter((r) => Number.isFinite(r[1]));
  if (!rows.length) return "  (no level data)";
  // The hit = the first moment within 1 dB of the peak (a held plateau reports its start).
  const max = Math.max(...rows.map((r) => r[1]));
  const hit = rows.find((r) => r[1] >= max - 1);
  const line = rows.map(([x, v]) => `${x.toFixed(2)}:${Math.round(v)}`).join(" ");
  return `  hit at ${hit[0].toFixed(2)} s (peak ${Math.round(max)} dB)\n  ${line}`;
}

(async () => {
  fs.mkdirSync(outDir, { recursive: true });
  const before = await counter();
  for (const s of sounds) {
    const dest = path.join(outDir, s.file);
    if (fs.existsSync(dest)) { console.log("exists, skipped:", s.file); continue; }
    const r = await fetch("https://api.elevenlabs.io/v1/sound-generation", {
      method: "POST",
      headers: H,
      body: JSON.stringify({ text: s.text, duration_seconds: s.seconds, prompt_influence: s.influence ?? 0.6 }),
    });
    if (!r.ok) {
      console.error(s.file, "HTTP", r.status, scrub(await r.text()).slice(0, 300));
      process.exit(1);
    }
    fs.writeFileSync(dest, Buffer.from(await r.arrayBuffer()));
    const hdr = costHeaders(r);
    console.log("saved", s.file + (hdr.length ? "  (" + hdr.join(", ") + ")" : ""));
    console.log(summarise(peaks(dest)));
  }
  const after = await counter();
  if (after == null) { console.log("credit counter: unavailable"); return; }
  const moved = before == null ? "?" : after.used - before.used;
  console.log(`credit counter: ${after.used} of ${after.limit} used (moved ${moved} during this run).`);
  console.log("Note: ElevenLabs updates this counter late, so it can read 0 even though the sounds used plan credits.");
})();
