#!/usr/bin/env node
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const baseline = readFileSync(path.join(ROOT, 'database/ddl/baseline/postgres/0001_skills_baseline.sql'), 'utf8');
const up = readFileSync(path.join(ROOT, 'database/migrations/postgres/0018_skills_reference_indexes.up.sql'), 'utf8');
const down = readFileSync(path.join(ROOT, 'database/migrations/postgres/0018_skills_reference_indexes.down.sql'), 'utf8');
const expected = ["idx_skills_category_parent_id","idx_skills_definition_tenant_id_package_id","idx_skills_category_binding_category_id","idx_skills_artifact_capability_capability_id","idx_skills_installation_tenant_id_package_id_artifact_id","idx_skills_asset_skill_id","idx_skills_asset_package_id","idx_skills_asset_artifact_id","idx_skills_action_skill_id"];
for (const name of expected) {
  assert.ok(name.length <= 63, `index name too long: ${name}`);
  assert.ok(baseline.includes(`CREATE INDEX IF NOT EXISTS ${name}`), `baseline missing ${name}`);
  assert.ok(up.includes(`CREATE INDEX CONCURRENTLY IF NOT EXISTS ${name}`), `up missing ${name}`);
  assert.ok(down.includes(`DROP INDEX CONCURRENTLY IF EXISTS ${name}`), `down missing ${name}`);
}
process.stdout.write('0018_skills_reference_indexes-indexes.contract.test.mjs passed (' + expected.length + ' indexes)\n');
