// `rt:i18n` (049): the messages of an application in several languages, and numbers, dates and lists as each one writes them.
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
