import type { ReactNode } from "react";
import { AbsoluteFill, Easing, interpolate, useCurrentFrame } from "remotion";
import { color, font, rise, window01 } from "./theme";

const clamp = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

const Stage = ({ children }: { children: ReactNode }) => (
  <AbsoluteFill
    style={{
      background: `radial-gradient(120% 90% at 22% 12%, #1b1c22 0%, ${color.ground} 62%)`,
      color: color.ink,
      fontFamily: font.display,
    }}
  >
    {children}
  </AbsoluteFill>
);

const Rise = ({ frame, delay, distance = 30, children }: { frame: number; delay: number; distance?: number; children: ReactNode }) => {
  const t = rise(frame, delay);
  return <div style={{ opacity: t, transform: `translateY(${(1 - t) * distance}px)` }}>{children}</div>;
};

const Spark = ({ width }: { width: number }) => (
  <svg width={width} height={(width * 16) / 34} viewBox="0 0 34 16" aria-hidden>
    <polyline
      points="1,12 5,8 9,11 13,6 17,10 21,4 25,9 29,5 33,8"
      fill="none"
      stroke={color.accent}
      strokeWidth={2}
      strokeLinejoin="round"
      strokeLinecap="round"
    />
  </svg>
);

/* Hook: a CPU chart draws in while the question lands. */

export const HOOK_FRAMES = 105;
const CHART_POINTS = 96;
const load = Array.from({ length: CHART_POINTS }, (_, i) => {
  const base = 0.3 + 0.06 * Math.sin(i * 0.45) + 0.04 * Math.sin(i * 1.3 + 1);
  const spike = 0.52 * Math.exp(-((i - 70) ** 2) / 30);
  return Math.min(0.95, base + spike);
});

export const Hook = () => {
  const frame = useCurrentFrame();
  const left = 0;
  const right = 1920;
  const base = 1010;
  const height = 400;
  const x = (i: number) => left + (i / (CHART_POINTS - 1)) * (right - left);
  const y = (v: number) => base - v * height;
  const line = load.map((v, i) => `${x(i)},${y(v)}`).join(" ");
  const area = `M${left},${base} L${line.split(" ").join(" L")} L${right},${base} Z`;
  const reveal = interpolate(frame, [4, 90], [0, right], clamp);
  const headIndex = (reveal / right) * (CHART_POINTS - 1);
  const lower = Math.floor(headIndex);
  const upper = Math.min(CHART_POINTS - 1, lower + 1);
  const headValue = load[lower] + (load[upper] - load[lower]) * (headIndex - lower);

  return (
    <Stage>
      <svg width={1920} height={1080} style={{ position: "absolute", inset: 0 }}>
        <defs>
          <clipPath id="hook-reveal">
            <rect x={0} y={0} width={reveal} height={1080} />
          </clipPath>
        </defs>
        {[0.25, 0.5, 0.75].map((v) => (
          <line key={v} x1={0} x2={1920} y1={y(v)} y2={y(v)} stroke={color.rule} strokeWidth={1.5} strokeDasharray="3 9" />
        ))}
        <g clipPath="url(#hook-reveal)">
          <path d={area} fill={color.cpuFill} fillOpacity={0.85} />
          <polyline points={line} fill="none" stroke={color.accent} strokeWidth={4} strokeLinejoin="round" />
        </g>
        {reveal > 10 && reveal < right - 4 ? (
          <g>
            <line x1={reveal} x2={reveal} y1={y(headValue) - 20} y2={base} stroke={color.ink} strokeOpacity={0.35} strokeWidth={2} />
            <circle cx={reveal} cy={y(headValue)} r={9} fill={color.accent} />
            <text x={reveal + 18} y={y(headValue) - 22} fill={color.ink} fontFamily={font.mono} fontSize={30} fontWeight={500}>
              CPU {Math.round(headValue * 100)}%
            </text>
          </g>
        ) : null}
      </svg>
      <div style={{ position: "absolute", left: 140, top: 130, fontWeight: 800, fontSize: 118, lineHeight: 1.04, letterSpacing: -3.5 }}>
        <Rise frame={frame} delay={6}>
          Your Mac feels slow.
        </Rise>
        <Rise frame={frame} delay={40}>
          <span style={{ color: color.accent }}>Which app is it?</span>
        </Rise>
      </div>
    </Stage>
  );
};

