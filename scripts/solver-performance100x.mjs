// Frozen inputs and serial experiments. Never reads the user's solution library.
import {mkdirSync,readFileSync,writeFileSync,existsSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
const dir=resolve('.artifacts/performance100x'); mkdirSync(dir,{recursive:true});
const limits={maxIterations:20,targetExploitability:0.005,maxMemoryBytes:2147483648,maxSeconds:30};
const cards=[...'23456789TJQKA'].flatMap(r=>[...'cdhs'].map(s=>r+s));
function full(board){const c=cards.filter(c=>!board.includes(c));return Object.fromEntries(c.flatMap((a,i)=>c.slice(i+1).map(b=>[a+b,1])));}
const flopBoard=['2c','7d','Jh'];
const flop={schemaVersion:6,caseId:'perf-full-flop-1176',board:flopBoard,pot:200,stack:2000,ranges:[full(flopBoard),full(flopBoard)],flopBets:[100,100],turnBets:[150,150],riverBets:[225,225],limits};
const turnBoard=[...flopBoard,'9s'];
const turn={schemaVersion:4,caseId:'perf-turn-128',board:turnBoard,pot:200,stack:2000,ranges:[Object.fromEntries(Object.entries(full(turnBoard)).slice(0,128)),Object.fromEntries(Object.entries(full(turnBoard)).slice(400,528))],turnBets:[100,100],riverBets:[150,150],limits:{...limits,maxMemoryBytes:268435456}};
const oracle=JSON.parse(readFileSync('benchmarks/solver/flop-cases.json','utf8'));
const control={...oracle.cases.find(x=>x.caseId==='F02-flop-bet'),limits:{...oracle.limits,maxSeconds:30}};
const cases={flop,turn,control};
// One bounded convergence run after the short throughput pilots. Identical game
// and target; only the explicit resource budget/iteration cap differ.
cases['flop-convergence']={...flop,limits:{...limits,maxIterations:5000,maxSeconds:120}};
cases['turn-convergence']={...turn,limits:{...turn.limits,maxIterations:10000}};
// Product-shaped supplementary proxy: original source range weights are absent.
// Uniform full ranges are explicitly a different input, never the historical run.
const proxyBoard=['Ad','3h','7c'];
const proxyMenu=()=>[{bet:'50%',raise:'1000c1r'},{bet:'50%',raise:'1000c1r'}];
cases['compressed-proxy']={schemaVersion:9,caseId:'perf-compressed-uniform-proxy',board:proxyBoard,pot:2000,stack:9000,ranges:[full(proxyBoard),full(proxyBoard)],streetMenus:{flop:proxyMenu(),turn:proxyMenu(),river:proxyMenu()},limits:{...limits,maxMemoryBytes:4294967296,maxIterations:2,targetExploitability:0.5}};
const [mode='generate',backend='baseline',name='flop',tag='pilot',interval='10']=process.argv.slice(2);
if(mode==='build'){
 if(!['baseline','parallel','native'].includes(backend))throw Error('baseline | parallel | native');
 const env={...process.env,CARGO_TARGET_DIR:resolve(dir,backend)};
 delete env.RUSTFLAGS; delete env.CARGO_ENCODED_RUSTFLAGS;
 delete env.CARGO_PROFILE_RELEASE_LTO; delete env.CARGO_PROFILE_RELEASE_CODEGEN_UNITS;
 if(backend==='native')Object.assign(env,{RUSTFLAGS:'-C target-cpu=native',CARGO_PROFILE_RELEASE_LTO:'thin',CARGO_PROFILE_RELEASE_CODEGEN_UNITS:'1'});
 const task={baseline:'performance-build',parallel:'performance-parallel-build',native:'performance-fast-build'}[backend];
 const r=spawnSync(process.execPath,['scripts/solver-tool.mjs',task],{env,stdio:'inherit',windowsHide:true});
 if(r.error||r.status!==0)throw Error(r.error??`build exited ${r.status}`);
}else if(mode==='generate'){
 for(const [name,input] of Object.entries(cases)){
  const bytes=JSON.stringify(input);writeFileSync(resolve(dir,`${name}.json`),bytes);
  console.log(name,createHash('sha256').update(bytes).digest('hex'));
 }
}else if(mode==='run'){
 const binary=resolve(dir,backend,'release/performance-probe.exe');
 const output=resolve(dir,`${name}.${backend}.${tag}.json`);
 if(existsSync(output)||existsSync(output+'.native'))throw Error('refusing overwrite; choose a fresh tag');
 const started=performance.now();
 const input=JSON.parse(readFileSync(resolve(dir,`${name}.json`),'utf8'));
 const r=spawnSync(binary,[resolve(dir,`${name}.json`),output,interval],{encoding:'utf8',windowsHide:true,timeout:(input.limits.maxSeconds+30)*1000,env:{...process.env,RAYON_NUM_THREADS:process.env.RAYON_NUM_THREADS??'8'}});
 writeFileSync(output+'.stderr.txt',r.stderr??'');
 if(r.error||r.status!==0)throw Error(r.error??r.stderr);
 const result=JSON.parse(readFileSync(output,'utf8'));
 const digest=file=>createHash('sha256').update(readFileSync(file)).digest('hex');
 const summary={backend,name,tag,binarySha256:digest(binary),inputSha256:digest(resolve(dir,`${name}.json`)),wallMs:performance.now()-started,iterations:result.iterations,quality:result.exploitability,reached:result.qualityReached,memoryBytes:result.memoryBytes,peakWorkingSetBytes:result.peakWorkingSetBytes,phasesMs:result.phasesMs};
 console.log(JSON.stringify(summary));writeFileSync(output+'.summary.json',JSON.stringify(summary,null,2));
}else throw Error('generate | build BACKEND | run BACKEND CASE TAG CHECK_INTERVAL');
