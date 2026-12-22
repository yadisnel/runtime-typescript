export declare namespace JSX {
  type El = { readonly html: string } | string | false | null | undefined | El[];
  interface A { children?: El; id?: string; }
  interface F extends A { method?: "get"; }
}
declare const el: JSX.El;
declare const one: { html: string };
type P = { children: JSX.El } & JSX.A;
export const p: P = { children: el };
export const p1: P = { children: one };
type P2 = { children: JSX.El } & JSX.F;
export const p2: P2 = { children: el };
declare function form<I>(props: { action: I; children: JSX.El } & JSX.F): void;
form({ action: 1, children: el });
export const wrong: P = { children: 1 };
type Child = string | false | Child[];
declare const both: (Child | null) & (Child | undefined);
export const child: Child = both;
export const text: string = both;
