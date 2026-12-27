use std::collections::{BTreeMap, HashMap, HashSet};

use regex_lite::Regex;
use sdkwork_drive_contract::DriveUri;
use sdkwork_skills_contract::{
    is_valid_archive_storage_key, SkillArtifactRecord, SkillArtifactSource, SkillArtifactStatus,
    SkillCapabilityRecord, SkillCategoryRecord, SkillInstallationRecord,
    SkillInstallationSubjectKind, SkillLifecycleStatus, SkillPackageRecord,
    MAX_UPLOADED_ARCHIVE_BYTES,
};
use sdkwork_utils_rust::trim;

use crate::{SkillsResult, SkillsServiceError};

fn invalid(message: impl Into<String>) -> SkillsServiceError {
    SkillsServiceError::InvalidArgument(message.into())
}

fn skill_key_pattern() -> Regex {
    Regex::new(r"^skill\.[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$").expect("valid skill key regex")
}

fn capability_key_pattern() -> Regex {
    Regex::new(r"^[a-z0-9_-]+(?:\.[a-z0-9_-]+)+$").expect("valid capability key regex")
}

fn sha256_pattern() -> Regex {
    Regex::new(r"^[0-9a-f]{64}$").expect("valid sha256 regex")
}

fn git_repository_url_pattern() -> Regex {
    Regex::new(r"^https://[A-Za-z0-9][A-Za-z0-9.-]*(?::[0-9]{1,5})?/[^\s]+$")
        .expect("valid git repository URL regex")
}

fn git_ref_pattern() -> Regex {
    Regex::new(r"^[A-Za-z0-9._/-]+$").expect("valid git ref regex")
}

fn role_code_pattern() -> Regex {
    Regex::new(r"^[a-z][a-z0-9_.-]{0,127}$").expect("valid IAM role code regex")
}

/// A package cover is a single image reference and a gallery holds at most
/// eight, mirroring an App Store screenshot strip.
const MAX_PACKAGE_COVER_LENGTH: usize = 512;
const MAX_PACKAGE_SCREENSHOT_REFS: usize = 8;
const MAX_PACKAGE_SCREENSHOT_LENGTH: usize = 512;

pub fn validate_skill_key(value: &str) -> SkillsResult<()> {
    let value = trim(value);
    if !skill_key_pattern().is_match(&value) {
        return Err(invalid(
            "skill_key must use skill.<segment>[.<segment>] lowercase format",
        ));
    }
    Ok(())
}

fn validate_json_object(value: &serde_json::Value, field: &str) -> SkillsResult<()> {
    if !value.is_object() {
        return Err(invalid(format!("{field} must be a JSON object")));
    }
    Ok(())
}

fn validate_drive_uri(drive_uri: &str) -> SkillsResult<()> {
    DriveUri::parse(drive_uri)
        .map_err(|error| invalid(format!("drive source URI is invalid: {error}")))?;
    Ok(())
}

/// A package media reference is either a stable Drive reference or an absolute
/// `http(s)` image URL; anything else (including a bare path) is rejected so the
/// catalog never renders an unusable source.
fn validate_package_media_ref(reference: &str, field: &str) -> SkillsResult<()> {
    let value = trim(reference);
    if value.is_empty() {
        return Err(invalid(format!("{field} must not be empty")));
    }
    if value.len() > MAX_PACKAGE_SCREENSHOT_LENGTH {
        return Err(invalid(format!(
            "{field} must be at most {MAX_PACKAGE_SCREENSHOT_LENGTH} characters"
        )));
    }
    if value.starts_with("drive://") {
        DriveUri::parse(&value).map_err(|error| {
            invalid(format!(
                "{field} is not a valid drive:// reference: {error}"
            ))
        })?;
        return Ok(());
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        if value.chars().any(char::is_whitespace) || value.chars().any(char::is_control) {
            return Err(invalid(format!(
                "{field} must be a URL without whitespace or control characters"
            )));
        }
        return Ok(());
    }
    Err(invalid(format!(
        "{field} must be a drive:// or http(s) image reference"
    )))
}

fn validate_git_repository_url(repository_url: &str) -> SkillsResult<()> {
    let value = trim(repository_url);
    if value.len() > 2048 || !git_repository_url_pattern().is_match(&value) {
        return Err(invalid(
            "git repository_url must be an absolute https URL without credentials or whitespace",
        ));
    }
    Ok(())
}

