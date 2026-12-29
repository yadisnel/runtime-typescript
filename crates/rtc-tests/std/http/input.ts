// `ctx.query` and `ctx.body`: the values of their types, and what the client reads of what is not (033 FR-008).
import { Ctx, HttpError } from "rt:http";
import { InputError } from "rt:web/problem";

interface Search {
  readonly q: string;
  readonly page?: i32;
  readonly tag: string[];
}

interface Order {
  readonly id: i64;
  readonly lines: { readonly name: string; readonly price: number }[];
}

function asked(url: string, type?: string, body?: string): Ctx {
  const headers: [string, string][] = type === undefined ? [] : [["content-type", type]];
  const init = body === undefined ? { headers } : { method: "POST", headers, body };
  return Ctx.of(new Request(`http://a.example${url}`, init), {});
}

async function shown(make: () => unknown): Promise<string> {
  try {
    return JSON.stringify(await make());
  } catch (error) {
    if (error instanceof InputError) {
      return error.document();
    }
    return error instanceof HttpError ? `${error.status} ${error.message}` : "another";
  }
}

export async function run(): Promise<string> {
  const search = (query: string): Promise<string> => shown(() => asked(`/${query}`).query<Search>());
  const order = (type: string, body: string): Promise<string> =>
    shown(() => asked("/", type, body).body<Order>());
  return [
    await search("?q=a+b&page=2&tag=x&tag=y&other=1"),
    await search("?q=%C3%B1&tag=x"),
    await search("?q=a&q=b&page=two&tag=x"),
    await order("application/json", `{"id":7,"lines":[{"name":"pen","price":1.5,"more":true}]}`),
    await order("Application/Vnd.Shop+JSON; charset=utf-8", `{"id":7,"lines":[]}`),
    await order("application/json", `{"id":7.5,"lines":[{"name":3,"price":1}]}`),
    await order("application/json", "{"),
    await order("text/plain", "{}"),
    await order("application/x-www-form-urlencoded", "id=7&lines=pen"),
    await shown(() => asked("/", "application/x-www-form-urlencoded", "q=a%26b&tag=1").body<Search>()),
  ].join("\n");
}
