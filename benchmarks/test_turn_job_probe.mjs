import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import os from "node:os";
import {createHash} from "node:crypto";
import {runTurn,reopenTurn} from "./turn_job_probe.mjs";

const [executable,python]=process.argv.slice(2).map(p=>path.resolve(p));
const args=["2c,3d,7h,9s","200","300","10","AcAd:1,QcQd:0.5","KcKd:1,AcKs:0.25","0/5000/-/-/-","0/5000/-/-/-","1000","0.2"];
if(process.argv[4]==="reopen"){
  const x=await reopenTurn(process.argv[5],process.argv[6],args);
  assert.equal(x.cases[0].nodes.length,582);
  console.log(JSON.stringify(x.manifest));
  process.exit(0);
}
const outputRoot=await fs.mkdtemp(path.join(os.tmpdir(),"riverline-independent-jobs-"));
const engineSha256=createHash("sha256").update(await fs.readFile(executable)).digest("hex");
const fixture={executable,python,outputRoot,engineSha256,args,timeoutMs:20000};
try{
  const empty=async()=>assert.deepEqual(await fs.readdir(outputRoot),[]);
  await assert.rejects(runTurn({...fixture,executable:executable+".absent"}),/ENOENT/); await empty();
  await assert.rejects(runTurn({...fixture,engineSha256:"0".repeat(64)}),/engine identity/); await empty();
  const missed=args.slice();missed[8]="1";missed[9]="0";
  await assert.rejects(runTurn({...fixture,args:missed}),/accuracy target not reached/); await empty();
  const controller=new AbortController();
  await assert.rejects(runTurn({...fixture,signal:controller.signal,onSolverStart:()=>controller.abort()}),/abort/i); await empty();
  await assert.rejects(runTurn({...fixture,timeoutMs:1}),/deadline|command failed/i); await empty();
  const completed=await runTurn(fixture);
  const reopened=JSON.parse(execFileSync(process.execPath,[process.argv[1],executable,python,"reopen",outputRoot,completed.id],{encoding:"utf8",windowsHide:true}));
  assert.deepEqual(reopened,completed.manifest);
  assert.deepEqual(await fs.readdir(outputRoot),[completed.id]);
  await assert.rejects(reopenTurn(outputRoot,completed.id,missed),/identity/);
  await fs.appendFile(path.join(outputRoot,completed.id,"turn.tsv"),"\n");
  await assert.rejects(reopenTurn(outputRoot,completed.id,args),/hash/);
  console.log(JSON.stringify({missingEngine:"refused",wrongEngine:"refused",qualityMiss:"no artifact",cancel:"no artifact",deadline:"no artifact",reopen:"verified in new process",tamper:"rejected",...reopened}));
}finally{await fs.rm(outputRoot,{recursive:true,force:true});}
