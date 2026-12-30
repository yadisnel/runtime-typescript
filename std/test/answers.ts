// The answer of an application to a request of a test, as `rt:web/serve` gives it to the server (055 FR-005).

import { error as report } from "../lang/console.ts";
import { retyped } from "../lang/native.ts";
import { Body } from "../web/body.ts";
import { Ctx } from "../web/context.ts";
import { drafts } from "../web/drafts.ts";
import { HttpError } from "../web/http_error.ts";
import { tell } from "../web/insights.ts";
import { InputError } from "../web/problem.ts";
import type { Response as Answer } from "../web/response.ts";
import type { Application } from "../web/serve.ts";
import { Served } from "../web/served.ts";
import { traced } from "../web/traced.ts";
import { reasonOf } from "./reasons.ts";

const INTERNAL_ERROR = 500;
const PROBLEM_TYPE = "application/problem+json";
/** The address of the client. */
const CLIENT = "127.0.0.1";

/** An answer, and what goes on after it. */
interface Answered {
  readonly response: Response;
  readonly rest: Promise<void>;
}

/** The document of an error, as `problem` of `crates/rt-std-http` writes it. */
function documentOf(status: number, detail: string): string {
  const about = { type: "about:blank", title: reasonOf(status), status };
  return JSON.stringify(detail === "" ? about : { ...about, detail });
}

/** The answer of the application, with what its context adds to it. */
async function given(app: Application, ctx: Ctx): Promise<Response> {
  const response = await app.fetch(ctx.req, ctx);
  // What comes now is of the answer: its body, or what goes on after it.
  ctx.kind$ = "endpoint";
  if (response.type === "error") {
    throw new TypeError("The program answered with 'Response.error()'");
  }
  const { status, statusText } = response;
  const whole = new Response(null, { status, statusText, headers: ctx.answered(response) });
  if (ctx.method !== "HEAD") {
    // The program may answer again with the same response, so the test reads a copy of a body that is no stream.
    const own = retyped<Response, Answer>(response).body$;
    const { content } = own;
    const isKept = own.place === undefined && !own.isStream;
    retyped<Response, Answer>(whole).body$ = isKept ? new Body(content) : own;
  }
  return whole;
}

/** The answer to a request that ended with `error`. */
function refused(ctx: Ctx, error: unknown): Response {
  const isAnswer = error instanceof HttpError;
  const status = isAnswer ? Number(error.status) : INTERNAL_ERROR;
  const headers = ctx.refused(isAnswer ? error.headers : new Headers());
  headers.set("content-type", PROBLEM_TYPE);
  if (error instanceof InputError) {
    return new Response(error.document(), { status, headers });
  }
  if (status >= INTERNAL_ERROR) {
    report(error);
    tell(ctx, error);
  }
  const detail = isAnswer && error.expose ? error.message : "";
  return new Response(documentOf(status, detail), { status, headers });
}

export async function answerOf(app: Application, request: Request): Promise<Answered> {
  const served = new Served(0);
  const ctx = Ctx.received$(request, CLIENT, served);
  served.onFailure = (error): void => tell(ctx, error);
  const answers: Response[] = [];
  const work = async (): Promise<void> => {
    try {
      answers.push(await given(app, ctx));
    } catch (error) {
      if (!(error instanceof HttpError) || Number(error.status) >= INTERNAL_ERROR) {
        served.failure = error instanceof Error ? error : new Error("No error was thrown");
      }
      answers.push(refused(ctx, error));
    }
    served.status = answers[0]?.status ?? INTERNAL_ERROR;
  };
  const end = traced.begin?.(ctx, served);
  const publish = drafts.begin?.(ctx);
  await work();
  publish?.();
  end?.();
  const [response] = answers;
  if (response === undefined) {
    throw new Error("the application gave no answer");
  }
  return { response, rest: served.rest() };
}
