import { type JSX, unsafeHTML } from "rt:ui";

import { Fields } from "./fields.tsx";
import { Far, Idle, Likes, Still, Touched } from "./likes.tsx";
import { told } from "./told.ts";

export function Page(): JSX.Element {
  const props = { start: 1, since: new Date(5), names: ["a", "b"] };
  return (
    <html lang="en">
      <head><title>islands</title></head>
      <body>
        <Likes {...props} />
        <Touched {...props} />
        <Still {...props} />
        <div style="height: 9000px"></div>
        <Far {...props} />
        <Idle {...props} />
        <Fields />
        {unsafeHTML(told)}
      </body>
    </html>
  );
}
