// @throws: rt_property_type_fail: x
// A wider alias puts an object where the type of the first one has a text. Both take the same bytes, and the object that
// has it is of another type for that alone.
export function run(): string {
  const texts: { d: { x: string } } = { d: { x: "a" } };
  const wide: { d: { x: string } | { x: { deep: string } } } = texts;
  wide.d = { x: { deep: "b" } };
  return texts.d.x;
}
