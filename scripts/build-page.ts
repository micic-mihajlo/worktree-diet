// Bundles src/public into one self-contained HTML file (scripts, styles and fonts inlined) and writes it
// as a Blood constant, so the server embeds the page and the executable runs from anywhere.
import { resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const result = await Bun.build({
  entrypoints: [resolve(root, "src/public/index.html")],
  compile: true,
  target: "browser",
  minify: true,
});
const [page] = result.outputs;
if (!page || result.outputs.length !== 1) throw new Error(`expected one page, got ${result.outputs.length} files`);
const html = await page.text();
// A raw string ends at a quote followed by its own number of hashes, so use more than the page contains.
const longest = Math.max(0, ...[...html.matchAll(/"(#*)/g)].map((match) => match[1]?.length ?? 0));
const hashes = "#".repeat(longest + 1);
await Bun.write(
  resolve(root, "src/page.blood"),
  `/// Generated from src/public by scripts/build-page.ts; edit that instead.\nnamespace diet\n\npub const PAGE: str = r${hashes}"${html}"${hashes}\n`,
);
console.log(`page: ${(html.length / 1024).toFixed(0)} KB embedded in src/page.blood`);
