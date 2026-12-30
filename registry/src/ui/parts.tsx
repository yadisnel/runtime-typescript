// The parts that several pages have.
import { formatDate } from "rt:i18n";
import type { Timestamp } from "rt:time";
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";

export type Tone = "neutral" | "good" | "warning" | "danger";

/** The state of something. */
export function Label({ tone, children }: { tone: Tone; children: JSX.Element }): JSX.Element {
  return <span class={`label ${tone}`}>{children}</span>;
}

/** What a list says when it has nothing. */
export function Empty({ title, text }: { title: string; text: string }): JSX.Element {
  return (
    <div class="empty">
      <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
        <path d="M3 7.5 12 3l9 4.5v9L12 21l-9-4.5zM3 7.5l9 4.5 9-4.5M12 12v9" />
      </svg>
      <p class="name">{title}</p>
      <p>{text}</p>
    </div>
  );
}

/** What the person has to know of a state. */
export function Notice({ tone, title, children }: {
  tone: Tone;
  title: string;
  children: JSX.Element;
}): JSX.Element {
  return (
    <div class={`notice ${tone}`} role="status">
      <p class="name">{title}</p>
      <div>{children}</div>
    </div>
  );
}

/** A day, the same for everybody who reads the page. */
export function dayOf(at: Timestamp, language: string): string {
  return formatDate(at, { locale: language, dateStyle: "medium", timeZone: "UTC" });
}

/** The form that searches the packages. It works without JavaScript. */
export function SearchForm({ language, text = "" }: {
  language: string;
  text?: string;
}): JSX.Element {
  return (
    <search>
      <form class="search" action="/search" method="get">
        <label class="unseen" for="q">{texts.t("search.label", {}, language)}</label>
        <input
          id="q"
          name="q"
          type="search"
          value={text}
          placeholder={texts.t("search.hint", {}, language)}
          autoComplete="off"
        />
        <button type="submit" class="main">{texts.t("search.button", {}, language)}</button>
      </form>
    </search>
  );
}

interface Shown {
  name: string;
  description: string;
  version: string;
  published: Timestamp;
}

/** Some packages, each one with its last version. */
export function PackageList({ packages, language }: {
  packages: readonly Shown[];
  language: string;
}): JSX.Element {
  return (
    <ul class="rows">
      {packages.map(({ name, description, version, published }) => (
        <li>
          <a class="name" href={`/${name}`}>{name}</a>
          <p>{description}</p>
          <p class="soft">
            {texts.t("search.published", { version, date: dayOf(published, language) }, language)}
          </p>
        </li>
      ))}
    </ul>
  );
}

/** The links to the pages before and after. `address` gives where a page is. */
export function Pager({ page, count, size, address, language }: {
  page: number;
  count: number;
  size: number;
  address: (page: number) => string;
  language: string;
}): JSX.Element {
  const last = Math.max(1, Math.ceil(count / size));
  if (last === 1) {
    return <></>;
  }
  return (
    <nav class="pager" aria-label={texts.t("search.pages", {}, language)}>
      <span>{texts.t("search.page", { page, last }, language)}</span>
      {
        page > 1
          ? (
              <a class="button" rel="prev" href={address(page - 1)}>
                {texts.t("search.previous", {}, language)}
              </a>
            )
          : null
      }
      {
        page < last
          ? (
              <a class="button" rel="next" href={address(page + 1)}>
                {texts.t("search.next", {}, language)}
              </a>
            )
          : null
      }
    </nav>
  );
}

/** A list of options of a form. */
export function Choice({ name, label, options, chosen, help }: {
  name: string;
  label: string;
  options: readonly (readonly [value: string, text: string])[];
  chosen?: string;
  help?: string;
}): JSX.Element {
  const id = `choice-${name}`;
  return (
    <>
      <label for={id}>{label}</label>
      <select id={id} name={name} aria-describedby={help === undefined ? undefined : `${id}-help`}>
        {options.map(([value, text]) => (
          <option value={value} selected={value === chosen}>{text}</option>
        ))}
      </select>
      {help === undefined ? null : <div id={`${id}-help`}>{help}</div>}
    </>
  );
}

/** An action that cannot be undone, which asks first. */
export function Sure({ label, text, children }: {
  label: string;
  text: string;
  children: JSX.Element;
}): JSX.Element {
  return (<details class="sure"><summary>{label}</summary><p>{text}</p>{children}</details>);
}
