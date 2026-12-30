import { fileURLToPath } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

const ui = fileURLToPath(new URL("./ui", import.meta.url));

/** `demo` runs the interface with sample mail and without any server. */
export default defineConfig(({ mode }) => ({
  root: ui,
  base: "./",
  plugins: [svelte()],
  define: { __DEMO__: JSON.stringify(mode === "demo" || mode === "test") },
  resolve: { alias: { $lib: `${ui}/src/lib`, $features: `${ui}/src/features` }, conditions: mode === "test" ? ["browser"] : undefined },
  // Tauri expects this port and wants to see its own errors.
  server: {
    port: 5173,
    strictPort: true,
    host: process.env.TAURI_DEV_HOST || "127.0.0.1",
    proxy: { "/api": { target: "http://127.0.0.1:4600", changeOrigin: false } },
  },
  clearScreen: false,
  // 4 stands for `:dir()`. Its replacement would ask for the language of the interface instead of the direction of the text.
  css: { lightningcss: { exclude: 4 } },
  build: { outDir: "dist", emptyOutDir: true, target: ["es2022", "chrome111", "safari16.4"], assetsInlineLimit: 0 },
  test: { environment: "jsdom", include: ["src/**/*.test.ts"] },
}));
