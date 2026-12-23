/** The whole number a person typed, or an error naming the field: a guessed default is never sent. */
export function wholeNumber(text: string, field: string, minimum = 0): number {
  const value = Number(text.trim());
  if (!/^\d+$/.test(text.trim()) || !Number.isSafeInteger(value) || value < minimum) {
    throw new Error(`${field} must be a whole number of at least ${minimum}.`);
  }
  return value;
}
