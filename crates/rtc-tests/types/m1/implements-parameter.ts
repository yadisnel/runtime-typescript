// A class implements an object type, whose members are known.
class Holder<T> implements T { item?: T; }
type Text = string;
class Named implements Text { item = 1; }
interface Shape { area: number }
class Square implements Shape { area = 1; }
export { Holder, Named, Square };
