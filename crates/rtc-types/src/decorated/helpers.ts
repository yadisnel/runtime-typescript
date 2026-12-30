type $Later<This> = ((this: This) => void)[];
interface $Done { is: boolean }
function $adder<This>(later: $Later<This>, done: $Done): (initializer: (this: This) => void) => void {
  return (initializer: (this: This) => void): void => {
    if (done.is) throw new TypeError("Cannot add initializers after decoration has completed");
    later.push(initializer);
  };
}
function $extra<This>(self: This, later: $Later<This>): undefined {
  for (const initializer of later) initializer.call(self);
  return undefined;
}
function $init<This, Value>(self: This, initializers: ((this: This, value: Value) => Value)[], first: Value): Value {
  let value = first;
  for (const initializer of initializers) value = initializer.call(self, value);
  return value;
}
