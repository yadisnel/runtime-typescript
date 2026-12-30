import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { type JSX, Meta, notFound, Title } from "rt:ui";

import { isWeb } from "../../../lib/markdown.ts";
import { partsOf } from "../../../lib/names.ts";
import { highest } from "../../../lib/versions.ts";
import { texts } from "../../../messages.ts";
import { advisoriesOf, type Advisory } from "../../../server/advisories.ts";
import { type Details, detailsOf, instantOf } from "../../../server/details.ts";
import { describe } from "../../../server/packages.ts";
import { Builds, Origin } from "../../../ui/origin.tsx";
import { dayOf, Empty, Label, Notice } from "../../../ui/parts.tsx";
import { Prose } from "../../../ui/prose.tsx";

type Package = Awaited<ReturnType<typeof describe>>;
type Version = Package["versions"][number];

interface Data {
  readonly info: Package;
  readonly latest: Version;
  readonly details: Details;
  readonly advisories: readonly Advisory[];
}

/** The version that `rt add` takes, or the highest of all when each one is withdrawn. */
function latestOf(versions: readonly Version[]): Version | undefined {
  const good = versions.filter(({ yanked }) => !yanked);
  const wanted = highest((good.length > 0 ? good : versions).map(({ version }) => version));
  return versions.find(({ version }) => version === wanted);
}

export async function loader(ctx: Ctx<{ scope: string; name: string }>): Promise<Data> {
  const place = partsOf(`${ctx.params.scope}/${ctx.params.name}`);
  if (place === null) {
    notFound();
  }
  const { scope, name } = place;
  const info = await describe(scope, name);
  const latest = latestOf(info.versions);
  if (latest === undefined) {
    notFound();
  }
  const [details, advisories] = await Promise.all([
    detailsOf({ scope, name, version: latest.version }),
    advisoriesOf(scope, name),
  ]);
  return { info, latest, details, advisories };
}

function Facts({ data, language }: { data: Data; language: string }): JSX.Element {
  const { info, latest, details: { repository, keywords } } = data;
  return (
    <section>
      <h2>{texts.t("pack.details", {}, language)}</h2>
      <dl>
        <dt>{texts.t("pack.version", {}, language)}</dt>
        <dd>{latest.version}</dd>
        <dt>{texts.t("pack.publishedOn", {}, language)}</dt>
        <dd>{dayOf(instantOf(latest.published), language)}</dd>
        <dt>{texts.t("pack.license", {}, language)}</dt>
        <dd>{info.license}</dd>
        <dt>{texts.t("pack.needs", {}, language)}</dt>
        <dd>{latest.rt}</dd>
        <dt>{texts.t("pack.repository", {}, language)}</dt>
        <dd>
          {
            isWeb(repository)
              ? <a href={repository} rel="nofollow noopener ugc">{repository}</a>
              : repository
          }
        </dd>
        {
          keywords.length === 0
            ? null
            : (
                <>
                  <dt>{texts.t("pack.keywords", {}, language)}</dt>
                  <dd>
                    {keywords.map((word) => (
                      <a class="word" href={`/search?q=${encodeURIComponent(word)}`}>{word}</a>
                    ))}
                  </dd>
                </>
              )
        }
      </dl>
    </section>
  );
}

function Dependencies({ of: { dependencies }, language }: {
  of: Details;
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("pack.dependencies", {}, language)}</h2>
      {
        dependencies.length === 0
          ? <p>{texts.t("pack.noDependencies", {}, language)}</p>
          : (
              <ul class="rows">
                {dependencies.map(({ name, range }) => (
                  <li class="pair">
                    {
                      partsOf(name) === null
                        ? <span class="name">{name}</span>
                        : <a class="name" href={`/${name}`}>{name}</a>
                    }
                    <span>{range}</span>
                  </li>
                ))}
              </ul>
            )
      }
    </section>
  );
}

function Versions({ of: versions, language }: {
  of: readonly Version[];
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("pack.versions", {}, language)}</h2>
      <ul class="rows">
        {versions.map(({ version, published, provenance, yanked }) => (
          <li class="pair">
            <span class="name">
              {version}
              {yanked ? <Label tone="warning">{texts.t("pack.yanked", {}, language)}</Label> : null}
              {
                provenance === "verified"
                  ? <Label tone="good">{texts.t("origin.verified", {}, language)}</Label>
                  : null
              }
            </span>
            <span class="soft">{dayOf(instantOf(published), language)}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

export default function PackagePage({ data, ctx }: { data: Data; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const { info, latest, details, advisories } = data;
  const { name, description, readme, versions } = info;
  return (
    <>
      <Title>{name}</Title>
      <Meta name="description" content={description} />
      <div class="heading"><h1>{name}</h1><p>{description}</p></div>
      {
        latest.yanked
          ? (
              <Notice tone="warning" title={texts.t("pack.yanked", {}, language)}>
                {texts.t("pack.allYanked", {}, language)}
              </Notice>
            )
          : null
      }
      {
        advisories.length === 0
          ? null
          : (
              <Notice tone="danger" title={texts.t("pack.advisory", {}, language)}>
                {advisories.map(({ id, affected }) => (
                  <p><a href={`/advisories#${id}`}>{id}</a>: {affected}</p>
                ))}
              </Notice>
            )
      }
      <div class="columns">
        <div>
          <section>
            <h2>{texts.t("pack.readme", {}, language)}</h2>
            {
              readme.trim() === ""
                ? (
                    <Empty
                      title={texts.t("pack.noReadme", {}, language)}
                      text={texts.t("pack.noReadmeText", {}, language)}
                    />
                  )
                : <Prose text={readme} />
            }
          </section>
          <Dependencies of={details} language={language} />
          <Versions of={versions} language={language} />
        </div>
        <aside>
          <section>
            <h2>{texts.t("pack.install", {}, language)}</h2>
            <pre tabIndex={0}><code>{`rt add ${name}`}</code></pre>
            <a class="button" href={`/${name}/${latest.version}/docs`}>
              {texts.t("pack.docs", {}, language)}
            </a>
          </section>
          <Facts data={data} language={language} />
          <Origin
            isVerified={latest.provenance === "verified"}
            source={details.source}
            language={language}
          />
          <Builds of={details.builds} language={language} />
        </aside>
      </div>
    </>
  );
}
