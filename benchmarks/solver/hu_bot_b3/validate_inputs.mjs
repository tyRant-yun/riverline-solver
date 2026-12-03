// Exact product Bot/2 strict schema, offline only. Never sends cases to a Bot.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
const [product, casesPath] = process.argv.slice(2);
const { botRequestSchema } = await import(pathToFileURL(path.join(product, 'contracts/bot.ts')).href);
const bundle = JSON.parse(fs.readFileSync(casesPath, 'utf8'));
assert.equal(bundle.contract, 'riverline-hu-terminal-guard-cases/1');
assert.ok(bundle.cases.length >= 12);
assert.equal(new Set(bundle.cases.map(c => c.id)).size, bundle.cases.length);
for (const c of bundle.cases) {
  botRequestSchema.parse(c.input);
  assert.equal(c.input.contract, 'riverline-bot/2');
  assert.equal(c.input.originPlayers, 2);
  assert.equal(c.input.budgetMs, 100);
  assert.deepEqual(c.input.startingStacks, [10000, 10000]);
  assert.ok(['eligible', 'ineligible'].includes(c.expected.eligibility));
  assert.ok([null, 0, 0.5, 1].includes(c.expected.minEquity));
  assert.equal(typeof c.expected.overrideBaseFold, 'boolean');
  const call = c.input.legal.find(a => a.kind === 'call');
  if (c.expected.eligibility === 'eligible') {
    assert.equal(c.input.street, 3);
    assert.ok(call?.amount > 0);
    assert.equal(c.expected.opponentCombosChecked, 990);
    assert.equal(c.expected.overrideBaseFold, !c.expected.canLose && c.expected.callMinusFoldLowerBoundCentibb >= 1);
    assert.equal(c.expected.callMinusFoldLowerBoundCentibb,
      Math.floor(c.expected.minEquity * (c.input.pot + call.amount)) - call.amount);
  } else {
    assert.equal(c.expected.overrideBaseFold, false);
    assert.equal(c.expected.canLose, null);
    assert.equal(c.expected.minEquity, null);
    assert.equal(c.expected.callMinusFoldLowerBoundCentibb, null);
    assert.ok(c.input.street !== 3 || !call);
  }
}
console.log(JSON.stringify({passed: bundle.cases.length, node: process.version}));
