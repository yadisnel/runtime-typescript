// An export list that repeats the module's default export (TS2323, TS2484, TS2528, 007 T006).

const first = 1;
const second = 2;

export default function named(): number {
  return first + second;
}
export { first as default };
export { second as "default", second as other };
