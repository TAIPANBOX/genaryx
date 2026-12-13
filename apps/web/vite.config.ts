import { defineConfig, loadEnv } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// https://vite.dev/config/
export default defineConfig(async ({ mode }) => ({
  plugins: [react(), tailwindcss()],

  // The demo scenario is pinned to a literal, set or not. Vite leaves an
  // unset VITE_ variable as a runtime lookup, which would keep the bank
  // scenario (src/demo/meridianBank.ts and its JSON) in every mock build;
  // as a literal, every `=== "meridian-bank"` check folds and a build without
  // the variable carries none of it. `vitest.config.ts` does not read this
  // file, so the tests still select the scenario with `vi.stubEnv`.
  define: {
    "import.meta.env.VITE_GENARYX_SCENARIO": JSON.stringify(loadEnv(mode, process.cwd(), "VITE_").VITE_GENARYX_SCENARIO ?? ""),
  },

  // The scenario module computes its tables at load and has no other effect,
  // so a build that never reads it drops it whole.
  build: {
    rollupOptions: {
      treeshake: { moduleSideEffects: (id: string) => !id.includes("/src/demo/meridian") },
    },
  },

  server: {
    port: 1420,
    strictPort: true,
    // `pnpm dev` develops this UI against a real genaryx-web. Proxying keeps
    // it same-origin, so the session cookie and the SSE stream behave exactly
    // as they do in production.
    proxy: {
      "/api": {
        target: process.env.GENARYX_WEB_ORIGIN || "http://127.0.0.1:7420",
        changeOrigin: false,
      },
    },
  },
}));
