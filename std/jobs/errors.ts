// The errors of the scheduled jobs, each with its code of `runtime-error-codes.md`.

function coded(message: string, code: string): RangeError {
  const error = new RangeError(message);
  error.code = code;
  return error;
}

export function badCron(text: string): RangeError {
  return coded(`${JSON.stringify(text)} is not a cron schedule`, "ERR_BAD_CRON");
}

export function badName(name: string): RangeError {
  return coded(
    `${JSON.stringify(name)} is not the name of a job: it has letters, digits, ".", "_" and "-", and starts with a letter or a digit`,
    "ERR_JOB_NAME",
  );
}

export function repeatedName(name: string): RangeError {
  return coded(`There are two jobs with the name ${JSON.stringify(name)}`, "ERR_JOB_NAME");
}

export function noLeader(leader: string): RangeError {
  return coded(
    `This program has no ${JSON.stringify(leader)} for \`jobs.leader\``,
    "ERR_JOB_LEADER",
  );
}
