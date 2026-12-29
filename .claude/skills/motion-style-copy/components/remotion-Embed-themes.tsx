import React from "react";
import { AbsoluteFill, interpolate, useCurrentFrame, Easing, continueRender, delayRender } from "remotion";
import { CARDS, CARD_W, CARD_H, f } from "./layout";

// Load the same faces HyperFrames uses (Inter, JetBrains Mono).
const fontHandle = typeof document !== "undefined" ? delayRender("fonts") : 0;
if (typeof document !== "undefined") {
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = "https://fonts.googleapis.com/css2?family=Inter:wght@400;700&family=Montserrat:wght@500;700&family=Outfit:wght@500;700&family=Open+Sans:wght@500;700&family=Playfair+Display:wght@700&family=JetBrains+Mono:wght@400&display=block";
  document.head.appendChild(link);
  link.onload = () => {
    Promise.all([
      document.fonts.load("400 30px Inter"),
      document.fonts.load("700 34px Inter"),
      document.fonts.load("500 30px Montserrat"),
      document.fonts.load("700 40px Montserrat"),
      document.fonts.load("500 30px Outfit"),
      document.fonts.load("700 40px Outfit"),
      document.fonts.load("500 30px 'Open Sans'"),
      document.fonts.load("700 40px 'Playfair Display'"),
      document.fonts.load("400 28px 'JetBrains Mono'"),
    ]).then(() => continueRender(fontHandle));
  };
}

const INK = "#1F1B24";
const PINK = "#E8458B";
const DIGITS = "0123456789";

// Deterministic scramble: a digit that changes every 2 frames until it settles.
const scramble = (target: string, progress: number, frame: number, seed: number) => {
  const settled = Math.floor(progress * target.length);
  return target
    .split("")
    .map((ch, i) => {
      if (i < settled) return ch;
      if (i > settled + 3) return " ";
      if (ch === " " || ch === "." || ch === "-" || ch === "…") return ch;
      const n = (Math.floor(frame / 2) * 7 + i * 13 + seed * 31) % 10;
      return DIGITS[n];
    })
    .join("");
};

export type EmbedProps = { offsetX?: number; offsetY?: number; scale?: number; dark?: boolean; theme?: "light" | "dark" | "amber" | "ember" };

// v4: navy glass cards with cyan edges (style reference), same layout and timing.
const LIGHT = { cardBg: "#FFFFFF", border: "2px solid #D8D2C8", radius: 10, shadow: "0 12px 24px rgba(31,27,36,0.18)", font: "Inter", weight: 400, text: INK, band: PINK, nums: "#5E6B7A", label: INK, labelSoft: "#5E6B7A", line: INK };
// v5: Amber Line — dark slate cards, cream text, amber reading band and numbers.
const AMBER = { cardBg: "linear-gradient(180deg, #1b2534 0%, #111a27 100%)", border: "2px solid rgba(243,230,208,0.42)", radius: 16, shadow: "0 16px 34px rgba(0,0,0,0.6)", font: "Outfit", weight: 500, text: "#F3E6D0", band: "#F5A65B", nums: "#F5A65B", label: "#F3E6D0", labelSoft: "#B8AD9C", line: "#F5A65B" };
const DARK = { cardBg: "linear-gradient(180deg, #1d3a57 0%, #0c2239 100%)", border: "2px solid rgba(74,179,240,0.85)", radius: 16, shadow: "0 0 28px rgba(74,179,240,0.22), 0 18px 36px rgba(0,0,0,0.55)", font: "Montserrat", weight: 500, text: "#E6F0FA", band: "#4AB3F0", nums: "#7CC4F0", label: "#FFFFFF", labelSoft: "#B9CDE0", line: "#4AB3F0" };

