import { Config } from "@remotion/cli/config";

// Frames come from `bun run frames` (examples/record_launch.rs), not from checked-in images.
Config.setPublicDir("../../artifacts/launch-frames");
Config.setVideoImageFormat("jpeg");
Config.setJpegQuality(92);
Config.setCodec("h264");
Config.setCrf(18);
