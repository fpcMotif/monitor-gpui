import { loadFont as loadDisplay } from "@remotion/google-fonts/SchibstedGrotesk";
import { loadFont as loadMono } from "@remotion/google-fonts/JetBrainsMono";
import { loadFont as loadSerif } from "@remotion/google-fonts/Newsreader";
import { interpolate, spring } from "remotion";

const displayFamily = loadDisplay("normal", {
  weights: ["500", "600", "700", "800"],
  subsets: ["latin"],
}).fontFamily;
const monoFamily = loadMono("normal", { weights: ["400", "500"], subsets: ["latin"] }).fontFamily;
const serifFamily = loadSerif("italic", { weights: ["400"], subsets: ["latin"] }).fontFamily;

// System fallbacks cover glyphs the web fonts lack, such as the Command key.
export const font = {
  display: `${displayFamily}, -apple-system, "Helvetica Neue", sans-serif`,
  mono: `${monoFamily}, "SF Mono", Menlo, monospace`,
  serif: `${serifFamily}, Georgia, serif`,
};

// Sampled from the app's dark theme and the newsroom page.
export const color = {
  ground: "#121317",
  surface: "#1b1c21",
  raised: "#24252b",
  ink: "#e8e8ed",
  muted: "#a3a5b1",
  rule: "#2d2f37",
  accent: "#e3ac4b",
  cpuFill: "#b0822f",
  mem: "#cf92b1",
};

export const FPS = 30;

// 0 → 1 without overshoot, starting at `delay` frames.
export const rise = (frame: number, delay = 0, durationInFrames = 22) =>
  spring({ frame: frame - delay, fps: FPS, durationInFrames, config: { damping: 200 } });

// Visible between `start` and `end`, with short fades at both edges.
export const window01 = (frame: number, start: number, end: number, fade = 8) =>
  interpolate(frame, [start, start + fade, end - fade, end], [0, 1, 1, 0], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
