// The type arguments of a call after `?.` are those of any other call (007).
class Message {
  read<T>(): T | null {
    return null;
  }
  pair<A, B>(a: A, b: B): [A, B] {
    return [a, b];
  }
}

declare function none<T>(): T[];
declare const maybe: (<T>(value: T) => T) | undefined;

export function right(one: Message | undefined): void {
  const id: number | undefined = one?.read<{ id: number }>()?.id;
  const pair: [string, number] | undefined = one?.pair<string, number>("a", 1);
  const same: string | undefined = maybe?.<string>("a");
  const wide: [string | number, number] | undefined = one?.pair("a", 1);
  const list: string[] | undefined = one === undefined ? undefined : none();
  void [id, pair, same, wide, list];
}

export function wrong(one: Message | undefined): void {
  const id: string | undefined = one?.read<{ id: number }>()?.id;
  one?.pair<string>("a", 1);
  one?.pair<string, number>(1, 1);
  one?.read<Nothing>();
  void id;
}
