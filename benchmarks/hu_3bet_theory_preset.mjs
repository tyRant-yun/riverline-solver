// Board-specific sizing candidates, not a production default or a solved policy.
// Seat 0 is BB, the preflop 3-bettor; seat 1 is SB, the preflop caller.
// Default-check removes only open betting sizes on the selected street.
// Raises after an opposing bet are separate and are not changed by that switch.
export const streets = ["flop", "turn", "river"];
export function lowConnectedThreeBetPreset({defenderCheck=[], riverJamRaise=false, defender=1}={}) {
  if (defender!==0 && defender!==1) throw Error("invalid defender seat");
  if (!Array.isArray(defenderCheck) || new Set(defenderCheck).size!==defenderCheck.length ||
      defenderCheck.some(s=>!streets.includes(s))) throw Error("invalid check streets");
  const opens=[["3300","5000"],["6600","6600"],["7500","7500"]];
  return Object.fromEntries(streets.map((street,i)=>{
    const bet=opens[i].slice();
    if (defenderCheck.includes(street)) bet[defender]="-";
    // 1000% after matching clips to the exact remaining stack on this
    // particular 20bb pot / 90bb behind fixture. Not a universal jam token.
    const jam=street==="river" && riverJamRaise;
    return [street,[jam?1:0,...bet,jam?"100000":"-",jam?"100000":"-"].join("/")];
  }));
}