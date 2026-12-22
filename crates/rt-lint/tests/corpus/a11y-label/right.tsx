function Field(props: { children: unknown }) {
  return <label>Name {props.children}</label>;
}
export function form(id: string, type: string, rest: { name: string }) {
  return (
    <form>
      <label>
        Email <input name="email" />
      </label>
      <label for="age">Age</label>
      <input id="age" name="age" />
      <label htmlFor="city">City</label>
      <input id="city" name="city" />
      <input id={id} name="given" />
      <input aria-label="Search" type="search" />
      <select aria-labelledby="title" />
      <textarea title="Note" />
      <input type="hidden" name="token" />
      <input type="submit" />
      <input type={type} />
      <input {...rest} />
      <Field>
        <input name="name" />
      </Field>
    </form>
  );
}
