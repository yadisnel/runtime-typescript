// Where a version was built, and how its reference builds ended (061 FR-003, FR-010).
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";
import type { Build, Source } from "../server/details.ts";
import { Label, type Tone } from "./parts.tsx";

const SHORT_COMMIT = 7;

const TONES: Readonly<{ [state in Build["state"]]: Tone }> = {
  queued: "neutral",
  running: "neutral",
  passed: "good",
  failed: "danger",
};

export function Origin({ isVerified, source, language }: {
  isVerified: boolean;
  source: Source | null;
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("origin.title", {}, language)}</h2>
      {
        isVerified
          ? <Label tone="good">{texts.t("origin.verified", {}, language)}</Label>
          : <Label tone="neutral">{texts.t("origin.unverified", {}, language)}</Label>
      }
      <p>
        {
          isVerified
            ? texts.t("origin.verifiedText", {}, language)
            : texts.t("origin.unverifiedText", {}, language)
        }
      </p>
      {
        source === null
          ? null
          : (
              <dl>
                <dt>{texts.t("origin.commit", {}, language)}</dt>
                <dd>
                  <a href={source.address}><code>{source.commit.slice(0, SHORT_COMMIT)}</code></a>
                </dd>
                <dt>{texts.t("origin.run", {}, language)}</dt>
                <dd><a href={source.run}>{source.run.split("/").at(-3) ?? source.run}</a></dd>
              </dl>
            )
      }
    </section>
  );
}

function testsText(tests: Build["tests"], language: string): string | null {
  switch (tests) {
    case "passed":
      return texts.t("builds.testsPassed", {}, language);
    case "failed":
      return texts.t("builds.testsFailed", {}, language);
    case "none":
      return texts.t("builds.testsNone", {}, language);
    case null:
      return null;
  }
}

function stateText(state: Build["state"], language: string): string {
  switch (state) {
    case "queued":
      return texts.t("builds.queued", {}, language);
    case "running":
      return texts.t("builds.running", {}, language);
    case "passed":
      return texts.t("builds.passed", {}, language);
    case "failed":
      return texts.t("builds.failed", {}, language);
  }
}

export function Builds({ of: builds, language }: {
  of: readonly Build[];
  language: string;
}): JSX.Element {
  return (
    <section>
      <h2>{texts.t("builds.title", {}, language)}</h2>
      <ul class="rows">{builds.map(({ target, toolchain, state, tests, log }) => {
          const about = testsText(tests, language);
          return (
            <li>
              <div class="pair">
                <span class="name">{target}</span>
                <Label tone={TONES[state]}>{stateText(state, language)}</Label>
              </div>
              <p class="soft">
                {about === null ? `rt ${toolchain}` : `rt ${toolchain} · ${about}`}
              </p>
              {
                log === ""
                  ? null
                  : (
                      <details>
                        <summary>{texts.t("builds.log", {}, language)}</summary>
                        <pre tabIndex={0}><code>{log}</code></pre>
                      </details>
                    )
              }
            </li>
          );
        })}</ul>
    </section>
  );
}
