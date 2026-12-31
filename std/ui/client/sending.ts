// What sends the forms in the place of `fetch`, in a page that shows how much of them has gone.

export const sending: {
  form: ((url: string, headers: [string, string][], body: FormData) => Promise<Response>) | null;
} = { form: null };
