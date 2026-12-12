# Specs

How specs record what Shuriken should do: an append-only log of changes, where each spec builds on
the ones before it and names what it overrides, so an agent can implement one spec without reading
the whole history. Only the latest spec stays open to edits, until a newer one is added.

## Context

*Applies to:* every file in `specs/`, and the plan and review work that reads them
*Level:* Strategic
*Audience:* The owner, planners and coding agents

## Core Principles

1. *An event log, not a document set:* each spec is a change to the project. Read in order, the
   specs build up what Shuriken does; no single spec describes it all. The log is append-only
   except at its head: the latest spec may still be edited until a newer spec is added.
2. *The latest spec wins:* where a spec contradicts an earlier one, the later spec holds and the
   earlier one is left as written.
3. *Each spec stands on its own:* an agent reads the spec it is given and applies it to the code
   as it is. It never needs the full history to do its work.
4. *Overrides point backwards:* a spec names what it replaces in older specs. Older specs never
   point forward to the specs that replace them.

## Rules

### Must Have (Critical)

- *RULE-001:* Never edit an earlier spec because a later spec overrides it. The override lives
  only in the later spec.
- *RULE-002:* A spec that overrides any part of an earlier spec lists that spec's id in its
  frontmatter `amends`, as quoted three-digit strings in ascending order (`amends: ["001", "002"]`).
- *RULE-003:* A spec's Summary names every clause it overrides, by spec and by FR id, NFR id,
  section or decision name, and says whether it replaces or amends each one. For example: "This
  replaces FR-4 to FR-7 of `specs/001-steel-thread.md`."
- *RULE-004:* A spec's "Changes to other documents" names only documents that describe the
  project as it is now: `README.md`, `rules/`, `docs/` and `AGENTS.md`. It never names a file in
  `specs/`.
- *RULE-005:* An agent implements the spec it is given as written. It reads an earlier spec only
  to understand a clause that the given spec overrides or depends on, and never treats an earlier
  spec as a requirement of the current work.
- *RULE-006:* Only the latest spec, the one with the highest number, may be edited, and only until
  a newer spec is added; from then on it is immutable. Editing a spec whose `status` is
  `implemented` sets it back to `draft` until the edit is implemented.

### Should Have (Important)

- *RULE-101:* A spec's frontmatter holds `id`, `title`, `status` (`draft` or `implemented`),
  `created`, and `amends` when it overrides anything. The `id` matches the file name's number.
- *RULE-102:* A new spec takes the next free number, in a file named `NNN-kebab-title.md`. Never
  delete, rename or renumber a spec once its implementation has started.
- *RULE-103:* A spec states what Shuriken does, never how the code does it. Module names, types
  and algorithms belong in the plan and the code.
- *RULE-104:* A spec that needs another spec implemented first says so in its Summary, by path.

### Could Have (Preferred)

- *RULE-201:* Name an overridden clause by its exact id (FR-6, NFR-2) rather than describing it,
  so a reader can find it with a search.

## Patterns & Anti-Patterns

### ✅ Do This

```markdown
---
id: "004"
title: "Browse Screen"
status: draft
created: 2026-12-08
amends: ["001"]
---

## Summary

This replaces FR-4 to FR-7, FR-12 and FR-13 of `specs/001-steel-thread.md`, and the list
columns of its Controls by screen table.
```

### ❌ Don't Do This

```markdown
<!-- In specs/001-steel-thread.md, edited when 005 was written -->
| FR-4 | Library | Show the files as a list ... Replaced by `specs/005-browse-screen.md`. |
```

```markdown
<!-- In specs/005-browse-screen.md, Changes to other documents -->
- **`specs/001-steel-thread.md`:** mark FR-4 to FR-7 as replaced by this spec.
```

## Decision Framework

*When rules conflict:*
1. A later spec beats an earlier one on any clause it names.
2. A spec beats `rules/` and `docs/` on what to build. If a spec changes something a rule or
   document states, its "Changes to other documents" updates that rule or document in the same
   change.

*When facing edge cases:*
- A spec that is wrong while it is the latest: correct the spec itself (RULE-006), whether or not
  it is implemented.
- A spec that is wrong once a newer spec exists: write a new spec that overrides the wrong clause.
- A clause that two earlier specs both changed: the new spec names the most recent one it
  overrides, and lists both in `amends` only if it overrides both.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- `specs/001-steel-thread.md` points forward to `specs/002-track-selection.md` in three places.
  Those notes came before this rule and stay as history. Add no more.

*Process for exceptions:*
1. Name the spec and the clause in the progress log.
2. Get the owner's approval before editing an earlier spec for any reason.

## Quality Gates

- *Automated checks:* this command prints only the three waived lines in
  `specs/001-steel-thread.md`. A spec may mention a later spec, for example as out of scope, but
  never marks its own clauses as replaced or amended by one.

  ```bash
  rg -nU -i '(replaced|amended) by\s+`specs/' specs
  ```
- *Code review focus:* a change under `specs/` to any spec but the latest; an `implemented` spec
  edited without going back to `draft`; an override in the body that is missing from `amends`; a
  "Changes to other documents" line that names a spec.
- *Testing requirements:* none. Specs are checked by reading.

## Related Rules

- rules/architecture.md - the modules and core that specs ask agents to change
- rules/testing.md - how a spec's automated acceptance criteria become tests

---

## TL;DR

*Key Principles:*
- Specs are an append-only log; the latest spec wins.
- Only the latest spec may be edited, until a newer one is added.
- Each spec stands on its own and names what it overrides.
- Overrides point backwards, never forwards.

*Critical Rules:*
- Must not edit an earlier spec to record an override
- Must not edit any spec but the latest
- Must list every overridden spec in `amends`
- Must name every overridden clause in the Summary
- Must not name a spec in "Changes to other documents"

*Quick Decision Guide:*
When in doubt: write it in the new spec, and leave the old one alone.
