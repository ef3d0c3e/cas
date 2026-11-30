// The frontend build (to dist/, tauri.conf.json's frontendDist) and vitest's
// config in one file (CAS-DOC-62 §1, §8).
import { defineConfig } from "vitest/config";

export default defineConfig({
  clearScreen: false,
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
  },
  test: {
    environment: "jsdom",
    include: ["test/**/*.test.ts"],
  },
});
