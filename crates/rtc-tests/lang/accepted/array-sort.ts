// milestone: M1
// Stable with a comparator, and by the UTF-16 units of the texts without one.
const people = Array.from({ length: 40 }, (_, i) => ({ name: `p${i}`, group: i % 3 }));
people.sort((a, b) => a.group - b.group);
console.log(people.map((p) => p.name).join(" "));
console.log([10, 9, 1, 100, -1].sort().join(" "));
const texts = ["\u{1f600}", "\uffff", "z", "é", "Z"];
console.log(texts.toSorted().map((t) => t.codePointAt(0)?.toString(16)).join(" "));
console.log(texts.toSorted((a, b) => (a < b ? 1 : a > b ? -1 : 0)).map((t) => t.length).join(" "));
console.log([3, undefined, 1, undefined, 2].sort().map((v) => v ?? "none").join(" "));
