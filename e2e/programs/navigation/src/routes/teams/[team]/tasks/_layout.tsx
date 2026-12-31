import type { JSX } from "rt:ui";

import { Where } from "../../../../where.tsx";

export default function Tasks({ children }: { children: JSX.Element }): JSX.Element {
  return (<section id="tasks"><Where of="tasks" />{children}</section>);
}
