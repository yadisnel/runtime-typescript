import type { Curve } from "./ecdsa.ts";

/** The curves of ECDSA, in the order of their numbers in the runtime. No program sees them. */
export const CURVES: readonly Curve[] = ["p256", "p384"];
