// Every user-facing string in the web app comes from the Fluent catalogs:
// - each t("id") has an English message (i18n/en/*.ftl);
// - no JSX text, labelled attribute or sentence-like string literal is left hard-coded in
//   components (a line can opt out with an `i18n-ignore` comment, for non-UI strings).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
// TypeScript 7 (the type checker) has no JavaScript API; parsing uses TypeScript 5.9 (devDependency "typescript5").
import ts from "typescript5";

const web = join(dirname(fileURLToPath(import.meta.url)), "..");
const ftl = ["fashionablyquick.ftl", "web.ftl"].map((f) => readFileSync(join(web, "../i18n/en", f), "utf8")).join("\n");
const ids = new Set([...ftl.matchAll(/^([a-z][a-z0-9-]*) =/gm)].map((m) => m[1]));
const sources = [];
const walk = (d) => {
  for (const f of readdirSync(d, { withFileTypes: true })) {
    if (f.isDirectory()) f.name !== "pkg" && walk(join(d, f.name));
    else if (/\.(tsx?)$/.test(f.name) && !f.name.endsWith(".d.ts")) sources.push(join(d, f.name));
  }
};
walk(join(web, "src"));

test("every message ID used by the web app exists in English", () => {
  const missing = [];
  for (const f of sources)
    for (const m of readFileSync(f, "utf8").matchAll(/\bt\(\s*"([a-z0-9-]+)"/g)) {
      // t("prefix-" + key) builds the ID at run time: at least one message must have the prefix.
      const ok = m[1].endsWith("-") ? [...ids].some((id) => id.startsWith(m[1])) : ids.has(m[1]);
      if (!ok) missing.push(`${f.replace(web, "")}: ${m[1]}`);
    }
  assert.deepEqual(missing, []);
});

test("no duplicate message IDs", () => {
  const all = [...ftl.matchAll(/^([a-z][a-z0-9-]*) =/gm)].map((m) => m[1]);
  assert.deepEqual(all.filter((id, i) => all.indexOf(id) !== i), []);
});

test("components have no hard-coded user-facing text", () => {
  const found = [];
  const ATTRS = new Set(["aria-label", "placeholder", "title", "alt", "label"]);
  for (const f of sources.filter((x) => x.endsWith(".tsx"))) {
    const src = readFileSync(f, "utf8");
    const sf = ts.createSourceFile(f, src, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
    const lineOf = (n) => sf.getLineAndCharacterOfPosition(n.getStart(sf)).line;
    const ignored = (n) => (src.split("\n")[lineOf(n)] || "").includes("i18n-ignore");
    const report = (n, what) => !ignored(n) && found.push(`${f.replace(web, "")}:${lineOf(n) + 1} ${what}: ${n.getText(sf).slice(0, 60)}`);
    const v = (n) => {
      if (ts.isJsxText(n) && /[A-Za-z]{2,}/.test(n.text)) report(n, "JSX text");
      if (ts.isJsxAttribute(n) && ATTRS.has(n.name.getText(sf)) && n.initializer && ts.isStringLiteral(n.initializer) && /[A-Za-z]{2,}/.test(n.initializer.text)) report(n, "attribute");
      // Sentence-like literals: two or more words starting with a capital letter.
      if ((ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) && (/^[A-Z][a-z'’]+[:,;]?(\s+\S+)+/.test(n.text) || /^[A-Z][a-z]+[.!?]$/.test(n.text)) && !ts.isImportDeclaration(n.parent) && !(ts.isCallExpression(n.parent) && n.parent.expression.getText(sf) === "t")) report(n, "string");
      ts.forEachChild(n, v);
    };
    v(sf);
  }
  assert.deepEqual(found, []);
});
