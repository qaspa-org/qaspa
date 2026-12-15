import { cp, mkdir, rm } from "node:fs/promises";
import { basename, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const source=fileURLToPath(new URL("../../services/explorer/shared/live-ui/",import.meta.url));
const target=fileURLToPath(new URL("../shared/live-ui/",import.meta.url));
await rm(target,{recursive:true,force:true});
await mkdir(dirname(target),{recursive:true});
await cp(source,target,{recursive:true,filter:path=>basename(path)!=="node_modules"});
