import {execFile} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdtempSync,writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {promisify} from "node:util";
import assert from "node:assert/strict";
const [binary,commit,pick="12"]=process.argv.slice(2);
assert.ok(["12","14"].includes(pick));
assert.match(commit,/^[a-f0-9]{40}$/);
const invoke=promisify(execFile);
const opts={windowsHide:true,shell:false,timeout:120000,maxBuffer:24*1024*1024};
const mode="flop-medium-review";
const oop="AcAd:1,QcQd:0.5,9c9d:0.4,8h8s:0.9,AhKh:0.6,ThJh:0.4,5c5d:0.8,4h4s:0.8,2d2h:0.7,3c3s:0.55,QhJh:0.3,6d5d:0.21";
const ip="KcKd:1,AcKs:0.25,JcJd:0.5,6h6s:0.6,AsQs:0.7,TcTd:0.2,8c8d:0.4,5h5s:0.3,2s2h:0.35,7c7s:0.68,4d5d:0.42,9hTh:0.28";
const size="0/10000/-/-/-";
const args=["2c,3d,7h","200","70","10",
  oop+(pick==="14"?",JsTs:0.35,8c9c:0.44":""),
  ip+(pick==="14"?",AdJd:0.63,QcTc:0.32":""),
  size,size,size,"400","0.2"];
const describe=JSON.parse((await invoke(binary,["--describe"],opts)).stdout);
assert.equal(describe.sourceCommit,commit);
assert.ok(!describe.capabilities.includes(mode));
const guard=["--memory-limit","134217728"];
for (const attempt of [[mode,...args],[...guard,"flop-factored",...args],[...guard,mode,...args.slice(0,-2),"1","0"]]) {
  await assert.rejects(invoke(binary,attempt,opts),e=>e.code===2 && e.stdout==="");
}
const root=mkdtempSync(join(tmpdir(),"riverline-"+pick+"x"+pick+"-short-stack-"));
const started=performance.now();
try {
  const {stdout,stderr}=await invoke(binary,[...guard,mode,...args],{...opts,encoding:"buffer"});
  const wallMs=Math.round(performance.now()-started);
  const wire=stdout.toString("utf8");
  assert.ok(stderr.toString().startsWith("memory-limit\t134217728\n"));
  assert.ok(wire.startsWith("flop-policy\t1\t"));
  const lines=wire.trimEnd().split("\n");
  const vals=lines.at(-1).split("\t");
  assert.equal(vals[0],"values");
  const cbb=Number(vals.at(-1));
  assert.ok(Number.isFinite(cbb) && cbb>=0 && cbb<=0.2);
  const sha256=createHash("sha256").update(stdout).digest("hex");
  const receipt={commit,args,wallMs,sha256,cbb,bytes:stdout.length};
  writeFileSync(join(root,"snapshot.tsv"),stdout,{flag:"wx"});
  writeFileSync(join(root,"receipt.json"),JSON.stringify(receipt,null,2),{flag:"wx"});
  writeFileSync(join(root,"native.log"),stderr,{flag:"wx"});
  console.log({root,receipt,phases:stderr.toString().split(/\r?\n/).filter(line=>line.startsWith("phase-profile/1"))});
} catch(e) {
  console.log({root,code:e.code,stderr:String(e.stderr??e.message),bytes:e.stdout?.length??0});
  throw new Error("medium fixture did not produce a verified snapshot");
}
