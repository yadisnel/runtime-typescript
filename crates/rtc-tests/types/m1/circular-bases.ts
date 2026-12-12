interface Itself extends Itself {
  size: number;
}

interface Ping extends Pong {}
interface Pong extends Ping {}

type Holder<T> = { value: T };
interface Indexed extends Holder<Read> {}
type Read = Indexed[keyof Indexed];

type Keys<T> = { [K in keyof T]: string } & { extra: string };
interface Mapped extends Keys<Mapped> {
  name: "";
}

interface Tree extends Array<Tree> {
  label: string;
}

type List<T> = { items: T[] };
interface Node extends List<Node> {
  id: number;
}

export type { Itself, Ping, Pong, Indexed, Mapped, Tree, Node };