/* Title card. */

export const TITLE_FRAMES = 120;

export const Title = () => {
  const frame = useCurrentFrame();
  return (
    <Stage>
      <div style={{ position: "absolute", left: 140, top: 250, display: "flex", flexDirection: "column", gap: 26 }}>
        <Rise frame={frame} delay={4}>
          <div style={{ display: "flex", alignItems: "center", gap: 36 }}>
            <Spark width={150} />
            <div style={{ fontWeight: 800, fontSize: 176, letterSpacing: -6, lineHeight: 1 }}>Monitor GPUI</div>
          </div>
        </Rise>
        <Rise frame={frame} delay={20}>
          <div style={{ fontWeight: 600, fontSize: 58, lineHeight: 1.18, letterSpacing: -1, color: color.muted, maxWidth: 1500 }}>
            Shows what is using your Mac, in under{" "}
            <span style={{ fontFamily: font.mono, fontWeight: 500, color: color.accent, letterSpacing: -2 }}>2,000</span> lines
            of Rust you can read.
          </div>
        </Rise>
      </div>
      <div style={{ position: "absolute", left: 140, bottom: 110, opacity: rise(frame, 40) }}>
        <div style={{ fontFamily: font.mono, fontSize: 26, color: color.muted, letterSpacing: 1 }}>
          Version 0.1 · native macOS · built on GPUI, the UI framework behind Zed
        </div>
      </div>
    </Stage>
  );
};

/* Mechanism: one sample's path from the system to the screen. Coordinates match the newsroom diagram. */

export const MECHANISM_FRAMES = 205;

type Node = { x: number; y: number; w: number; title: string; sub: string; code: boolean; enter: number; lit?: [number, number] };

const nodes: Node[] = [
  { x: 30, y: 70, w: 160, title: "Sampling loop", sub: "ends with the window", code: false, enter: 10, lit: [188, 205] },
  { x: 200, y: 220, w: 190, title: "Collector::sample()", sub: "sysinfo, every process", code: true, enter: 16 },
  { x: 400, y: 70, w: 160, title: "accept()", sub: "60 samples per row", code: true, enter: 22, lit: [116, 128] },
  { x: 640, y: 70, w: 120, title: "render()", sub: "no frame loop", code: true, enter: 28, lit: [132, 144] },
  { x: 820, y: 70, w: 160, title: "uniform_list", sub: "~18 of ~740 rows", code: true, enter: 34, lit: [148, 162] },
];

type Point = [number, number];
const trips: { from: number; to: number; points: Point[] }[] = [
  { from: 70, to: 86, points: [[150, 134], [150, 252], [196, 252]] },
  { from: 100, to: 116, points: [[390, 252], [480, 252], [480, 138]] },
  { from: 124, to: 132, points: [[560, 102], [636, 102]] },
  { from: 140, to: 148, points: [[760, 102], [816, 102]] },
  { from: 160, to: 188, points: [[900, 70], [900, 38], [110, 38], [110, 66]] },
];

const along = (points: Point[], t: number): Point => {
  const lengths = points.slice(1).map((p, i) => Math.hypot(p[0] - points[i][0], p[1] - points[i][1]));
  let remaining = t * lengths.reduce((sum, length) => sum + length, 0);
  for (let i = 0; i < lengths.length; i++) {
    if (remaining <= lengths[i]) {
      const k = lengths[i] === 0 ? 0 : remaining / lengths[i];
      return [points[i][0] + (points[i + 1][0] - points[i][0]) * k, points[i][1] + (points[i + 1][1] - points[i][1]) * k];
    }
    remaining -= lengths[i];
  }
  return points[points.length - 1];
};

