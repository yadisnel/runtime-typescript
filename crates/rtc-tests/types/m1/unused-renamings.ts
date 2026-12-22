// A signature without a body that gives a property another name and does not read it (TS2842).
type Named = { name: string; inner: { deep: number } };
export type Plain = ({ name: alias }: Named) => void;
export type Read = ({ name: alias }: Named) => typeof alias;
export type Made = new ({ name: alias }: Named, other: typeof alias) => Named;
export type Unmade = new ({ name: alias }: Named) => Named;
export type Kept = ({ name }: Named) => void;
export type Nested = ({ inner: { deep: low } }: Named) => void;
export type Listed = ([{ name: first }]: Named[]) => void;
export interface Signatures {
  ({ name: alias }: Named): void;
  new ({ name: alias }: Named): Named;
  method({ name: alias }: Named): void;
  reader({ name: alias }: Named): typeof alias;
}
export declare function outside({ name: alias }: Named): void;
export function inside({ name: alias }: Named): void {}
