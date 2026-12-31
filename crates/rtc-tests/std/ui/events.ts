// The server writes the fields of an island, and none of the code that reads them.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { page } from "./page.tsx";

export async function run(): Promise<string> {
  return renderToString(page());
}
// @filename: page.tsx
import { island, type JSX, signal } from "rt:ui";

function namesOf(files: FileList | null): string {
  const names: string[] = [];
  for (const file of files ?? []) {
    names.push(file.name);
  }
  return names.join();
}

function Fields({ start }: { start: string }): JSX.Element {
  const [shown, show] = signal(start);
  const write = (event: JSX.TargetInputEvent<HTMLInputElement>): void => {
    show(event.currentTarget.value);
  };
  const send = (event: JSX.FormSubmitEvent): void => {
    event.preventDefault();
    event.currentTarget.reset();
  };
  return (
    <form onSubmit={send}>
      <input value={shown()} onInput={write} />
      <input type="checkbox" checked onChange={(event) => show(String(event.currentTarget.checked))} />
      <input type="file" onChange={(event) => show(namesOf(event.currentTarget.files))} />
      <textarea onKeyUp={(event) => show(event.key + event.currentTarget.value)}></textarea>
      <select onChange={(event) => show(event.currentTarget.value)}><option>a</option></select>
      <button onClick={(event) => show(event.currentTarget.name)}>{shown()}</button>
    </form>
  );
}

const Shown = island(Fields, {}, "/_a/rt.js#/_a/a.js#Shown");

export function page(): JSX.Element {
  return <Shown start="a" />;
}
