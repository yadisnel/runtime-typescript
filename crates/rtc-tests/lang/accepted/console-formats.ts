// milestone: M1
// The lines of the standard output: values, arrays, plain objects, groups and tables.
console.log("text", 1, -0, true, null, undefined, 12n);
console.log(["a", 1, [2, [3, [4, [5]]]]], { a: 1, "b-c": "it's", d: { e: { f: { g: 1 } } } });
console.log("%s is %d and %i, %j %%", "a", 1.5, 2.9, { a: 1 }, "rest");
console.log([], {}, [undefined, null], new Map([["k", 1]]), new Set(["v"]));
console.log(Array.from({ length: 120 }, (_, i) => i));
console.log(["a long text number one", "a long text number two", "a long text number three", "four"]);
console.group("outer");
console.log("inside\nof the group");
console.group();
console.info("deeper");
console.groupEnd();
console.groupEnd();
console.count();
console.count("named");
console.count();
console.countReset();
console.count();
console.dir({ a: [1, { b: 2 }] });
console.table([{ a: 1, b: "x" }, { a: 2, b: "y" }]);
console.log();
