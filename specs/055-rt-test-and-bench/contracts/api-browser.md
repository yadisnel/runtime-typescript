# Contract: `rt:test/browser`

Exports of `rt:test/browser`.

### `browser`

```ts
function browser(options?: { engine?: "chromium" | "firefox"; headless?: boolean; viewport?: { width: i32; height: i32 }; locale?: string; colorScheme?: "light" | "dark"; javaScript?: boolean }): Promise<Browser>;
```

Starts a browser for a test through the Chrome DevTools Protocol or WebDriver BiDi, implemented in `rt-std-browser` without npm (the same client as 065).

### `Browser.prototype.page`

```ts
page(): Promise<Page>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Page.prototype.goto`

```ts
goto(href: TypedHref | string): Promise<Response>;
```

Against the in-process test server of 055 or a URL.

### `Page.prototype.getByRole`

```ts
getByRole(role: AriaRole, options?: { name?: string | RegExp }): Locator;
```

Locators by accessible role and name, as Testing Library and Playwright recommend.

### `Page.prototype.getByLabel`

```ts
getByLabel(text: string | RegExp): Locator;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Page.prototype.getByText`

```ts
getByText(text: string | RegExp): Locator;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Page.prototype.getByTestId`

```ts
getByTestId(id: string): Locator;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Locator.prototype.click`

```ts
click(): Promise<void>;
```

Waits until the element is visible, enabled and stable.

### `Locator.prototype.fill`

```ts
fill(value: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Locator.prototype.expect`

```ts
expect(): LocatorExpectation;
```

Auto-waiting assertions: `toBeVisible`, `toHaveText`, `toHaveValue`, `toHaveAttribute`, `toHaveCount`, `toBeFocused`.

### `Page.prototype.screenshot`

```ts
screenshot(options?: { fullPage?: boolean }): Promise<Bytes>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Page.prototype.expectScreenshot`

```ts
expectScreenshot(name: string, options?: { maxDiffPixelRatio?: f64 }): Promise<void>;
```

Visual comparison with a stored image in `__snapshots__/`.

### `Page.prototype.accessibility`

```ts
accessibility(): Promise<A11yViolation[]>;
```

Runs accessibility rules equivalent to axe-core's WCAG 2.2 A and AA rules, implemented in rt.

### `Page.prototype.trace`

```ts
trace(): Promise<Bytes>;
```

A trace of the test (actions, network, console, screenshots) saved on failure under `.rt/test-traces/`.
