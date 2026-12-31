// The answer of an application to a request of a test, as `rt:web/serve` gives it to the server.

import { taskContext } from "../core/native.ts";
import { inside } from "../core/task_local.ts";
import { error as report } from "../lang/console.ts";
import { retyped } from "../lang/native.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { Body, chunkOf } from "../web/body.ts";
import { Ctx } from "../web/context.ts";
import { drafts } from "../web/drafts.ts";
import { HttpError, statusOf } from "../web/http_error.ts";
import { tell } from "../web/insights.ts";
import { InputError } from "../web/problem.ts";
import { ReadableStream } from "../web/readable.ts";
import type { Response as Answer } from "../web/response.ts";
import type { Application } from "../web/serve.ts";
import { Served } from "../web/served.ts";
import { traced } from "../web/traced.ts";
import { aheadOf, elsewhere } from "./ahead.ts";
import { reasonOf } from "./reasons.ts";

const INTERNAL_ERROR = 500;
const PROBLEM_TYPE = "application/problem+json";
/** The address of the client. */
const CLIENT = "127.0.0.1";

/** An answer, and what goes on after it. */
interface Answered {
  readonly response: Response;
  readonly served: Served;
}

/** The document of an error, as `problem` of `crates/rt-std-http` writes it. */
function documentOf(status: number, detail: string): string {
  const about = { type: "about:blank", title: reasonOf(status), status };
  return JSON.stringify(detail === "" ? about : { ...about, detail });
}

/** The body `own`, whose program knows that the client has left when nobody reads it any more, as `Served.send` says it. */
function sent(own: Body, served: Served): Body {
  const reader = own.reader();
  const leave = async (reason?: Error): Promise<void> => {
    served.cut = undefined;
    served.abandon();
    await reader.cancel(reason);
  };
  served.cut = leave;
  const stream = new ReadableStream<Uint8Array>(
    {
      async pull(controller): Promise<void> {
        const { done, value } = await reader.read();
        if (done) {
          served.cut = undefined;
          controller.close();
        } else {
          controller.enqueue(chunkOf(value));
        }
      },
      async cancel(reason): Promise<void> {
        await leave(reason instanceof Error ? reason : undefined);
      },
    },
    { highWaterMark: 0 },
  );
  return new Body(null, stream);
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
  // The program may answer again with the same response, so the test reads a copy of a body that is no stream.
  const own = retyped<Response, Answer>(response).body$;
  const { content } = own;
  const isOfServer = own.place !== undefined;
  const kept = own.isStream && !isOfServer ? sent(own, ctx.served$) : new Body(content);
  if (ctx.method !== "HEAD") {
    retyped<Response, Answer>(whole).body$ = isOfServer ? own : kept;
  }
  return whole;
}

/** The answer to a request that ended with `error`. */
function refused(ctx: Ctx, error: unknown): Response {
  const isAnswer = error instanceof HttpError;
  const status = Number(statusOf(error));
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

async function answered(app: Application, request: Request): Promise<Answered> {
  const served = new Served(0);
  // Neither the program nor its middleware sees these requests.
  const ahead = aheadOf(request, served);
  if (ahead === undefined) {
    return { response: await elsewhere(request, served), served };
  }
  if (ahead instanceof Response) {
    return { response: ahead, served };
  }
  const ctx = Ctx.received$(ahead, CLIENT, served);
  served.onFailure = (error): void => tell(ctx, error);
  const answers: Response[] = [];
  const work = async (): Promise<void> => {
    try {
      answers.push(await given(app, ctx));
    } catch (error) {
      if (Number(statusOf(error)) >= INTERNAL_ERROR) {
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
  return { response, served };
}

/** The answer to `request`. What its code has while it runs, such as its span, does not stay in the test. */
export function answerOf(app: Application, request: Request): Promise<Answered> {
  return inside(taskContext(), () => answered(app, request));
}
