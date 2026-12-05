import { z } from "zod";
import { riverInputSchema } from "./engine.ts";
import {
  widePostflopPageSchema,
  widePostflopPageQuerySchema,
} from "./wide-postflop.ts";

// Separate identity: configurable menus on every remaining street; no implicit checkdown.
// Size syntax is the pinned upstream grammar, never executable code or hand-class rules.
export const streetMenuSchema = z
  .object({ bet: z.string().max(160), raise: z.string().max(160) })
  .strict();
export const generalPostflopInputSchema = riverInputSchema
  .omit({ sizes: true })
  .extend({
    schemaVersion: z.literal(8),
    board: z
      .array(z.string().regex(/^[2-9TJQKA][cdhs]$/))
      .min(3)
      .max(5),
    streetMenus: z
      .object({
        flop: z.tuple([streetMenuSchema, streetMenuSchema]),
        turn: z.tuple([streetMenuSchema, streetMenuSchema]),
        river: z.tuple([streetMenuSchema, streetMenuSchema]),
      })
      .strict(),
    limits: riverInputSchema.shape.limits
      .extend({
        maxMemoryBytes: z.number().int().min(1).max(2_147_483_648),
        maxSeconds: z.number().int().min(1).max(600),
      })
      .strict(),
    locks: z.tuple([]).default([]),
  })
  .strict();
export type GeneralPostflopInput = z.infer<typeof generalPostflopInputSchema>;
export const generalPostflopProfileSchema = generalPostflopInputSchema
  .pick({ streetMenus: true })
  .extend({ kind: z.literal("hu-general-postflop/8") })
  .strict();
export const generalPostflopPageQuerySchema = widePostflopPageQuerySchema
  .extend({ schemaVersion: z.literal(8) })
  .strict();
export const generalPostflopPageSchema = widePostflopPageSchema
  .extend({ schemaVersion: z.literal(8) })
  .strict();
export type GeneralPostflopPageQuery = z.infer<
  typeof generalPostflopPageQuerySchema
>;
export type GeneralPostflopPage = z.infer<typeof generalPostflopPageSchema>;

// Separate compressed storage identity and resource envelope; schema8 is unchanged.
export const compressedPostflopInputSchema = generalPostflopInputSchema
  .extend({
    schemaVersion: z.literal(9),
    limits: generalPostflopInputSchema.shape.limits
      .extend({
        maxMemoryBytes: z.number().int().min(1).max(4_294_967_296),
      })
      .strict(),
  })
  .strict();
export type CompressedPostflopInput = z.infer<
  typeof compressedPostflopInputSchema
>;
export const compressedPostflopProfileSchema = generalPostflopProfileSchema
  .extend({
    kind: z.literal("hu-compressed-postflop/9"),
  })
  .strict();
export const compressedPostflopPageQuerySchema = generalPostflopPageQuerySchema
  .extend({
    schemaVersion: z.literal(9),
    maxMemoryBytes: z.number().int().min(1).max(4_294_967_296),
  })
  .strict();
export const compressedPostflopPageSchema = generalPostflopPageSchema
  .extend({ schemaVersion: z.literal(9) })
  .strict();
