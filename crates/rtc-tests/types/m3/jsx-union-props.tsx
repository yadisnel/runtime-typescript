// @filename: rt:ui/jsx-runtime.d.ts
export namespace JSX {
  type Element = { readonly kind: "element" };
  interface IntrinsicElements {
    p: { children?: unknown };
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
// The props of these components are not one object type.
type Data = string | number | object | readonly Data[];
function kept<P extends Data>(component: (props: P) => JSX.Element): (props: P) => JSX.Element {
  return component;
}
const Offers = kept(() => <p>Offers</p>);
const Named = kept((props: { name: string }) => <p>{props.name}</p>);
const Text = kept((props: string) => <p>{props}</p>);
function Either(props: { a: string } | { b: number }): JSX.Element {
  return <p>{"a" in props ? props.a : props.b}</p>;
}
function Shape(props: { kind: "circle"; radius: number } | { kind: "square"; side: number }): JSX.Element {
  return <p>{props.kind === "circle" ? props.radius : props.side}</p>;
}
const offers = <Offers />;
const named = <Named name="x" />;
const text = <Text />;
const one = <Either a="x" />;
const other = <Either b={2} />;
const neither = <Either />;
const wrong = <Either a={3} />;
const circle = <Shape kind="circle" radius={2} />;
const flat = <Shape kind="circle" />;
const unknown = <Shape kind="line" side={2} />;
export { circle, flat, named, neither, offers, one, other, text, unknown, wrong };
