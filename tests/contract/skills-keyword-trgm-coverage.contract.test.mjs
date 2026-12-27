#!/usr/bin/env node
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const baseline = readFileSync(
  path.join(ROOT, 'database/ddl/baseline/postgres/0001_skills_baseline.sql'),
  'utf8',
);
const up = readFileSync(
  path.join(ROOT, 'database/migrations/postgres/0017_skills_keyword_trgm_coverage.up.sql'),
  'utf8',
);

const indexes = [
  'idx_skills_package_key_trgm',
  'idx_skills_package_code_trgm',
  'idx_skills_package_tags_trgm',
  'idx_skills_category_name_trgm',
  'idx_skills_category_code_trgm',
  'idx_skills_capability_key_trgm',
  'idx_skills_capability_name_trgm',
];
for (const index of indexes) {
  assert.match(baseline, new RegExp(`CREATE INDEX IF NOT EXISTS ${index}`));
  assert.match(up, new RegExp(`CREATE INDEX CONCURRENTLY IF NOT EXISTS ${index}`));
}
assert.match(up, /idx_skills_package_tags_trgm\s+ON skills_package USING GIN \(tags_json gin_trgm_ops\)/);
assert.match(up, /idx_skills_capability_key_trgm\s+ON skills_capability USING GIN \(capability_key gin_trgm_ops\)/);

process.stdout.write('skills-keyword-trgm-coverage.contract.test.mjs passed\n');
