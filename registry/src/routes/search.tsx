import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";
import { instantOf } from "../server/details.ts";
import { search } from "../server/packages.ts";
import { Empty, PackageList, Pager, SearchForm } from "../ui/parts.tsx";

interface Asked {
  q?: string;
  page?: i32;
}

type Found = Awaited<ReturnType<typeof search>> & { text: string };

const SIZE = 20;

export async function loader(ctx: Ctx): Promise<Found> {
  const { q = "", page = 1 } = ctx.query<Asked>();
  return { ...await search(q, page), text: q.trim() };
}

function addressOf(text: string, page: number): string {
  return `/search?${new URLSearchParams([["q", text], ["page", String(page)]]).toString()}`;
}

export default function Search({ data, ctx }: { data: Found; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const { text, page } = data;
  const total = Number(data.total);
  const packages = data.packages.map((one) => ({ ...one, published: instantOf(one.published) }));
  const title = texts.t("site.packages", {}, language);
  return (
    <>
      <Title>{text === "" ? title : text}</Title>
      <h1>{title}</h1>
      <SearchForm language={language} text={text} />
      {
        packages.length === 0
          ? (
              <Empty
                title={texts.t("search.none", {}, language)}
                text={texts.t("search.noneText", {}, language)}
              />
            )
          : (
              <>
                <p class="soft">{texts.t("search.count", { total }, language)}</p>
                <PackageList packages={packages} language={language} />
                <Pager
                  page={Number(page)}
                  count={total}
                  size={SIZE}
                  address={(at) => addressOf(text, at)}
                  language={language}
                />
              </>
            )
      }
    </>
  );
}
