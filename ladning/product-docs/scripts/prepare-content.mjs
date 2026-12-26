import { mkdir, writeFile, rm } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guides } from "./testnet-guides.ts";

const site = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repo = path.resolve(site, "../..");
const destination = path.join(site, "reference/generated");
const revision = execFileSync("git", ["rev-parse", "--verify", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
if (!/^[a-f\d]{40}$/.test(revision)) throw new Error("Cannot identify the documentation source revision");
const sources = [
  ...guides.map((guide) => guide.source),
  "operator/RUNBOOK.md",
  "operator/README.md",
  "bridge/docs/README.md",
  "services/release-bundle/RUNBOOK.md",
  "docs/protocol/PQ_PAYMENT_V1.md",
  "docs/explorer/05_go_rest_api_endpoints_contract.md",
  "docs/DEVELOPMENT.md",
  "docs/product/STATUS.md",
  "docs/product/QASPA_MVP.md",
  "docs/product/LAUNCH_READINESS_CHECKLIST.md"
];

const routeFor = (source) => guides.find((guide) => guide.source === source)?.link
  ?? `/reference/generated/${source.replace(/\.md$/i, "").toLowerCase()}`;
const selected = new Map(sources.map((source) => [source.toLowerCase(), source]));

function rewriteLink(target, source) {
  if (!target || /^(?:[a-z][a-z\d+.-]*:|#|\/\/|\/)/i.test(target)) return target;
  const match = /^([^?#]*)([?#].*)?$/.exec(target);
  if (!match?.[1]) return target;
  const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(source), match[1]));
  if (resolved === ".." || resolved.startsWith("../")) return target;
  const existing = selected.get(resolved.toLowerCase());
  if (existing) return `${routeFor(existing)}${match[2] || ""}`;
  return `https://github.com/qaspa-org/qaspa/blob/${revision}/${resolved}${match[2] || ""}`;
}

await rm(destination, { recursive: true, force: true });
for (const source of sources) {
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
  await writeFile(output, `<!-- Generated from ${source}; edit that source, not this file. -->\n\n> Source snapshot: [${source}](${sourceUrl}) at commit \`${revision.slice(0, 12)}\`. Check the repository for later changes.\n\n${lines.join("\n")}`);
}
