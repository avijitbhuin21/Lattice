export function describeDay(day: number): string {
  if (!Number.isInteger(day) || day < 0) {
    throw new Error(`bad day ${day}`);
  }
  return `day ${day}`;
}

export function parseDay(text: string): number {
  if (!/^\d+$/.test(text)) {
    throw new Error(`bad day ${text}`);
  }
  return Number(text);
}
