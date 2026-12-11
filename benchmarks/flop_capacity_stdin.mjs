import {spawn} from "node:child_process";
import assert from "node:assert/strict";
const binary=process.argv[2];
assert.ok(binary);
const ranks="23456789TJQKA", suits="cdhs";
const label=c=>ranks[c>>2]+suits[c&3];
const board=["8h","7d","2c"];
const ranges=[[],[]];
for(let a=0;a<52;a++) for(let b=a+1;b<52;b++) {
  if(board.includes(label(a)) || board.includes(label(b))) continue;
  const hi=b>>2, lo=a>>2, gap=hi-lo, pair=hi===lo, broad=lo>=8, suited=a%4===b%4;
  const weights=[pair||broad?1:(hi>=11&&lo>=4)||(suited&&(gap<=3||hi>=10))?0.65:
    gap<=1&&lo>=6?0.25:0,pair||broad||hi===12?1:suited||(hi>=10&&lo>=4)||(gap<=2&&lo>=5)?0.7:
    hi>=9&&lo>=5?0.3:0];
  weights.forEach((w,p)=>{if(w) ranges[p].push(label(a)+label(b)+":"+w);});
}
assert.deepEqual(ranges.map(r=>r.length),[498,712]);
assert.ok(ranges.every(r=>r.join(",").length>4096));
function run(args,input){
  return new Promise((resolve,reject)=>{
    const cp=spawn(binary,args,{windowsHide:true,shell:false,stdio:"pipe"});
    const t=setTimeout(()=>cp.kill(),15_000);
    let stdout="",stderr="";
    cp.stdout.setEncoding("utf8").on("data",x=>{stdout+=x;if(stdout.length>8192) cp.kill();});
    cp.stderr.setEncoding("utf8").on("data",x=>{stderr+=x;if(stderr.length>8192) cp.kill();});
    cp.once("error",e=>{clearTimeout(t);reject(e);});
    cp.once("close",code=>{clearTimeout(t);resolve({code,stdout,stderr});});
    cp.stdin.on("error",e=>{if(e.code!=="EPIPE" && e.code!=="EINVAL") reject(e);});
    cp.stdin.end(input);
  });
}
const modes=["--memory-limit","134217728","flop-capacity-stdin"];
const one=["0/3300/-/-/-","0/7500/-/-/-","0/7500/-/-/-"];
const rich="1/3300,5000,7500,10000/3300,5000,7500,10000/5000,10000/5000,10000";
const frame=menus=>["riverline-flop-capacity/1",board.join(","),"500","9750","100",
  ...ranges.map(r=>r.join(",")),...menus].join("\n")+"\n";
const result=await run(modes,frame(one));
assert.equal(result.code,0,result.stderr);
assert.match(result.stderr,/^memory-limit\t134217728\r?\n$/);
assert.equal(result.stdout.trimEnd(),"flop-capacity/1\toop=498\tip=712\tnodes=57042\tforced=9507\thand_slots=69020820\tdense_actions=23006940\tlive_actions=21158060");
const noGuard=await run(modes.slice(2),frame(one));
assert.equal(noGuard.code,2);
assert.equal(noGuard.stdout,"");
const full=await run(modes,frame([rich,rich,rich]));
assert.equal(full.code,2);
assert.equal(full.stdout,"");
assert.match(full.stderr,/budget/);
console.log(result.stdout.trimEnd(), "complete rich-menu frame rejected on topology budget");
