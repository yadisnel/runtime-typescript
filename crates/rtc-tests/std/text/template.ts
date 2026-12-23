import { StringBuilder, Template } from "rt:text";

interface Line {
  readonly name: string;
  readonly price: number;
}
interface Order {
  readonly customer: { readonly name: string };
  readonly lines: readonly Line[];
  readonly paid: boolean;
  readonly note?: string;
}

const RECEIPT = "Hello {{ customer.name | upper }}\n{{#each lines}}- {{ name }}: {{price}} for {{ customer.name }}\n" +
  "{{else}}Nothing\n{{/each}}{{#if paid}}Paid{{else}}Due{{/if}}{{ note }}{{#if note}} ({{note|trim|title}}){{/if}}";

function thrown(source: string): string {
  try {
    Template.compile<{ a: number }>(source);
    return "nothing";
  } catch (error) {
    return error instanceof SyntaxError ? `${error.code}: ${error.message}` : "another error";
  }
}

export function run(): string {
  const receipt = Template.compile<Order>(RECEIPT);
  const lines = [{ name: "Pen", price: 1.5 }, { name: "Ink", price: 3 }];
  const out = new StringBuilder();
  receipt.renderTo(out.append("> "), { customer: { name: "Ana" }, lines, paid: true });
  const list = Template.compile<{ rows: number[][] }>(
    "{{#each rows}}[{{#each this}}{{this}};{{/each}}]{{/each}}",
  );
  const parts = (...of: string[]): string => of.join("");
  return [
    out.toString(),
    receipt.render({ customer: { name: "Bo" }, lines: [], paid: false, note: " LATE " }),
    list.render({ rows: [[1, 2], [], [3]] }),
    `[${Template.compile<{ a: string }>("<{{a}}> }} {").render({ a: "<b>" })}]`,
    Template.compile<{ a: number }>(parts("{{#each a}}{{this}}{{else}}no list{{/each}}{{b.c}}")).render({ a: 1 }),
    thrown(parts("{{ a")),
    thrown(parts("{{#if a}}")),
    thrown(parts("{{#if a}}{{/each}}")),
    thrown(parts("{{/if}}")),
    thrown(parts("{{else}}")),
    thrown(parts("{{#if a}}{{else}}{{else}}{{/if}}")),
    thrown(parts("{{#with a}}{{/with}}")),
    thrown(parts("{{ a b }}")),
    thrown(parts("{{}}")),
    thrown(parts("{{ a | loud }}")),
  ].join("\n");
}
