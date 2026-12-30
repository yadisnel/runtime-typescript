// The images that a program draws from its elements (068 FR-005). `crates/rt-std-og` tests their pixels.
// @filename: main.ts
import type { Element } from "./page.tsx";
import { ImageResponse } from "rt:ui";
import { boxes } from "./font.ts";
import { Broken, Card, Picture, Titled } from "./page.tsx";

const SIDE = 40;
const WIDTH_AT = 16;
const HEIGHT_AT = 20;

async function shown(element: Element, width: i32 = SIDE): Promise<string> {
  const response = await ImageResponse(element, { width, height: 21, fonts: [boxes] });
  const bytes = await response.arrayBuffer();
  const view = new DataView(bytes);
  const name = new TextDecoder().decode(new Uint8Array(bytes, 1, 3));
  const size = `${view.getUint32(WIDTH_AT)}x${view.getUint32(HEIGHT_AT)}`;
  return `${response.status} ${response.headers.get("content-type")} ${name} ${size}`;
}

async function refused(element: Element, width?: i32): Promise<string> {
  try {
    return await shown(element, width);
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : "no error";
  }
}

export async function run(): Promise<string> {
  const lines = [
    await shown(Card({ children: null })),
    await shown(Titled({ title: "AB <&> \"" })),
    await shown(Picture({ of: "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI0IiBoZWlnaHQ9IjQiLz4=" })),
    await refused(Picture({ of: "https://example.com/a.png" })),
    await refused(Broken()),
    await refused(Card({ children: null }), 0),
  ];
  return lines.join("\n");
}
// @filename: page.tsx
import type { JSX } from "rt:ui";

export type Element = JSX.Element;

export function Card(props: { children: JSX.Element }): JSX.Element {
  return <div style="background: linear-gradient(red, #00f); padding: 2px">{props.children}</div>;
}

export function Titled(props: { title: string }): JSX.Element {
  return (
    <Card>
      <h1 style="font-size: 8px">{props.title}</h1>
    </Card>
  );
}

export function Picture(props: { of: string }): JSX.Element {
  return (
    <Card>
      <img src={props.of} alt="" width={4} height={4} />
    </Card>
  );
}

export function Broken(): JSX.Element {
  return <div style="float: left"></div>;
}
// @filename: font.ts
import type { FontAsset } from "rt:ui";

const FILE = "d09GMgABAAAAAAOEABAAAAAACYwAAAMqAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAImUjFhtQHHoGYACCAi8kCoNIghIwhAoBNgIk" +
  "Q0QjCyQABCAFgQQHbxt2ByCeBXbDdcNEDSEMSof0I1chX0bwZeu138zuwdweCtD2fRmIRLFLoTITUMSRS9EPDRiZc0IIvQaMsxvI" +
  "JOQl44WBDuUZQvBzQzZKpRNaBM9FFPsfAEeg//1903f+b9ko4GVDixoPcFnvpRaQ7GMgzT9AqQayLtjkAea7BxQANxFonhtIbE2q" +
  "0sfEIP9PhcA67CZhP6wHABQkAzQCYYQSCZDQYFZYqhnRU6sLHePEeiAJCSPQpiUwslwRlorNoUQBcnF2ddSDWEJYrYCg7VihUSHM" +
  "hJCF1H4gMLFSkcztNuhyUumcZr0I48Xd8gAmc1QIu4jUIfAeQUtCCMuFmWSppGNy0dso6asllRz3hapVIpGT9XBsocC85TuYS6iQ" +
  "sRNqXIIksJOs4F6VLWBiImPuRDVNK1+7aBWv237Zfs4I/mgkOP4I2yP8D7AMwYk4GnABgB7mO8J7IpL3NGTvmai8V6Hv/TLWYxdZ" +
  "RuI/s1AEJpKwFL3L640J4YXlHPkWCGAK1mGMTeAEMEIDAmHL0bYiWlV1pK56gxjQ+vk+NzmeWHmQUr6/Saw8NHV+xaqHVfDriwsd" +
  "V2WLJwPm4nmhvGB49vPZF5Q/HvxDWbnQvmnLUdb/r8c8w6DSqBpgPrXw8nYvP6V88fiF0lu4+mZNR9lvm0vZarB+WreCecN7Nyj3" +
  "L3z85sf3K28I32AXCV1dYi83oKzd6vEHPi2HmYIjUBQr7epgm+UUTZzdY9Gjnveyj/yw3iGgp+D2LkaxjFm7m7idxtJOL6v2kGap" +
  "gtIaJx2UdrnC2qGmJ9RkNoz28RuQgtIB3iwNSoc4GaF0jJOJAcb4BB9v++iH48fef3uk/APw5ZNPSH9sIa2tHkeWQJDn7YlFpb1l" +
  "JAAA0xx3R4ocJWq06DFixoodFic8brwIgala6EsSAEgCHcchgFAjQNJVCwg6GllUfaGYHcaSkbV9QWOPv5xLM/AVZ8j7FODTt1A1" +
  "llNVN9VRNHKlqqmuYYIodjtFtllUIoiR3eFMD0GOOjrRjV70o+TTnprkomNcJr/wHVJ1WaV8HlUp5ZHFzoQ0nvZIo+KSvHKMywAA";

export const boxes: FontAsset = {
  family: "Boxes",
  weight: "400",
  style: "normal",
  url: `data:font/woff2;base64,${FILE}`,
};
