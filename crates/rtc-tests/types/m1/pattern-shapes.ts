// A destructured parameter without a type takes the one its pattern gives it.
function pair([left, right]) {} // Both are untyped.
pair([1]); // Two are needed.
pair([1, 2]);

function padded([left, right = 1]) {}
padded([1]);
padded([]); // One is needed.

function several([head, ...others]) {}
several([1, 2, 3]);
several([]); // One is needed.

function fields({ name, size = 1 }) {}
fields({ name: "a" });
fields({ size: 2 }); // It has no `name`.
fields({ name: "a", other: 1 }); // `other` is unknown.

function open({ name, ...others }) {}
open({ name: "a", other: 1 });

function nested({ at: [x, y], [1]: one }) {}
nested({ at: [1], 1: 2 }); // Two are needed.

function spread(...[a, b]) {}
spread(1); // Two are needed.
spread(1, 2);

function empty([], {}) {}
empty([], {});

class Point {
  constructor([x, y]) {}
}
export const point = new Point([1]); // Two are needed.
