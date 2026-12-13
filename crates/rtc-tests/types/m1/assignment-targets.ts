let first: number;
(first satisfies number) = 1;

let second: number;
[(second satisfies number)] = [2];

let third = 3;
(third satisfies number) = 4;
(third) = 5;

const holder: { make?: <T>() => T } = {};
holder.make<number> = () => 6;

let maker: <T>() => T;
maker<number> = () => 7;

export { first, second, third, holder, maker };
