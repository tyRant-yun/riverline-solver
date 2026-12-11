import { execFile } from "node:child_process";
import { promisify } from "node:util";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createHash, randomUUID } from "node:crypto";

const exec = promisify(execFile);
const dir = path.dirname(fileURLToPath(import.meta.url));
const digest = x => createHash("sha256").update(x).digest("hex");
function requireThat(test, message) { if (!test) throw Error(message); }
function options(s) {
  requireThat(Number.isSafeInteger(s.timeoutMs) && s.timeoutMs > 0 && s.timeoutMs <= 120_000, "bad deadline");
  for (const name of ["executable", "python", "outputRoot"]) requireThat(path.isAbsolute(s[name]), "absolute paths required: "+name);
  requireThat(/^[a-f0-9]{64}$/.test(s.engineSha256), "pinned engine hash required");
  requireThat(Array.isArray(s.args) && s.args.length === 10 && s.args.every(x => typeof x === "string"), "invalid arguments");
}
function validate(t, args) {
  const lines = t.trimEnd().split(/\r?\n/);
  const head = lines[0]?.split("\t"), tail = lines.at(-1)?.split("\t");
  requireThat(head?.[0] === "turn-policy" && head[1] === "2" && Number.isSafeInteger(+head[2]) && +head[2]>0 && +head[2]<=+args[8], "invalid snapshot header");
  requireThat(tail?.[0] === "values" && tail.length===6 && tail.slice(1).every(x=>x!=="" && Number.isFinite(+x)), "bad audit footer");
  const ev0=+tail[1],ev1=+tail[2],gap=(+tail[3]+ +tail[4])/2,quality=+tail[5];
  requireThat(Math.abs(ev0+ev1)<1e-8 && Math.abs(gap-quality)<1e-8 && quality>=-1e-9 && quality<=+args[9], "quality or EV mismatch");
  return {rounds:+head[2],halfNashConvCbb:quality};
}
function bind(view, args) {
  requireThat(view.board.join(",")===args[0] && view.pot===+args[1], "snapshot case identity mismatch");
  const asKey=x=>[x.slice(0,2),x.slice(2,4)].sort().join("");
  for(const p of [0,1]) {
    const expected=Object.fromEntries(args[p+4].split(",").map(pair=>{const [c,w]=pair.split(":");return [asKey(c),+w]}));
    const max=Math.max(...Object.values(expected));
    const actual=Object.entries(view.ranges[p]);
    requireThat(actual.length===Object.keys(expected).length && actual.every(([h,w])=>Math.abs(w - expected[asKey(h)]/max)<1e-10), "snapshot range identity mismatch");
  }
}
export async function runTurn(s) {
  options(s);
  s.signal?.throwIfAborted();
  requireThat(digest(await fs.readFile(s.executable))===s.engineSha256, "independent engine identity mismatch");
  s.signal?.throwIfAborted();
  const started=performance.now();
  const remaining=()=> {
    s.signal?.throwIfAborted();
    const timeout=Math.floor(s.timeoutMs-(performance.now()-started));
    requireThat(timeout>0,"deadline expired");
    return {encoding:"utf8",windowsHide:true,timeout,signal:s.signal,maxBuffer:8*1024*1024};
  };
  await fs.mkdir(s.outputRoot,{recursive:true});
  const scratch=await fs.mkdtemp(path.join(s.outputRoot,".pending-"));
  try {
    const process=exec(s.executable,s.args,remaining());
    if (s.onSolverStart) process.child.once("spawn",s.onSolverStart);
    const run=await process;
    const audit=validate(run.stdout,s.args);
    const t=path.join(scratch,"turn.tsv"), view=path.join(scratch,"view.json");
    await fs.writeFile(t,run.stdout,{flag:"wx"});
    await exec(s.python,["-B",path.join(dir,"../tests/oracle/turn_best_response.py"),t],remaining());
    await exec(s.python,["-B",path.join(dir,"turn_product_bridge.py"),t,view],remaining());
    const viewText=await fs.readFile(view,"utf8"), cases=JSON.parse(viewText);
    requireThat(Array.isArray(cases)&&cases.length===1,"invalid product view");
    bind(cases[0],s.args);
    const id=randomUUID();
    const manifest={version:1,engineSha256:s.engineSha256,inputSha256:digest(JSON.stringify(s.args)),archiveSha256:digest(run.stdout),viewSha256:digest(viewText),...audit};
    await fs.writeFile(path.join(scratch,"manifest.json"),JSON.stringify(manifest),{flag:"wx"});
    remaining();
    const final=path.join(s.outputRoot,id);
    await fs.rename(scratch,final);
    return {id,manifest};
  } finally {
    // This invocation owns this uniquely allocated temporary directory. Never remove the final study.
    await fs.rm(scratch,{recursive:true,force:true,maxRetries:2});
  }
}
export async function reopenTurn(outputRoot,id,args) {
  requireThat(path.isAbsolute(outputRoot)&&/^[a-f0-9-]{36}$/.test(id),"invalid study location");
  const d=path.join(outputRoot,id);
  const [m,t,v]=await Promise.all(["manifest.json","turn.tsv","view.json"].map(n=>fs.readFile(path.join(d,n),"utf8")));
  const manifest=JSON.parse(m);
  requireThat(manifest.version===1 && manifest.inputSha256===digest(JSON.stringify(args)) && manifest.archiveSha256===digest(t) && manifest.viewSha256===digest(v),"study identity or hash mismatch");
  const audit=validate(t,args),cases=JSON.parse(v);
  requireThat(audit.rounds===manifest.rounds&&audit.halfNashConvCbb===manifest.halfNashConvCbb,"study audit metadata mismatch");
  bind(cases[0],args);
  return {manifest,cases};
}
