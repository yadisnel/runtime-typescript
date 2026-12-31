// What the forms of the web pages do. Each one needs the second factor, except those that sign in.
import { type Ctx, formAction, HttpError, redirect } from "rt:http";
import { locale } from "rt:i18n";
import type { Email, Max, MaxLength, Min, MinLength } from "rt:validate";

import { texts } from "../messages.ts";
import { type Gated, prove, type Visitor, visitor } from "./accounts.ts";
import { add, change, type Severity } from "./advisories.ts";
import { allow, deny, isWaiting } from "./devices.ts";
import { hasMail, sendLink } from "./links.tsx";
import { tellChange } from "./notices.tsx";
import { remove } from "./passkeys.ts";
import { explained, refused } from "./problems.ts";
import { create, removeMember, type Role, setMember } from "./scopes.ts";
import { check } from "./second_factor.ts";
import { type Action, cancelOwn } from "./tokens.ts";

type DeviceUse = "publish" | "yank" | "both";

interface AdvisoryFields {
  package: string & MaxLength<200>;
  affected: string & MinLength<1> & MaxLength<200>;
  /** Empty when no version has the solution. */
  fixed: string & MaxLength<100>;
  severity: Severity;
  description: string & MinLength<1> & MaxLength<4000>;
}

const FORBIDDEN = 403;
const NOT_FOUND = 404;
const CONFLICT = 409;
const UNPROCESSABLE = 422;
const TOO_MANY = 429;
const ACCOUNT = "/account";

/** Who sends a form. Without a session, or once the second factor is old, they go to where it is asked for. */
async function sender(ctx: Ctx): Promise<Visitor> {
  const person = await visitor(ctx);
  if (person === null || !person.isProved) {
    redirect(ACCOUNT);
  }
  return person;
}

async function administrator(ctx: Ctx): Promise<Visitor> {
  const person = await sender(ctx);
  if (!person.is_admin) {
    throw new HttpError(FORBIDDEN, "only an administrator of the registry writes advisories");
  }
  return person;
}

/** Sends a link to an address. The page after it is the same for an address with an account and for any other. */
export const requestLink = formAction(
  async (ctx, { email, page }: { email: string & Email; page: Gated }): Promise<void> => {
    if (!hasMail()) {
      throw new HttpError(NOT_FOUND, "this registry has no server of mail");
    }
    await sendLink(ctx, email, page, locale(ctx));
    redirect("/account/link");
  },
);

export const showCode = formAction(
  async (ctx, { code, page }: { code: string & MaxLength<20>; page: Gated }): Promise<void> => {
    const person = await visitor(ctx);
    if (person === null) {
      redirect(ACCOUNT);
    }
    const verdict = await check(person.id, code, person.isRecent);
    if (verdict === "wrong") {
      throw refused(UNPROCESSABLE, texts.t("account.wrongCode", {}, locale(ctx)));
    }
    if (verdict === "blocked") {
      throw refused(TOO_MANY, texts.t("account.blocked", {}, locale(ctx)));
    }
    if (verdict === "added") {
      await tellChange(person.id, { kind: "appAdded" }, locale(ctx));
    }
    if (verdict === "right" || verdict === "added") {
      await prove(ctx);
    }
    redirect(page);
  },
  { secrets: ["code"] },
);

export const createScope = formAction(async (ctx, { name }: { name: string }): Promise<void> => {
  const { id } = await sender(ctx);
  const language = locale(ctx);
  await explained(create(name.trim(), id), [
    [FORBIDDEN, texts.t("scopes.reserved", {}, language)],
    [CONFLICT, texts.t("scopes.taken", {}, language)],
    [UNPROCESSABLE, texts.t("scopes.wrong", {}, language)],
  ]);
  redirect(`/account/scopes/${name.trim()}`);
});

