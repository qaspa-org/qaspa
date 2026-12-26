import { mkdir, writeFile, rm } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guides, references } from "./pages.ts";

const site = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repo = path.resolve(site, "../..");
const destination = path.join(site, "reference/generated");
const revision = execFileSync("git", ["rev-parse", "--verify", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
if (!/^[a-f\d]{40}$/.test(revision)) throw new Error("Cannot identify the documentation source revision");
const pages = [...guides, ...references];
const selected = new Map(pages.map(({ source, link }) => [source.toLowerCase(), link]));

// In the product notes GitHub drops a spaced em dash, VitePress keeps it in the ID.
function localFragment(fragment = "") {
  return fragment.startsWith("#") ? fragment.replaceAll("--", "-—-") : fragment;
}

function rewriteLink(target, source) {
  if (target.startsWith("#")) return localFragment(target);
  if (!target || /^(?:[a-z][a-z\d+.-]*:|\/\/|\/)/i.test(target)) return target;
  const match = /^([^?#]*)([?#].*)?$/.exec(target);
  if (!match?.[1]) return target;
  const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(source), match[1]));
  if (resolved === ".." || resolved.startsWith("../")) return target;
  const existing = selected.get(resolved.toLowerCase());
  if (existing) return existing + localFragment(match[2]);
  return `https://github.com/qaspa-org/qaspa/blob/${revision}/${resolved}${match[2] || ""}`;
}

await rm(destination, { recursive: true, force: true });
for (const { source } of pages) {
  const input = execFileSync("git", ["show", `${revision}:${source}`], { cwd: repo, encoding: "utf8" });
  let fenced = false;
  const lines = input.split("\n").map((line) => {
    if (/^\s*(```|~~~)/.test(line)) { fenced = !fenced; return line; }
    if (fenced) return line;
    return line.replace(/(!?\[[^\]]*\]\()([^\s)]+)(\))/g, (_, open, target, close) =>
      `${open}${rewriteLink(target, source)}${close}`);
  });
  const output = path.join(destination, source.toLowerCase());
  await mkdir(path.dirname(output), { recursive: true });
  const sourceUrl = `https://github.com/qaspa-org/qaspa/blob/${revision}/${source}`;
  const reference = references.find(page => page.source === source);
  if (reference) {
    // Orient readers arriving from search before they reach a profile-specific command.
    lines.splice(1, 0, "", reference.description, "",
      `> [Source at \`${revision.slice(0, 12)}\`](${sourceUrl}) · [Choose the right network](/guide/network)`);
  } else {
    lines.push("", "---", "", `[Guide source at \`${revision.slice(0, 12)}\`](${sourceUrl})`);
  }
  await writeFile(output, `<!-- Generated from ${source}; edit that source, not this file. -->\n\n${lines.join("\n")}\n`);
}
