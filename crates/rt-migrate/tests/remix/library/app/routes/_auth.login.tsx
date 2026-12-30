import type { MetaFunction } from "@remix-run/node";
import { useActionData } from "@remix-run/react";

export const meta: MetaFunction = () => [{ title: "Sign in" }];

export default function Login() {
  const errors = useActionData<{ email: string }>();
  return <p>{errors?.email}</p>;
}
