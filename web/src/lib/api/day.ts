import { request } from "./client.ts";

/** When the day ends, "HH:MM" from midnight to 06:00. */
export interface DayEnd {
  dayEnd: string;
}

export function getDayEnd() {
  return request<DayEnd>("GET", "/api/day-end");
}

export function putDayEnd(dayEnd: string) {
  return request<DayEnd>("PUT", "/api/day-end", { dayEnd });
}
