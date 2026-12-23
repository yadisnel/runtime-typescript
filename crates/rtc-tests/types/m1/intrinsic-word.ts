// The word `intrinsic` is a type of the library alone.
export type Mine = intrinsic;
export type Named<intrinsic> = intrinsic;
export type Bound<intrinsic extends intrinsic> = intrinsic;
export type Inside = { [K in "a"]: intrinsic };
export let value: intrinsic;
export function local(): string {
  type intrinsic = string;
  const text = "a";
  return text;
}