const lessons = [
  { at: 86, text: "Sampling runs off the UI thread" },
  { at: 116, text: "History stays at 60 samples" },
  { at: 132, text: "Redraws only after new data" },
  { at: 148, text: "Builds only the rows on screen" },
];

const Edge = ({ d, label, x, y, dashed = false, hot = false }: { d: string; label: string; x: number; y: number; dashed?: boolean; hot?: boolean }) => (
  <g>
    <path d={d} fill="none" stroke={hot ? color.accent : color.muted} strokeWidth={1.6} strokeDasharray={dashed ? "5 4" : undefined} markerEnd={hot ? "url(#m-hot)" : "url(#m)"} />
    <text x={x} y={y} fill={hot ? color.accent : color.muted} fontFamily={font.mono} fontSize={12} textAnchor={dashed ? "middle" : undefined}>
      {label}
    </text>
  </g>
);

export const Mechanism = () => {
  const frame = useCurrentFrame();
  const trip = trips.find((t) => frame >= t.from && frame <= t.to);
  const dot = trip ? along(trip.points, interpolate(frame, [trip.from, trip.to], [0, 1], { ...clamp, easing: Easing.inOut(Easing.quad) })) : null;
  const edgesIn = rise(frame, 38);

  return (
    <Stage>
      <div style={{ position: "absolute", left: 140, top: 96 }}>
        <Rise frame={frame} delay={2}>
          <div style={{ fontWeight: 800, fontSize: 80, letterSpacing: -2.5 }}>Built to teach GPUI.</div>
        </Rise>
        <Rise frame={frame} delay={10}>
          <div style={{ fontSize: 34, color: color.muted, marginTop: 10 }}>Follow one sample from your Mac to the screen.</div>
        </Rise>
      </div>

      <svg viewBox="0 0 1000 318" width={1640} height={521.6} style={{ position: "absolute", left: 140, top: 300 }}>
        <defs>
          <marker id="m" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
            <path d="M0,0 L10,5 L0,10 z" fill={color.muted} />
          </marker>
          <marker id="m-hot" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
            <path d="M0,0 L10,5 L0,10 z" fill={color.accent} />
          </marker>
        </defs>

        <g opacity={edgesIn}>
          <Edge d="M 900 70 V 38 H 110 V 66" label="timer: 0.5, 1, 2 or 5 s, then repeat" x={505} y={30} dashed />
          <Edge d="M 150 134 V 252 H 196" label="spawn" x={158} y={206} hot />
          <Edge d="M 390 252 H 480 V 138" label="Snapshot" x={488} y={206} hot />
          <Edge d="M 560 102 H 636" label="notify()" x={571} y={93} />
          <Edge d="M 760 102 H 816" label="builds" x={769} y={93} />
          <text x={30} y={166} fill={color.muted} fontSize={11.5} fontWeight={600} letterSpacing={1.2}>
            UI THREAD
          </text>
          <line x1={20} x2={990} y1={180} y2={180} stroke={color.muted} strokeOpacity={0.45} strokeDasharray="2 5" />
          <text x={30} y={306} fill={color.muted} fontSize={11.5} fontWeight={600} letterSpacing={1.2}>
            BACKGROUND EXECUTOR
          </text>
        </g>

        {nodes.map((node) => {
          const shown = rise(frame, node.enter);
          const hot = node.lit === undefined;
          const lit = node.lit ? window01(frame, node.lit[0], node.lit[1] + 14, 5) : 0;
          const cx = node.x + node.w / 2;
          return (
            <g key={node.title} opacity={shown} transform={`translate(0 ${(1 - shown) * 12})`}>
              <rect x={node.x} y={node.y} width={node.w} height={64} rx={6} fill={color.surface} stroke={hot ? color.accent : color.muted} strokeWidth={hot ? 2 : 1.25} />
              <rect x={node.x} y={node.y} width={node.w} height={64} rx={6} fill={color.accent} fillOpacity={lit * 0.12} stroke={color.accent} strokeOpacity={lit} strokeWidth={2} />
              <text x={cx} y={node.y + 28} textAnchor="middle" fill={color.ink} fontFamily={node.code ? font.mono : font.display} fontWeight={node.code ? 500 : 600} fontSize={node.code ? 13.5 : 15}>
                {node.title}
              </text>
              <text x={cx} y={node.y + 49} textAnchor="middle" fill={color.muted} fontFamily={font.mono} fontSize={12}>
                {node.sub}
              </text>
            </g>
          );
        })}

        {dot ? <circle cx={dot[0]} cy={dot[1]} r={6} fill={color.accent} style={{ filter: `drop-shadow(0 0 6px ${color.accent})` }} /> : null}
      </svg>

      <div style={{ position: "absolute", left: 140, top: 850, display: "grid", gridTemplateColumns: "max-content max-content", gap: 14 }}>
        {lessons.map((lesson) => {
          const t = rise(frame, lesson.at, 16);
          return (
            <div
              key={lesson.text}
              style={{
                opacity: t,
                transform: `translateY(${(1 - t) * 16}px)`,
                display: "flex",
                alignItems: "center",
                gap: 12,
                padding: "12px 20px",
                borderRadius: 999,
                border: `2px solid ${color.accent}88`,
                background: `${color.accent}14`,
                fontSize: 24,
                fontWeight: 600,
              }}
            >
              <div style={{ width: 10, height: 10, borderRadius: 5, background: color.accent }} />
              {lesson.text}
            </div>
          );
        })}
      </div>
    </Stage>
  );
};

