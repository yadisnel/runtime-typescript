// `e2e/tests/social.rs` puts the fonts in `assets/`.
import type { JSX } from "rt:ui";

import arabic from "../../../../assets/arabic.ttf";
import chinese from "../../../../assets/chinese.otf";
import latin from "../../../../assets/latin.ttf";
import { titleOf } from "../../../titles.ts";

const STYLE =
  "background: linear-gradient(135deg, #0b1120, #1e3a8a); color: white; " +
  "padding: 48px; font-size: 96px; line-height: 1.3";

export const fonts = [latin, arabic, chinese];

export default function Card({ params }: { params: { name: string } }): JSX.Element {
  return <div style={STYLE}>{titleOf(params.name)}</div>;
}
