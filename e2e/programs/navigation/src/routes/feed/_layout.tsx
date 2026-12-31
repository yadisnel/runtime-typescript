import type { JSX } from "rt:ui";

interface Props {
  children: JSX.Element;
  modal: JSX.Element;
}

export default function Feed({ children, modal }: Props): JSX.Element {
  return (<section id="feed">{children}<aside id="modal">{modal}</aside></section>);
}
