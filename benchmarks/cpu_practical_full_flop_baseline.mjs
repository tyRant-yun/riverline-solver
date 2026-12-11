import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {readFileSync,writeFileSync,mkdtempSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";

const [exe,reference,rounds="2"]=process.argv.slice(2);
assert.match(rounds,/^(?:[2-9]|1[0-2])$/);
if(!exe||!reference) throw Error("provide the verified CPU executable and the local HU reference");
const hash=x=>createHash("sha256").update(x).digest("hex");
const src=readFileSync(reference);
const referenceSha256=hash(src);
assert.equal(referenceSha256,"e27c7dff45c60195c7bd6c5336c4bebac012f571bf81c7003e09773cae26fa0c");
const d=JSON.parse(src), board=["8h","7d","2c"];
assert.equal(d.status,"reference-only-not-certified");
const card=/^[2-9TJQKA][cdhs]$/;
const holdings=h=>[h.slice(0,2),h.slice(2,4)];
const source=[d.nodes.open.actions.find(a=>a.id==="raise-to-10"),d.nodes["open-10"].actions.find(a=>a.id==="call")];
const rows=source.map(action=>Object.entries(action.weights).filter(([h,w])=>{
  const [a,b]=holdings(h);
  assert.ok(h.length===4 && card.test(a) && card.test(b) && a!==b && Number.isInteger(w) && w>0 && w<=10_000);
  return !board.includes(a) && !board.includes(b);
}));
assert.deepEqual(rows.map(r=>r.length),[607,427]);
const ranges=rows.map(r=>r.map(([h,w])=>h+":"+w/10_000).join(","));
const frame=["riverline-flop-capacity/1",board.join(","),"2000","9000","100",...ranges,
  "0/3300/-/-/-","0/6600/-/-/-","0/7500/-/-/-"].join("\n")+"\n";
assert.equal(hash(frame),"f0e5addee0ebdc0a77ba9dae61ef5a213ed50860610b4fd953a750d48d8952f6");
const output=mkdtempSync(join(tmpdir(),"riverline-cpu-practical-full-baseline-"));
console.log("diagnostic receipt directory",output);
async function run(mode,memory,tail=[]){
  const started=performance.now();
  const p=spawn(exe,["--memory-limit",String(memory),mode,...tail],{stdio:"pipe",windowsHide:true,shell:false});
  let stdout="",stderr="";
  p.stdout.setEncoding("utf8").on("data",v=>stdout+=v);
  p.stderr.setEncoding("utf8").on("data",v=>stderr+=v);
  p.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code)) throw e;});
  const done=once(p,"close");
  const timebox=setTimeout(()=>p.kill(),60_000);
  p.stdin.end(frame);
  try{
    const [code,signal]=await done;
    return {mode,memory,code,signal,elapsedMs:Math.round(performance.now()-started),stdout:stdout.trim(),stderr:stderr.trim()};
  }finally{clearTimeout(timebox);}
}
const census=await run("flop-capacity-compact-stdin",128*1024**2);
assert.equal(census.code,0);
assert.match(census.stdout,/nodes=57042\b/);
const progress=await run("flop-wide-progress-stdin",1280*1024**2,[rounds]);
assert.ok(!progress.stdout.startsWith("flop-policy"));
const receipt={referenceSha256,frameSha256:hash(frame),board,ranges:rows.map(r=>r.length),census,progress,
  publishedSolution:false,goalCbb:2};
writeFileSync(join(output,"baseline.json"),JSON.stringify(receipt,null,2),{flag:"wx"});
console.log(JSON.stringify(receipt,null,2));
