// A callback whose parameter is a mapped type of another mapped type that the same call infers: the fields that a
// definition declares give the types of the values its function takes.

interface Field {
  kind?: "text" | "count" | "flag";
  note?: string;
}
type Fields<F> = { readonly [K in keyof F]: Field };
interface Named extends Field {
  short?: string;
}
type NamedFields<F> = { readonly [K in keyof F]: Named };
type Held<F> = F extends { kind: "count" } ? number : F extends { kind: "flag" } ? boolean : string;
type Values<S> = { readonly [K in keyof S]: Held<S[K]> };

interface Task {
  readonly name: string;
}
declare function define<A extends Fields<A>, O extends NamedFields<O>>(definition: {
  name: string;
  args?: A;
  options?: O;
  run?: (input: { args: Values<A>; options: Values<O> }) => void | Promise<void>;
}): Task;

export const greet = define({
  name: "greet",
  args: { name: { kind: "text" }, times: { kind: "count" } },
  run: ({ args }) => {
    const name: string = args.name;
    const times: number = args.times;
    const wrong: string = args.times;
    console.log(name, times, wrong, args.missing);
  },
});
export const both = define({
  name: "both",
  options: { loud: { kind: "flag", short: "l" } },
  args: { file: {} },
  run: (input) => {
    const loud: boolean = input.options.loud;
    const file: string = input.args.file;
    const wrong: number = input.options.loud;
    console.log(loud, file, wrong, input.options.quiet);
  },
});
export const before = define({
  name: "before",
  run: ({ args }) => console.log(args.name),
  args: { name: { kind: "text" } },
});
export const misfit = define({ name: "misfit", args: { size: { kind: "size" } } });
export const none = define({ name: "none", run: ({ args }) => console.log(args) });
