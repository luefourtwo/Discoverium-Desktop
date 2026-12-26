// Run from crates/app-tauri/ui: node --test tests/filters.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { matches, selectAll, selectNone, tagCounts, toggleTag, toggleUntagged, visibleTags, groupFor, emptyFilter } from "../src/filters.js";

const items = [
  { name: "obs", tags: ["media", "streaming"] },
  { name: "dolphin", tags: ["game", "gamecube"] },
  { name: "rufus", tags: [] },
  { name: "vlc", tags: ["media"] },
];
const shown = (f) => items.filter((x) => matches(x.tags, f)).map((x) => x.name);

test("no filter shows everything", () => {
  assert.deepEqual(shown(emptyFilter()), ["obs", "dolphin", "rufus", "vlc"]);
});

test("All selects every tag and Untagged, in Any mode, so nothing vanishes", () => {
  const { counts } = tagCounts(items, (x) => x.tags);
  const all = selectAll(tagCounts(items, (x) => x.tags));
  assert.equal(all.match_all, false);
  assert.equal(all.untagged, true);
  assert.deepEqual([...all.tags].sort(), ["game", "gamecube", "media", "streaming"]);
  assert.deepEqual(shown(all), ["obs", "dolphin", "rufus", "vlc"]);
  // Then click off the ones you don't want.
  const noGames = toggleTag(toggleTag(all, "game"), "gamecube");
  assert.deepEqual(shown(noGames), ["obs", "rufus", "vlc"]);
  assert.deepEqual(shown(toggleUntagged(noGames)), ["obs", "vlc"]);
});

test("Untagged alone shows only items without tags", () => {
  assert.deepEqual(shown(toggleUntagged(emptyFilter())), ["rufus"]);
});

test("All leaves Untagged off when every item has a tag", () => {
  const tagged = items.filter((x) => x.tags.length);
  assert.equal(selectAll(tagCounts(tagged, (x) => x.tags)).untagged, false);
});

test("None clears tags and Untagged but keeps all/any", () => {
  const f = { tags: ["media"], match_all: true, untagged: true };
  assert.deepEqual(selectNone(f), { tags: [], match_all: true, untagged: false });
});

test("match all with Untagged still lets untagged items through", () => {
  assert.deepEqual(shown({ tags: ["media", "streaming"], match_all: true, untagged: true }), ["obs", "rufus"]);
});

test("counts include untagged; untagged is never a tag", () => {
  const { counts, untagged } = tagCounts(items, (x) => x.tags);
  assert.equal(untagged, 1);
  assert.deepEqual(counts[0], ["media", 2]);
  assert.ok(!counts.some(([t]) => t === "untagged"));
});

test("a collapsed row keeps selected tags visible", () => {
  const counts = [["a", 9], ["b", 8], ["c", 7], ["d", 6]];
  const f = { tags: ["d"], match_all: false, untagged: false };
  assert.deepEqual(visibleTags(counts, f, 2, false).map(([t]) => t), ["a", "b", "d"]);
  assert.equal(visibleTags(counts, f, 2, true).length, 4);
});

test("a group matches only with the same Untagged flag", () => {
  const groups = [{ name: "Media", tags: ["media"], match_all: false }, { name: "Media+none", tags: ["media"], match_all: false, untagged: true }];
  assert.equal(groupFor(groups, { tags: ["media"], match_all: false, untagged: false }), "Media");
  assert.equal(groupFor(groups, { tags: ["media"], match_all: false, untagged: true }), "Media+none");
  assert.equal(groupFor(groups, emptyFilter()), null);
});

test("the same cases as the core's TagFilter (tag-filter-vectors.json)", async () => {
  const { readFileSync } = await import("node:fs");
  const cases = JSON.parse(readFileSync(new URL("./tag-filter-vectors.json", import.meta.url), "utf8"));
  for (const c of cases) assert.equal(matches(c.tags, c.filter), c.matches, JSON.stringify(c));
});
