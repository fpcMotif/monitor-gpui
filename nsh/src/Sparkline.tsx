import { Canvas, token } from "nsh";

const SLOTS = 60;

type Tint = "data-cpu" | "data-memory" | "data-disk-read" | "data-disk-write" | "data-net-receive" | "data-net-send";

function fade(color: string, alpha: number): string {
  const a = Math.round(Math.min(1, Math.max(0, alpha)) * 255)
    .toString(16)
    .padStart(2, "0");
  return `${color.slice(0, 7)}${a}`;
}

export function Sparkline(props: { values: () => number[] | undefined; tint: Tint; fill: number; max: () => number; class?: string }) {
  return (
    <Canvas
      class={props.class ?? "absolute inset-0"}
      draw={(cx, { width, height }) => {
        const all = props.values() ?? [];
        const values = all.length > SLOTS ? all.slice(all.length - SLOTS) : all;
        if (values.length === 0 || width <= 0 || height <= 0) return;
        const color = token(props.tint);
        const top = Math.max(1, props.max());
        const slot = width / SLOTS;
        const first = SLOTS - values.length;
        const x = (i: number) => slot * (first + i + 0.5);
        const y = (i: number) => height * (1 - Math.min(top, Math.max(0, values[i]!)) / top);
        if (props.fill > 0) {
          cx.beginPath();
          cx.moveTo(x(0) - slot * 0.5, height);
          for (let i = 0; i < values.length; i++) cx.lineTo(x(i), y(i));
          cx.lineTo(x(values.length - 1) + slot * 0.5, height);
          cx.closePath();
          cx.fillStyle = fade(color, props.fill);
          cx.fill();
        }
        cx.beginPath();
        if (values.length === 1) {
          cx.moveTo(x(0) - 0.5, y(0));
          cx.lineTo(x(0) + 0.5, y(0));
        } else {
          cx.moveTo(x(0), y(0));
          for (let i = 1; i < values.length; i++) cx.lineTo(x(i), y(i));
        }
        cx.lineWidth = 1;
        cx.strokeStyle = color;
        cx.stroke();
      }}
    />
  );
}
