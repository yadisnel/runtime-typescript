import { Image } from "rt:ui";
export const page = (
  <main>
    <img src="/a.jpg" /* finds lint::a11y-img-alt */ />
    <Image src="/b.jpg" /* finds lint::a11y-img-alt */ />
    <map name="plan">
      <area href="/hall" /* finds lint::a11y-img-alt */ />
    </map>
  </main>
);
