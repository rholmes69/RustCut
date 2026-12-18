//! Suggests the best-fit HeyGen motion prompt for a clip (free, offline): the song's
//! tempo and the section and loudness under the clip pick how big the movement is, and
//! the lyric words under it pick the genre. The result indexes `heygen::motion_prompts`.

use crate::ai::{heygen, lipsync};
use crate::model::{Id, Project, TrackKind};

/// How big each prompt's movement is (1 small, 2 medium, 3 big), in the order of
/// `heygen::MOTION_PROMPTS` and `MALE_MOTION_PROMPTS` (both lists share this order).
const INTENSITY: [[u8; 5]; 5] = [
    [2, 1, 3, 1, 2], // Ballad
    [1, 2, 1, 3, 2], // Slow jam
    [2, 3, 2, 1, 1], // Neo-soul
    [2, 3, 3, 2, 3], // Up-tempo
    [2, 3, 3, 2, 3], // Gospel / power
];

/// Lyric words that point to each genre, in the same order.
const WORDS: [&[&str]; 5] = [
    &["heart", "cry", "tears", "miss", "lonely", "goodbye", "forever", "pain", "hurt", "remember", "always", "mind", "alone", "broken"],
    &["tonight", "body", "touch", "baby", "slow", "bed", "desire", "kiss", "skin", "lips", "close", "midnight", "want", "feel"],
    &["vibe", "soul", "groove", "sun", "easy", "mellow", "smoke", "rain", "flow", "peace", "morning", "coffee"],
    &["dance", "party", "club", "champagne", "money", "floor", "pop", "bottle", "lit", "hands", "move", "shake", "celebrate", "vip"],
    &["lord", "pray", "faith", "rise", "free", "heaven", "grace", "glory", "higher", "believe", "light", "mountain", "praise"],
];

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub genre: usize,
    pub prompt: usize,
    /// Why, in a line, for the window.
    pub reason: String,
}

/// What the suggestion is based on, gathered from the project (kept separate so the
/// choice itself is pure and testable).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signals {
    pub bpm: Option<f64>,
    /// intro, verse, chorus, bridge, break or outro.
    pub section: Option<String>,
    /// 0..1, relative to the song's loudest section.
    pub energy: Option<f32>,
    pub lyrics: String,
}

/// The signals for `clip` over the timeline span `(a, b)`: the audio HeyGen gets, which
/// may run past a short cut.
pub fn signals(project: &Project, clip: Id, (a, b): (f64, f64)) -> Signals {
    let mut lines: Vec<(f64, String)> = project
        .tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Text)
        .flat_map(|t| t.clips.iter())
        .filter(|c| c.end().min(b) - c.start.max(a) > 0.3)
        .filter_map(|c| Some((c.start, c.text()?.content.replace('\n', " "))))
        .collect();
    lines.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut s = Signals { lyrics: lines.into_iter().map(|l| l.1).collect::<Vec<_>>().join(" / "), ..Default::default() };
    let song = lipsync::find_voice(project, clip).and_then(|id| project.clip(id));
    if let Some((song, m)) = song.and_then(|c| Some((c, project.music.get(&c.media_id()?)?))) {
        s.bpm = (m.bpm > 0.0).then_some(m.bpm);
        // The section under the middle of the shot itself.
        let mid = project.clip(clip).map_or((a + b) / 2.0, |c| (c.start + c.end()) / 2.0);
        if let Some(sec) = m.section_at(song.source_time(mid)) {
            s.section = Some(sec.label.clone());
            s.energy = Some(sec.energy);
        }
    }
    s
}

pub fn suggest(project: &Project, clip: Id, span: (f64, f64)) -> Suggestion {
    choose(&signals(project, clip, span))
}

/// How big the movement should be for the section under the clip: 1 small, 2 medium, 3 big.
pub fn target_intensity(s: &Signals) -> u8 {
    let loud = s.energy.unwrap_or(0.6);
    match s.section.as_deref() {
        Some("chorus") => if loud >= 0.7 { 3 } else { 2 },
        Some("intro") | Some("outro") | Some("break") => 1,
        Some("bridge") => 2,
        Some(_) => if loud >= 0.8 { 2 } else { 1 },
        None => 2,
    }
}

