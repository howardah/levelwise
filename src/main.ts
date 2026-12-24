import { createApp } from "vue";
import "@fontsource-variable/manrope";
import "@fontsource-variable/playfair-display/wght-italic.css";
import "@fontsource-variable/jost";
import "@fontsource/archivo-black";
import "@fontsource/dm-mono/400.css";
import "@fontsource/dm-mono/500.css";
import "./styles.css";
import "./themes/mondrian.css";
import "./themes/brutalist.css";
import "./themes/calm.css";
import App from "./App.vue";
import { applyTheme, loadTheme } from "./lib/theme";

applyTheme(loadTheme());

createApp(App).mount("#app");
