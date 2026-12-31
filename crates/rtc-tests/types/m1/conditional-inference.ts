// A value given for a conditional type that waits tells of the type parameter that a branch of it names.
type Names<P> = P extends `${string}:${infer Name}` ? Name : never;
type Params<T extends object | string> = T extends string ? { [Name in Names<T>]: string }
  : T extends object ? T
  : never;
interface Handlers<P> {
  get: (params: P) => string;
}
interface Made<T> {
  of: T;
}

declare function route<T extends object | string>(
  pattern: T extends string ? T : string,
  handlers: Handlers<Params<T>>,
): Made<T>;
declare function either<T>(value: T extends string ? number : T): Made<T>;
declare function nested<T>(value: T extends string ? string : T extends number ? T : boolean): Made<T>;

const user = route("/users/:id", { get: (params) => params.id });
const kept: Made<"/users/:id"> = user;
const lost: Made<"/other"> = user;
const wrong = route("/users/:id", { get: (params) => params.name });
const own = route<{ page: number }>("/pages/:page", { get: ({ page }) => page.toFixed() });
const ownKept: Made<{ page: number }> = own;
const ownWrong = route<{ page: number }>("/pages/:page", { get: ({ id }) => "" });

const flag: Made<boolean> = either(true);
const flagWrong: Made<string> = either(true);
const five: Made<number> = nested(5);
const fiveWrong: Made<string> = nested(5);
