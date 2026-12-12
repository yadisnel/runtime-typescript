// @filename: rt:ui/jsx-runtime.d.ts
export namespace JSX {
  type Element = { readonly kind: "element" };
  interface IntrinsicElements {
    div: { id?: string; class?: string; children?: unknown };
    button: { disabled?: boolean; onClick?: () => void; children?: unknown };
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
function Card(props: { title: string }): JSX.Element {
  return (
    <>
      <div id="card">
        <button onClick={() => {}}>{props.title}</button>
        {props.title}
      </div>
      <></>
    </>
  );
}
const shared = { id: "x", class: "c" };
const spread = <div {...shared} />;
const wrongSpread = <div {...shared} id={2} />;
const notCallable = 3;
const numberTag = <notCallable />;
const value = 4;
const Value = value;
const fromValue = <Value />;
const nested = (
  <div>
    <Card title={1} />
  </div>
);
export { Card, spread, wrongSpread, numberTag, fromValue, nested };
