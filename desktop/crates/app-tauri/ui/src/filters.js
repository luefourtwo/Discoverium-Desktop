// Tag filters, shared by Apps, Installed and Search. A filter is
// { tags: [...], match_all: bool, untagged: bool }; "untagged" is a flag,
// never a real tag (tags are normalized, so it can't clash).

export const emptyFilter = (match_all = false) => ({ tags: [], match_all, untagged: false });

export const filterActive = (f) => f.tags.length > 0 || !!f.untagged;

/** Same rules as the core's TagFilter::matches. */
export function matches(tags, f) {
  if (!filterActive(f)) return true;
  if (f.untagged && !tags.length) return true;
  if (!f.tags.length) return false;
  return f.match_all ? f.tags.every((t) => tags.includes(t)) : f.tags.some((t) => tags.includes(t));
}

export const toggleTag = (f, t) => ({ ...f, tags: f.tags.includes(t) ? f.tags.filter((x) => x !== t) : [...f.tags, t] });

export const toggleUntagged = (f) => ({ ...f, untagged: !f.untagged });

/** Every tag on the tab, plus Untagged when some items have no tag. "All
 *  of these" would then match nothing, so it switches to "Any". */
export const selectAll = (info) => ({ tags: info.counts.map(([t]) => t), match_all: false, untagged: info.untagged > 0 });

/** Clears the tags only; the all/any choice stays. */
export const selectNone = (f) => emptyFilter(f.match_all);

/** [tag, count] pairs, most used first, and how many items have no tag. */
export function tagCounts(items, tagsOf) {
  const c = {};
  let untagged = 0;
  for (const x of items) {
    const ts = tagsOf(x);
    if (!ts.length) untagged++;
    for (const t of ts) c[t] = (c[t] ?? 0) + 1;
  }
  return { counts: Object.entries(c).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])), untagged };
}

/** Tags to show in a collapsed row: the first `limit`, plus any selected
 *  ones beyond it, so a picked tag never disappears. */
export function visibleTags(counts, f, limit, expanded) {
  if (expanded || counts.length <= limit) return counts;
  return counts.filter(([t], i) => i < limit || f.tags.includes(t));
}

const sameSet = (a, b) => a.length === b.length && a.every((x) => b.includes(x));

/** The saved group this filter is, if any. */
export const groupFor = (groups, f) =>
  filterActive(f)
    ? groups.find((g) => sameSet(g.tags, f.tags) && g.match_all === f.match_all && !!g.untagged === !!f.untagged)?.name ?? null
    : null;
