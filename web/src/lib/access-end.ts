/** The day, in UTC, on which access ends. */
export const accessEnd = (seconds: unknown): string =>
  typeof seconds === "number" ? new Date(seconds * 1000).toISOString().slice(0, 10) : "unknown";