export const addMember = formAction(
  async (
    ctx,
    { scope, email, role }: { scope: string; email: string & Email; role: Role },
  ): Promise<void> => {
    const { id } = await sender(ctx);
    const language = locale(ctx);
    await explained(setMember(scope, id, email, role), [
      [FORBIDDEN, texts.t("scopes.notOwner", {}, language)],
      [NOT_FOUND, texts.t("scopes.noAccount", {}, language)],
      [CONFLICT, texts.t("scopes.lastOwner", {}, language)],
    ]);
    redirect(`/account/scopes/${encodeURIComponent(scope)}`);
  },
);

export const dropMember = formAction(
  async (ctx, { scope, member }: { scope: string; member: string }): Promise<void> => {
    const { id } = await sender(ctx);
    const language = locale(ctx);
    await explained(removeMember(scope, id, member), [
      [FORBIDDEN, texts.t("scopes.notOwner", {}, language)],
      [CONFLICT, texts.t("scopes.lastOwner", {}, language)],
    ]);
    redirect(member === id ? ACCOUNT : `/account/scopes/${encodeURIComponent(scope)}`);
  },
);

export const dropPasskey = formAction(
  async (ctx, { passkey }: { passkey: string }): Promise<void> => {
    const { id, isFresh } = await sender(ctx);
    if (!isFresh) {
      // The page asks for the second factor again.
      redirect(ACCOUNT);
    }
    const language = locale(ctx);
    const last = texts.t("passkeys.last", {}, language);
    const name = await explained(remove(id, passkey), [[CONFLICT, last]]);
    if (name !== null) {
      await tellChange(id, { kind: "passkeyRemoved", name }, language);
    }
    redirect(ACCOUNT);
  },
);

export const cancelToken = formAction(async (ctx, { token }: { token: string }): Promise<void> => {
  const { id } = await sender(ctx);
  await cancelOwn(id, token);
  redirect(ACCOUNT);
});

function actionsOf(use: DeviceUse): Action[] {
  return use === "both" ? ["publish", "yank"] : [use];
}

export const allowDevice = formAction(
  async (
    ctx,
    { code, scope, use, days }: {
      code: string & MaxLength<20>;
      scope: string;
      use: DeviceUse;
      days: i32 & Min<1> & Max<90>;
    },
  ): Promise<void> => {
    const { id } = await sender(ctx);
    const language = locale(ctx);
    await explained(allow(code, { account: id, scope, actions: actionsOf(use), days }), [
      [FORBIDDEN, texts.t("fault.refusedText", {}, language)],
      [NOT_FOUND, texts.t("device.unknown", {}, language)],
    ]);
    redirect("/device?end=allowed");
  },
);

export const denyDevice = formAction(
  async (ctx, { code }: { code: string & MaxLength<20> }): Promise<void> => {
    await sender(ctx);
    if (!await isWaiting(code)) {
      throw refused(NOT_FOUND, texts.t("device.unknown", {}, locale(ctx)));
    }
    await deny(code);
    redirect("/device?end=denied");
  },
);

/** The reasons to refuse an advisory. */
function advisoryReasons(ctx: Ctx): readonly [status: number, why: string][] {
  const language = locale(ctx);
  return [
    [NOT_FOUND, texts.t("advisories.noPackage", {}, language)],
    [UNPROCESSABLE, texts.t("advisories.wrong", {}, language)],
  ];
}

export const publishAdvisory = formAction(async (ctx, fields: AdvisoryFields): Promise<void> => {
  const { id } = await administrator(ctx);
  const { fixed } = fields;
  const written = { ...fields, fixed: fixed === "" ? undefined : fixed };
  await explained(add(written, id), advisoryReasons(ctx));
  redirect("/advisories");
});

interface AdvisoryEdit extends AdvisoryFields {
  id: string;
  withdrawn?: boolean;
}

export const editAdvisory = formAction(
  async (ctx, { id, withdrawn = false, ...fields }: AdvisoryEdit): Promise<void> => {
    await administrator(ctx);
    const { fixed } = fields;
    const written = { ...fields, withdrawn, fixed: fixed === "" ? undefined : fixed };
    await explained(change(id, written), advisoryReasons(ctx));
    redirect("/advisories");
  },
);
