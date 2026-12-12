// Copies the Stockfish.js lite single-threaded engine (about 1.7 MB) from node_modules into public/, so Vite
// serves it as a plain static file and the page can start it as a Web Worker. Stockfish is GPL-3.0: its licence
// text is copied next to it.
import { cpSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "node_modules", "stockfish");
const to = join(root, "public", "stockfish");
if (!existsSync(from)) {
  console.error("stockfish is not installed: run `npm install` first");
  process.exit(1);
}
mkdirSync(to, { recursive: true });
for (const f of ["bin/stockfish-19-lite-single.js", "bin/stockfish-19-lite-single.wasm", "Copying.txt"]) {
  cpSync(join(from, f), join(to, f.split("/").pop()));
}
console.log("stockfish engine copied to public/stockfish");
