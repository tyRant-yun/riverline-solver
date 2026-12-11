import assert from "node:assert/strict";
import {execFile,spawn} from "node:child_process";
import {createHash} from "node:crypto";
import {readFileSync,writeFileSync,mkdtempSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";

const [legacy,independent,reference]=process.argv.slice(2);
assert.ok(legacy&&independent&&reference,"usage: node hu_srp_acceptance.mjs OLD_EXE INDEPENDENT_EXE LOCAL_HU_REFERENCE_JSON");
const sha=(data)=>createHash("sha256").update(data).digest("hex");
const raw=readFileSync(reference);
assert.equal(sha(raw),"e27c7dff45c60195c7bd6c5336c4bebac012f571bf81c7003e09773cae26fa0c");
const ref=JSON.parse(raw);
const open=ref.nodes.root.actions.find(a=>a.id==="raise-to-2.5");
const call=ref.nodes[open.next].actions.find(a=>a.id==="call");
assert.equal(ref.nodes.root.player,"SB");
assert.equal(ref.nodes[open.next].player,"BB");
assert.equal(open.raiseToBb,2.5);
assert.equal(call.outcome,"flop");
const board=["8h","7d","2c"], cards=h=>[h.slice(0,2),h.slice(2)];
// OOP is the BB caller. IP is the SB opener.
const weighted=[call,open].map(action=>Object.entries(action.weights).filter(([h,w])=>{
  const parts=cards(h);
  assert.ok(h.length===4&&parts.every(c=>/^[2-9TJQKA][cdhs]$/.test(c))&&parts[0]!==parts[1]);
  assert.ok(Number.isInteger(w)&&w>0&&w<=10_000);
  return !parts.some(c=>board.includes(c));
}).map(([h,w])=>[h,w/10_000]));
const full=[call,open].map(a=>Object.keys(a.weights).length);
assert.deepEqual(full,[820,1106]);
const ranges=weighted.map(row=>Object.fromEntries(row));
const flat=weighted.map(row=>row.map(([h,w])=>h+":"+w).join(","));
const root=mkdtempSync(join(tmpdir(),"riverline-hu-srp-acceptance-"));
const tree=[["33%,75%","3300,7500"],["50%,75%","5000,7500"],["50%,100%","5000,10000"]];
const memory=2*1024**3;
function oldCase(file,timeout=25_000){
  return new Promise(resolve=>{
    const start=performance.now();
    execFile(legacy,["preflight-general-postflop-page",file],{windowsHide:true,timeout,maxBuffer:8192,
      env:{...process.env,RAYON_NUM_THREADS:"8"}},(err,out,stderr)=>{
      resolve({ms:Math.round(performance.now()-start),code:err?.code??0,killed:err?.killed??false,
        stdout:out.trim(),stderr:stderr.trim()});
    });
  });
}
function census(frame){
  return new Promise((resolve,reject)=>{
    const start=performance.now();
    const p=spawn(independent,["--memory-limit",String(128*1024**2),"flop-capacity-compact-stdin"],
      {windowsHide:true,shell:false});
    const ts=setTimeout(()=>p.kill(),25_000);
    let out="",err="";
    p.stdout.setEncoding("utf8").on("data",v=>out+=v);
    p.stderr.setEncoding("utf8").on("data",v=>err+=v);
    p.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code))reject(e);});
    p.once("error",e=>{clearTimeout(ts);reject(e);});
    p.once("close",code=>{clearTimeout(ts);resolve({ms:Math.round(performance.now()-start),code,out:out.trim(),stderr:err.trim()});});
    p.stdin.end(frame);
  });
}
const cases=[];
for(const [kind,stack,simplified] of [["100bb-symmetric",9750,false],["100bb-bb-check",9750,true],["30bb-bb-check-diagnostic",2750,true]]){
  // 100 bb and 30 bb are explicit effective-stack workload assumptions, not a
  // claim that the imported source was solved with either exact stack depth.
  const oldMenus=tree.map(([display])=>[{bet:simplified?"":display,raise:"@1:2.5x"},{bet:display,raise:"@1:2.5x"}]);
  const newMenus=tree.map(([,wire])=>`1/${simplified?"-":wire}/${wire}/@1:25000x/@1:25000x`);
  const input={schemaVersion:8,caseId:"hu-srp-"+kind,board,pot:500,stack,ranges,locks:[],
    streetMenus:Object.fromEntries(["flop","turn","river"].map((s,i)=>[s,oldMenus[i]])),
    limits:{maxIterations:400,targetExploitability:0.5,maxMemoryBytes:memory,maxSeconds:120}};
  const file=join(root,`${kind}-local-input.json`), json=JSON.stringify(input);
  writeFileSync(file,json,{flag:"wx"});
  const frame=["riverline-flop-capacity/1",board.join(","),"500",String(stack),"100",...flat,...newMenus].join("\n")+"\n";
  const oldPreflight=await oldCase(file);
  const compact=await census(frame);
  const stats=compact.code===0?Object.fromEntries(compact.out.split("\t").slice(1).map(x=>{const [k,v]=x.split("=");return [k,Number(v)]})):null;
  const row={kind,players:["BB/OOP","SB/IP"],potCbb:500,stackCbb:stack,board,full,live:weighted.map(x=>x.length),
    rangeBytes:flat.map(x=>Buffer.byteLength(x)),sourceHash:sha(raw),inputSha:sha(json),frameSha:sha(frame),oldPreflight,compact,stats};
  cases.push(row);
  console.log(JSON.stringify(row));
}
writeFileSync(join(root,"fingerprints-and-preflight.json"),JSON.stringify(cases,null,2),{flag:"wx"});
console.log("private exact inputs and aggregate receipts",root);
