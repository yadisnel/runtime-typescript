import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Image, type JSX } from "rt:ui";

import home from "../../assets/home.png";
import { texts } from "../messages.ts";

export default function Home({ ctx }: { ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  return (
    <>
      <p>{texts.t("home.lead", {}, language)}</p>
      <Image
        src={home}
        alt={texts.t("home.picture", {}, language)}
        sizes="(min-width: 40rem) 38rem, 100vw"
        priority
      />
    </>
  );
}
