import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import os from "node:os";
import {fileURLToPath} from "node:url";
import {createHash} from "node:crypto";
import {runTurn} from "./turn_job_probe.mjs";
const dir=path.dirname(fileURLToPath(import.meta.url));
const [productRoot,executable,python]=process.argv.slice(2,5).map(x=>path.resolve(x));
const cases=JSON.parse(await fs.readFile(path.join(dir,"turn-cutover-cases.json"),"utf8"));
const outputRoot=await fs.mkdtemp(path.join(os.tmpdir(),"riverline-turn-cutover-"));
const engineSha256=createHash("sha256").update(await fs.readFile(executable)).digest("hex");
try {
  for(const {name,args,pages} of cases) {
    const solve=await runTurn({executable,python,args,outputRoot,engineSha256,timeoutMs:20000});
    const pp=JSON.parse(execFileSync(process.execPath,[
      path.join(productRoot,"node_modules","tsx","dist","cli.mjs"),path.join(dir,"turn_product_accept.cjs"),
      productRoot,path.join(outputRoot,solve.id,"view.json"),
    ],{encoding:"utf8",windowsHide:true}));
    assert.equal(pp.pages,pages);
    console.log(JSON.stringify({name,rounds:solve.manifest.rounds,halfNashConvCbb:solve.manifest.halfNashConvCbb,pages,nodes:pp.nodes}));
  }
}finally{await fs.rm(outputRoot,{recursive:true,force:true});}