fn validate_git_repository_path(repository_path: &str) -> SkillsResult<()> {
    let value = trim(repository_path);
    if value.is_empty() || value.len() > 1024 {
        return Err(invalid(
            "git repository_path must contain 1 to 1024 characters",
        ));
    }
    if value.starts_with('/') || value.contains('\\') || value.chars().any(char::is_control) {
        return Err(invalid(
            "git repository_path must be a relative POSIX path without control characters",
        ));
    }
    if value != "." {
        for segment in value.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(invalid(
                    "git repository_path must not contain empty, '.', or '..' segments",
                ));
            }
        }
    }
    Ok(())
}

fn validate_git_ref(git_ref: &str) -> SkillsResult<()> {
    let value = trim(git_ref);
    if value.is_empty() || value.len() > 255 || !git_ref_pattern().is_match(&value) {
        return Err(invalid(
            "git_ref must be a 1 to 255 character branch, tag, or commit id",
        ));
    }
    if value == "@"
        || value.contains("..")
        || value.starts_with('/')
        || value.ends_with('/')
        || value.contains("//")
    {
        return Err(invalid("git_ref is not a safe revision name"));
    }
    Ok(())
}

fn validate_artifact_source(source: &SkillArtifactSource) -> SkillsResult<()> {
    match source {
        SkillArtifactSource::DriveFile {
            drive_uri,
            checksum_sha256,
            ..
        } => {
            validate_drive_uri(drive_uri)?;
            if !sha256_pattern().is_match(checksum_sha256) {
                return Err(invalid(
                    "checksum_sha256 must be 64 lowercase hexadecimal characters",
                ));
            }
        }
        SkillArtifactSource::DriveDirectory { drive_uri } => {
            validate_drive_uri(drive_uri)?;
        }
        SkillArtifactSource::Git {
            repository_url,
            repository_path,
            git_ref,
        } => {
            validate_git_repository_url(repository_url)?;
            validate_git_repository_path(repository_path)?;
            if let Some(value) = git_ref {
                validate_git_ref(value)?;
            }
        }
        SkillArtifactSource::Upload {
            storage_key,
            checksum_sha256,
            size_bytes,
        } => {
            if !is_valid_archive_storage_key(storage_key) {
                return Err(invalid(
                    "storage_key must be the archive's lowercase sha256 followed by .zip",
                ));
            }
            if !sha256_pattern().is_match(checksum_sha256) {
                return Err(invalid(
                    "checksum_sha256 must be 64 lowercase hexadecimal characters",
                ));
            }
            if *size_bytes == 0 || *size_bytes > MAX_UPLOADED_ARCHIVE_BYTES {
                return Err(invalid(format!(
                    "size_bytes must be between 1 and {MAX_UPLOADED_ARCHIVE_BYTES}"
                )));
            }
        }
    }
    Ok(())
}

pub fn validate_artifact_record(record: &SkillArtifactRecord) -> SkillsResult<()> {
    if record.status == SkillArtifactStatus::Yanked {
        return Err(invalid(
            "a new artifact must be draft or published; yanked is a post-publication lifecycle state",
        ));
    }
    validate_artifact_fields(record)
}

/// Validates an existing artifact update. Unlike creation, a published
/// artifact may advance to the yanked lifecycle state.
pub fn validate_artifact_update_record(record: &SkillArtifactRecord) -> SkillsResult<()> {
    validate_artifact_fields(record)
}

fn validate_artifact_fields(record: &SkillArtifactRecord) -> SkillsResult<()> {
    if trim(&record.version_label).is_empty() || record.version_label.len() > 128 {
        return Err(invalid("version_label must contain 1 to 128 characters"));
    }
    validate_artifact_source(&record.source)?;
    if trim(&record.entrypoint).is_empty() || record.entrypoint.len() > 255 {
        return Err(invalid("entrypoint must contain 1 to 255 characters"));
    }
    validate_json_object(&record.input_schema, "input_schema")?;
    validate_json_object(&record.output_schema, "output_schema")?;
    validate_json_object(&record.config_schema, "config_schema")?;
    validate_json_object(&record.default_config, "default_config")?;
    if record.capability_keys.len() > 64 {
        return Err(invalid(
            "capability_keys cannot contain more than 64 entries",
        ));
    }
    for key in &record.capability_keys {
        if !capability_key_pattern().is_match(&trim(key)) {
            return Err(invalid(format!("invalid capability key: {key}")));
        }
    }
    Ok(())
}

/// Validates an artifact lifecycle transition. A draft can be published, a
/// published artifact can be yanked or stay published, and a yanked artifact
/// can be republished; a published row never returns to draft.
pub fn validate_artifact_status_transition(
    current: SkillArtifactStatus,
    target: SkillArtifactStatus,
) -> SkillsResult<()> {
    match (current, target) {
        (SkillArtifactStatus::Draft, SkillArtifactStatus::Yanked) => Err(invalid(
            "only a published artifact can be yanked",
        )),
        (
            SkillArtifactStatus::Published | SkillArtifactStatus::Yanked,
            SkillArtifactStatus::Draft,
        ) => Err(invalid("a published artifact cannot return to draft")),
        _ => Ok(()),
    }
}

