import { useMemo } from "react";
import { View } from "react-native";

const SLOTS = 60;

type Props = {
  values: number[];
  color: string;
  max: number;
  height: number;
  width?: number;
};

export function Sparkline({ values, color, max, height, width = 90 }: Props) {
  const bars = useMemo(() => {
    const scale = Math.max(max, 1);
    const shown = values.slice(-SLOTS);
    return shown.map((value, index) => {
      const slot = SLOTS - shown.length + index;
      const clamped = Math.min(Math.max(value, 0), scale);
      return {
        key: slot,
        left: (slot / SLOTS) * width,
        barHeight: Math.max(1, (clamped / scale) * height),
      };
    });
  }, [values, max, height, width]);

  return (
    <View style={{ width, height, backgroundColor: "#2c2c30", overflow: "hidden" }}>
      {bars.map((bar) => (
        <View
          key={bar.key}
          style={{
            position: "absolute",
            left: bar.left,
            bottom: 0,
            width: Math.max(1, width / SLOTS),
            height: bar.barHeight,
            backgroundColor: color,
          }}
        />
      ))}
    </View>
  );
}
