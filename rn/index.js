import { AppRegistry } from "react-native";
import { name as appName } from "./app.json";
import App from "./src/App";

console.log("monitor-rn index loaded", appName);
AppRegistry.registerComponent(appName, () => App);
