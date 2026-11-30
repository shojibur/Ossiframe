import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import Mermaid from "./Mermaid.vue";
import RecipeGallery from "./RecipeGallery.vue";
import ConceptList from "./ConceptList.vue";
import "./custom.css";

export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component("Mermaid", Mermaid);
    app.component("RecipeGallery", RecipeGallery);
    app.component("ConceptList", ConceptList);
  },
} satisfies Theme;
