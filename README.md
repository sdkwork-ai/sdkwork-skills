# SDKWork Skills

repository-kind: application

Single-owner Skills application root with a PC client, Rust APIs, generated SDK
families, and a portable ten-table `ai_*` persistence module.

## Surfaces

| Surface | Path |
| --- | --- |
| Skills Hub | `apps/sdkwork-skills-pc` at `/skills-hub` |
| Tenant console | `/console/skills` |
| Admin CRUD | `/admin/skills`, `/admin/categories` |

The HTTP product exposes app-api and backend-api only. No public open-api is
declared until a separate public-product requirement is approved.

## Quick Start

```bash
pnpm install
pnpm db:materialize:contract
pnpm api:check
cargo test --workspace
pnpm dev
```

The marketplace mirror is data, not schema: after `db:init` (or whenever the
upstream market changes) make the catalog complete and re-check it with the
SkillHub sync tool. `skills:catalog:bootstrap` is idempotent — it initializes an empty
database, loads the staged catalog into a migrated one, and is a no-op when the
mirror is already aligned:

```bash
pnpm db:init
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:bootstrap   # ensure the full mirror
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:status      # exit 2 when the market moved
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:update      # refresh from the live market
```

See [scripts/skillhub/README.md](scripts/skillhub/README.md) for the crawl,
pass, and audit details.

## Documentation Canon

- [docs/README.md](docs/README.md)
- [docs/product/prd/PRD.md](docs/product/prd/PRD.md)
- [docs/architecture/tech/TECH_ARCHITECTURE.md](docs/architecture/tech/TECH_ARCHITECTURE.md)

## Verification

```bash
pnpm verify
node ../sdkwork-specs/tools/check-repository-docs-standard.mjs --root .
```

## Application Roots

- [apps directory index](apps/README.md)

<!-- sdkwork:open-source:start -->
## License

This repository is licensed under `AGPL-3.0-or-later`; see [LICENSE](LICENSE). When a `COMMERCIAL-LICENSE.md` file is present, it governs commercial licensing terms.

SDK integration documentation starts at [sdks/README.md](sdks/README.md). Family-level agent guides live at `sdks/<family>/AGENTS.md` with machine-readable capability indexes at `sdks/<family>/sdk-capabilities.json`.
<!-- sdkwork:open-source:end -->
