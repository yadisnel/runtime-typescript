// The utility types of the library: what each gives, the number of its type arguments and what they have to fit.
class Tag {
  #mark = 1;
  constructor(
    readonly name: string,
    readonly size?: number,
  ) {}
  get mark(): number {
    return this.#mark;
  }
}
type Named = (this: Tag, count: number) => string;
interface Overloaded {
  (value: string): number;
  (value: number): string;
}
interface Maker {
  new (text: string): Tag;
}
declare const values: {
  awaited: Awaited<Promise<Promise<string>>>;
  capital: Capitalize<"left" | "right">;
  lower: Lowercase<"LEFT">;
  upper: Uppercase<"left">;
  uncapital: Uncapitalize<"Left">;
  built: ConstructorParameters<typeof Tag>;
  made: ConstructorParameters<Maker>;
  instance: InstanceType<typeof Tag>;
  maker: InstanceType<Maker>;
  same: NoInfer<string>;
  called: Parameters<Named>;
  overloaded: ReturnType<Overloaded>;
  either: ReturnType<Named | (() => boolean)>;
  receiver: ThisParameterType<Named>;
  free: OmitThisParameter<Named>;
};
export const awaited: number = values.awaited;
export const capital: "Left" = values.capital;
export const lower: "Left" = values.lower;
export const upper: "LEFT" = values.upper;
export const uncapital: "Left" = values.uncapital;
export const built: [string] = values.built;
export const made: [string] = values.made;
export const instance: string = values.instance;
export const maker: Tag = values.maker;
export const same: number = values.same;
export const called: [string] = values.called;
export const overloaded: number = values.overloaded;
export const either: string = values.either;
export const receiver: string = values.receiver;
export const free: (count: string) => string = values.free;

export type Few = Record<"a">;
export type None = Partial;
export type Many = Partial<Tag, Tag>;
export type NoKey = Pick<{ a: 1 }, "b">;
export type NotKey = Record<boolean, 1>;
export type NotText = Uppercase<1>;
export type NotFunction = ReturnType<string>;
export type NotClass = InstanceType<() => Tag>;
export type Open<T> = ReturnType<T>;
export type Held<T extends string> = Uppercase<T>;
export const held: Held<"a"> = "a";

declare function choose<T extends string>(all: T[], first: NoInfer<T>): T;
choose(["a", "b"], "c");
