import assert from "node:assert/strict";
import {test} from "node:test";
import {lowConnectedThreeBetPreset} from "./hu_3bet_theory_preset.mjs";
test("default check changes only the defending seat's selected opening bets",()=>{
  const baseline=lowConnectedThreeBetPreset({riverJamRaise:true});
  const opt=lowConnectedThreeBetPreset({riverJamRaise:true,defenderCheck:["flop","river"]});
  assert.equal(baseline.flop,"0/3300/5000/-/-");
  assert.equal(opt.flop,"0/3300/-/-/-");
  assert.equal(opt.turn,baseline.turn);
  assert.equal(opt.river,"1/7500/-/100000/100000");
  assert.equal(lowConnectedThreeBetPreset({defender:0,defenderCheck:["turn"]}).turn,"0/-/6600/-/-");
  assert.throws(()=>lowConnectedThreeBetPreset({defenderCheck:["unknown"]}));
  assert.throws(()=>lowConnectedThreeBetPreset({defenderCheck:["flop","flop"]}));
});