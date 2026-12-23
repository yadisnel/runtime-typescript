// `target op= value` reads the target first: an element or an optional property may be missing, unless `+=` joins text.
declare const numbers: number[];
declare const words: string[];
declare let at: number;
declare const fixed: number;
declare const bytes: Uint8Array;
declare const pair: [number, string];
interface Held { count?: number; total: number; next?: Held; text?: string }
declare const held: Held;
numbers[at] += 1; numbers[at] -= 1; words[at] += "x"; words[at] += 1;
if (numbers[0] !== undefined) { numbers[0] += 1; }
if (numbers[fixed] !== undefined) { numbers[fixed] += 1; }
if (numbers[at] !== undefined) { numbers[at] += 1; }
numbers[2] = 1; numbers[2] += 1;
numbers[3]! += 1;
pair[0] += 1;
export const whole: number = (numbers[1] += 2);
bytes[at] += 1; bytes[at] ||= 1; bytes[at] ??= 1;
held.count += 1; held.total += 1; held["count"] *= 2; held.text += "x";
if (held.count !== undefined) { held.count += 1; }
held.next.count += 1;
numbers[fixed] = 1; numbers[fixed]++; numbers[at] = 1; numbers[at]++;
numbers[4] = 1; export const four: number = numbers[4];
