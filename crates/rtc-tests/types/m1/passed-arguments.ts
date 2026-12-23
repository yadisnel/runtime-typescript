// The arguments a call passes on to a function are the ones the function takes, also when it writes no types.
declare function run<A extends unknown[]>(work: (...args: A) => void, ...args: A): void;
run(() => {});
run((a) => a);
run((a) => a, 1);
run((a, b) => [a, b], 1);
run((a, b = 2) => [a, b], 1);
run((a: number) => a);
run(() => {}, 1);

export const tried = Promise.try((given) => "x");
export const passed = Promise.try((given) => given, "x");
