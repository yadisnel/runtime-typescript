// @filename: rt:ui/jsx-runtime.d.ts
export namespace JSX {
  type Element = { readonly kind: "element" } | string | number | null | Element[];
  interface IntrinsicElements {
    li: { id?: string; children?: Element };
    ul: { children?: Element };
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
declare function For<T>(props: { each: readonly T[]; key?: (value: T) => string; children: (value: T, index: number) => JSX.Element }): JSX.Element;
declare function Show<T>(props: { when: T | null | undefined | false; fallback?: JSX.Element; children: JSX.Element | ((value: T) => JSX.Element) }): JSX.Element;
declare function Match<T>(props: { when: T; children: JSX.Element }): JSX.Element;
declare function Plain(props: { children: (name: string) => JSX.Element }): JSX.Element;
declare function Text(props: { children: string }): JSX.Element;
declare const users: { name: string; tags: string[] }[];
declare const name: string | undefined;

export const list = <ul><For each={users}>{(user) => <li>{user.name}</li>}</For></ul>;
export const keyed = <For each={users} key={(user) => user.name}>{(user, index) => <li id={user.name}>{index}</li>}</For>;
export const nested = (
  <For each={users}>
    {(user) => <For each={user.tags}>{(tag) => <li>{tag.length}</li>}</For>}
  </For>
);
export const wrong = <For each={users}>{(user) => <li>{user.age}</li>}</For>;
export const shown = <Show when={name}>{(text) => <li>{text.length}</li>}</Show>;
export const simple = <Show when={name} fallback="nobody"><li>somebody</li></Show>;
export const matched = <Match when={name === "Ada"}><li>Ada</li></Match>;
export const noList = <For each={3}>{(one) => <li>{String(one)}</li>}</For>;
export const plain = <Plain>{(text) => text.length}</Plain>;
export const badPlain = <Plain>{(text) => text.nothing}</Plain>;
export const label = <Text>{name}</Text>;
export const number = <Text>{3}</Text>;
declare function Pair(props: { children: JSX.Element[]; title: string }): JSX.Element;
declare function One(props: { children: { readonly kind: "element" } }): JSX.Element;
const titled = { title: "a" };
const numbered = { title: 1 };
export const spread = <Pair {...titled}><li />two</Pair>;
export const badSpread = <Pair {...numbered}><li /><li /></Pair>;
export const single = <Pair title="a"><li /></Pair>;
export const several = <One><li /><li /></One>;
export const words = <One>words</One>;
export const written = <For<string> each={["a"]}>{(one) => <li>{one.length}</li>}</For>;
export const badWritten = <For<string> each={[1]}>{(one) => <li>{one.length}</li>}</For>;
declare function Styled(props: { style: { width: number }; sizes: number[]; pick: () => number }): JSX.Element;
export const styled = <Styled style={{ width: 1 }} sizes={[1, 2]} pick={() => 3} />;
export const badStyled = <Styled style={{ width: "1" }} sizes={[1, "2"]} pick={() => "3"} />;
export const extraStyle = <Styled style={{ width: 1, height: 2 }} sizes={[]} pick={() => 3} />;
declare function Rows<T>(props: { rows: T[]; same: T; render: (row: T) => string }): JSX.Element;
export const rows = <Rows rows={[1]} same={2} render={(row) => row.toFixed(1)} />;
export const badRows = <Rows rows={[1]} same={2} render={(row) => row} />;
export const tooMany = <For<string, number> each={["a"]}>{(one) => one}</For>;
export const mixed = <ul><li />{users}</ul>;
export const alone = <ul>{users}</ul>;