/* Efficiency: the one recorded idle run against its budget. */

export const EFFICIENCY_FRAMES = 140;

const meters = [
  { name: "CPU, one core", value: 4.47, digits: 2, unit: "%", budget: "budget 5%", share: 4.47 / 5, fill: color.accent, delay: 22 },
  { name: "Resident memory, peak", value: 137.81, digits: 2, unit: " MiB", budget: "budget 512 MiB", share: 137.81 / 512, fill: color.mem, delay: 34 },
];

export const Efficiency = () => {
  const frame = useCurrentFrame();
  return (
    <Stage>
      <div style={{ position: "absolute", left: 140, top: 110, width: 1640 }}>
        <Rise frame={frame} delay={2}>
          <div style={{ fontWeight: 800, fontSize: 80, letterSpacing: -2.5, lineHeight: 1.05 }}>Watching your Mac should not slow it down.</div>
        </Rise>
        <div style={{ display: "flex", flexDirection: "column", gap: 70, marginTop: 90 }}>
          {meters.map((meter) => {
            const t = interpolate(frame, [meter.delay, meter.delay + 40], [0, 1], { ...clamp, easing: Easing.out(Easing.cubic) });
            return (
              <div key={meter.name} style={{ opacity: rise(frame, meter.delay - 6) }}>
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "baseline" }}>
                  <div style={{ fontSize: 36, fontWeight: 600 }}>{meter.name}</div>
                  <div style={{ fontFamily: font.mono, fontSize: 72, fontWeight: 500, fontVariantNumeric: "tabular-nums" }}>
                    {(meter.value * t).toFixed(meter.digits)}
                    <span style={{ fontSize: 40, color: color.muted }}>{meter.unit}</span>
                  </div>
                </div>
                <div style={{ position: "relative", height: 26, borderRadius: 6, background: color.raised, marginTop: 14 }}>
                  <div style={{ position: "absolute", left: 0, top: 0, bottom: 0, width: `${meter.share * t * 100}%`, borderRadius: 6, background: meter.fill }} />
                </div>
                <div style={{ fontFamily: font.mono, fontSize: 24, color: color.muted, marginTop: 12, textAlign: "right" }}>{meter.budget}</div>
              </div>
            );
          })}
        </div>
      </div>
      <div style={{ position: "absolute", left: 140, bottom: 90, fontFamily: font.mono, fontSize: 22, color: color.muted, opacity: rise(frame, 60) }}>
        One 30-second idle run of the optimized build · 12-core Apple Silicon Mac · about 740 processes · Sep 23, 2026
      </div>
    </Stage>
  );
};

