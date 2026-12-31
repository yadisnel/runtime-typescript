import type { JSX } from "rt:ui";

interface RowProps {
  readonly name: string;
  readonly last?: boolean;
  readonly children?: JSX.Element;
}

function Row({ name, last = false, children }: RowProps): JSX.Element {
  return (
    <li class={last ? "last" : "row"} title={name}>
      {name}
      {children}
    </li>
  );
}

export function page(names: readonly string[]): JSX.Element {
  return (
    <>
      <h1>Names: {names.length}</h1>
      {names.length > 0 ? <ul>{names.map((name, at) => <Row name={name} last={at === names.length - 1}><b>{at}</b></Row>)}</ul> : <p hidden>None</p>}
    </>
  );
}
