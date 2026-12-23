// A function whose `return` or `yield` calls the function itself has no type to give without an annotation (007 T006).

function listed() {
  return [listed][0]();
}
function held() {
  return { held }.held();
}
function carried() {
  const own = [carried];
  return own[0]();
}
function annotated(): number {
  return [annotated][0]?.() ?? 0;
}
function* delegating() {
  yield* delegating();
}
function* yielding() {
  yield yielding();
}
async function* later() {
  yield* later();
}
function* passing() {
  const inner = passing();
  yield 1;
  void inner;
}
function* deferring() {
  yield (): unknown => deferring();
}
function* typed(): Generator<number> {
  yield* typed();
}

void [listed, held, carried, annotated, delegating, yielding, later, passing, deferring, typed];
