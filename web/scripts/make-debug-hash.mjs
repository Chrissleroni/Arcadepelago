// Makes the value for the GitHub secret DEBUG_HASH from your debug password. Run it on your own computer:
//   node scripts/make-debug-hash.mjs "your long password here"
// The output looks like  <salt hex>:<hash hex>.  Paste it into GitHub: Settings > Secrets and variables > Actions >
// New repository secret, name DEBUG_HASH. The password itself is never stored anywhere; only this hash is built in.
// For local testing, put  VITE_DEBUG_HASH=<the output>  in web/.env.local (that file is not committed).
import { pbkdf2Sync, randomBytes } from "node:crypto";

const password = process.argv[2];
if (!password) {
  console.error('Usage: node scripts/make-debug-hash.mjs "your password"');
  process.exit(1);
}
const salt = randomBytes(16);
const hash = pbkdf2Sync(password, salt, 310_000, 32, "sha256"); // same settings as src/app/debug.ts
console.log(`${salt.toString("hex")}:${hash.toString("hex")}`);
