import { describe, expect, test } from "bun:test";
import type { Link } from "#lib/api/types.ts";
import {
  extractUrl,
  hostname,
  linkTitle,
  matchesLink,
  prettyUrl,
  searchLinks,
} from "./links.ts";
import { parseTags } from "./tags.ts";

describe("extractUrl", () => {
  test("accepts a plain URL", () => {
    expect(extractUrl(" https://example.com/a?b=1 ")).toBe(
      "https://example.com/a?b=1",
    );
  });
  test("finds a URL inside text and drops trailing punctuation", () => {
    expect(extractUrl("read this: https://go.dev/blog/x).")).toBe(
      "https://go.dev/blog/x",
    );
  });
  test("adds https to a bare domain", () => {
    expect(extractUrl("svelte.dev/docs")).toBe("https://svelte.dev/docs");
  });
  test("rejects plain words and sentences", () => {
    expect(extractUrl("hello")).toBeNull();
    expect(extractUrl("see example.com later")).toBeNull();
    expect(extractUrl("")).toBeNull();
  });
});

describe("labels", () => {
  test("hostname drops www", () => {
    expect(hostname("https://www.nytimes.com/x")).toBe("nytimes.com");
    expect(hostname("not a url")).toBe("not a url");
  });
  test("prettyUrl keeps host, path and query", () => {
    expect(prettyUrl("https://www.a.com/b/c%20d/?q=1")).toBe("a.com/b/c d?q=1");
    expect(prettyUrl("https://a.com/")).toBe("a.com");
  });
  test("linkTitle falls back to the pretty URL", () => {
    expect(linkTitle({ url: "https://a.com/x", title: "  " })).toBe("a.com/x");
    expect(linkTitle({ url: "https://a.com/x", title: "Hi" })).toBe("Hi");
  });
});

describe("matchesLink", () => {
  const link: Link = {
    id: "1",
    url: "https://go.dev/blog",
    title: "The Go Blog",
    notes: "Release notes",
    tagIds: ["t1"],
    createdAt: 0,
    updatedAt: 0,
  };
  const pathOf = (id: string) => (id === "t1" ? "dev::go" : "");
  test("matches any field and tag path, case-insensitively", () => {
    expect(matchesLink(link, "go blog")).toBe(true);
    expect(matchesLink(link, "RELEASE")).toBe(true);
    expect(matchesLink(link, "dev::", pathOf)).toBe(true);
    expect(matchesLink(link, "dev::")).toBe(false);
    expect(matchesLink(link, "rust")).toBe(false);
    expect(matchesLink(link, " ")).toBe(true);
  });
});

test("parseTags trims, drops empties and dedupes", () => {
  expect(parseTags("a, b ,, a,c ")).toEqual(["a", "b", "c"]);
});

describe("searchLinks", () => {
  const link = (id: string, url: string, title?: string, createdAt = 0) =>
    ({ id, url, title, tagIds: [], createdAt, updatedAt: 0 }) as Link;
  const all = [
    link("a", "https://go.dev/blog/compiler", "Writing a compiler", 1),
    link("b", "https://compiler.dev", "Compilers explained", 2),
    link("c", "https://example.com/compiler-notes", undefined, 3),
  ];
  test("ranks title prefix matches before word and URL matches", () => {
    expect(searchLinks(all, "compiler").map((l) => l.id)).toEqual([
      "b",
      "a",
      "c",
    ]);
  });
  test("matches the host when there is no title match", () => {
    expect(searchLinks(all, "go.dev").map((l) => l.id)).toEqual(["a"]);
  });
  test("returns nothing for an empty query", () => {
    expect(searchLinks(all, " ")).toEqual([]);
  });
});
