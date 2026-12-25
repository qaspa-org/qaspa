import type { Theme } from "vitepress";
import DefaultTheme from "vitepress/theme";
import Layout from "./DocsLayout.vue";
import "./brand-tokens.css";
import "./custom.css";

export default { extends: DefaultTheme, Layout } satisfies Theme;
