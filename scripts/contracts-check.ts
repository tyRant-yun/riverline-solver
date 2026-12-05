import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { z } from "zod";
import {
  engineCommandSchema,
  engineEventSchema,
  riverInputSchema,
} from "../contracts/solver/engine.ts";
import {
  explicitRiverSchema,
  nativeQuerySchema,
  nativePageSchema,
} from "../contracts/solver/river-tree.ts";
import {
  turnInputSchema,
  flopInputSchema,
  turnNodeSchema,
  turnPathSchema,
  turnPageSchema,
  turnPageQuerySchema,
} from "../contracts/solver/turn.ts";
import {
  wideFlopInputSchema,
  wideFlopPageSchema,
  wideFlopPageQuerySchema,
} from "../contracts/solver/turn.ts";
import {
  widePostflopInputSchema,
  widePostflopPageSchema,
  widePostflopPageQuerySchema,
  widePostflopProfileSchema,
} from "../contracts/solver/wide-postflop.ts";
import {
  generalPostflopInputSchema,
  generalPostflopPageSchema,
  generalPostflopPageQuerySchema,
  generalPostflopProfileSchema,
} from "../contracts/solver/general-postflop.ts";
import {
  compressedPostflopInputSchema,
  compressedPostflopPageSchema,
  compressedPostflopPageQuerySchema,
  compressedPostflopProfileSchema,
} from "../contracts/solver/general-postflop.ts";
const compressed = {
  "compressed-postflop": compressedPostflopInputSchema,
  "compressed-postflop-page": compressedPostflopPageSchema,
  "compressed-postflop-page-query": compressedPostflopPageQuerySchema,
  "compressed-postflop-profile": compressedPostflopProfileSchema,
};
const general = {
  "general-postflop": generalPostflopInputSchema,
  "general-postflop-page": generalPostflopPageSchema,
  "general-postflop-page-query": generalPostflopPageQuerySchema,
  "general-postflop-profile": generalPostflopProfileSchema,
};
const schemas = {
  command: engineCommandSchema,
  event: engineEventSchema,
  river: riverInputSchema,
  "river-tree": explicitRiverSchema,
  "native-query": nativeQuerySchema,
  "native-page": nativePageSchema,
  turn: turnInputSchema,
  flop: flopInputSchema,
  "turn-node": turnNodeSchema,
  "turn-path": turnPathSchema,
  "turn-page": turnPageSchema,
  "turn-page-query": turnPageQuerySchema,
};
const wide = {
  "flop-wide": wideFlopInputSchema,
  "flop-wide-page": wideFlopPageSchema,
  "flop-wide-page-query": wideFlopPageQuerySchema,
};
const postflop = {
  "wide-postflop": widePostflopInputSchema,
  "wide-postflop-page": widePostflopPageSchema,
  "wide-postflop-page-query": widePostflopPageQuerySchema,
  "wide-postflop-profile": widePostflopProfileSchema,
};
for (const [name, schema] of Object.entries({
  ...schemas,
  ...wide,
  ...postflop,
  ...general,
  ...compressed,
}))
  assert.deepEqual(
    z.toJSONSchema(schema),
    JSON.parse(
      readFileSync(
        new URL(`../contracts/solver/${name}.schema.json`, import.meta.url),
        "utf8",
      ),
    ),
    name,
  );
console.log(
  `${Object.keys(compressed).length} compressed-postflop, ${Object.keys(general).length} general-postflop, ${Object.keys(schemas).length} legacy, ${Object.keys(wide).length} wide-flop and ${Object.keys(postflop).length} wide-postflop schemas match their TypeScript sources`,
);