pub fn validate_skill_package_record(record: &SkillPackageRecord) -> SkillsResult<()> {
    if record.status == SkillLifecycleStatus::Deleted {
        return Err(invalid(
            "status cannot be set to deleted through the write API",
        ));
    }
    validate_skill_key(&record.skill_key)?;
    for (field, value, max) in [
        ("package_key", record.package_key.as_str(), 128_usize),
        ("code", record.code.as_str(), 128_usize),
        ("display_name", record.display_name.as_str(), 255_usize),
    ] {
        let value = trim(value);
        if value.is_empty() || value.len() > max {
            return Err(invalid(format!(
                "{field} must contain 1 to {max} characters"
            )));
        }
    }
    if record.categories.len() > 32 {
        return Err(invalid("categories cannot contain more than 32 entries"));
    }
    if record.tags.len() > 64 {
        return Err(invalid("tags cannot contain more than 64 entries"));
    }
    if record.allowed_role_codes.len() > 64 {
        return Err(invalid(
            "allowed_role_codes cannot contain more than 64 entries",
        ));
    }
    for code in &record.allowed_role_codes {
        if !role_code_pattern().is_match(&trim(code)) {
            return Err(invalid(format!("invalid allowed role code: {code}")));
        }
    }
    let cover_ref = trim(&record.cover_ref);
    if cover_ref.len() > MAX_PACKAGE_COVER_LENGTH {
        return Err(invalid(format!(
            "cover_ref must be at most {MAX_PACKAGE_COVER_LENGTH} characters"
        )));
    }
    if !cover_ref.is_empty() {
        validate_package_media_ref(&cover_ref, "cover_ref")?;
    }
    if record.screenshot_refs.len() > MAX_PACKAGE_SCREENSHOT_REFS {
        return Err(invalid(format!(
            "screenshot_refs cannot contain more than {MAX_PACKAGE_SCREENSHOT_REFS} entries"
        )));
    }
    for reference in &record.screenshot_refs {
        validate_package_media_ref(reference, "screenshot_refs")?;
    }
    Ok(())
}

pub fn validate_category_record(record: &SkillCategoryRecord) -> SkillsResult<()> {
    if !(0_i16..=2).contains(&record.status) {
        return Err(invalid("category status must be 0, 1 or 2"));
    }
    if trim(&record.code).is_empty() || record.code.len() > 128 {
        return Err(invalid("category code must contain 1 to 128 characters"));
    }
    if trim(&record.name).is_empty() || record.name.len() > 255 {
        return Err(invalid("category name must contain 1 to 255 characters"));
    }
    if trim(&record.permission_code).is_empty() {
        return Err(invalid("category permission_code is required"));
    }
    if let Some(icon_ref) = record.icon_ref.as_deref() {
        validate_drive_uri(icon_ref)?;
    }
    validate_category_taxonomy(&record.tags, &record.attributes)
}

/// Deepest supported category level (a root category is level 1).
pub const MAX_CATEGORY_DEPTH: usize = 5;
const MAX_CATEGORY_TAGS: usize = 20;
const MAX_CATEGORY_TAG_LENGTH: usize = 64;
const MAX_CATEGORY_ATTRIBUTES: usize = 50;
const MAX_ATTRIBUTE_KEY_LENGTH: usize = 64;
const MAX_ATTRIBUTE_VALUE_LENGTH: usize = 512;

fn validate_category_taxonomy(
    tags: &[String],
    attributes: &BTreeMap<String, String>,
) -> SkillsResult<()> {
    if tags.len() > MAX_CATEGORY_TAGS {
        return Err(invalid(format!(
            "category tags cannot contain more than {MAX_CATEGORY_TAGS} entries"
        )));
    }
    for tag in tags {
        let normalized = trim(tag);
        if normalized.is_empty() {
            return Err(invalid("category tags must not contain empty entries"));
        }
        if normalized.chars().count() > MAX_CATEGORY_TAG_LENGTH {
            return Err(invalid(format!(
                "category tag must be at most {MAX_CATEGORY_TAG_LENGTH} characters: {tag}"
            )));
        }
    }
    if attributes.len() > MAX_CATEGORY_ATTRIBUTES {
        return Err(invalid(format!(
            "category attributes cannot contain more than {MAX_CATEGORY_ATTRIBUTES} entries"
        )));
    }
    for (key, value) in attributes {
        let normalized_key = trim(key);
        if normalized_key.is_empty() {
            return Err(invalid("category attribute keys must not be empty"));
        }
        if normalized_key.chars().count() > MAX_ATTRIBUTE_KEY_LENGTH {
            return Err(invalid(format!(
                "category attribute key must be at most {MAX_ATTRIBUTE_KEY_LENGTH} characters: {key}"
            )));
        }
        if value.chars().count() > MAX_ATTRIBUTE_VALUE_LENGTH {
            return Err(invalid(format!(
                "category attribute {key} must be at most {MAX_ATTRIBUTE_VALUE_LENGTH} characters"
            )));
        }
    }
    Ok(())
}

