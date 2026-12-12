enum Color {
  Red,
  Green,
}

const table = { red: "r", green: "g" };
const name = "n";

const fine = [
  "text" as const,
  1 as const,
  -1 as const,
  true as const,
  `tpl` as const,
  [1, 2] as const,
  { a: 1 } as const,
  Color.Red as const,
  ("paren" as const),
];

const wrong = [table.red as const, name as const, (1 + 2) as const, null as const];

export { fine, wrong };
