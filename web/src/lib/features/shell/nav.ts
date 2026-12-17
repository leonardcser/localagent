import Archive from "@lucide/svelte/icons/archive";
import CalendarCheck from "@lucide/svelte/icons/calendar-check";
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import CalendarRange from "@lucide/svelte/icons/calendar-range";
import ChartColumn from "@lucide/svelte/icons/chart-column";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import Goal from "@lucide/svelte/icons/goal";
import Image from "@lucide/svelte/icons/image";
import Inbox from "@lucide/svelte/icons/inbox";
import Layers from "@lucide/svelte/icons/layers";
import Link from "@lucide/svelte/icons/link";
import MessageCircle from "@lucide/svelte/icons/message-circle";
import Settings from "@lucide/svelte/icons/settings";
import Star from "@lucide/svelte/icons/star";
import StickyNote from "@lucide/svelte/icons/sticky-note";
import Target from "@lucide/svelte/icons/target";
import type { RouteId } from "$app/types";
import type { IconComponent } from "#lib/ui/types.ts";

export interface NavItem {
  id: string;
  label: string;
  href: RouteId;
  icon: IconComponent;
  /** Key after "g" in the go-to shortcut. */
  key: string;
}

export const todayItem: NavItem = {
  id: "today",
  label: "Today",
  href: "/",
  icon: Star,
  key: "t",
};

export const agentItem: NavItem = {
  id: "agent",
  label: "Agent",
  href: "/agent",
  icon: MessageCircle,
  key: "a",
};

const calendarItem: NavItem = {
  id: "calendar",
  label: "Calendar",
  href: "/calendar",
  icon: CalendarRange,
  key: "c",
};

const habitItem: NavItem = {
  id: "habits",
  label: "Habits",
  href: "/habits",
  icon: Target,
  key: "h",
};

/** Where work is captured and planned. */
export const planItems: NavItem[] = [
  { id: "inbox", label: "Inbox", href: "/inbox", icon: Inbox, key: "i" },
  {
    id: "upcoming",
    label: "Upcoming",
    href: "/upcoming",
    icon: CalendarDays,
    key: "u",
  },
  { id: "anytime", label: "Anytime", href: "/anytime", icon: Layers, key: "y" },
  calendarItem,
  habitItem,
  { id: "goals", label: "Goals", href: "/goals", icon: Goal, key: "o" },
  {
    id: "projects",
    label: "Projects",
    href: "/projects",
    icon: FolderKanban,
    key: "p",
  },
];

/** Looking back: trends, the weekly review and what got done. */
export const reviewItems: NavItem[] = [
  {
    id: "trends",
    label: "Trends",
    href: "/review",
    icon: ChartColumn,
    key: "s",
  },
  {
    id: "week",
    label: "Weekly review",
    href: "/review/week",
    icon: CalendarCheck,
    key: "w",
  },
  {
    id: "logbook",
    label: "Logbook",
    href: "/review/logbook",
    icon: Archive,
    key: "l",
  },
];

export const libraryItems: NavItem[] = [
  { id: "notes", label: "Notes", href: "/notes", icon: StickyNote, key: "n" },
  { id: "links", label: "Links", href: "/links", icon: Link, key: "k" },
  { id: "images", label: "Images", href: "/images", icon: Image, key: "m" },
];

export const settingsItem: NavItem = {
  id: "settings",
  label: "Settings",
  href: "/settings",
  icon: Settings,
  key: ",",
};

const moreItem: NavItem = {
  id: "more",
  label: "More",
  href: "/more",
  icon: Ellipsis,
  key: "",
};

export const tabItems: NavItem[] = [
  todayItem,
  calendarItem,
  habitItem,
  agentItem,
  moreItem,
];

export const allNav = [
  todayItem,
  agentItem,
  ...planItems,
  ...reviewItems,
  ...libraryItems,
  settingsItem,
];

/** Sections whose pages sit under another item's path match exactly. */
const exact = new Set(["/", "/review"]);

export function isActive(href: string, pathname: string): boolean {
  if (exact.has(href)) return pathname === href;
  return pathname === href || pathname.startsWith(`${href}/`);
}

/** Pages of another section that Settings links to as well. */
const inSettings = new Set(["/habits/settings"]);

/**
 * The page above this one: the list a project is in, the area a nested one is
 * under. Pages the tab bar has no room for sit under More, and the tabs
 * under nothing. `from` is the page before, for those with two ways in.
 */
export function parentOf(
  pathname: string,
  from?: string,
): { href: string; label: string } | undefined {
  if (from === settingsItem.href && inSettings.has(pathname))
    return settingsItem;
  if (tabItems.some((i) => i.href === pathname)) return;
  const up = pathname.slice(0, pathname.lastIndexOf("/"));
  const top = !up || up === "/area" || allNav.some((i) => i.href === pathname);
  if (top) return moreItem;
  const label =
    allNav.find((i) => i.href === up)?.label ??
    decodeURIComponent(up.slice(up.lastIndexOf("/") + 1));
  return { href: up, label };
}
