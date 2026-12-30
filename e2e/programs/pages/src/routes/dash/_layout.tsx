import type { JSX } from "rt:ui";

export default function Dash(props: { children: JSX.Element; team: JSX.Element }): JSX.Element {
  return <main>{props.children}<aside>{props.team}</aside></main>;
}
