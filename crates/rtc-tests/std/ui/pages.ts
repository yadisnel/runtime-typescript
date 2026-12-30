// The answers of the pages of `src/routes/`, called as the router calls them: with a loader, inside layouts and error pages,
// and with metadata that come in time or late (042 FR-006, FR-010; 068 FR-002, FR-003).
// @std: ui/page, web/context, web/insights
// @filename: main.ts
import { Ctx, HttpError } from "rt:http";
import { observe } from "rt:web/insights";
import { about, book, dash, late, slow, styled } from "./app.tsx";

async function shown(answer: Promise<Response>): Promise<string> {
  try {
    const response = await answer;
    const headers = ["content-type", "location", "retry-after"].map((name) => response.headers.get(name) ?? "-");
    return `${response.status} ${headers.join(" ")}\n${await response.text()}`;
  } catch (error) {
    const status = error instanceof HttpError ? ` ${error.status}` : "";
    return `thrown${status}: ${error instanceof Error ? error.message : "?"}`;
  }
}

export async function run(): Promise<string> {
  const told: string[] = [];
  observe(({ error, kind }) => {
    told.push(`${kind} ${error.message}`);
  });
  const ctx = (path: string): Ctx => Ctx.of(new Request(`https://a.example${path}`), {});
  const lines = [
    await shown(about(ctx("/about"))),
    await shown(book(ctx("/books/1"), ["1"], true)),
    await shown(book(ctx("/books/2"), ["2"], true)),
    await shown(book(ctx("/books/3"), ["3"], true)),
    await shown(book(ctx("/books/4"), ["4"], true)),
    await shown(book(ctx("/books/x"), ["x"], true)),
    await shown(book(ctx("/books/3"), ["3"], false)),
    await shown(slow(ctx("/slow"))),
    await shown(late(ctx("/late"))),
    await shown(dash(ctx("/dash/1"), ["1"])),
    await shown(dash(ctx("/dash/2"), ["2"])),
    await shown(styled(ctx("/styled"), true)),
    await shown(styled(ctx("/styled"), false)),
  ];
  return [...lines, told.join(", ")].join("\n");
}
// @filename: app.tsx
import { type Ctx, HttpError, type Metadata, type ResolvedMetadata } from "rt:http";
import { type ErrorPageProps, type JSX, Suspense, Title } from "rt:ui";
import { drawn, Failing, generated, Loaded, loaded, paged, seen, Shown, Slotted } from "rt:ui/page";

interface Book {
  title: string;
  year: i32;
}

const LAYOUT: Metadata = { title: { default: "Shop", template: "%s | Shop" }, description: "All" };

function Layout(props: { children: JSX.Element; ctx: Ctx }): JSX.Element {
  return <html><body><nav>{props.ctx.url.pathname}</nav>{props.children}</body></html>;
}

function Wrong({ error, status, ctx }: ErrorPageProps): JSX.Element {
  return <p>{status} {error.message} {ctx.method}</p>;
}

function About(): JSX.Element {
  return <h1>About</h1>;
}

export function about(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => (
    <Shown component={Layout} props={{ ctx, children: <Shown component={About} props={{ ctx }} /> }} />
  ), []);
}

/** With the sheets that the page waits for, or with its rules and the sheets at its end. */
export function styled(ctx: Ctx, waits: boolean): Promise<Response> {
  const page = (): JSX.Element => <Shown component={About} props={{ ctx }} />;
  const link = "<link rel=\"stylesheet\" href=\"/_a/a.css\">";
  const styles = waits
    ? { hints: [], css: [], head: link, end: "" }
    : { hints: [], css: ["h1{top:0}", "p{top:0}"], head: "", end: link };
  return drawn(ctx, waits ? page : () => <Shown component={Layout} props={{ ctx, children: page() }} />, [], styles);
}

async function loader(ctx: Ctx<{ id: i64 }>): Promise<Book | Response> {
  await Promise.resolve();
  switch (ctx.params.id) {
    case 1:
      return { title: "Kindred <1>", year: 1979 };
    case 2:
      return ctx.redirect("/books/1");
    case 3:
      throw new HttpError(503, "Later", { headers: [["retry-after", "9"]] });
    default:
      throw new HttpError(404, "No book");
  }
}

async function generateMetadata(ctx: Ctx<{ id: string }>, parent: Promise<ResolvedMetadata>): Promise<Metadata> {
  const { description = "" } = await parent;
  return { title: `Book ${ctx.params.id}`, description: `${description} books` };
}

function BookPage({ data, ctx }: { data: Book; ctx: Ctx<{ id: string }> }): JSX.Element {
  return <h1 id={ctx.params.id}>{data.title}, {data.year}</h1>;
}

export function book(ctx: Ctx, values: readonly string[], hasErrorPage: boolean): Promise<Response> {
  return paged(ctx, () => loaded(ctx, loader, ["id"], values), (from, answer) => {
    const page = (
      <Loaded from={from}>
        {(data) => <Shown component={BookPage} props={{ ctx: seen(ctx, BookPage, ["id"], values), data }} />}
      </Loaded>
    );
    const inside = hasErrorPage ? <Failing component={Wrong} answer={answer}>{page}</Failing> : page;
    return <Shown component={Layout} props={{ ctx, children: inside }} />;
  }, [() => LAYOUT, (parent) => generated(ctx, generateMetadata, ["id"], values, parent)]);
}

async function Slow(props: { fails: boolean }): Promise<JSX.Element> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 5);
  });
  if (props.fails) {
    throw new Error("broken");
  }
  return <b>slow</b>;
}

function SlowPage(): JSX.Element {
  return (
    <div>
      <Title>Mine</Title>
      <Suspense fallback="..."><Slow fails={false} /></Suspense>
      <Suspense fallback="..."><Slow fails /></Suspense>
    </div>
  );
}

export function slow(ctx: Ctx): Promise<Response> {
  return drawn(ctx, (answer) => (
    <Failing component={Wrong} answer={answer}><Shown component={SlowPage} props={{ ctx }} /></Failing>
  ), []);
}

async function lateMetadata(): Promise<Metadata> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 20);
  });
  return { title: "Late" };
}

export function late(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <Shown component={About} props={{ ctx }} />, [
    (parent) => generated(ctx, lateMetadata, [], [], parent),
  ]);
}

function Dash(props: { children: JSX.Element; team: JSX.Element; notes: JSX.Element }): JSX.Element {
  return <main>{props.children}<aside>{props.team}</aside><footer>{props.notes}</footer></main>;
}

/** A layout with two slots: one whose page has a loader, and one without a page for the address (067 FR-008). */
export function dash(ctx: Ctx, values: readonly string[]): Promise<Response> {
  return drawn(ctx, (answer) => {
    const team = (
      <Failing component={Wrong} answer={answer}>
        <Slotted from={() => loaded(ctx, loader, ["id"], values)}>
          {(data) => <Shown component={BookPage} props={{ ctx: seen(ctx, BookPage, ["id"], values), data }} />}
        </Slotted>
      </Failing>
    );
    return <Shown component={Dash} props={{ ctx, team, notes: null, children: <Shown component={About} props={{ ctx }} /> }} />;
  }, []);
}
