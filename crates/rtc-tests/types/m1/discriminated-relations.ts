type Switch = { on: true; level: number } | { on: false; level: number };
type Kind = { kind: "a"; size: number } | { kind: "b"; size: number } | { kind: "c"; size: string };

declare const flag: { on: boolean; level: number };
const switched: Switch = flag;

declare const either: { kind: "a" | "b"; size: number };
const kinded: Kind = either;

declare const mixed: { kind: "a" | "c"; size: number };
const wrong: Kind = mixed;

export { switched, kinded, wrong };
