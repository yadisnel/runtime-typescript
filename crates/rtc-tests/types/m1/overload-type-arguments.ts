// The type arguments that a call writes say what the literals it gives are.
type Size = `${number}px`;
type Route = `/${string}`;
new Map<Size, string>([["1px", "/one"]]);
new Map<string, Route>([["1px", "/one"]]);
new Map<string, "a">([["1px", "a"]]);
new Map<Size, Route>([["1px", "/one"]]);
const a: [Size, Route][] = [["1px", "/one"]];
const b: readonly (readonly [Size, Route])[] = [["1px", "/one"]];
const c: Iterable<readonly [Size, Route]> = [["1px", "/one"]];
new Set<Route>(["/x"]);
new Set<Route>(["x"]);
