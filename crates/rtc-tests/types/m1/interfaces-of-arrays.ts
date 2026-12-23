interface Leaf { value: number }
type Tree = Leaf | Trees;
interface Trees extends Array<Tree> {}
declare const plain: Tree[];
export const a: Trees = plain;
declare const leaves: Leaf[];
export const b: Trees = leaves;
export const c: Trees = [];
interface Numbers extends Array<number> {}
declare const numbers: number[];
export const d: Numbers = numbers;
interface Either extends Array<number | string> {}
export const e: Either = numbers;
export const f: Numbers = ["x"];
declare const either: (number | string)[];
export const g: Numbers = either;
interface Tagged extends Array<number> {
  tag: string;
}
export const h: Tagged = numbers;
interface Every {
  every<S extends number>(test: (value: number) => value is S): this is S[];
  every(test: (value: number) => boolean): boolean;
}
export const i: Every = numbers;
export const j: Every = either;
