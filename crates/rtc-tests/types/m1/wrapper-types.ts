// A primitive value has every member of the interface that describes its methods.
const text: String = "x";
const count: Number = 1;
const flag: Boolean = true;
const large: BigInt = 1n;
class Base<U extends String> { constructor(readonly value: U) {} }
class Derived extends Base<string> {}
const wrong: String = 1;
const short: string = text;
export { text, count, flag, large, Derived, wrong, short };
