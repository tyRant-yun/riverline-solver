import assert from "node:assert/strict";
import {openProjectedStudy} from "./turn_study_probe.mjs";
import {runTurn} from "./turn_job_probe.mjs";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";

const [productRoot,executable,python]=process.argv.slice(2,5).map(x=>path.resolve(x));
const args=["2c,3d,7h,9s","200","300","10","AcAd:1,QcQd:0.5","KcKd:1,AcKs:0.25","0/5000/-/-/-","0/5000/-/-/-","1000","0.2"];
async function useStudy(outputRoot,id){
  const workbench=await openProjectedStudy({productRoot,outputRoot,id,args});
  const root=workbench.query({combos:["AcAd","QcQd"],player:0});
  assert.deepEqual(root.node.board,args[0].split(","));
  assert.equal(root.node.actor,0);
  assert.equal(root.node.actions.length,2);
  assert.ok(root.items.every(r=>r.availability==="available"&&r.allocation.length===2&&Number.isFinite(r.evBb)));
  const response=workbench.query({path:[{kind:"action",index:0}],combos:["KcKd"],player:1});
  assert.equal(response.node.actor,1);
  const chance=workbench.query({path:[{kind:"action",index:0},{kind:"action",index:0}],combos:["AcAd"],player:0});
  assert.equal(chance.node.kind,"chance");
  const next=workbench.query({path:[{kind:"action",index:0},{kind:"action",index:0},{kind:"deal",card:"Jc"}],combos:["AcAd"],player:0});
  assert.equal(next.node.board.at(-1),"Jc");
  assert.ok(Number.isFinite(next.items[0].evBb));
  assert.throws(()=>workbench.query({path:[{kind:"deal",card:"2c"}]}),/not in saved/);
  return {root:root.items,response:response.node.actor,river:next.node.board,receipt:workbench.manifest};
}
if(process.argv[5]==="reopen"){
  console.log(JSON.stringify(await useStudy(process.argv[6],process.argv[7])));
}else{
  const outputRoot=await fs.mkdtemp(path.join(os.tmpdir(),"riverline-independent-study-"));
  try{
    const engineSha256=createHash("sha256").update(await fs.readFile(executable)).digest("hex");
    const job=await runTurn({executable,python,args,outputRoot,engineSha256,timeoutMs:20000});
    const first=await useStudy(outputRoot,job.id);
    const tsxCli=path.join(productRoot,"node_modules","tsx","dist","cli.mjs");
    const reopened=JSON.parse(execFileSync(process.execPath,[tsxCli,process.argv[1],productRoot,executable,python,"reopen",outputRoot,job.id],{encoding:"utf8",windowsHide:true}));
    assert.deepEqual(reopened,first);
    console.log(JSON.stringify({paths:["turn-root","turn-response","chance","river-root"],reopened:true,rounds:first.receipt.rounds,halfNashConvCbb:first.receipt.halfNashConvCbb}));
  }finally{await fs.rm(outputRoot,{recursive:true,force:true});}
}
