// `rt:i18n` (049).
export { useT } from "./component.ts";
export {
  compare,
  displayName,
  formatDate,
  formatList,
  formatNumber,
  formatRelative,
  plural,
} from "./format.ts";
export {
  type DeepPartial,
  defineMessages,
  type KeyOf,
  Messages,
  type MessageTree,
  type VarsOf,
} from "./messages.ts";
export { negotiate } from "./negotiate.ts";
export { locale, setLocale } from "./request.ts";
