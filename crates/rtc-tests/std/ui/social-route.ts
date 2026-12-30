// What the router answers with for `opengraph-image.tsx`: how many times each image is drawn, and what the head of the pages
// of its folder says of it (068 FR-002, FR-005).
// @std: ui/page, ui/social_route, web/router, web/metadata, web/metadata_head
// @filename: main.ts
import { Ctx } from "rt:http";
import { mergedMetadata } from "rt:web/metadata";
import { metadataHead } from "rt:web/metadata_head";
import { called } from "rt:web/router";
import { pictured } from "rt:ui/page";
import { socialImage } from "rt:ui/social_route";
import { Mark } from "./mark.tsx";

const WIDTH_AT = 16;
const HEIGHT_AT = 20;
const SITE = new URL("https://a.example");
const PATTERN = "/books/:id/opengraph-image.png";

async function shown(answer: Promise<Response>): Promise<string> {
  const response = await answer;
  const view = new DataView(await response.arrayBuffer());
  const size = `${view.getUint32(WIDTH_AT)}x${view.getUint32(HEIGHT_AT)}`;
  return `${response.headers.get("content-type")}; ${response.headers.get("cache-control")}; ${size}`;
}

function shownOf(values: readonly string[], size?: { width: number; height: number }): string {
  const metadata = pictured(PATTERN, values, size);
  return metadataHead(mergedMetadata({}, metadata), SITE);
}

export async function run(): Promise<string> {
  const drawn: string[] = [];
  const small = socialImage(({ params }: { params: { id: string } }) => {
    drawn.push(params.id);
    return Mark();
  }, { size: { width: 12, height: 8 } });
  const usual = socialImage(async () => {
    drawn.push("usual");
    return Mark();
  }, {});
  const asked = (id: string): Promise<Response> =>
    called(Ctx.of(new Request("https://a.example/"), {}), small, ["id"], [id]);
  const lines = [
    await shown(asked("a")),
    await shown(asked("a")),
    await shown(asked("b")),
    await shown(called(Ctx.of(new Request("https://a.example/"), {}), usual, [], [])),
    drawn.join(" "),
    shownOf(["a b"], { width: 12, height: 8 }),
    shownOf(["é"]),
  ];
  return lines.join("\n");
}
// @filename: mark.tsx
import type { JSX } from "rt:ui";

export function Mark(): JSX.Element {
  return <div style="background: red"></div>;
}
