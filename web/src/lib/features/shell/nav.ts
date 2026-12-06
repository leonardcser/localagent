import Archive from "@lucide/svelte/icons/archive";
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import CalendarRange from "@lucide/svelte/icons/calendar-range";
import Image from "@lucide/svelte/icons/image";
import Inbox from "@lucide/svelte/icons/inbox";
import Layers from "@lucide/svelte/icons/layers";
import Link from "@lucide/svelte/icons/link";
import MessageCircle from "@lucide/svelte/icons/message-circle";
import Settings from "@lucide/svelte/icons/settings";
import Star from "@lucide/svelte/icons/star";
import type { IconComponent } from "#lib/ui/types.ts";

export interface NavItem {
  id: string;
  label: string;
  href: string;
  icon: IconComponent;
  /** Key after "g" in the go-to shortcut. */
  key: string;
}

export const agentItem: NavItem = {
  id: "agent",
  label: "Agent",
  href: "/",
  icon: MessageCircle,
  key: "a",
};

export const taskLists: NavItem[] = [
  { id: "today", label: "Today", href: "/today", icon: Star, key: "t" },
  {
    id: "upcoming",
    label: "Upcoming",
    href: "/upcoming",
    icon: CalendarDays,
    key: "u",
  },
  {
    id: "calendar",
    label: "Calendar",
    href: "/calendar",
    icon: CalendarRange,
    key: "c",
  },
  { id: "inbox", label: "Inbox", href: "/inbox", icon: Inbox, key: "i" },
  { id: "anytime", label: "Anytime", href: "/anytime", icon: Layers, key: "y" },
  {
    id: "logbook",
    label: "Logbook",
    href: "/logbook",
    icon: Archive,
    key: "l",
  },
];

export const libraryItems: NavItem[] = [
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

export const allNav = [agentItem, ...taskLists, ...libraryItems, settingsItem];

export function isActive(href: string, pathname: string): boolean {
  if (href === "/") return pathname === "/";
  return pathname === href || pathname.startsWith(`${href}/`);
}
