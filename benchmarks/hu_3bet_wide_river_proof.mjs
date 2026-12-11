import {spawn} from "node:child_process";
import {once} from "node:events";
import {createWriteStream,readFileSync,writeFileSync,mkdtempSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
const [exe,file]=process.argv.slice(2);
const input=JSON.parse(readFileSync(file));
const root=mkdtempSync(join(tmpdir(),"riverline-wide-river-factored-"));
console.log(root);
const fields=[input.board.join(","),String(input.pot),String(input.stack),"100",
  ...input.ranges.map(r=>Object.entries(r).map(([h,w])=>h+":"+w).join(",")),
  "1/3300,7500/3300,7500/@1:25000x/@1:25000x","220","2"];
const bytes=["riverline-river-review/1",...fields].join("\n")+"\n";
const out=createWriteStream(join(root,"snapshot.tsv"),{flags:"wx"});
const start=performance.now();
const cp=spawn(exe,["--memory-limit","2147483648","river-wide-review-stdin"],{windowsHide:true,shell:false});
cp.stdout.pipe(out);
let stderr="";
cp.stderr.setEncoding("utf8").on("data",d=>{stderr+=d;process.stdout.write(d)});
const done=once(cp,"close"), written=once(out,"finish");
const timer=setTimeout(()=>cp.kill(),90_000);
cp.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code)) throw e;});
cp.stdin.end(bytes);
const [code,signal]=await done; clearTimeout(timer);await written;
const snapshot=readFileSync(join(root,"snapshot.tsv"),"utf8");
const lines=snapshot.trimEnd().split("\n");
const report={code,signal,ms:Math.round(performance.now()-start),counts:input.ranges.map(r=>Object.keys(r).length),
  header:lines[0],root:lines.filter(x=>x.startsWith("action\t0\t")),values:lines.at(-1),bytes:Buffer.byteLength(snapshot),
  raise1650:lines.some(x=>x.endsWith("Raise(1650)")),nodeCount:lines.filter(x=>/^(act|fold|show)\t/.test(x)).length,stderr};
writeFileSync(join(root,"evidence.json"),JSON.stringify(report,null,2));
console.log(JSON.stringify(report));
