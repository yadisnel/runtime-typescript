import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, notFound, Title } from "rt:ui";

import { fullName, partsOf } from "../../../../lib/names.ts";
import { texts } from "../../../../messages.ts";
import { type DocModule, docsOf } from "../../../../server/details.ts";
import { Empty } from "../../../../ui/parts.tsx";
import { Reference } from "../../../../ui/reference.tsx";

interface Data {
  readonly name: string;
  readonly version: string;
  readonly modules: readonly DocModule[];
  /** The one that the page shows; null when there is no documentation. */
  readonly shown: DocModule | null;
}

export async function loader(ctx: Ctx<{ scope: string; name: string; version: string }>): Promise<
  Data
> {
  const { scope, name, version } = ctx.params;
  const place = partsOf(`${scope}/${name}`);
  if (place === null) {
    notFound();
  }
  const modules = await docsOf({ ...place, version }) ?? [];
  const { module } = ctx.query<{ module?: string }>();
  const shown = module === undefined ? modules[0] : modules.find(({ path }) => path === module);
  if (shown === undefined && modules.length > 0) {
    notFound();
  }
  return { name: fullName(place.scope, place.name), version, modules, shown: shown ?? null };
}

export default function Docs({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const { name, version, modules, shown } = data;
  return (
    <>
      <Title>{texts.t("docs.title", { name, version }, language)}</Title>
      <div class="heading">
        <h1>{name}</h1>
        <p>{version} · <a href={`/${name}`}>{texts.t("docs.back", {}, language)}</a></p>
      </div>
      {
        shown === null
          ? (
              <Empty
                title={texts.t("docs.none", {}, language)}
                text={texts.t("docs.noneText", {}, language)}
              />
            )
          : (
              <div class="columns reversed">
                <nav class="modules" aria-label={texts.t("docs.modules", {}, language)}>
                  <p class="small">{texts.t("docs.modules", {}, language)}</p>
                  <ul>
                    {modules.map(({ name: title, path }) => (
                      <li>
                        <a
                          href={`?module=${encodeURIComponent(path)}`}
                          aria-current={path === shown.path ? "page" : undefined}
                        >
                          {title}
                        </a>
                      </li>
                    ))}
                  </ul>
                </nav>
                <div><Reference module={shown} language={language} /></div>
              </div>
            )
      }
    </>
  );
}
