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
function Broken(props: Missing): JSX.Element {
  return <div />;
}
function Holder(props: { children: unknown; label: string }): JSX.Element {
  return <div>{props.label}</div>;
}
const broken = <Broken anything="x" />;
const held = (
  <Holder label="a">
    <div />
  </Holder>
);
const missingLabel = (
  <Holder>
    <div />
  </Holder>
);
// A name with a hyphen may be of nobody; one without it may not.
const marked = <div data-id="1" aria-label={2} />;
const labelled = <Holder label="a" data-id={3}>b</Holder>;
const unknownName = <div dataId="1" />;
// A component that takes any object has no name to check.
function Open(props: object): JSX.Element {
  return <div class={typeof props} />;
}
const open = <Open />;
const named = <Open label="a" />;
export { named, open };
export { broken, held, labelled, marked, missingLabel, unknownName };
