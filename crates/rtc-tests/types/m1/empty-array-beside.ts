// An `[]` beside an array: `never[]` is a subtype of any array, so the value has the type of the other one.
declare const names: string[] | undefined;
declare const numbers: readonly number[] | null;
declare const some: boolean;

const all = names ?? [];
all.push("a");
all.push(1);

const kept = numbers || [];
kept.push(1);

const chosen = some ? names ?? [] : [];
const first: string = chosen[0];

const lists = [["a"], [], names ?? []];
lists[0]?.push(2);

const apart = some ? [] : 1;
const wrong: string = apart;

export { all, kept, chosen, first, lists, wrong };
