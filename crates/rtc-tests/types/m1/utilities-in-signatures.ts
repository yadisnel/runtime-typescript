// A utility type over a type parameter inside the parameters and the result of a function a generic call returns.
type Update<T> = (change: Partial<T> | ((previous: T) => Partial<T>)) => void;
declare function store<T extends object>(initial: T): [T, Update<T>];
const [user, setUser] = store({ name: "Ada", admin: false });
export const promote = (): void => setUser({ admin: true });
export const rename = (): void => setUser((previous) => ({ name: previous.name }));
export const wrong = (): void => setUser({ admin: "yes" });
export const missing = (): void => setUser((previous) => ({ name: previous.age }));
export { user };

type Change<T> = (change: Partial<T>) => Readonly<T>;
declare function changer<T extends object>(initial: T): Change<T>;
const change = changer({ a: 1, b: "x" });
change({ a: 2 });
change({ a: "q" });
change({ a: 1 }).a = 2;
type Kept<T> = { pick: (value: NonNullable<T>) => void };
declare function keeper<T>(value: T): Kept<T>;
declare const maybe: string | null;
keeper(maybe).pick("a");
keeper(maybe).pick(null);
