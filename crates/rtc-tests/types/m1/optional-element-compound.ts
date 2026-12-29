// `held["count"] *= 2` reads a property that may be missing, as `held.count *= 2` does (known-differences.md).
interface Held { count?: number }
declare const held: Held;
held["count"] *= 2;
export const whole: number = (held["count"] += 1);
