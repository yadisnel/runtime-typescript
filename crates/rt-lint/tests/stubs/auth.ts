import type { Ctx } from "rt:http";
export declare class SessionManager<S> {
  read(ctx: Ctx): Promise<S | null>;
  write(ctx: Ctx, data: S): Promise<void>;
}
export declare function session<S>(options: { secret: string }): SessionManager<S>;
export declare class Policy<U, R, A extends string> {
  readonly user: U;
  readonly resource: R;
  readonly action: A;
}
export declare function policy<U, R, A extends string>(
  rules: Record<A, (user: U, resource: R) => boolean>,
): Policy<U, R, A>;
export declare function authorize<U, R, A extends string>(
  p: Policy<U, R, A>,
  user: U | null,
  action: A,
  resource: R,
): Promise<void>;
