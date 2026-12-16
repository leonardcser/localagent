import Activity from "@lucide/svelte/icons/activity";
import AlarmOff from "@lucide/svelte/icons/alarm-clock-off";
import Apple from "@lucide/svelte/icons/apple";
import Bath from "@lucide/svelte/icons/bath";
import Bed from "@lucide/svelte/icons/bed";
import Beer from "@lucide/svelte/icons/beer";
import Bike from "@lucide/svelte/icons/bike";
import Book from "@lucide/svelte/icons/book-open";
import Brain from "@lucide/svelte/icons/brain";
import Broom from "@lucide/svelte/icons/brush-cleaning";
import Camera from "@lucide/svelte/icons/camera";
import Candy from "@lucide/svelte/icons/candy";
import Carrot from "@lucide/svelte/icons/carrot";
import ChefHat from "@lucide/svelte/icons/chef-hat";
import Cigarette from "@lucide/svelte/icons/cigarette";
import Code from "@lucide/svelte/icons/code";
import Coffee from "@lucide/svelte/icons/coffee";
import Dice from "@lucide/svelte/icons/dice-5";
import Dog from "@lucide/svelte/icons/dog";
import Droplet from "@lucide/svelte/icons/droplet";
import Dumbbell from "@lucide/svelte/icons/dumbbell";
import Gratitude from "@lucide/svelte/icons/hand-heart";
import Hand from "@lucide/svelte/icons/hand";
import Footprints from "@lucide/svelte/icons/footprints";
import Gamepad from "@lucide/svelte/icons/gamepad-2";
import GraduationCap from "@lucide/svelte/icons/graduation-cap";
import HeartPulse from "@lucide/svelte/icons/heart-pulse";
import Languages from "@lucide/svelte/icons/languages";
import Laptop from "@lucide/svelte/icons/laptop";
import Leaf from "@lucide/svelte/icons/leaf";
import ListChecks from "@lucide/svelte/icons/list-checks";
import Moon from "@lucide/svelte/icons/moon";
import Music from "@lucide/svelte/icons/music";
import Journal from "@lucide/svelte/icons/notebook-pen";
import Palette from "@lucide/svelte/icons/palette";
import Phone from "@lucide/svelte/icons/smartphone";
import PhoneCall from "@lucide/svelte/icons/phone-call";
import PiggyBank from "@lucide/svelte/icons/piggy-bank";
import Pill from "@lucide/svelte/icons/pill";
import Pizza from "@lucide/svelte/icons/pizza";
import Scissors from "@lucide/svelte/icons/scissors";
import Shirt from "@lucide/svelte/icons/shirt";
import Toothbrush from "@lucide/svelte/icons/toothbrush";
import Laundry from "@lucide/svelte/icons/washing-machine";
import Salad from "@lucide/svelte/icons/salad";
import ShoppingCart from "@lucide/svelte/icons/shopping-cart";
import Sprout from "@lucide/svelte/icons/sprout";
import Sun from "@lucide/svelte/icons/sun";
import Sunrise from "@lucide/svelte/icons/sunrise";
import Target from "@lucide/svelte/icons/target";
import Timer from "@lucide/svelte/icons/timer";
import Tv from "@lucide/svelte/icons/tv";
import Users from "@lucide/svelte/icons/users";
import Utensils from "@lucide/svelte/icons/utensils";
import Waves from "@lucide/svelte/icons/waves";
import Wine from "@lucide/svelte/icons/wine";

import Briefcase from "@lucide/svelte/icons/briefcase";
import Flower from "@lucide/svelte/icons/flower-2";
import Lightbulb from "@lucide/svelte/icons/lightbulb";
import Piano from "@lucide/svelte/icons/piano";
import ShieldCheck from "@lucide/svelte/icons/shield-check";
import Shower from "@lucide/svelte/icons/shower-head";
import Sparkles from "@lucide/svelte/icons/sparkles";
import {
  AREA_HUES,
  FLAG_HUE,
  markColor,
} from "#lib/features/areas/areaColor.ts";

// Seven icons per theme, one row of the picker each. Without a chosen color a
// habit or goal takes its theme's hue. Names are stored, so they never change.
const themes = [
  {
    hue: 155,
    icons: {
      target: Target,
      footprints: Footprints,
      activity: Activity,
      bike: Bike,
      dumbbell: Dumbbell,
      waves: Waves,
      leaf: Leaf,
    },
  },
  {
    hue: 235,
    icons: {
      droplet: Droplet,
      moon: Moon,
      timer: Timer,
      bed: Bed,
      pill: Pill,
      sunrise: Sunrise,
      heart: HeartPulse,
    },
  },
  {
    hue: 290,
    icons: {
      book: Book,
      journal: Journal,
      brain: Brain,
      languages: Languages,
      study: GraduationCap,
      code: Code,
      plan: ListChecks,
    },
  },
  {
    hue: 65,
    icons: {
      sun: Sun,
      apple: Apple,
      coffee: Coffee,
      salad: Salad,
      carrot: Carrot,
      cook: ChefHat,
      utensils: Utensils,
    },
  },
  {
    hue: 195,
    icons: {
      sprout: Sprout,
      clean: Broom,
      shopping: ShoppingCart,
      savings: PiggyBank,
      dog: Dog,
      people: Users,
      call: PhoneCall,
    },
  },
  {
    hue: 345,
    icons: {
      music: Music,
      phone: Phone,
      laptop: Laptop,
      palette: Palette,
      camera: Camera,
      tv: Tv,
      games: Gamepad,
    },
  },
  {
    hue: 258,
    icons: {
      shower: Shower,
      skincare: Sparkles,
      meditate: Flower,
      piano: Piano,
      idea: Lightbulb,
      work: Briefcase,
      discipline: ShieldCheck,
    },
  },
  {
    hue: 105,
    icons: {
      toothbrush: Toothbrush,
      bath: Bath,
      scissors: Scissors,
      handwash: Hand,
      shirt: Shirt,
      laundry: Laundry,
      gratitude: Gratitude,
    },
  },
  {
    hue: FLAG_HUE,
    icons: {
      smoking: Cigarette,
      wine: Wine,
      beer: Beer,
      candy: Candy,
      pizza: Pizza,
      gambling: Dice,
      snooze: AlarmOff,
    },
  },
];

export const icons = themes.flatMap(({ hue, icons }) =>
  Object.entries(icons).map(([name, icon]) => ({ name, icon, hue })),
);

/** Every area color, plus the red and indigo areas reserve for flags and
 * untagged items, which habits and goals are free to use. */
export const LOOK_HUES = [
  ...AREA_HUES,
  { hue: FLAG_HUE, name: "Red" },
  { hue: 258, name: "Indigo" },
].sort((a, b) => a.hue - b.hue);

/** How a habit or goal is drawn: an icon, and a color that defaults to the
 * icon's theme (or the avoid color for a habit to avoid). */
export interface Look {
  icon: string;
  hue?: number;
  negative?: boolean;
}

export function lookHue({ icon, negative, hue }: Look) {
  return (
    hue ?? (negative ? 28 : (icons.find((i) => i.name === icon)?.hue ?? 155))
  );
}

export function lookColor(look: Look) {
  return look.negative && look.hue == null
    ? "var(--color-avoid)"
    : markColor(lookHue(look));
}

export function lookIcon(name: string) {
  return icons.find((i) => i.name === name)?.icon ?? Target;
}
