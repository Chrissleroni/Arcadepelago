import { defineConfig } from "vite";
import preact from "@preact/preset-vite";
import { fileURLToPath } from "node:url";

// CI builds the real Rust core into ./pkg with wasm-pack. CORE_STUB=1 swaps in a pure-JS stand-in
// (used for local checks where the wasm32 toolchain is unavailable).
const stub = process.env.CORE_STUB === "1" || process.env.VITEST === "true";
export default defineConfig({
  base: "./",
  plugins: [preact()],
  resolve: {
    alias: stub ? { "@core-pkg": fileURLToPath(new URL("./stub/arcade_core.ts", import.meta.url)) }
                : { "@core-pkg": fileURLToPath(new URL("./pkg/arcade_core.js", import.meta.url)) },
  },
  build: { target: "es2022", sourcemap: false },
  test: { environment: "node", include: ["src/**/*.test.{ts,tsx}"] },
});
