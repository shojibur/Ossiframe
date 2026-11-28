import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { applyStoredTheme } from "@ossiframe/ui";
import { App } from "./App";
import "./index.css";

applyStoredTheme();

const root = document.getElementById("root");
if (root) {
  // Development only: `#gallery` shows the component gallery. The branch is removed from production builds.
  if (import.meta.env.DEV && location.hash === "#gallery") {
    void import("../../../packages/ui/src/gallery").then(({ ComponentGallery }) => {
      createRoot(root).render(
        <StrictMode>
          <ComponentGallery />
        </StrictMode>,
      );
    });
  } else {
    createRoot(root).render(
      <StrictMode>
        <App />
      </StrictMode>,
    );
  }
}
