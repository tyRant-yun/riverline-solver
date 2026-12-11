import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {createHash} from "node:crypto";
import {createWriteStream,mkdtempSync,readFileSync,statSync,writeFileSync} from "node:fs";
import {tmpdir,freemem} from "node:os";
import {join} from "node:path";
import {once} from "node:events";

const [binary,source,rule="cfr-plus"]=process.argv.slice(2);
assert.ok(["cfr-plus","dcfr","dcfr-focus"].includes(rule));
assert.ok(binary&&source);
const input=JSON.parse(readFileSync(source));
const {board,ranges,streetMenus,pot,stack,limits}=input;
assert.equal(board.length,4);
if(freemem()<2*1024**3)throw Error("not enough available host memory for isolated turn trial");
const serialize=r=>Object.entries(r).map(([h,w])=>h+":"+w).join(",");
const menu=([a,b])=>{
  assert.deepEqual([a,b],[{bet:"33%,75%",raise:"@1:2.5x"},{bet:"33%,75%",raise:"@1:2.5x"}]);
  return "1/3300,7500/3300,7500/@1:25000x/@1:25000x";
};
const frame=[rule==="dcfr-focus"?"riverline-turn-trial-dcfr-focus/1":rule==="dcfr"?"riverline-turn-trial-dcfr/1":"riverline-turn-trial/1",board.join(","),pot,stack,100,
  ...ranges.map(serialize),menu(streetMenus.turn),menu(streetMenus.river),
  limits.maxIterations,limits.targetExploitability].join("\n")+"\n";
const dir=mkdtempSync(join(tmpdir(),"riverline-factored-turn-trial-"));
const path=join(dir,"turn-candidate.tsv");
console.log("trial path",dir);
const to=createWriteStream(path,{flags:"wx"});
const start=performance.now(), cap=1024**3;
const p=spawn(binary,["--memory-limit",String(cap),"turn-factored-trial-stdin"],{windowsHide:true,shell:false});
let active=true,trace="";
p.stdout.pipe(to);
p.stderr.setEncoding("utf8").on("data",v=>{trace+=v;process.stdout.write(v);});
const done=once(p,"close"),saved=once(to,"finish");
p.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code))throw e;});
const timer=setTimeout(()=>{active=false;p.kill();},95_000);
p.stdin.end(frame);
const [code,signal]=await done; clearTimeout(timer);await saved;
const len=statSync(path).size;
const receipt={rule,code,signal,timedOut:!active,ms:Math.round(performance.now()-start),cap,
  counts:ranges.map(r=>Object.keys(r).length),frameSha:createHash("sha256").update(frame).digest("hex"),
  bytes:len,trace:trace.trim(),publication:false};
if(code!==0)assert.equal(len,0,"non-successful trial emitted a snapshot");
writeFileSync(join(dir,"receipt.json"),JSON.stringify(receipt,null,2),{flag:"wx"});
console.log(JSON.stringify(receipt));
