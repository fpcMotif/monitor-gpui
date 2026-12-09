import { AbsoluteFill, Easing, Img, interpolate, staticFile, useCurrentFrame } from "remotion";
import { color, font, rise, window01 } from "./theme";

// Captured frames are 2x renders of the 1000 × 680 pt window.
const IMAGE_W = 2000;
const IMAGE_H = 1360;
const VIEW_H = 860;
const SCALE = VIEW_H / IMAGE_H;
const VIEW_W = IMAGE_W * SCALE;
const VIEW_LEFT = 1920 - 90 - VIEW_W;
const VIEW_TOP = 94;

type Box = { x: number; y: number; w: number; h: number };
type Camera = { scale: number; x: number; y: number };
type Step = {
  image: string;
  start: number;
  keycap?: string;
  title: string;
  body?: string;
  focus: Box[];
  camera?: Camera;
};

// Focus boxes are in captured-image pixels, read from the frames in artifacts/launch-frames.
const steps: Step[] = [
  {
    image: "processes.png",
    start: 0,
    title: "Every process, with its own history.",
    body: "Live CPU, memory, disk, and network charts sit above the list.",
    focus: [{ x: 0, y: 76, w: 2000, h: 162 }],
  },
  {
    image: "apps.png",
    start: 140,
    keycap: "⌘2",
    title: "Helpers fold into the app that owns them.",
    body: "Atlas 35.0% and Atlas Helper 15.0% become one Atlas row at 50.0%.",
    focus: [{ x: 8, y: 292, w: 1984, h: 56 }],
  },
  {
    image: "app-detail.png",
    start: 270,
    keycap: "Click",
    title: "Open an app to see its processes.",
    focus: [{ x: 1366, y: 972, w: 628, h: 96 }],
    camera: { scale: 1.2, x: 1, y: 1 },
  },
  {
    image: "search-atlas.png",
    start: 370,
    keycap: "⌘F",
    title: "Search by name, PID, or user.",
    focus: [{ x: 1460, y: 12, w: 520, h: 50 }],
  },
  {
    image: "process-detail.png",
    start: 460,
    keycap: "Click",
    title: "Every row opens its parent, app, and history.",
    focus: [{ x: 8, y: 980, w: 540, h: 282 }],
    camera: { scale: 1.2, x: 0, y: 1 },
  },
  {
    image: "paused.png",
    start: 560,
    keycap: "Space",
    title: "Freeze the list while you read it.",
    focus: [
      { x: 434, y: 12, w: 158, h: 50 },
      { x: 1056, y: 1308, w: 100, h: 44 },
    ],
  },
];

export const APP_DEMO_FRAMES = 650;

const WIDE: Camera = { scale: 1, x: 0.5, y: 0.5 };
const ease = Easing.bezier(0.33, 0, 0.2, 1);
const clamp = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

const endOf = (i: number) => steps[i + 1]?.start ?? APP_DEMO_FRAMES;

const stepAt = (frame: number) => {
  let current = 0;
  steps.forEach((step, i) => {
    if (step.start <= frame) current = i;
  });
  return current;
};

const cameraAt = (frame: number): Camera => {
  const i = stepAt(frame);
  const from = steps[i - 1]?.camera ?? WIDE;
  const to = steps[i].camera ?? WIDE;
  const t = interpolate(frame, [steps[i].start, steps[i].start + 22], [0, 1], { ...clamp, easing: ease });
  return {
    scale: from.scale + (to.scale - from.scale) * t,
    x: from.x + (to.x - from.x) * t,
    y: from.y + (to.y - from.y) * t,
  };
};

const Keycap = ({ label, frame, start }: { label: string; frame: number; start: number }) => {
  const press = interpolate(frame, [start + 6, start + 10, start + 16], [0, 4, 0], clamp);
  return (
    <div
      style={{
        alignSelf: "flex-start",
        padding: "8px 20px",
        borderRadius: 12,
        border: `2px solid ${color.rule}`,
        borderBottomWidth: 6 - press,
        marginTop: press,
        background: color.raised,
        fontFamily: font.display,
        fontWeight: 600,
        fontSize: 30,
        color: color.ink,
      }}
    >
      {label}
    </div>
  );
};

