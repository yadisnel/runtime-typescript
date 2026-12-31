// A sign-in with a link, whose emails stay in the memory for the tests.
import { magicLink } from "rt:auth";
import type { Ctx } from "rt:http";
import { mail } from "rt:mail";
import { validate } from "rt:validate";
import type { Email } from "rt:validate";

import { Link } from "./link.tsx";

export const mailer = mail.test();

const MESSAGE = { mailer, from: "shop@example.com", subject: "Your link", template: Link };

export default {
  async fetch(_: Request, ctx: Ctx): Promise<Response> {
    const { origin, pathname, searchParams } = ctx.url;
    if (pathname === "/ask") {
      await magicLink.send(ctx, validate<Email>("ana@example.com"), {
        ...MESSAGE,
        url: `${origin}/enter`,
      });
      return ctx.text("sent");
    }
    const opened = await magicLink.verify(ctx, searchParams.get("token") ?? "");
    return ctx.text(opened === null ? "nobody" : opened.email);
  },
};
