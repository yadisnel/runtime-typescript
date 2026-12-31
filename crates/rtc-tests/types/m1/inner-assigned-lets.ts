// A variable that functions inside its own assign: what the outer code and the other functions read.
function show(value: unknown): string {
  return value instanceof Error ? value.message : `${typeof value} ${String(value)}`;
}
function now(action: () => void): void { action(); }
async function soon(action: () => void): Promise<void> { await Promise.resolve(); action(); }

export function case_01(): string { let v; now(() => { v = "a"; }); return show(v); }
export function case_02(): string { let v; function set(): void { v = 7; } set(); return show(v); }
export function case_03(): string { let v; now(() => { v = new Error("e"); }); return show(v); }
export function case_04(): string { let v; v = 1; now(() => { v = undefined; }); return show(v); }
export function case_05(): string { let v = null; now(() => { v = { a: 1 }; }); return show(v); }
export function case_06(): string { let v; v = 1; now(() => { v = "s"; }); return show(v); }
export function case_07(): string { let v; now(() => { v = 1; v = "s"; }); return show(v); }
export async function case_08(): Promise<string> { let v; const p = soon(() => { v = "w"; }); const a = show(v); await p; return a + show(v); }
export async function case_09(): Promise<string> { let v; const f = async (): Promise<void> => { await Promise.resolve(); v = 3; }; await f(); return show(v); }
export function case_10(): string { let v; for (const n of [1, 2]) { now(() => { v = n; }); } return show(v); }
export function case_11(): string { let v; let out = ""; for (const n of [1, 2]) { out += show(v); now(() => { v = n; }); } return out; }
export function case_12(): string { let v; for (const n of [1, 2]) { v = n; now(() => { v = "x"; }); } return show(v); }
export function case_13(on: boolean): string { let v; if (on) { v = 1; } now(() => { v = "x"; }); return show(v); }
export function case_14(): string { let v; now(() => { v = "t"; }); return `${v}`; }
export function case_15(): boolean { let v; now(() => { v = "t"; }); return v === undefined; }
export function case_16(): number { let v; v = 1; now(() => { v = "x"; }); return v + 1; }
export function case_17(): string { let v; now(() => { [v] = [4]; }); return show(v); }
export function case_18(): string { let v; v = 1; now(() => { v = 5; }); v += 1; return show(v); }
let top; now(() => { top = "m"; });
export const read = show(top);
export function case_19(): void { let v; now(() => { v = 1; }); }
export function case_20(): string { let v; now(() => { v = "c"; }); const w = v; return show(w); }
export function case_21(): undefined { let v; now(() => { v = "r"; }); return v; }
export function case_22(): string { let v; now(() => { v = "o"; }); const o: { v: unknown } = { v }; return show(o.v); }
export function case_23(): string { let v; v = 2; const f = (): string => show(v); return f(); }
export function case_24(): string { let v; now(() => { v = 1; }); let out = ""; now(() => { out = show(v); }); return out; }
export function case_25(): void { let v; now(() => { v = 1; show(v); }); now(() => { show(v); }); }
export function case_26(): string { let v; v = 1; function f(): string { return show(v); } v = "s"; return f(); }
export function case_27(): Promise<string> { let v; now(() => { v = 1; }); const f = async (): Promise<string> => show(v); return f(); }
export function case_28(): string { let v; now(() => { v = "s"; }); if (v === undefined) { return "none"; } return v; }
export function case_29(): number { let v; now(() => { v = "s"; }); return v.length; }
export function case_30(): string { let v; now(() => { v = "s"; }); return v; }
export function case_31(): number { let v; return v.length; }
export function case_32(): number { let v; v = undefined; return v.length; }
export function case_33(): number { let v; const f = (): void => { v = 1; }; f(); return v + 1; }
export function case_34(): void { let v; v(); }
export function case_35(): void { let v; const { x } = v; }
export function case_36(): string { let v; const f = (): string => String(v); return f(); }
export function case_37(): void { let v; v[0]; }
export function case_38(): number { let v; now(() => { v = 1; }); if (v !== undefined) { return v; } return 0; }
export function case_39(): number { let v; now(() => { v = 1; }); if (v) { return v.length; } return 0; }
export function case_40(): number { let v = null; now(() => { v = 1; }); return v.length; }
export function case_41(): number { let v; now(() => { v = 1; }); if (typeof v === "number") { return v; } return 0; }
export function case_42(): number { let v: string | undefined; return v.length; }
export function case_43(): number { let v: string; now(() => { v = "s"; }); return v.length; }
export function case_44(): string { let v; for (const x of [1]) { now(() => { v = x; }); v = "s"; } return v; }
export let p; now(() => { p = 1; });
export function case_45(): number { let v: string; now(() => { v = "s"; }); return v.length; }
export function case_46(): number { let v: string; const f = (): void => { v = "s"; }; f(); return v.length; }
export function case_47(): number { let v: string; function f(): void { v = "s"; } f(); return v.length; }
export function case_48(): number { let v: string; now(() => { if (v) { v = "s"; } }); return v.length; }
export function case_49(): number { let v: string; now(() => { return; }); return v.length; }
export function case_50(): string { let v: string; now(() => { v = "s"; }); return v; }
export function case_51(u: undefined): string { if (u === undefined) { return "a"; } return u; }
export function case_52(u: undefined): string { return u !== undefined ? u : "a"; }
export function case_53(u: undefined): string { if (typeof u === "string") { return u; } return "b"; }
export function case_54(u: undefined): number { if (u) { return u.length; } return 0; }
export function case_55(u: null): string { if (u === null) { return "a"; } return u; }
export function grows_a(): void { let v; v.length; }
export function grows_b(): void { let v; v.push(1); }
export function grows_c(): void { let v; v.other; }
export function grows_d(): void { let v; v.other(); }
export function grows_e(): void { let v; v[0] = 1; }
export function grows_f(): void { let v; v.length = 1; }
export function grows_g(): void { let v; (v).length; }
export function grows_h(): void { let v; v?.length; }
export function grows_j(): void { let v; v.unshift(2); }
export function grows_k(): void { let v; v["length"]; }
export function union_a(c: boolean): void { let x; if (c) { x = "a"; } x.length; }
export function union_b(c: boolean): void { let x; if (c) { x = undefined; } else { x = "a"; } x.length; }
export function union_d(c: boolean): void { let x; if (c) { x = "a"; } x.at(0); }
export function union_e(c: boolean): void { let x; if (c) { x = [1]; } x.push(2); }
export function union_f(c: boolean): void { let x; if (c) { x = null; } else { x = "a"; } x.length; }
export function union_g(c: boolean): void { let x; if (c) { x = [1]; } x[0] = 2; }
export function loops_a(): void { let x; while (x.length < 1) { x = 1; } }
export function loops_b(): void { let x; while (x.length < 1) { x = "a"; } }
export function loops_c(): void { let x; while (x.length < 1) { x = x + 1; } }
