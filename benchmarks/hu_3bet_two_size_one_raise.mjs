import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdtempSync,readFileSync,writeFileSync,existsSync,statSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
const [oldExe,newExe,source,rule="unrestricted"]=process.argv.slice(2);
assert.ok(oldExe&&newExe&&source && ["unrestricted","defender-check"].includes(rule));
const sha=b=>createHash("sha256").update(b).digest("hex");
const ref=readFileSync(source);
assert.equal(sha(ref),"e27c7dff45c60195c7bd6c5336c4bebac012f571bf81c7003e09773cae26fa0c");
const json=JSON.parse(ref);
const selected=[json.nodes.open.actions.find(a=>a.id==="raise-to-10").weights,
  json.nodes["open-10"].actions.find(a=>a.id==="call").weights];
const root=mkdtempSync(join(tmpdir(),"riverline-two-size-one-raise-"));
console.log("receipts",root);
const budgets={maxIterations:220,targetExploitability:2,maxMemoryBytes:2*1024**3,maxSeconds:90};
const streets=["flop","turn","river"], fullBoard=["8h","7d","2c","9s","Jh"];
const blank=[{bet:"",raise:""},{bet:"",raise:""}];
function run(exe,args,{stdin="",timeout=15_000,buffer=4096}={}){
  return new Promise((resolve,reject)=>{
    const start=performance.now();
    const p=spawn(exe,args,{windowsHide:true,shell:false,env:{...process.env,RAYON_NUM_THREADS:"8"}});
    let stdout="",stderr="",hardStop=false;
    const timer=setTimeout(()=>{hardStop=true;p.kill();},timeout);
    p.stdout.setEncoding("utf8").on("data",v=>{stdout=(stdout+v).slice(-buffer);});
    p.stderr.setEncoding("utf8").on("data",v=>{stderr=(stderr+v).slice(-buffer);});
    p.stdin.on("error",e=>{if(!["EPIPE","EINVAL"].includes(e.code))reject(e);});
    p.once("error",e=>{clearTimeout(timer);reject(e);});
    p.once("close",(code,signal)=>{clearTimeout(timer);resolve({code,signal,hardStop,ms:Math.round(performance.now()-start),stdout:stdout.trim(),stderr:stderr.trim()});});
    p.stdin.end(stdin);
  });
}
const progress=[];
for(const [street,start] of [["river",2],["turn",1],["flop",0]]){
  const board=fullBoard.slice(0,3+start);
  const ranges=selected.map(row=>Object.fromEntries(Object.entries(row)
    .filter(([h])=>!board.includes(h.slice(0,2))&&!board.includes(h.slice(2,4))).map(([h,w])=>[h,w/10_000])));
  const nativeRanges=ranges.map(r=>Object.entries(r).map(([h,w])=>h+":"+w).join(","));
  const streetMenus=Object.fromEntries(streets.map((s,i)=>[s,i<start?blank:
    [{bet:"33%,75%",raise:"@1:2.5x"},
     {bet:rule==="defender-check"?"":"33%,75%",raise:"@1:2.5x"}]]));
  const menus=streets.slice(start).map(_=>`1/3300,7500/${rule==="defender-check"?"-":"3300,7500"}/@1:25000x/@1:25000x`);
  const oldInput={schemaVersion:8,caseId:"hu-3bet-"+street+"-"+rule,board,pot:2000,stack:9000,ranges,
    streetMenus,locks:[],limits:budgets};
  const file=join(root,street+"-private-input.json"), report=join(root,street+"-old-report.json");
  writeFileSync(file,JSON.stringify(oldInput),{flag:"wx"});
  const preflight=await run(oldExe,["preflight-general-postflop-page",file],{timeout:20_000,buffer:8000});
  const spec=[board.join(","),"2000","9000","100",...nativeRanges,...menus,"220","2"];
  const nativeMode={river:"river-cpu-review",turn:"turn-alternating-review",flop:"flop-factored"}[street];
  const native=await run(newExe,["--memory-limit",String(budgets.maxMemoryBytes),nativeMode,...spec],{timeout:13_000});
  const census=street==="flop" ? await run(newExe,["--memory-limit","134217728","flop-capacity-compact-stdin"],
    {stdin:["riverline-flop-capacity/1",...spec.slice(0,-2)].join("\n")+"\n",timeout:20_000}) : undefined;
  const row={street,rule,counts:ranges.map(r=>Object.keys(r).length),bytes:nativeRanges.map(r=>Buffer.byteLength(r)),
    legacyHash:sha(readFileSync(oldExe)),newHash:sha(readFileSync(newExe)),preflight,newProductNative:native,census};
  progress.push(row);
  writeFileSync(join(root,"baselines.json"),JSON.stringify(progress,null,2));
  console.log(JSON.stringify(row));
  if(street!=="flop"&&preflight.code===0){
    const oldSolve=await run(oldExe,["measure-general-postflop",file,report],{timeout:100_000});
    const wire=existsSync(report)?JSON.parse(readFileSync(report)):null;
    const artifact=report+".native.bin";
    const summary=wire?{iterations:wire.iterations,exploitability_cbb:wire.exploitability,stop:wire.stopReason,
      bytes:existsSync(artifact)?statSync(artifact).size:null}:null;
    row.oldSolve=oldSolve;row.oldResult=summary;
    if(oldSolve.code===0 && summary?.bytes && summary.exploitability_cbb<=budgets.targetExploitability){
      const ask=join(root,street+"-query.json"), answer=join(root,street+"-result.json");
      writeFileSync(ask,JSON.stringify({schemaVersion:8,nativeSha256:sha(readFileSync(artifact)),inputSha256:sha(readFileSync(file)),
        path:[],maxMemoryBytes:budgets.maxMemoryBytes,player:0,indices:[0,1]}));
      const oldQuery=await run(oldExe,["query-general-postflop-page",artifact,ask,answer]);
      row.oldQuery={...oldQuery,result:existsSync(answer)?(JSON.parse(readFileSync(answer)).node?.actions):null};
      const first=JSON.parse(readFileSync(ask)); first.path=[{kind:"action",index:1}]; writeFileSync(ask,JSON.stringify(first));
      const facing=await run(oldExe,["query-general-postflop-page",artifact,ask,answer]);
      row.oldFacing={code:facing.code,actions:facing.code===0?JSON.parse(readFileSync(answer)).node?.actions:null};
    }
    writeFileSync(join(root,"baselines.json"),JSON.stringify(progress,null,2));
    console.log(JSON.stringify({street,oldSolve,summary,oldQuery:row.oldQuery}));
  }
}
