import { asset, Font, Image, type JSX } from "rt:ui";

import boxes from "../../assets/boxes.ttf";
import shop from "../../assets/shop.png";

export default function Photo(): JSX.Element {
  return (
    <>
      <Font font={boxes} />
      <Image src={shop} alt="The shop" placeholder="blur" priority />
      <a href={asset("terms.txt").url} style={{ fontFamily: boxes.family }}>Terms</a>
    </>
  );
}
