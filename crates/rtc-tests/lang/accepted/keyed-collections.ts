// milestone: M1
// Order of insertion, `SameValueZero`, and changes during a walk.
const ages = new Map<string, number>([["ada", 36], ["alan", 41]]);
ages.set("grace", 85).set("ada", 37);
console.log([...ages].map((e) => e.join("=")).join(" "));
ages.delete("ada");
ages.set("ada", 38);
console.log([...ages.keys()].join(" "), ages.size);

const numbers = new Set([NaN, 0, -0, NaN, 1]);
console.log(numbers.size, numbers.has(-0), numbers.has(NaN));
const walked: number[] = [];
for (const n of new Set([1, 2, 3])) walked.push(n);
const growing = new Set([1]);
for (const n of growing) {
  if (n < 5) growing.add(n + 1);
  if (n === 3) growing.delete(4);
}
console.log(walked.join(), [...growing].join());

const evens = new Set([2, 4, 6]);
const small = new Set([1, 2, 3, 4]);
console.log([...small.union(evens)].join(), [...small.intersection(evens)].join(), [...small.difference(evens)].join());
console.log([...small.symmetricDifference(evens)].join(), new Set([2]).isSubsetOf(small), small.isDisjointFrom(new Set([9])));
