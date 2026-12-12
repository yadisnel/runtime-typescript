// @filename: rt:ui/jsx-runtime.d.ts
export namespace JSX {
  type Element = { readonly kind: "element" };
  interface IntrinsicElements {
    div: { id?: string; children?: unknown };
  }
  interface ElementChildrenAttribute {
    children: {};
  }
}
export function jsx(type: unknown, props: unknown): JSX.Element;
export function jsxs(type: unknown, props: unknown): JSX.Element;
export const Fragment: unique symbol;
// @filename: main.tsx
import type { JSX } from "rt:ui/jsx-runtime";
declare const settings: { flag: boolean | undefined };
if (settings.flag) {
  const set: boolean = settings.flag;
}
function identity<T>(value: T): T {
  return value;
}
const twice: number = identity(1, 2);
class BaseShape {
  size = 1;
}
function makeBase(): typeof BaseShape {
  return BaseShape;
}
class Derived extends makeBase() {
  size = "big";
}
const ui = {
  Panel(): JSX.Element {
    return <div />;
  },
};
const panel = <ui.Panel />;
function Titled(title: string): JSX.Element {
  return <div>{title}</div>;
}
const titled = <Titled title="x" />;
const spreadConst = { ...{ a: 1 }, b: 2 } as const;
const changed: 3 = spreadConst.a;
type Keys = keyof string;
const keyOfString: Keys = 5;
type Event = { kind: "a"; value: number } | { kind: "b"; text: string };
const kind = "a";
const event: Event = { kind, value: "wrong" };
export { set, twice, Derived, panel, titled, changed, keyOfString, event };
