import { Canvas, Path2D, token } from "nsh";

const GLYPHS = {
  "app-window": ["M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z", "M10 4v4", "M2 8h20", "M6 4v4"],
  "chevron-down": ["m6 9 6 6 6-6"],
  "chevron-up": ["m18 15-6-6-6 6"],
  "clock-3": ["M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0", "M12 6v6h4"],
  gauge: ["m12 14 4-4", "M3.34 19a10 10 0 1 1 17.32 0"],
  pause: [
    "M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z",
    "M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z",
  ],
  play: ["M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"],
  search: ["m21 21-4.34-4.34", "M3 11a8 8 0 1 0 16 0a8 8 0 1 0-16 0"],
  terminal: ["M12 19h8", "m4 17 6-6-6-6"],
} as const;

export type Glyph = keyof typeof GLYPHS;

const PATHS = Object.fromEntries(
  Object.entries(GLYPHS).map(([name, parts]) => [name, parts.map((d) => new Path2D(d))]),
) as Record<Glyph, Path2D[]>;

export function Icon(props: { glyph: Glyph; size: number; tint: "foreground" | "faint" | "muted-foreground" }) {
  return (
    <Canvas
      style={{ width: props.size, height: props.size }}
      draw={(cx) => {
        const scale = props.size / 24;
        cx.scale(scale, scale);
        cx.lineWidth = 2;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        cx.strokeStyle = token(props.tint);
        for (const path of PATHS[props.glyph]) cx.stroke(path);
      }}
    />
  );
}
