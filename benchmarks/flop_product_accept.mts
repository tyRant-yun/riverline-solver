import assert from "node:assert/strict";
import path from "node:path";
import fs from "node:fs";
import {pathToFileURL} from "node:url";
const [root, filename] = process.argv.slice(2);
const url=s=>pathToFileURL(path.resolve(root,s)).href;
const [{completeNodePage},{projectTurnPage,turnSelection},{generalPostflopPageSchema}]=await Promise.all([
  import(url('runtime/analysis/complete-node-page.ts')),
  import(url('runtime/analysis/turn-query.ts')),
  import(url('contracts/solver/general-postflop.ts')),
]);
const x=JSON.parse(fs.readFileSync(filename,'utf8'));
const close=(a,b)=>assert.ok(Math.abs(a-b)<1e-8,a+" differs from "+b);
assert.equal(x.audit.nodes,57042);
assert.equal(x.nodes.length,7);
let checked=0;
for(const [ix,n] of x.nodes.entries()){
  const totalEv=[];
  for(const player of [0,1]){
    const a={player,combos:n.privateCards[player],offset:0,limit:100};
    const s=turnSelection(x,n.privateCards,a);
    const page=generalPostflopPageSchema.parse(completeNodePage(n,8,s.selection));
    const result=projectTurnPage({ref:{id:'independent-snapshot-probe',version:1},metricDefinition:{}},x,a,s,page);
    assert.deepEqual(result.node.board,n.board);
    assert.deepEqual(result.node.path,n.path);
    assert.deepEqual(result.node.actions,n.actions);
    assert.equal(result.node.actor,n.player);
    close(result.node.potBb,[2,3,4,4,6,6,6][ix]);
    assert.deepEqual(result.node.returnedBb, ix===6 ? [1,0] : [0,0]);
    assert.equal(result.items.length,n.privateCards[player].length);
    let ev=0, mass=0;
    for(const row of result.items){
      if(row.availability==="available"){
        assert.ok(Number.isFinite(row.evBb)&&row.equity>=0&&row.equity<=1);
        if(player===n.player){
          close(row.allocation.reduce((s,v)=>s+v,0),1);
          close(row.evBb,row.actionEvBb.reduce((s,v,i)=>s+v*row.allocation[i],0));
        }else{assert.equal(row.allocation,null);}
        ev+=row.evBb*row.compatibleMass;
        mass+=row.compatibleMass;
      }else{assert.equal(row.evBb,null);}
    }
    if(mass>0)totalEv.push(ev/mass);
    if(n.kind==='chance'){
      assert.equal(result.node.chanceCards.length,52-n.board.length);
      if(mass>0)close(result.node.chanceCards.reduce((s,c)=>s+c.probability,0),1);
    }
    checked++;
  }
  if(!n.path.length){
    assert.equal(totalEv.length,2);
    close(totalEv[0]+totalEv[1],2);
  }
}
assert.deepEqual(x.nodes.map(n=>[n.kind,n.board.length]),[
  ["decision",3],["decision",3],["chance",3],["decision",4],
  ["chance",4],["decision",5],["terminal",5],
]);
console.log(JSON.stringify({pages:checked,paths:x.nodes.map(n=>({street:n.board.length,kind:n.kind,board:n.board,actions:n.actions,chanceCount:n.chanceCards.length})),audit:x.audit}));
