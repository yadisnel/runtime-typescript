// @throws: rt_property_type_fail: 
// A method takes a narrower class than the interface says, and gets an object of a wider one: the call throws.
class P {
  n = 1;
}
class Q extends P {
  size = 5;
  grow(): number {
    return this.size;
  }
}
interface Sink {
  take(v: P): number;
}
class Only {
  take(v: Q): number {
    return v.grow() + v.size;
  }
}
const sink: Sink = new Only();
export function run(): string {
  return `${sink.take(new P())}`;
}
