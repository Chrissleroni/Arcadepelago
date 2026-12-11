import type { CoreModule } from "./types";

let cached: Promise<CoreModule> | undefined;

/** Loads and initialises the Rust/WASM core once. */
export function loadCore(): Promise<CoreModule> {
  cached ??= (async () => {
    const mod = await import("@core-pkg");
    await mod.default();
    mod.initPanicHook();
    return mod as unknown as CoreModule;
  })();
  return cached;
}
