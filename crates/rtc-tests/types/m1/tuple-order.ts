// In a tuple type nothing but a required element follows the rest element, and none of those follows one that may be left
// out.
type TwoRests = [...string[], ...number[]];
type OptionalAfterRest = [...string[], 1?];
type RequiredAfterOptional = [1?, 2];
type FixedAfterRest = [...string[], ...[1, 2]];
type OpenAfterRest = [...string[], ...[1, ...number[]]];
type ThreeRests = [...1[], ...2[], ...3[]];
type NoList = [1, ...string];
type Unbound<T> = [1, ...T];
type Repeated<T extends unknown[]> = [...T, ...T, ...string[], ...T];
type Labelled = [first: 1, ...middle: string[], ...last: 2[]];
type ReadonlyList = [1, ...(readonly string[]), 2];

declare let both: Partial<[1, 2]>;
const bothShown: null = both;
declare let texts: Partial<string[]>;
const textsShown: null = texts;
declare let open: Partial<[boolean, ...string[]]>;
const openShown: null = open;
declare let needed: Required<[1, 2?, ...string[]]>;
const neededShown: null = needed;
type Loose<T> = { [K in keyof T]?: T[K] };
declare let loose: Loose<[boolean, ...string[], number]>;
const looseShown: null = loose;

type Ends = (...given: [...string[], number]) => void;
declare let ends: Ends;
declare let pair: (text: string, count: number) => void;
declare let any: (...given: (string | number)[]) => void;
declare let text: (text: string) => void;
declare let count: (count: number) => void;
ends = () => {};
ends = (one: string | number) => void one;
ends = (...given: (string | number)[]) => void given;
ends = (...given: [...string[], number]) => void given;
ends = (one: string | number, ...given: (string | number)[]) => void [one, given];
pair = ends;
ends = pair;
count = ends;
text = ends;
any = ends;
ends = any;
declare let begins: (first: boolean, ...given: [...string[], number]) => void;
begins(true, "a", 1);
begins(true, "a");
begins();
const [flag, ...others]: Parameters<typeof begins> = [true, 1];
const othersShown: null = others;

type AfterFirst<T> = T extends [infer H, ...(infer R)] ? [R, H] : 0;
const after: AfterFirst<[1, 2, 3]> = [[2, 3], 1];
const wrongAfter: AfterFirst<[1, 2, 3]> = [[2], 1];
declare const never: (...given: never) => void;
const taken: typeof never = ends;

void [after, wrongAfter, taken, bothShown, textsShown, openShown, neededShown, looseShown, flag, othersShown];
