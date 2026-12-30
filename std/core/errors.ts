/** The error of a call to a core that stopped before it answered. */
export function coreStopped(core: i32): Error {
  const error = new Error(`Core ${core} stopped before it answered`);
  error.code = "ERR_CORE_STOPPED";
  return error;
}

/** The error of the name of a channel with messages of another type. */
export function otherType(name: string): Error {
  const error = new TypeError(`The channel "${name}" has messages of another type`);
  error.code = "ERR_CHANNEL_TYPE";
  return error;
}

/** The error of using a channel after it closes. */
export function channelClosed(name: string): Error {
  const error = new Error(`The channel "${name}" is closed`);
  error.code = "ERR_CHANNEL_CLOSED";
  return error;
}

/** The error of a channel that is local here and of a server there. */
export function otherBackend(name: string): Error {
  const error = new TypeError(`The channel "${name}" is open with another backend`);
  error.code = "ERR_CHANNEL_TYPE";
  return error;
}
