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
function Greeting(props: { name: string; count?: number }): JSX.Element {
  return <div class="greeting">{props.name}</div>;
}
function Broken(): number {
  return 1;
}
const ok = <Greeting name="ada" />;
const missing = <Greeting />;
const wrongType = <Greeting name={1} />;
const extra = <Greeting name="ada" age={3} />;
const unknownTag = <section />;
const badAttr = <button disabled="yes" />;
const notComponent = <Broken />;
const element: JSX.Element = <div id="x">text</div>;
const count: number = <div />;
export { ok, missing, wrongType, extra, unknownTag, badAttr, notComponent, element, count };
