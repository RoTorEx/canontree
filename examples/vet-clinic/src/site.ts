export const OPENING_HOURS = { open: "08:00", close: "18:00" };

export function isOpen(hhmm: string): boolean {
  return hhmm >= OPENING_HOURS.open && hhmm < OPENING_HOURS.close;
}
