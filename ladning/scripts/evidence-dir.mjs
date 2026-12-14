import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
export async function evidenceDirectory(prefix) {
  const root = new URL("../visual-qa/", import.meta.url);
  await mkdir(root, {recursive:true});
  const folder = await mkdtemp(fileURLToPath(new URL(prefix+"-",root)));
  const out = pathToFileURL(folder + "/");
  let source = "unknown";
  try { source = execFileSync("git",["rev-parse","HEAD"],{encoding:"utf8"}).trim(); } catch {}
  await writeFile(new URL("source.txt",out),source+"\n");
  return out;
}
