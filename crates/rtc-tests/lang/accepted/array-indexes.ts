// milestone: M1
// `ArrayLike` with a function in place of `new Array(n)`, and what a write to `length` does.
const squares = Array.from({ length: 5 }, (_, i) => i * i);
console.log(squares.join(","), squares.length);
squares.length = 2;
console.log(squares.join(","), squares.at(-1), squares.at(2) === undefined);
squares[squares.length] = 9;
console.log(squares.join(","), squares.indexOf(9), squares.lastIndexOf(8));

const wide = 4294967296;
console.log(squares.at(wide) === undefined, squares.slice(-wide, wide).length, squares.includes(1, -wide));
console.log([NaN].includes(NaN), [NaN].indexOf(NaN), [0].includes(-0));
console.log(["a", "b", "c"].reduce((all, one) => all + one));
