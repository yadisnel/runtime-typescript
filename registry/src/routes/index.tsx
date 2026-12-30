import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";
import { instantOf } from "../server/details.ts";
import { search } from "../server/packages.ts";
import { Empty, PackageList, SearchForm } from "../ui/parts.tsx";

type Found = Awaited<ReturnType<typeof search>>;

export async function loader(_ctx: Ctx): Promise<Found> {
  return await search("", 1);
}

export default function Home({ data, ctx }: { data: Found; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const packages = data.packages.map((one) => ({ ...one, published: instantOf(one.published) }));
  return (
    <>
      <section class="hero">
        <h1>{texts.t("site.title", {}, language)}</h1>
        <p>{texts.t("site.lead", {}, language)}</p>
        <SearchForm language={language} />
      </section>
      <section>
        {
          packages.length === 0
            ? (
                <Empty
                  title={texts.t("search.empty", {}, language)}
                  text={texts.t("search.emptyText", {}, language)}
                />
              )
            : (
                <>
                  <h2>{texts.t("search.latest", {}, language)}</h2>
                  <PackageList packages={packages} language={language} />
                </>
              )
        }
      </section>
    </>
  );
}
