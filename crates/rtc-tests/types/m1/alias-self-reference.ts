// Each form of an alias that needs itself, and of one that only names itself.
interface Box<T> {
  a: T;
}
type Id<T> = T;

type A1 = A1 extends string ? 1 : 2;
type A2 = string extends A2 ? 1 : 2;
type A3 = 1 extends 1 ? A3 : 2;
type A4 = 1 extends 1 ? keyof A4 : 2;
type A5 = { a: A5 }["a"];
type A6 = [A6][0];
type A7 = keyof A7[];
type A8 = `x${keyof A8[]}`;
type A9 = `x${[A9]["length"]}`;
type A10 = Box<keyof A10>;
type A11 = Box<`${A11}`>;
type A12 = Id<A12>;
type A13 = `x${Id<A13>}`;
type A14 = `x${B14}`;
type B14 = A14 | "b";
type A15 = `x${B15}`;
type B15 = { a: A15 }["a"];
type A16 = { [K in B16]: 1 };
type B16 = keyof A16;
type A17 = { [K in Extract<keyof A17, string>]: 1 };
type A18<T> = { [K in keyof A18<T>]: 1 };
type A19<T> = `x${A19<T>}`;
type A20<T extends string> = T extends `${infer H}${infer R}` ? `${H}-${A20<R>}` : T;
type A21<T extends A21<T>> = T;
type A22<T extends { a: A22<T> }> = T;
type A23<T extends keyof A23<T>> = { a: T };
type A24 = (a: A24) => void;
type A25 = { a: `x${A25}` };
type A26 = { [K in "a"]: A26 };
type A27 = { [K in "a" as `${K}`]: `${keyof A27}` };
type A28 = `x${keyof { a: A28 }}`;
type A29 = readonly A29[];
type A30 = `x${typeof v30}`;
declare const v30: A30;
type A31 = typeof v31;
declare const v31: A31;
type A32 = A32["x"];
type A33 = { x: 1 }[A33];
type A34 = keyof A34;
type A35 = [...A35];
type A36 = [keyof A36];
type A37 = { a: keyof A37 };

export type Uses = [Box<1>, Id<1>];
