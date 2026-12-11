import {spawn} from "node:child_process";
import {lowConnectedThreeBetPreset,streets} from "./hu_3bet_theory_preset.mjs";
import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync,writeFileSync,mkdtempSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";

const [native,reference,uniformProfile,training,rounds="2"]=process.argv.slice(2);
assert.ok(/^(?:[2-9]|1[0-2])$/.test(rounds));
assert.ok(training===undefined||training==="--train-progress");
assert.ok(!uniformProfile||uniformProfile==="check-flop");
if(!native||!reference) throw Error("usage: node benchmarks/hu_3bet_full_flop_capacity.mjs NATIVE_EXE LOCAL_HU_REFERENCE_JSON");
const sha=b=>createHash("sha256").update(b).digest("hex");
const source=readFileSync(reference);
const data=JSON.parse(source);
assert.equal(data.status,"reference-only-not-certified");
const oop=data.nodes.open.actions.find(a=>a.id==="raise-to-10");
const ip=data.nodes["open-10"].actions.find(a=>a.id==="call");
assert.equal(oop.raiseToBb,10);
assert.equal(ip.outcome,"flop");
const board=["8h","7d","2c"], card=/^[2-9TJQKA][cdhs]$/;
const holdings=h=>[h.slice(0,2),h.slice(2)];
const names=new Set(board);
const raw=[oop,ip].map(a=>Object.entries(a.weights));
const rows=raw.map(side=>side.filter(([h,w])=>{
  const c=holdings(h);
  assert.ok(h.length===4 && c.every(x=>card.test(x)) && c[0]!==c[1]);
  assert.ok(Number.isInteger(w)&&w>0&&w<=10_000);
  return !c.some(x=>names.has(x));
}));
const serialized=rows.map(r=>r.map(([h,w])=>h+":"+w/10_000).join(","));
let compatiblePairs=0;
for(const [a] of rows[0]) for(const [b] of rows[1])
  if(new Set([...holdings(a),...holdings(b)]).size===4) ++compatiblePairs;
const open="3300,5000,7500,10000";
const profiles=[
  ["multisize-one-raise", Array(3).fill(`1/${open}/${open}/5000,10000/5000,10000`)],
  ["multisize-no-raise-control", Array(3).fill(`0/${open}/${open}/-/-`)],
  ...[["balanced",{}],["check-flop",{defenderCheck:["flop"]}],["check-all",{defenderCheck:streets}],
       ["check-all-river-jam-raise",{defenderCheck:streets,riverJamRaise:true}]].map(([id,opts])=>
       [id,Object.values(lowConnectedThreeBetPreset(opts))]),
];
const root=mkdtempSync(join(tmpdir(),"riverline-hu-3bet-full-capacity-"));
const memory=128*1024**2;
function probe(mode,frame,bytes=memory,timeboxMs=20_000,tail=[]) {
  return new Promise((resolve,reject)=>{
    const cp=spawn(native,["--memory-limit",String(bytes),mode,...tail],{stdio:"pipe",windowsHide:true,shell:false});
    let stdout="",stderr="";
    const started=performance.now();
    const timer=setTimeout(()=>cp.kill(),timeboxMs);
    cp.stdout.setEncoding("utf8").on("data",s=>{stdout+=s;if(stdout.length>8192)cp.kill();});
    cp.stderr.setEncoding("utf8").on("data",s=>{stderr+=s;if(stderr.length>8192)cp.kill();});
    cp.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code))reject(e);});
    cp.once("error",e=>{clearTimeout(timer);reject(e);});
    cp.once("close",code=>{clearTimeout(timer);resolve({code,elapsedMs:Math.round(performance.now()-started),stdout:stdout.trim(),stderr:stderr.trim()});});
    cp.stdin.end(frame);
  });
}
const results={};
for(const [id,menus] of profiles) {
  const frame=["riverline-flop-capacity/1",board.join(","),"2000","9000","100",
    ...serialized,...menus].join("\n")+"\n";
  const current=await probe("flop-capacity-stdin",frame);
  const compact=await probe("flop-capacity-compact-stdin",frame);
  const metrics=compact.code===0?Object.fromEntries(compact.stdout.split("\t").slice(1).map(v=>{
    const [name,n]=v.split("="); return [name,Number(n)];
  })):null;
  const actionBankBytes=metrics?metrics.live_actions*8:undefined;
  const uniform=id===uniformProfile && !training ? await probe("flop-uniform-review-stdin",frame,536870912,120_000) : undefined;
  const trained=id===uniformProfile && training ? await probe("flop-wide-progress-stdin",frame,2147483648,180_000,[rounds]) : undefined;
  results[id]={menus,frameSha256:sha(frame),current,compact,metrics,uniform,trained,
    packedThreeF64ActionBanksBytes:actionBankBytes===undefined?undefined:3*actionBankBytes,
    hypotheticalPackedTwoF32ActionBanksBytes:actionBankBytes===undefined?undefined:actionBankBytes};
}
const receipt={board,position:["BB/OOP","SB/IP"],line:"SB 2.5bb, BB 3-bet 10bb, SB call",
  potBb:20,stackBb:90,sourceReferenceSha256:sha(source),raw:raw.map(r=>r.length),
  legal:rows.map(r=>r.length),serializedBytes:serialized.map(r=>Buffer.byteLength(r)),compatiblePairs,memory,results};
writeFileSync(join(root,"capacity.json"),JSON.stringify(receipt,null,2),{flag:"wx"});
console.log(JSON.stringify({root,...receipt},null,2));