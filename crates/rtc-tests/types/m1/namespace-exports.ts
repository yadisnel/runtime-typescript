// @filename: constants.ts
export const COFFEE = 0;
export const TEA = 1;
// @filename: drink.ts
export type Drink = 0 | 1;
export * as Drink from "./constants";
// @filename: shadow.ts
import * as Shadow from "./constants";
interface Shadow {
  label: string;
}
const labelled: Shadow = { label: "" };
const tea: number = Shadow.TEA;
export { Shadow, labelled, tea };
// @filename: main.ts
import { Drink } from "./drink";
import { Shadow } from "./shadow";
import * as Original from "./constants";
const chosen: Drink = Drink.TEA;
const wrong: string = Drink.COFFEE;
const shaded: Shadow = { label: "" };
const viaShadow: number = Shadow.COFFEE;
const typed: Original = 1;
export { chosen, wrong, shaded, viaShadow, typed };
