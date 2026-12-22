// What a test of an optional chain tells of the objects it goes through.
declare const n: { a: { b?: number } | null; f?: () => number } | undefined;
declare const v: number | undefined;
if (n?.a?.b) { n.a.b; } const a1: 0 = n;
if (n?.a?.b === v) { n.a; } const a2: 0 = n;
if (n?.a !== null) { n.a; } const a3: 0 = n;
if (n?.a != null) { n.a.b; } const a4: 0 = n;
if (typeof n?.a?.b === "number") { n.a.b; } const a5: 0 = n;
if (n?.f?.()) { n.f(); } const a6: 0 = n;
if (n?.a!) { n.a.b; } const a7: 0 = n;
