import { weekStartsOn } from "#lib/domain/dates.ts";

type WeekStart = "monday" | "sunday" | "system";
const key = "calendar-week-start";

function stored(): WeekStart {
  const value =
    typeof localStorage !== "undefined" && localStorage.getItem(key);
  return value === "sunday" || value === "system" ? value : "monday";
}

let choice = $state(stored());

/** Calendar display only. Weekly habit goals use fixed Monday-Sunday periods. */
export const weekStart = {
  get value() {
    return choice;
  },
  set value(value: WeekStart) {
    choice = value;
    localStorage.setItem(key, value);
  },
  get day() {
    if (choice === "system") return weekStartsOn(navigator.language);
    return choice === "sunday" ? 0 : 1;
  },
};
