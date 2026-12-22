// A literal that lacks a property is reported at the keyword.
interface Shape { area: number; name?: string }
const empty = {} satisfies Shape;
const whole = { area: 1 } satisfies Shape;
const wrong = { area: "a" } satisfies Shape;
const list = [1] satisfies [number, number];
export { empty, whole, wrong, list };