pub fn choose(s: &Signals) -> Suggestion {
    let text = s.lyrics.to_lowercase();
    let words: Vec<&str> = text.split(|ch: char| !ch.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut score = [0.0f64; 5];
    let mut hits: Vec<Vec<&str>> = vec![Vec::new(); 5];
    for (g, list) in WORDS.iter().enumerate() {
        for w in &words {
            if list.contains(w) && !hits[g].contains(w) {
                score[g] += 1.0;
                hits[g].push(w);
            }
        }
    }
    let loud = s.energy.unwrap_or(0.6);
    let chorus = s.section.as_deref() == Some("chorus");
    // Tempo sets the base genre: slow songs are ballads or slow jams, fast ones up-tempo.
    if let Some(bpm) = s.bpm {
        // Half-time feel: a 140+ BPM reading on an R&B song is usually 70 felt.
        let felt = if bpm >= 135.0 && score[3] == 0.0 { bpm / 2.0 } else { bpm };
        match felt {
            x if x < 72.0 => { score[0] += 1.5; score[1] += 0.8; score[4] += 0.5 }
            x if x < 92.0 => { score[1] += 1.5; score[2] += 1.0; score[0] += 0.5 }
            x if x < 108.0 => { score[2] += 1.2; score[3] += 0.8 }
            _ => { score[3] += 1.8 }
        }
        // A loud chorus on a slow song is a big, gospel-style moment.
        if chorus && loud >= 0.85 && felt < 92.0 {
            score[4] += 1.2;
        }
    } else {
        score[1] += 0.5; // no tempo: the safe R&B default
    }
    let genre = (0..5).max_by(|&a, &b| score[a].total_cmp(&score[b]).then(b.cmp(&a))).unwrap_or(0);

    // How big the movement should be: the section and its loudness.
    let target = target_intensity(s);
    let mut prompt = (0..5).min_by_key(|&i| (INTENSITY[genre][i].abs_diff(target), i)).unwrap_or(0);
    // A lyric about the heart gets the hand-on-heart prompt when it fits the size.
    if words.contains(&"heart") {
        let heart = if genre == 0 { Some(2) } else if genre == 4 { Some(3) } else { None };
        if let Some(h) = heart.filter(|&h| INTENSITY[genre][h].abs_diff(target) <= 1) {
            prompt = h;
        }
    }

    let mut why = Vec::new();
    if let Some(b) = s.bpm {
        why.push(format!("{b:.0} BPM"));
    }
    if let Some(sec) = &s.section {
        why.push(format!("{sec}{}", match s.energy { Some(e) if e >= 0.8 => " (loud)", Some(e) if e < 0.5 => " (quiet)", _ => "" }));
    }
    if !hits[genre].is_empty() {
        why.push(format!("lyrics: {}", hits[genre].iter().take(4).copied().collect::<Vec<_>>().join(", ")));
    }
    if why.is_empty() {
        why.push("no beat analysis or lyrics under this shot".into());
    }
    let size = ["", "small", "medium", "big"][INTENSITY[genre][prompt] as usize];
    Suggestion {
        genre,
        prompt,
        reason: format!("{} → {}, {size} movement", why.join(" · "), heygen::MOTION_PROMPTS[genre].0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(bpm: f64, section: &str, energy: f32, lyrics: &str) -> Signals {
        Signals { bpm: Some(bpm), section: Some(section.into()), energy: Some(energy), lyrics: lyrics.into() }
    }

    #[test]
    fn genre_lists_line_up() {
        for male in [false, true] {
            let sets = heygen::motion_prompts(male);
            assert_eq!(sets.len(), INTENSITY.len());
            assert_eq!(sets.len(), WORDS.len());
        }
        assert_eq!(heygen::MOTION_PROMPTS.iter().map(|g| g.0).collect::<Vec<_>>(), heygen::MALE_MOTION_PROMPTS.iter().map(|g| g.0).collect::<Vec<_>>());
    }

    #[test]
    fn slow_quiet_verse_is_a_calm_ballad() {
        let s = choose(&sig(64.0, "verse", 0.4, "I still miss you, the tears won't stop"));
        assert_eq!(s.genre, 0);
        assert_eq!(INTENSITY[0][s.prompt], 1);
        assert!(s.reason.contains("64 BPM") && s.reason.contains("miss"), "{}", s.reason);
    }

    #[test]
    fn party_chorus_is_big_up_tempo() {
        let s = choose(&sig(118.0, "chorus", 0.95, "Champagne dreams on the dance floor"));
        assert_eq!(s.genre, 3);
        assert_eq!(INTENSITY[3][s.prompt], 3);
    }

    #[test]
    fn loud_slow_chorus_goes_gospel_and_heart_prompt() {
        let s = choose(&sig(68.0, "chorus", 0.95, "Lord, lift me higher, my heart is free"));
        assert_eq!(s.genre, 4);
        assert_eq!(s.prompt, 3);
    }

    #[test]
    fn sultry_mid_tempo_is_a_slow_jam_and_double_time_halves() {
        assert_eq!(choose(&sig(84.0, "verse", 0.6, "Baby, tonight your body close")).genre, 1);
        assert_eq!(choose(&sig(150.0, "verse", 0.6, "baby tonight")).genre, 1);
    }

    #[test]
    fn nothing_known_still_picks_something() {
        let s = choose(&Signals::default());
        assert_eq!(s.genre, 1);
        assert!(s.prompt < 5 && s.reason.contains("no beat analysis"));
    }

    /// `MS_PROJECT=<.rcproj>`: prints the suggestion for every main-track clip.
    #[test]
    #[ignore]
    fn suggest_live() {
        let path = std::env::var("MS_PROJECT").expect("MS_PROJECT");
        let p = Project::load(std::path::Path::new(&path)).unwrap();
        let main = p.tracks.iter().rev().find(|t| t.kind == crate::model::TrackKind::Video).unwrap();
        for c in &main.clips {
            let s = suggest(&p, c.id, (c.start, c.start + c.duration.max(10.0)));
            println!("{:7.2}  {} #{}  {}", c.start, heygen::MOTION_PROMPTS[s.genre].0, s.prompt + 1, s.reason);
        }
    }
}
