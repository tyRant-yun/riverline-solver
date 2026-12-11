import {execFile} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdtempSync,readFileSync,writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {promisify} from "node:util";
import assert from "node:assert/strict";

const [binary,source,variant]=process.argv.slice(2);
assert.ok(variant===undefined||variant==="--strict");
const strict=variant==="--strict", mode=strict?"turn-alternating-review":"turn";
if(!binary||!source) throw Error("usage: node benchmarks/hu_3bet_multisize_example.mjs NATIVE_EXE HU_PREFLOP_REFERENCE_JSON");
const hash=b=>createHash("sha256").update(b).digest("hex");
const input=readFileSync(source), data=JSON.parse(input.toString("utf8"));
const [open,threeBet,call]=[
  data.nodes.root.actions.find(a=>a.id==="raise-to-2.5"),
  data.nodes.open.actions.find(a=>a.id==="raise-to-10"),
  data.nodes["open-10"].actions.find(a=>a.id==="call"),
];
assert.equal(data.status,"reference-only-not-certified");
assert.equal(open.next,"open");
assert.equal(threeBet.next,"open-10");
assert.equal(call.outcome,"flop");
const board=["8h","7d","2c","9s"];
const selected=[["AcAd","KcKd","9c9d","AcQc","JcTc","6h5h"],
  ["8c8d","7c7s","KhQh","JdTd","Tc9c","AhQd"]];
const ranges=selected.map((side,p)=>side.map(h=>{
  const cards=[h.slice(0,2),h.slice(2)];
  assert.ok(cards.every(c=>!board.includes(c)));
  const combo=cards.slice().sort().join("");
  const w=[threeBet,call][p].weights[combo];
  assert.ok(Number.isInteger(w)&&w>0&&w<=10_000);
  return {combo:h,weight:w/10_000};
}));
const pot=2000, stack=9000, minimum=100, maxRounds=strict?220:300, qualityCbb=strict?2:10, memory=128*1024**2;
const turn="0/3300,5000,7500,10000/5000,10000/-/-";
const river="0/5000/5000/-/-";
const args=[board.join(","),String(pot),String(stack),String(minimum),
  ...ranges.map(side=>side.map(x=>x.combo+":"+x.weight).join(",")),turn,river,String(maxRounds),String(qualityCbb)];
const invoke=promisify(execFile);
const options={windowsHide:true,shell:false,timeout:60_000,maxBuffer:12*1024**2};
const {stdout: identity}=await invoke(binary,["--describe"],options);
const version=JSON.parse(identity);
assert.ok(version.capabilities.includes("bounded-turn-tsv/2"));
const root=mkdtempSync(join(tmpdir(),"riverline-hu-3bet-multisize-"));
const t=performance.now();
const {stdout,stderr}=await invoke(binary,["--memory-limit",String(memory),mode,...args],{...options,encoding:"buffer"});
const elapsedMs=Math.round(performance.now()-t);
const trace=stderr.toString("utf8");
assert.ok(trace.startsWith("memory-limit\t"+memory+"\n"));
const text=stdout.toString("utf8"), rows=text.trimEnd().split("\n").map(s=>s.split("\t"));
assert.deepEqual(rows.filter(r=>r[0]==="action"&&r[1]==="0").map(r=>r[3]),
  ["Check","Bet(660)","Bet(1000)","Bet(1500)","Bet(2000)"]);
const quality=Number(rows.at(-1).at(-1));
assert.ok(Number.isFinite(quality)&&quality>=0&&quality<=qualityCbb);
const receipt={root,version,inputReferenceFileSha256:hash(input),inputReferenceSourceSha256:data.sourceSha256,
  position:["BB/OOP","SB/IP"],preflop:"SB open 2.5bb, BB 3-bet 10bb, SB call",
  flopAssumption:"check/check on 8h 7d 2c; no flop strategy conditioning",board,pot,stack,minimum,ranges,
  turn,river,mode,maxRounds,qualityCbb,memory,elapsedMs,quality,rounds:Number(rows[0][2]),snapshotSha256:hash(stdout)};
writeFileSync(join(root,"snapshot.tsv"),stdout,{flag:"wx"});
writeFileSync(join(root,"native.log"),stderr,{flag:"wx"});
writeFileSync(join(root,"receipt.json"),JSON.stringify(receipt,null,2),{flag:"wx"});
console.log(JSON.stringify(receipt,null,2));