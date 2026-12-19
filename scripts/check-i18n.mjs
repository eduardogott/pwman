// Checks the translation catalog against the source code:
//   * every text passed to t()/tn() (UI) or tr!/trn!/tr() (Rust) has a translation,
//   * every translation is still used, and keeps the same {placeholders}.
// The entry types' labels and field names (crates/pwman-core/src/templates.rs) count as used.
//
//   node scripts/check-i18n.mjs            check (exit code 1 on problems)
//   node scripts/check-i18n.mjs --missing  print the missing keys as JSON, to translate

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = new URL("..", import.meta.url).pathname;
const catalogPath = join(root, "src/locales/pt-BR.json");
const catalog = JSON.parse(readFileSync(catalogPath, "utf8"));

function files(dir, exts) {
  const out = [];
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) out.push(...files(path, exts));
    else if (exts.some((e) => name.endsWith(e))) out.push(path);
  }
  return out;
}

// A string literal starting at text[i] (the opening quote). Returns [value, end] or null.
function jsString(text, i) {
  const q = text[i];
  if (q !== '"' && q !== "'" && q !== "`") return null;
  let value = "";
  for (let j = i + 1; j < text.length; j++) {
    const c = text[j];
    if (c === "\\") {
      const n = text[++j];
      value += { n: "\n", t: "\t", "\\": "\\", '"': '"', "'": "'", "`": "`" }[n] ?? n;
    } else if (q === "`" && c === "$" && text[j + 1] === "{") {
      return null; // not a constant
    } else if (c === q) {
      return [value, j + 1];
    } else {
      value += c;
    }
  }
  return null;
}

function rustString(text, i) {
  if (text[i] !== '"') return null;
  let value = "";
  for (let j = i + 1; j < text.length; j++) {
    const c = text[j];
    if (c === "\\") {
      const n = text[++j];
      if (n === "\n") {
        while (/\s/.test(text[j + 1])) j++; // line continuation
      } else {
        value += { n: "\n", t: "\t", r: "\r", "\\": "\\", '"': '"', "'": "'", 0: "\0" }[n] ?? n;
      }
    } else if (c === '"') {
      return [value, j + 1];
    } else {
      value += c;
    }
  }
  return null;
}

// Blank out comments (keeping line numbers): examples in comments are not uses.
const stripLineComments = (text) => text.replace(/^[ \t]*\/\/.*$/gm, "");
const stripComments = (text) =>
  stripLineComments(text).replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, " "));

const skipSpace = (text, i) => {
  while (i < text.length && /\s/.test(text[i])) i++;
  return i;
};

const used = new Map(); // key -> first place it is used
const problems = [];
const use = (key, where) => used.has(key) || used.set(key, where);

/** Collect the literal arguments of calls like `name(` in text. `count` = how many leading args. */
function collect(text, file, pattern, parse, count) {
  for (const m of text.matchAll(pattern)) {
    let i = skipSpace(text, m.index + m[0].length);
    const line = text.slice(0, m.index).split("\n").length;
    const where = `${relative(root, file)}:${line}`;
    for (let k = 0; k < count; k++) {
      const lit = parse(text, i);
      if (!lit) {
        if (k === 0 && !m.dynamicOk) problems.push(`${where}: ${m[0].trim()} needs a string literal`);
        break;
      }
      use(lit[0], where);
      i = skipSpace(text, lit[1]);
      if (text[i] !== ",") break;
      i = skipSpace(text, i + 1);
    }
  }
}

for (const file of files(join(root, "src"), [".ts", ".svelte"])) {
  let text = stripComments(readFileSync(file, "utf8"));
  // The i18n module defines t()/tn()/tParts(); only its language list holds keys.
  if (file.endsWith("i18n.svelte.ts")) text = text.slice(text.indexOf("export const LANGUAGES"));
  collect(text, file, /(?<![\w.$])t\(/g, jsString, 1);
  collect(text, file, /(?<![\w.$])tn\(/g, jsString, 2);
  collect(text, file, /(?<![\w.$])tParts\(/g, jsString, 1);
}

for (const dir of ["crates/pwman-core/src", "src-tauri/src"]) {
  for (const file of files(join(root, dir), [".rs"])) {
    // Tests are at the end of each file and may use any text.
    const text = stripLineComments(readFileSync(file, "utf8").split("#[cfg(test)]")[0]);
    collect(text, file, /\btr!\(/g, rustString, 1);
    collect(text, file, /\btrn!\(/g, rustString, 2);
    // tr("...") with a literal; tr(&something) translates data and is fine.
    for (const m of text.matchAll(/(?<![\w:!])tr\(\s*"/g)) {
      const lit = rustString(text, m.index + m[0].length - 1);
      if (lit) use(lit[0], `${relative(root, file)}:${text.slice(0, m.index).split("\n").length}`);
    }
  }
}

// Entry types: labels, standard field labels, field names, placeholders and list options.
{
  const file = join(root, "crates/pwman-core/src/templates.rs");
  const text = readFileSync(file, "utf8").split("#[cfg(test)]")[0];
  const start = text.indexOf("pub const TEMPLATES");
  const body = text.slice(start, text.indexOf("\n];", start));
  for (const m of body.matchAll(/(?:label|title_placeholder|notes):\s*|Some\(|field\(|select\(|&\[|,\s*(?="[^"]*"[,\]\)])/g)) {
    const i = skipSpace(body, m.index + m[0].length);
    const lit = rustString(body, i);
    if (lit && lit[0] && /[A-Za-z]/.test(lit[0])) use(lit[0], "crates/pwman-core/src/templates.rs");
  }
}

const placeholders = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
const missing = [...used.keys()].filter((k) => !(k in catalog));
const unused = Object.keys(catalog).filter((k) => !used.has(k));

if (process.argv.includes("--missing")) {
  const out = Object.fromEntries(missing.map((k) => [k, ""]));
  console.log(JSON.stringify(out, null, 2));
  process.exit(0);
}

for (const k of missing) problems.push(`missing translation: ${JSON.stringify(k)} (${used.get(k)})`);
for (const k of unused) problems.push(`unused translation: ${JSON.stringify(k)}`);
for (const [k, v] of Object.entries(catalog)) {
  if (typeof v !== "string" || !v.trim()) problems.push(`empty translation: ${JSON.stringify(k)}`);
  else if (placeholders(k) !== placeholders(v)) problems.push(`placeholders differ: ${JSON.stringify(k)}`);
}

if (problems.length) {
  console.error(problems.join("\n"));
  console.error(`\n${problems.length} problem(s) in ${relative(root, catalogPath)}`);
  process.exit(1);
}
console.log(`i18n: ${used.size} texts, all translated (${relative(root, catalogPath)})`);
