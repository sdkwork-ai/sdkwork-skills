use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::enums::{
    SkillArtifactStatus, SkillCapabilityRiskLevel, SkillInstallationSubjectKind,
    SkillInvocationKind, SkillLifecycleStatus, SkillVisibility,
};

/// Upper bound of one uploaded skill archive, measured on the decoded ZIP bytes.
///
/// The App API accepts the archive inside a JSON body as base64, and the Web
/// Framework caps the whole request body at 16 MiB by default. Base64 inflates
/// the archive by about 4/3, so a larger decoded limit could never be reached:
/// the platform would answer `413` before the upload handler ever ran. Keeping
/// the decoded cap at 10 MiB leaves room for the JSON envelope while keeping
/// the oversize answer an explicit `400` from this operation.
pub const MAX_UPLOADED_ARCHIVE_BYTES: u64 = 10 * 1024 * 1024;

/// Whether `value` is the storage key of an uploaded archive: the archive's
/// lowercase hexadecimal SHA-256 followed by `.zip`.
///
/// The key is a bare file name. It never carries a separator or a parent
/// segment, so a stored artifact descriptor cannot address a path outside the
/// configured archive root.
pub fn is_valid_archive_storage_key(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 68
        && bytes.ends_with(b".zip")
        && bytes[..64]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum SkillArtifactSource {
    #[serde(rename = "drive_file")]
    DriveFile {
        #[serde(rename = "driveUri")]
        drive_uri: String,
        #[serde(rename = "checksumSha256")]
        checksum_sha256: String,
        #[serde(
            default,
            rename = "sizeBytes",
            with = "sdkwork_utils_rust::serde_uint64::option"
        )]
        size_bytes: Option<u64>,
    },
    #[serde(rename = "drive_directory")]
    DriveDirectory {
        #[serde(rename = "driveUri")]
        drive_uri: String,
    },
    #[serde(rename = "git")]
    Git {
        #[serde(rename = "repositoryUrl")]
        repository_url: String,
        #[serde(rename = "repositoryPath")]
        repository_path: String,
        #[serde(default, rename = "gitRef")]
        git_ref: Option<String>,
    },
    /// A ZIP archive uploaded through the Skills App API and stored by this
    /// service. `storageKey` is the safe local file name of the stored archive.
    #[serde(rename = "upload")]
    Upload {
        #[serde(rename = "storageKey")]
        storage_key: String,
        #[serde(rename = "checksumSha256")]
        checksum_sha256: String,
        #[serde(rename = "sizeBytes", with = "sdkwork_utils_rust::serde_uint64")]
        size_bytes: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillArtifactRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub package_id: u64,
    pub version_label: String,
    pub source: SkillArtifactSource,
    pub invocation_kind: SkillInvocationKind,
    pub entrypoint: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub config_schema: Value,
    pub default_config: Value,
    pub security_profile_id: Option<String>,
    pub status: SkillArtifactStatus,
    pub capability_keys: Vec<String>,
    pub published_at: Option<String>,
    pub yanked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillPackageRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub owner_user_id: u64,
    pub skill_key: String,
    pub package_key: String,
    pub code: String,
    pub display_name: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    /// IAM role codes allowed to see this package. An empty list means every
    /// role, which is the default for existing and newly created packages.
    pub allowed_role_codes: Vec<String>,
    /// Drive or `http(s)` reference of the package cover image. Empty means the
    /// package has no cover and the catalog renders a placeholder.
    pub cover_ref: String,
    /// Ordered screenshot references (at most eight) shown as the package
    /// gallery, mirroring an App Store screenshot strip.
    pub screenshot_refs: Vec<String>,
    pub status: SkillLifecycleStatus,
    pub visibility: SkillVisibility,
    pub featured: bool,
    pub sort_weight: i32,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

/// Result of one organization package's public-market publication: the source
/// package identity plus the active tenant-global public clone id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicMarketPublicationRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub source_id: u64,
    pub source_key: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub public_id: u64,
}

/// Tenant-and-organization scoped aggregate of the backend-admin package
/// catalog under the filters the caller supplied.
///
/// Every field is a 64-bit count that crosses the HTTP JSON boundary as a
/// decimal string (`API_SPEC.md` §13.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillPackageSummary {
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub total: i64,
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub active: i64,
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub disabled: i64,
    #[serde(with = "sdkwork_utils_rust::serde_int64")]
    pub featured: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    pub skill_key: String,
    pub package_key: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub package_id: u64,
    pub name: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub market_status: String,
    pub visibility: SkillVisibility,
    pub review_status: String,
    pub categories: Vec<String>,
    pub enabled: bool,
    pub featured: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub install_count: u64,
    pub tags: Vec<String>,
    /// IAM role codes allowed to see and install this skill. An empty list
    /// means every role.
    pub allowed_role_codes: Vec<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCategoryRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    pub category_type: String,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64::option")]
    pub parent_id: Option<u64>,
    pub sort_weight: i32,
    /// Drive image reference used as the category logo.
    #[serde(default)]
    pub icon_ref: Option<String>,
    /// Free-form taxonomy tags used for filtering and display.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Free-form category attributes keyed by operator-defined names.
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    pub permission_code: String,
    pub visible: bool,
    pub status: i16,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCapabilityRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    pub capability_key: String,
    pub display_name: String,
    pub description: Option<String>,
    pub risk_level: SkillCapabilityRiskLevel,
    pub status: i16,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillInstallationRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    pub subject_kind: SkillInstallationSubjectKind,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub subject_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub skill_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub package_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub artifact_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub installed_by_user_id: u64,
    pub install_status: String,
    pub enabled: bool,
    pub config: Value,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub installed_at: String,
    pub updated_at: String,
}

/// Canonical role-assignment list: trimmed, empty entries dropped,
/// de-duplicated and sorted, so an unchanged selection never bumps a row.
pub fn normalize_allowed_role_codes(values: &[String]) -> Vec<String> {
    let mut codes = values
        .iter()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    codes.sort();
    codes.dedup();
    codes
}

/// One tenant's role-restriction switch for the Skill catalog.
///
/// `role_restriction_enabled = false` means every viewer sees the same
/// published catalog. `true` means a package with grants is visible only to a
/// viewer holding one of them; a package without grants stays open to every
/// role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisibilityPolicyRecord {
    pub role_restriction_enabled: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    /// RFC 3339 timestamp of the last change; empty for a tenant that never
    /// configured the catalog (the effective policy is then the default).
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
}
