import type { Level } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";

/** A level a group can study for: every Cambridge level, not the reasoning test. */
export type GroupLevel = Exclude<Level, "IQ">;

/** The levels of a group with their Cambridge names, from the youngest up. */
export const GROUP_LEVELS: Record<GroupLevel, string> = {
  PRE_A1_STARTERS: LEVEL_NAMES.PRE_A1_STARTERS,
  A1_MOVERS: LEVEL_NAMES.A1_MOVERS,
  A2_FLYERS: LEVEL_NAMES.A2_FLYERS,
  A2_KEY: LEVEL_NAMES.A2_KEY,
  B1_PRELIMINARY: LEVEL_NAMES.B1_PRELIMINARY,
  B2_FIRST: LEVEL_NAMES.B2_FIRST,
  C1_ADVANCED: LEVEL_NAMES.C1_ADVANCED,
  C2_PROFICIENCY: LEVEL_NAMES.C2_PROFICIENCY,
};

/** Whether a picked value is a level of a group. */
export function isGroupLevel(value: string): value is GroupLevel {
  return Object.hasOwn(GROUP_LEVELS, value);
}
