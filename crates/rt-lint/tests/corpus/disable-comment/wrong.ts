/* eslint-disable no-console */ // finds lint::disable-comment
// eslint-disable-next-line // finds lint::disable-comment
export const a = 1;
// @ts-ignore: old types // finds lint::disable-comment
export const b = 1;
/**
 * @ts-expect-error // finds lint::disable-comment
 */
export const c = 1;
// @ts-nocheck // finds lint::disable-comment
// biome-ignore lint: why // finds lint::disable-comment
// deno-lint-ignore no-explicit-any // finds lint::disable-comment
// prettier-ignore // finds lint::disable-comment
// tslint:disable-next-line // finds lint::disable-comment
// oxlint-disable // finds lint::disable-comment
/* istanbul ignore next */ // finds lint::disable-comment
/* c8 ignore start */ // finds lint::disable-comment
/* v8 ignore next */ // finds lint::disable-comment
// rt-ignore // finds lint::disable-comment
export const d = 1;
