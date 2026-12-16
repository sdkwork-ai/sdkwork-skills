-- sdkwork:migration
-- id: 0013_skills_artifact_source_integrity
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Make the legacy checksum/size columns a faithful projection of
--   source_json for archive-backed artifacts and pin the upload descriptor
--   shape at the database boundary: an `upload` row must carry the
--   content-addressed storage key ("<sha256>.zip"), the same checksum in the
--   column, and a size inside the service's 10 MiB archive bound. Until now
--   the columns stayed NULL on insert, so a hand-typed checksum could
--   reference archive bytes that were never stored.
-- reversible: true
-- rollback: down-migration (constraints only; backfilled columns stay)
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Backfill the projection for rows stored before the insert path wrote the
-- columns, so the constraints below validate against existing data.
UPDATE skills_artifact
SET artifact_ref = COALESCE(artifact_ref, NULLIF(source_json::jsonb ->> 'storageKey', '')),
    checksum_sha256 = COALESCE(checksum_sha256, NULLIF(source_json::jsonb ->> 'checksumSha256', '')),
    size_bytes = COALESCE(
        size_bytes,
        CASE
            WHEN source_json::jsonb ->> 'sizeBytes' ~ '^[0-9]+$'
            THEN (source_json::jsonb ->> 'sizeBytes')::bigint
        END
    )
WHERE source_json::jsonb ->> 'kind' = 'upload';

UPDATE skills_artifact
SET checksum_sha256 = COALESCE(checksum_sha256, NULLIF(source_json::jsonb ->> 'checksumSha256', '')),
    size_bytes = COALESCE(
        size_bytes,
        CASE
            WHEN source_json::jsonb ->> 'sizeBytes' ~ '^[0-9]+$'
            THEN (source_json::jsonb ->> 'sizeBytes')::bigint
        END
    )
WHERE source_json::jsonb ->> 'kind' = 'drive_file';

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_upload_source;
ALTER TABLE skills_artifact ADD CONSTRAINT ck_skills_artifact_upload_source CHECK (
    (source_json::jsonb ->> 'kind') IS DISTINCT FROM 'upload'
    OR (
        source_json::jsonb ->> 'storageKey' ~ '^[0-9a-f]{64}\.zip$'
        AND source_json::jsonb ->> 'storageKey' = (source_json::jsonb ->> 'checksumSha256') || '.zip'
        AND source_json::jsonb ->> 'checksumSha256' ~ '^[0-9a-f]{64}$'
        AND (source_json::jsonb ->> 'sizeBytes') ~ '^[0-9]+$'
        AND (source_json::jsonb ->> 'sizeBytes')::bigint BETWEEN 1 AND 10485760
        AND checksum_sha256 = source_json::jsonb ->> 'checksumSha256'
        AND size_bytes = (source_json::jsonb ->> 'sizeBytes')::bigint
        AND artifact_ref = source_json::jsonb ->> 'storageKey'
    )
);

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_drive_file_source;
ALTER TABLE skills_artifact ADD CONSTRAINT ck_skills_artifact_drive_file_source CHECK (
    (source_json::jsonb ->> 'kind') IS DISTINCT FROM 'drive_file'
    OR (
        source_json::jsonb ->> 'checksumSha256' ~ '^[0-9a-f]{64}$'
        AND checksum_sha256 = source_json::jsonb ->> 'checksumSha256'
        AND (
            (source_json::jsonb ->> 'sizeBytes') IS NULL
            OR (
                (source_json::jsonb ->> 'sizeBytes') ~ '^[0-9]+$'
                AND size_bytes = (source_json::jsonb ->> 'sizeBytes')::bigint
            )
        )
    )
);

COMMIT;
