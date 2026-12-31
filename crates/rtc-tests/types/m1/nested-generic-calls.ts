// The arguments of a generic call are read in order: what one tells of a type parameter is known to the next, and the
// call of a generic function among them takes from its context what the arguments before it, or the result, tell.
interface Box<A> {
  held: A;
}
declare function compose<A, B, C>(first: (box: Box<A>) => Box<B>, second: (box: Box<B>) => Box<C>): (box: Box<A>) => Box<C>;
declare function keep<A>(test: (value: A) => boolean): (box: Box<A>) => Box<A>;
declare function map<A, B>(change: (value: A) => B): (box: Box<A>) => Box<B>;
declare function transform<B>(change: (box: Box<number>) => Box<B>): Box<B>;
declare function pipe<A, B, C>(value: A, first: (value: A) => B, second: (value: B) => C): C;

export const doubled = transform(compose(keep((x) => x % 1 === 0), map((x) => x + x)));
export const wrong: string = doubled.held;
export const texts: (box: Box<number>) => Box<string> = compose(keep((x) => x % 1 === 0), map((x) => x.toFixed()));
export const alone = compose(keep((x) => x % 1 === 0), map(() => "a"));
export const label: string = pipe(1, (n) => n > 0, (positive) => (positive ? "x" : "y"));
export const size: number = pipe("a", (text) => text.length, (length) => length);
export const mismatch: number = pipe("a", (text) => text.length, (length) => length.toFixed());

function read<T>(source = class { static held: T }): T {
  throw new TypeError(typeof source);
}
export const letters: number = read(class { static held = "hello" }).length;
export const letter: number = read(class { static held = "hello" });

// The type parameter of a method keeps apart from one of the same name in the type arguments of what it returns.
class Bag<A> {
  items: A[] = [];
  change<B>(by: (bag: Bag<A>) => Bag<B>): Bag<B> {
    return by(this);
  }
}
declare function pick<A>(test: (value: A) => boolean): (bag: Bag<A>) => Bag<A>;
declare function turn<A, B>(change: (value: A) => B): (bag: Bag<A>) => Bag<B>;
export const picked: Bag<number> = new Bag<number>().change(pick((x) => x % 1 === 0));
export const turned: Bag<number> = new Bag<number>().change(turn((x) => x.toFixed()));
export const again: Bag<string> = new Bag<number>().change(turn((x) => x.toFixed())).change(pick((x) => x.length > 0));