/// Trims tags, drops empty entries and removes case-insensitive duplicates
/// while keeping the operator's original spelling and order.
pub fn normalize_category_tags(tags: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for tag in tags {
        let value = trim(tag);
        if value.is_empty() {
            continue;
        }
        if seen.insert(value.to_lowercase()) {
            normalized.push(value);
        }
    }
    normalized
}

/// Trims attribute keys and values and drops rows without a key.
pub fn normalize_category_attributes(
    attributes: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    attributes
        .into_iter()
        .map(|(key, value)| (trim(&key), trim(&value)))
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

/// Validates one placement decision against the loaded category tree of the
/// same `category_type`. `category_id` is `0` for a create.
pub fn validate_category_placement(
    categories: &[SkillCategoryRecord],
    category_id: u64,
    parent_id: Option<u64>,
) -> SkillsResult<()> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };
    if category_id != 0 && parent_id == category_id {
        return Err(invalid("a category cannot be its own parent"));
    }
    let by_id = categories
        .iter()
        .map(|record| (record.id, record))
        .collect::<HashMap<_, _>>();
    let Some(parent) = by_id.get(&parent_id) else {
        return Err(invalid(format!(
            "parent category {parent_id} does not exist"
        )));
    };
    if category_id != 0 && parent.id == category_id {
        return Err(invalid("a category cannot be its own parent"));
    }

    let mut depth = 1usize;
    let mut cursor = Some(parent_id);
    let mut visited = HashSet::new();
    while let Some(current) = cursor {
        if !visited.insert(current) {
            return Err(invalid("the category hierarchy contains a cycle"));
        }
        if category_id != 0 && current == category_id {
            return Err(invalid(
                "a category cannot be moved under its own descendant",
            ));
        }
        let node = by_id
            .get(&current)
            .ok_or_else(|| invalid(format!("parent category {current} does not exist")))?;
        let Some(next) = node.parent_id else {
            break;
        };
        depth += 1;
        cursor = Some(next);
    }
    if depth + 1 > MAX_CATEGORY_DEPTH {
        return Err(invalid(format!(
            "category hierarchy cannot be deeper than {MAX_CATEGORY_DEPTH} levels"
        )));
    }
    Ok(())
}

/// Returns every descendant id of `category_id`, breadth-first.
pub fn descendant_category_ids(categories: &[SkillCategoryRecord], category_id: u64) -> Vec<u64> {
    let mut descendants = Vec::new();
    let mut frontier = vec![category_id];
    while let Some(parent) = frontier.pop() {
        for record in categories
            .iter()
            .filter(|record| record.parent_id == Some(parent))
        {
            descendants.push(record.id);
            frontier.push(record.id);
        }
    }
    descendants
}

pub fn validate_capability_record(record: &SkillCapabilityRecord) -> SkillsResult<()> {
    if !capability_key_pattern().is_match(&trim(&record.capability_key)) {
        return Err(invalid(
            "capability_key must contain at least two lowercase dotted segments",
        ));
    }
    if trim(&record.display_name).is_empty() || record.display_name.len() > 255 {
        return Err(invalid(
            "capability display_name must contain 1 to 255 characters",
        ));
    }
    Ok(())
}

pub fn validate_installation_subject(subject_kind: &str, subject_id: u64) -> SkillsResult<()> {
    if SkillInstallationSubjectKind::parse(subject_kind).is_none() {
        return Err(invalid(
            "subject_kind must be user, organization, project, or agent",
        ));
    }
    if subject_id == 0 {
        return Err(invalid("subject_id must be a positive Snowflake id"));
    }
    Ok(())
}

pub fn validate_installation_record(record: &SkillInstallationRecord) -> SkillsResult<()> {
    validate_installation_subject(record.subject_kind.as_str(), record.subject_id)?;
    if record.package_id == 0 || record.artifact_id == 0 || record.installed_by_user_id == 0 {
        return Err(invalid(
            "package_id, artifact_id, and installed_by_user_id are required",
        ));
    }
    validate_json_object(&record.config, "config")
}
