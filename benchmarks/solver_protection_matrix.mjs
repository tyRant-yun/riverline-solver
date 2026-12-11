import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync,writeFileSync,mkdtempSync} from "node:fs";
import {spawn} from "node:child_process";
import {freemem,tmpdir} from "node:os";
import {join} from "node:path";
const [exe,riv,medium,srp]=process.argv.slice(2);
assert.ok(exe&&riv&&medium&&srp,"usage: EXE RIVER_LOCAL_JSON FLOP_12X12_RECEIPT SRP_LOCAL_JSON");
const hash=b=>createHash("sha256").update(b).digest("hex");
const river=JSON.parse(readFileSync(riv));
const srpInput=JSON.parse(readFileSync(srp));
const original=JSON.parse(readFileSync(medium)).args;
const out=mkdtempSync(join(tmpdir(),"riverline-guard-ab-"));
console.log("guard matrix evidence",out);
const mib=1024**2, limits=[2*1024*mib,3*1024*mib];
function range(row){return Object.entries(row).map(([h,w])=>h+":"+w).join(",");}
const riverFields=[river.board.join(","),"2000","9000","100",...river.ranges.map(range),
  "1/3300,7500/3300,7500/@1:25000x/@1:25000x","220","2"];
const riverFrame=["riverline-river-review/1",...riverFields].join("\n")+"\n";
const mediumFrame=["riverline-flop-adaptive-review/1",...original].join("\n")+"\n";
// A transport stress, not a distinct poker range: extend exact decimals
// with trailing zeros so the same 12x12 weights exceed 4 KiB per field.
const padded=original.map((arg,i)=>[4,5].includes(i)?arg.split(",").map(row=>
  row+(row.includes(".")?"":".")+"0".repeat(350)).join(","):arg);
assert.ok(padded[4].length>4096&&padded[5].length>4096);
const paddedFrame=["riverline-flop-adaptive-review/1",...padded].join("\n")+"\n";
const srpFrame=["riverline-flop-adaptive-review/1",srpInput.board.join(","),"500","9750","100",
  ...srpInput.ranges.map(range),"1/-/3300,7500/@1:25000x/@1:25000x",
  "1/-/5000,7500/@1:25000x/@1:25000x","1/-/5000,10000/@1:25000x/@1:25000x","400","0.5"].join("\n")+"\n";
const receipts=[];
async function run(name,cap,mode,more=[],stdin=""){
  const available=Math.min(freemem(),process.availableMemory?.()||Infinity);
  const reserve=Math.max(512*mib,Math.ceil(available/4));
  if(cap>available-reserve) throw Error(`Host rejected ${name}: measured available/reserve ${available}/${reserve}`);
  const started=performance.now();
  const out=await new Promise((resolve,reject)=>{
    let text=[], stderr="",forced=false;
    const p=spawn(exe,["--memory-limit",String(cap),mode,...more],{windowsHide:true,shell:false});
    const deadline=setTimeout(()=>{forced=true;p.kill();},40_000);
    p.stdout.on("data",v=>text.push(v));
    p.stderr.setEncoding("utf8").on("data",v=>stderr+=v);
    p.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code))reject(e);});
    p.once("error",e=>{clearTimeout(deadline);reject(e);});
    p.once("close",(code,signal)=>{clearTimeout(deadline);resolve({code,signal,forced,stderr:stderr.trim(),buffer:Buffer.concat(text)});});
    p.stdin.end(stdin);
  });
  const body=out.buffer.toString("utf8");
  const result={name,cap,available,reserve,ms:Math.round(performance.now()-started),code:out.code,
    signal:out.signal,forced:out.forced,bytes:out.buffer.length,
    sha:out.buffer.length?hash(out.buffer):null,last:body?body.trimEnd().split("\n").at(-1):null,
    stderr:out.stderr.split("\n").filter(x=>/^memory-limit|^error/.test(x))};
  receipts.push(result);
  console.log(JSON.stringify(result));
  return result;
}
const loadOnly=await run("argv-control: wide river",limits[0],"river-cpu-review",riverFields);
assert.equal(loadOnly.bytes,0);
assert.match(loadOnly.stderr.join("\n"),/argument exceeds/);
const framed=await run("single: framed input, 2 GiB",limits[0],"river-wide-review-stdin",[],riverFrame);
assert.ok(framed.code===0&&framed.bytes>0);
const widthControl=await run("width-control: 12x12",128*mib,"flop-factored",original);
assert.equal(widthControl.bytes,0);
assert.match(widthControl.stderr.join("\n"),/factored training shape/);
const width=await run("single: adaptive width, ordinary argv, 128 MiB",128*mib,"flop-adaptive-review",original);
assert.equal(width.sha,"f3e1716ecb05778a83607392acdcffe3da6e180f4b6ae17839868cffc7edffff");
const capControl=await run("budget-control: equal narrow fixture, 2 GiB",limits[0],"flop-adaptive-review",original);
const capTrial=await run("single: 3 GiB guard readback, narrow fixture",limits[1],"flop-adaptive-review",original);
assert.equal(capControl.sha,width.sha); assert.equal(capTrial.sha,width.sha);
assert.match(capTrial.stderr.join("\n"),new RegExp("memory-limit\\t"+limits[1]));
const inputPlusCap=await run("pair: framed wide river + 3 GiB",limits[1],"river-wide-review-stdin",[],riverFrame);
assert.equal(inputPlusCap.sha,framed.sha);
const widePlusCap=await run("pair: widened flop +3 GiB, same ordinary argv",limits[1],"flop-adaptive-review",original);
assert.equal(widePlusCap.sha,width.sha);
const inputPlusWidth=await run("pair: >4 KiB input +12x12 flop, 128 MiB",128*mib,"flop-adaptive-review-stdin",[],paddedFrame);
assert.equal(inputPlusWidth.sha,width.sha);
const rejectCap=await run("protection: insufficient 24 MiB, same paired flop",24*mib,"flop-adaptive-review-stdin",[],paddedFrame);
assert.ok(rejectCap.bytes===0&&rejectCap.code===2&&!rejectCap.forced&&!rejectCap.signal);
assert.match(rejectCap.stderr.join("\n"),/adaptive flop preflight exceeds/);
const rejectHuge=await run("protection: real SRP too large, 128 MiB",128*mib,"flop-adaptive-review-stdin",[],srpFrame);
assert.ok(rejectHuge.bytes===0&&rejectHuge.code===2&&!rejectHuge.forced&&!rejectHuge.signal);
assert.match(rejectHuge.stderr.join("\n"),/budget|resource limit/);
const recover=await run("recovery: retry permitted same input",128*mib,"flop-adaptive-review-stdin",[],mediumFrame);
assert.equal(recover.sha,width.sha);
writeFileSync(join(out,"matrix.json"),JSON.stringify(receipts,null,2),{flag:"wx"});
