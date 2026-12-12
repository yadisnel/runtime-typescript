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
function NoProps(): JSX.Element {
  return <div />;
}
function Labelled(props: { label: string }): JSX.Element {
  return <div>{props.label}</div>;
}
const empty = <div>{/* nothing here */}</div>;
const withoutProps = <NoProps />;
const extraOnNoProps = <NoProps title="x" />;
const missingComponent = <Missing />;
const namespaced = <div data:role="x" />;
const children = (
  <Labelled label="a">
    <div />
  </Labelled>
);
export { empty, withoutProps, extraOnNoProps, missingComponent, namespaced, children };
