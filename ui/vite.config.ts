/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import solid from "@solidjs/vite-plugin";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    watch: { ignored: ["**/src-tauri/**", "**/target/**"] },
  },
  build: {
    target: "es2022",
    sourcemap: false,
  },
  test: {
    environment: "jsdom",
    globals: false,
    setupFiles: ["./src/test-setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    // Stylesheets are left out of tests, except those imported as text (`?raw`: theme CSS).
    css: { include: [/\.css\?raw$/] },
  },
  resolve: {
    conditions: ["development", "browser"],
  },
});