/* Get started, then the end card. */

export const GET_STARTED_FRAMES = 200;

const commands = [
  { text: "mise trust", from: 18 },
  { text: "mise install", from: 40 },
  { text: "mise run run", from: 64 },
];

export const GetStarted = () => {
  const frame = useCurrentFrame();
  const terminalShown = window01(frame, 0, 112, 12);
  const endCard = rise(frame, 110, 26);

  return (
    <Stage>
      <div style={{ position: "absolute", inset: 0, opacity: terminalShown }}>
        <div style={{ position: "absolute", left: 140, top: 150 }}>
          <Rise frame={frame} delay={2}>
            <div style={{ fontWeight: 800, fontSize: 80, letterSpacing: -2.5 }}>Run it in three commands.</div>
          </Rise>
          <Rise frame={frame} delay={8}>
            <div style={{ fontSize: 34, color: color.muted, marginTop: 10 }}>macOS, Apple's command-line tools, and Mise. No account or API key.</div>
          </Rise>
        </div>
        <div
          style={{
            position: "absolute",
            left: 140,
            top: 440,
            width: 1100,
            borderRadius: 16,
            border: `1.5px solid ${color.rule}`,
            background: "#0d0e11",
            boxShadow: "0 40px 90px -40px rgba(0,0,0,0.9)",
            opacity: rise(frame, 6),
          }}
        >
          <div style={{ display: "flex", gap: 12, padding: "18px 22px", borderBottom: `1.5px solid ${color.rule}` }}>
            {["#ff5f57", "#febc2e", "#28c840"].map((fill) => (
              <div key={fill} style={{ width: 16, height: 16, borderRadius: 8, background: fill }} />
            ))}
          </div>
          <div style={{ padding: "30px 36px 36px", fontFamily: font.mono, fontSize: 44, lineHeight: 1.6 }}>
            {commands.map((command, i) => {
              const typed = Math.floor(interpolate(frame, [command.from, command.from + command.text.length * 1.4], [0, command.text.length], clamp));
              const active = frame >= command.from && (i === commands.length - 1 || frame < commands[i + 1].from);
              const cursorOn = active && Math.floor(frame / 8) % 2 === 0;
              return (
                <div key={command.text} style={{ opacity: frame >= command.from - 2 ? 1 : 0 }}>
                  <span style={{ color: color.accent }}>$ </span>
                  {command.text.slice(0, typed)}
                  <span style={{ opacity: cursorOn ? 1 : 0, color: color.muted }}>▌</span>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      <div style={{ position: "absolute", left: 140, top: 300, opacity: endCard, transform: `translateY(${(1 - endCard) * 30}px)` }}>
        <div style={{ display: "flex", alignItems: "center", gap: 36 }}>
          <Spark width={140} />
          <div style={{ fontWeight: 800, fontSize: 160, letterSpacing: -5.5, lineHeight: 1 }}>Monitor GPUI</div>
        </div>
        <div style={{ fontSize: 50, fontWeight: 600, color: color.muted, marginTop: 30 }}>A native Mac activity monitor you can read end to end.</div>
        <div style={{ fontFamily: font.mono, fontSize: 46, fontWeight: 500, color: color.accent, marginTop: 56 }}>github.com/fpcMotif/monitor-gpui</div>
      </div>
      <div style={{ position: "absolute", left: 140, bottom: 80, fontFamily: font.mono, fontSize: 21, color: color.muted, opacity: endCard }}>
        App screens use fixture data. Performance figures come from one idle run.
      </div>
    </Stage>
  );
};
