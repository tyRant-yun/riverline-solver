import { z } from "zod";
import { explicitRiverSchema } from "./river-tree.ts";
import { wideFlopPageQuerySchema, wideFlopPageSchema } from "./turn.ts";

// Version 7 has its own identity. The old street and paging contracts retain
// their original widths, action counts and native memo bindings.
export const widePostflopInputSchema = explicitRiverSchema
  .extend({
    schemaVersion: z.literal(7),
    board: z
      .array(z.string().regex(/^[2-9TJQKA][cdhs]$/))
      .min(3)
      .max(4),
    turnBets: z.tuple([
      z.number().int().nonnegative().max(1_000_000),
      z.number().int().nonnegative().max(1_000_000),
    ]),
    riverBets: z.tuple([
      z.number().int().nonnegative().max(1_000_000),
      z.number().int().nonnegative().max(1_000_000),
    ]),
    limits: explicitRiverSchema.shape.limits
      .extend({
        maxMemoryBytes: z.number().int().min(1).max(2_147_483_648),
        maxSeconds: z.number().int().min(1).max(600),
      })
      .strict(),
    locks: explicitRiverSchema.shape.locks
      .unwrap()
      .element.extend({
        path: z.array(z.number().int().min(0).max(15)).max(16),
        allocations: z.record(
          z.string().regex(/^(?:[2-9TJQKA][cdhs]){2}$/),
          z.array(z.number().finite().min(0).max(1)).min(1).max(16),
        ),
      })
      .strict()
      .array()
      .max(128)
      .default([]),
  })
  .strict();
export type WidePostflopInput = z.infer<typeof widePostflopInputSchema>;
export const widePostflopProfileSchema = widePostflopInputSchema
  .pick({ treeLines: true, turnBets: true, riverBets: true })
  .extend({ kind: z.literal("hu-wide-postflop/7") })
  .strict();
export type WidePostflopProfile = z.infer<typeof widePostflopProfileSchema>;
export const widePostflopPageQuerySchema = wideFlopPageQuerySchema
  .extend({ schemaVersion: z.literal(7) })
  .strict();
export type WidePostflopPageQuery = z.infer<typeof widePostflopPageQuerySchema>;
export const widePostflopPageSchema = wideFlopPageSchema
  .extend({
    schemaVersion: z.literal(7),
    node: wideFlopPageSchema.shape.node
      .extend({
        actions: z.array(z.string()).max(16),
      })
      .strict(),
    rows: wideFlopPageSchema.shape.rows.element
      .extend({
        strategy: z
          .array(z.number().finite().min(0).max(1.000001))
          .max(16)
          .nullable(),
        actionEv: z.array(z.number().finite()).max(16).nullable(),
      })
      .strict()
      .array()
      .max(100),
    aggregate: wideFlopPageSchema.shape.aggregate
      .extend({
        frequencies:
          wideFlopPageSchema.shape.aggregate.shape.frequencies.element
            .array()
            .max(16),
      })
      .strict(),
  })
  .strict();
export type WidePostflopPage = z.infer<typeof widePostflopPageSchema>;