// v6: Ember Paper — cream paper cards with orange edges, dark brown text, orange band and numbers.
const EMBER = { cardBg: "linear-gradient(180deg, #fffdf8 0%, #fbf3e7 100%)", border: "2px solid rgba(255,93,0,0.75)", radius: 16, shadow: "0 10px 26px rgba(140,70,20,0.16)", font: "Open Sans", weight: 500, text: "#2B1F15", band: "#FF5D00", nums: "#DB4C00", label: "#2B1F15", labelSoft: "#7A6A5A", line: "#FF5D00" };

export const Embed: React.FC<EmbedProps> = ({ offsetX = 0, offsetY = 0, scale = 1, dark = false, theme }) => {
  const frame = useCurrentFrame();
  const T = theme === "ember" ? EMBER : theme === "amber" ? AMBER : theme === "dark" || dark ? DARK : LIGHT;
  const titleFont = theme === "ember" ? "Playfair Display" : theme === "amber" ? "Outfit" : dark ? "Montserrat" : "Inter";
  const labelIn = f(20.5);
  const labelOut = f(24.0);
  return (
    <AbsoluteFill style={{ backgroundColor: "transparent" }}>
      {/* v2 places the desk right of her square: the same layout, moved and scaled */}
      <div style={{ position: "absolute", left: 0, top: 0, width: 1920, height: 1080, transformOrigin: "0 0", transform: `translate(${offsetX}px, ${offsetY}px) scale(${scale})` }}>
      {CARDS.map((c, i) => {
        const s = f(19.55) + i * 8; // "Each chunk" (19.57), one card every 8 frames
        const scan = interpolate(frame, [s, s + 12], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.inOut(Easing.sin) });
        const typed = interpolate(frame, [s + 6, s + 22], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
        const scanOpacity = scan > 0 && scan < 1 ? 1 : 0;
        // the words dim slightly while they're read, then come back
        const textOpacity = interpolate(frame, [s, s + 6, s + 14, s + 22], [1, 0.45, 0.45, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
        return (
          <div
            key={i}
            style={{
              position: "absolute",
              left: c.left,
              top: c.top,
              width: CARD_W,
              height: CARD_H,
              background: T.cardBg,
              border: T.border,
              borderRadius: T.radius,
              boxShadow: T.shadow,
              padding: "26px 28px",
              boxSizing: "border-box",
              overflow: "hidden",
            }}
          >
            <div style={{ fontFamily: T.font, fontWeight: T.weight, fontSize: 30, lineHeight: 1.3, color: T.text, opacity: textOpacity }}>{c.text}</div>
            {/* the reading line sweeps down the words */}
            <div
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                top: 14 + scan * 140,
                height: 46,
                background: T.band,
                opacity: scanOpacity * 0.22,
              }}
            />
            <div
              style={{
                position: "absolute",
                left: 28,
                bottom: 24,
                fontFamily: "'JetBrains Mono'",
                fontSize: 28,
                color: T.nums,
                whiteSpace: "pre",
              }}
            >
              {typed > 0 ? scramble(c.nums, typed, frame, i) : ""}
            </div>
          </div>
        );
      })}
      {/* "embedding" (20.54): the label, with a leader line up to the middle card's numbers */}
      {(() => {
        const a = interpolate(frame, [labelIn, labelIn + 8, labelOut, labelOut + 8], [0, 1, 1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
        const line = interpolate(frame, [labelIn, labelIn + 10], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.out(Easing.cubic) });
        return (
          <>
            <div style={{ position: "absolute", left: 958, top: 808, width: 4, height: 92 * line, background: T.line, opacity: a, transformOrigin: "top" }} />
            <div
              style={{
                position: "absolute",
                left: 960,
                top: 905,
                transform: `translateX(-50%) translateY(${(1 - a) * 12}px)`,
                fontFamily: titleFont,
                fontWeight: 700,
                fontSize: 40,
                color: T.label,
                opacity: a,
                whiteSpace: "nowrap",
              }}
            >
              Embedding <span style={{ fontWeight: 400, color: T.labelSoft }}>= the chunk's meaning as numbers</span>
            </div>
          </>
        );
      })()}
      </div>
    </AbsoluteFill>
  );
};
