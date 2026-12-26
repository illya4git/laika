// Collects the licences of everything that ends up in the app, for Settings > About.
// Runs with each UI build.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(root, "app");
// Without a target, Cargo also downloads the crates for every other system.
const target = process.env.TAURI_ENV_TARGET_TRIPLE ?? "x86_64-pc-windows-msvc";
const run = (cwd, program, ...args) =>
  execFileSync(program, args, { cwd, encoding: "utf8", maxBuffer: 1 << 28 });

/** The licence and notice files in a package's folder. */
const texts = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(f.name))
    .map((f) => readFileSync(join(folder, f.name), "utf8").replaceAll("\r\n", "\n").trim())
    .filter(Boolean);

function crates() {
  const tree = run(root, "cargo", "tree", "--locked", "-p", "laika", "-e", "normal", "--prefix", "none",
    "-f", "{p}", "--target", target);
  // Lines look like "serde v1.0.0" or "serde v1.0.0 (*)".
  const used = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ")));
  const { packages } = JSON.parse(run(root, "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", target));
  return packages
    .filter((p) => p.source && used.has(`${p.name} v${p.version}`))
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: p.license ?? "See text",
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
      authors: p.authors,
      texts: texts(dirname(p.manifest_path)),
    }));
}

function modules() {
  // On Windows, `npm` is a script that Node can't start directly.
  const folders = run(app, process.execPath, process.env.npm_execpath, "ls", "--omit=dev", "--all",
    "--parseable").trim().split("\n").slice(1);
  // A development tool, but its base styles are in the app.
  folders.push(join(app, "node_modules/tailwindcss"));
  return folders
    .filter((folder) => existsSync(join(folder, "package.json")))
    .map((folder) => {
      const p = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
      const author = typeof p.author === "string" ? p.author : p.author?.name;
      return {
        name: p.name,
        version: p.version,
        license: p.license ?? "See text",
        url: `https://www.npmjs.com/package/${p.name}`,
        authors: author ? [author] : [],
        texts: texts(folder),
      };
    });
}

// Many packages share the same text, so each is stored once.
const shared = [];
const packages = [...crates(), ...modules()]
  .sort((a, b) => a.name.localeCompare(b.name, "en") || a.version.localeCompare(b.version, "en"))
  .filter((p, i, all) => p.name !== all[i - 1]?.name || p.version !== all[i - 1]?.version)
  .map((p) => ({
    ...p,
    texts: p.texts.map((text) => {
      if (!shared.includes(text)) shared.push(text);
      return shared.indexOf(text);
    }),
  }));

mkdirSync(join(app, "public"), { recursive: true });
writeFileSync(join(app, "public/licenses.json"), JSON.stringify({ packages, texts: shared }));
const bare = packages.filter((p) => !p.texts.length);
console.log(`${packages.length} licences collected, ${bare.length} packages without a text of their own`);
if (process.argv.includes("--verbose")) for (const p of bare) console.log(`  ${p.name} ${p.version}: ${p.license}`);
