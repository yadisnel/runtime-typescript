// The images and the fonts of a page.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { pages } from "./page.tsx";

export async function run(): Promise<string> {
  return (await Promise.all(pages().map((page) => renderToString(page)))).join("\n");
}
// @filename: page.tsx
import { asset, Font, type FontAsset, Image, type ImageAsset, type JSX } from "rt:ui";

const PHOTO: ImageAsset = {
  url: "/_a/a.1.jpg",
  width: 1200,
  height: 800,
  blur: "data:image/webp;base64,AA==",
  type: "image/jpeg",
  sources: [
    { type: "image/avif", width: 600, url: "/_a/a-600.1.avif" },
    { type: "image/avif", width: 1200, url: "/_a/a-1200.1.avif" },
    { type: "image/webp", width: 600, url: "/_a/a-600.1.webp" },
    { type: "image/webp", width: 1200, url: "/_a/a-1200.1.webp" },
  ],
};
const LOGO: ImageAsset = {
  url: "/_a/b.1.svg",
  width: 90,
  height: 60,
  blur: null,
  type: "image/svg+xml",
  sources: [],
};
const INTER: FontAsset = {
  family: "In</style>\"ter",
  url: "/_a/i.1.woff2",
  weight: "100 900",
  style: "normal",
};

function whole(inside: JSX.Element): JSX.Element {
  return <html><head><title>T</title></head><body>{inside}</body></html>;
}

function thrown(): string {
  const path = ["a", "txt"].join(".");
  const named = asset;
  try {
    return named(path).url;
  } catch (error) {
    return String(error);
  }
}

export function pages(): JSX.Element[] {
  return [
    <Image src={PHOTO} alt="A &quot;cat&quot;" />,
    <Image src={PHOTO} alt="" sizes="50vw" widths={[600]} class="wide" id="a" loading="eager" />,
    <Image src={PHOTO} alt="" widths={[4000]} width={300} placeholder="blur" style={{ color: "red" }} />,
    <Image src={PHOTO} alt="" widths={[]} height={200} placeholder="blur" style="color:red" />,
    <Image src={LOGO} alt="Shop" placeholder="blur" decoding="sync" />,
    <Image src={LOGO} alt="Shop" width="45" height="30" />,
    <Image src={PHOTO} alt="" widths={[600]} width="50%" loading="eager" />,
    <Image src={LOGO} alt="Shop" width="45" />,
    <Image src={LOGO} alt="Shop" height="30" />,
    <Image src={LOGO} alt="Shop" height="50%" />,
    whole(<Image src={PHOTO} alt="" priority />),
    whole(<Image src={LOGO} alt="" priority fetchPriority="auto" />),
    whole(<><Font font={INTER} /><Font font={INTER} /><Font font={{ ...INTER, url: "/b.ttf" }} display="optional" /></>),
    <p>{thrown()}</p>,
  ];
}
