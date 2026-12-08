import { linearTiming, TransitionSeries } from "@remotion/transitions";
import { fade } from "@remotion/transitions/fade";
import { AppDemo, APP_DEMO_FRAMES } from "./AppDemo";
import {
  Efficiency,
  EFFICIENCY_FRAMES,
  GET_STARTED_FRAMES,
  GetStarted,
  Hook,
  HOOK_FRAMES,
  Mechanism,
  MECHANISM_FRAMES,
  Title,
  TITLE_FRAMES,
} from "./scenes";

const FADE = 15;

const scenes = [
  { Scene: Hook, frames: HOOK_FRAMES },
  { Scene: Title, frames: TITLE_FRAMES },
  { Scene: AppDemo, frames: APP_DEMO_FRAMES },
  { Scene: Mechanism, frames: MECHANISM_FRAMES },
  { Scene: Efficiency, frames: EFFICIENCY_FRAMES },
  { Scene: GetStarted, frames: GET_STARTED_FRAMES },
];

// Each fade overlaps two neighbouring scenes.
export const LAUNCH_FRAMES = scenes.reduce((sum, scene) => sum + scene.frames, 0) - FADE * (scenes.length - 1);

export const Launch = () => (
  <TransitionSeries>
    {scenes.flatMap(({ Scene, frames }, i) => [
      ...(i === 0
        ? []
        : [<TransitionSeries.Transition key={`fade-${i}`} presentation={fade()} timing={linearTiming({ durationInFrames: FADE })} />]),
      <TransitionSeries.Sequence key={`scene-${i}`} durationInFrames={frames}>
        <Scene />
      </TransitionSeries.Sequence>,
    ])}
  </TransitionSeries>
);
