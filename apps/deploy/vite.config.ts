import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));

/**
 * Tauri's `freezePrototype` freezes Object.prototype, so plain `obj.toString = fn` throws in strict
 * mode. xterm 6 does exactly that once, at module load (its vscode key-code namespace), which left
 * Deploy with a white screen. Define the property instead of assigning it. The freeze stays on.
 */
function xtermFrozenPrototypeFix(): Plugin {
  return {
    name: "xterm-frozen-prototype-fix",
    enforce: "pre",
    transform(code, id) {
      if (!/@xterm\/xterm\/lib\/xterm\.mjs/.test(id.replaceAll("\\", "/"))) return null;
      const re = /([A-Za-z_$][\w$]*)\.toString=([A-Za-z_$][\w$]*)(?=[;,}])/g;
      let hits = 0;
      const out = code.replace(re, (_m, o: string, f: string) => {
        hits += 1;
        return `Object.defineProperty(${o},"toString",{value:${f},writable:true,configurable:true,enumerable:true})`;
      });
      if (hits === 0) this.error("xterm toString patch no longer matches; review xterm-frozen-prototype-fix");
      return { code: out, map: null };
    },
  };
}

// Tauri expects a fixed port and must see Rust errors in the terminal.
export default defineConfig({
  plugins: [xtermFrozenPrototypeFix(), react(), tailwindcss()],
  clearScreen: false,
  resolve: {
    // Module UI folders live outside this package, so they cannot find
    // node_modules on their own. Point them at the same copies Doctor uses.
    alias: {
      "@ossiframe/ui": here("../../packages/ui/src/index.ts"),
      "@ossiframe/client": here("../../packages/client/src/index.ts"),
      // The terminal module UI lives outside this package; resolve xterm (and its CSS) from here.
      "@xterm/xterm": here("./node_modules/@xterm/xterm"),
      "@xterm/addon-fit": here("./node_modules/@xterm/addon-fit"),
    },
    dedupe: ["react", "react-dom"],
  },
  // Dev pre-bundling would skip the transform above, so serve xterm through the plugin pipeline.
  optimizeDeps: { exclude: ["@xterm/xterm"] },
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "safari16", sourcemap: false },
});