const Caption = ({ step, end, frame }: { step: Step; end: number; frame: number }) => {
  const shown = window01(frame, step.start + 2, end, 8);
  const lift = rise(frame, step.start + 2, 20);
  return (
    <div
      style={{
        position: "absolute",
        left: 110,
        top: 0,
        bottom: 0,
        width: VIEW_LEFT - 110 - 56,
        display: "flex",
        flexDirection: "column",
        justifyContent: "center",
        gap: 24,
        opacity: shown,
        transform: `translateY(${(1 - lift) * 26}px)`,
      }}
    >
      {step.keycap ? <Keycap label={step.keycap} frame={frame} start={step.start} /> : null}
      <div style={{ fontFamily: font.display, fontWeight: 700, fontSize: 52, lineHeight: 1.08, letterSpacing: -1 }}>
        {step.title}
      </div>
      {step.body ? (
        <div style={{ fontFamily: font.display, fontSize: 26, lineHeight: 1.35, color: color.muted }}>{step.body}</div>
      ) : null}
    </div>
  );
};

const Focus = ({ box, frame, start, end }: { box: Box; frame: number; start: number; end: number }) => {
  const shown = window01(frame, start, end, 8);
  const settle = interpolate(frame, [start, start + 12], [1.05, 1], { ...clamp, easing: ease });
  return (
    <div
      style={{
        position: "absolute",
        left: box.x - 8,
        top: box.y - 8,
        width: box.w + 16,
        height: box.h + 16,
        border: `5px solid ${color.accent}`,
        borderRadius: 18,
        boxShadow: `0 0 48px ${color.accent}66`,
        opacity: shown,
        transform: `scale(${settle})`,
      }}
    />
  );
};

// The headless capture omits the window controls, which sit in the toolbar's empty left edge.
const TrafficLights = () => (
  <div style={{ position: "absolute", left: 34, top: 26, display: "flex", gap: 16 }}>
    {["#ff5f57", "#febc2e", "#28c840"].map((fill) => (
      <div key={fill} style={{ width: 24, height: 24, borderRadius: 12, background: fill }} />
    ))}
  </div>
);

export const AppDemo = () => {
  const frame = useCurrentFrame();
  const enter = rise(frame, 0, 28);
  const camera = cameraAt(frame);

  return (
    <AbsoluteFill style={{ background: color.ground, color: color.ink }}>
      {steps.map((step, i) => (
        <Caption key={step.image} step={step} end={endOf(i)} frame={frame} />
      ))}

      <div
        style={{
          position: "absolute",
          left: VIEW_LEFT,
          top: VIEW_TOP,
          width: VIEW_W,
          height: VIEW_H,
          borderRadius: 18,
          overflow: "hidden",
          background: "#1e1e22",
          boxShadow: "0 0 0 1.5px rgba(255,255,255,0.08), 0 40px 90px -30px rgba(0,0,0,0.8)",
          opacity: enter,
          transform: `translateY(${(1 - enter) * 80}px)`,
        }}
      >
        <div style={{ position: "absolute", width: IMAGE_W, height: IMAGE_H, transformOrigin: "0 0", transform: `scale(${SCALE})` }}>
          <div
            style={{
              position: "absolute",
              inset: 0,
              transformOrigin: `${camera.x * 100}% ${camera.y * 100}%`,
              transform: `scale(${camera.scale})`,
            }}
          >
            {steps.map((step, i) => (
              <Img
                key={step.image}
                src={staticFile(step.image)}
                style={{
                  position: "absolute",
                  width: IMAGE_W,
                  height: IMAGE_H,
                  opacity: i === 0 ? 1 : interpolate(frame, [step.start, step.start + 10], [0, 1], clamp),
                }}
              />
            ))}
            <TrafficLights />
            {steps.map((step, i) =>
              step.focus.map((box, j) => (
                <Focus key={`${step.image}-${j}`} box={box} frame={frame} start={step.start + 16 + j * 8} end={endOf(i) - 2} />
              )),
            )}
          </div>
        </div>
      </div>

      <div
        style={{
          position: "absolute",
          right: 90,
          top: VIEW_TOP + VIEW_H + 22,
          fontFamily: font.mono,
          fontSize: 18,
          color: color.muted,
          opacity: enter,
        }}
      >
        Fixture data, rendered by GPUI's Metal renderer
      </div>
    </AbsoluteFill>
  );
};
