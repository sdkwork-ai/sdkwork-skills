# Featured curation

One curation model, several catalogs. A shelf is either a single placement or a
collection of items, and every catalog that adopts the model renders it with the
same client module.

## What a shelf is

| Piece | Meaning |
|---|---|
| `scope` | Which catalog the shelf belongs to: `plugin`, `skill`, `mcp` or `expert` |
| `kind` | `item` (one card) or `collection` (a card that opens its member list) |
| member `itemKey` | The owning catalog's key for one record — a skill package key here |
| `installWithCollection` | Whether "install the whole collection" includes the member |
| `displayName` / `displayDescription` | Copy for a member the reader does not own |

Members are logical keys, never foreign keys across services: the catalog that
owns a record resolves the key. That is what lets one shelf model serve four
catalogs, and what lets a catalog list a member it cannot install.

## The three layers

- **Database** — `skills_featured_shelf` + `skills_featured_shelf_item`
  (`database/migrations/postgres/0002_skills_featured_curation.up.sql`), the same
  columns and semantics as the plugins catalog's `ai_featured_shelf`. Each
  service owns its tables; the contract is the shared thing, not the store.
- **API** — `GET /app/v3/api/skills/featured_shelves?scope=skill` returns the shelves of
  one scope with their member keys and copy. It never returns catalog records.
- **Client** — `FeaturedShelfView` and `shelvesFromPayload` from
  `@sdkwork/plugins-pc-marketplace`, which know nothing about skills: the page
  supplies its records and its install actions.

## Adopting it in another catalog

1. Serve the shelves of your scope with the same record shape.
2. Map the records you already loaded into `key → record`.
3. Call `shelvesFromPayload(payloads, recordsByKey)`; while your service has no
   shelf endpoint, `shelvesFromEntries(...)` renders one item shelf per featured
   record.
4. Pass your actions (`title`, `description`, `installed`, `installing`,
   `install`) as `face`.

A member you cannot resolve is still listed from its display copy and gets no
install action; "install all" installs only the members you own.

## Legacy flags

`skills_package.featured` stays readable: a catalog without a shelf endpoint
keeps rendering through `shelvesFromEntries`. Once the endpoint serves shelves,
the shelf rows are the curation and the flag is only the fallback.
