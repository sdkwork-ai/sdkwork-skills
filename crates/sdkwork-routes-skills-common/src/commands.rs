use std::collections::BTreeMap;

use sdkwork_skills_contract::{
    SkillArtifactSource, SkillArtifactStatus, SkillCapabilityRiskLevel, SkillCategoryType,
    SkillInstallationStatus, SkillInstallationSubjectKind, SkillInvocationKind,
    SkillLifecycleStatus, SkillVisibility,
};
use serde::{de::Error as _, Deserialize, Deserializer};
use serde_json::{Map, Value};

#[derive(Debug, Default, PartialEq, Eq)]
pub enum NullablePatch<T> {
    #[default]
    Unset,
    Null,
    Value(T),
}

impl<'de, T> Deserialize<'de> for NullablePatch<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

impl<T> NullablePatch<T> {
    pub fn apply_to(self, target: &mut Option<T>) {
        match self {
            Self::Unset => {}
            Self::Null => *target = None,
            Self::Value(value) => *target = Some(value),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum NullableSnowflakeIdPatch {
    #[default]
    Unset,
    Null,
    Value(u64),
}

impl<'de> Deserialize<'de> for NullableSnowflakeIdPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Option::<String>::deserialize(deserializer)?;
        match value {
            None => Ok(Self::Null),
            Some(value) => value
                .parse::<u64>()
                .ok()
                .filter(|id| *id > 0)
                .map(Self::Value)
                .ok_or_else(|| D::Error::custom("Snowflake id must be a positive decimal string")),
        }
    }
}

impl NullableSnowflakeIdPatch {
    pub fn apply_to(self, target: &mut Option<u64>) {
        match self {
            Self::Unset => {}
            Self::Null => *target = None,
            Self::Value(value) => *target = Some(value),
        }
    }
}

fn empty_object() -> Value {
    Value::Object(Map::new())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkillInstallationTargetCommand {
    pub kind: SkillInstallationSubjectKind,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
}

/// App-api installation command. Omitting `target` always means the authenticated user.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSkillInstallationCommand {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub artifact_id: u64,
    #[serde(default)]
    pub target: Option<SkillInstallationTargetCommand>,
    #[serde(default = "empty_object")]
    pub config: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSkillInstallationCommand {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub expected_version: u64,
    pub install_status: SkillInstallationStatus,
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64::option")]
    pub artifact_id: Option<u64>,
    #[serde(default)]
    pub config: Option<Value>,
    #[serde(default)]
    pub target: Option<SkillInstallationTargetCommand>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSkillArtifactCommand {
    pub version_label: String,
    pub source: SkillArtifactSource,
    pub invocation_kind: SkillInvocationKind,
    pub entrypoint: String,
    #[serde(default = "empty_object")]
    pub input_schema: Value,
    #[serde(default = "empty_object")]
    pub output_schema: Value,
    #[serde(default = "empty_object")]
    pub config_schema: Value,
    #[serde(default = "empty_object")]
    pub default_config: Value,
    #[serde(default)]
    pub security_profile_id: Option<String>,
    #[serde(default)]
    pub status: Option<SkillArtifactStatus>,
    #[serde(default)]
    pub capability_keys: Vec<String>,
}

/// Backend-api partial artifact update. Ownership ids are immutable; omitted
/// fields keep their stored value and `status` advances the artifact lifecycle.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSkillArtifactCommand {
    #[serde(default)]
    pub version_label: Option<String>,
    #[serde(default)]
    pub source: Option<SkillArtifactSource>,
    #[serde(default)]
    pub invocation_kind: Option<SkillInvocationKind>,
    #[serde(default)]
    pub entrypoint: Option<String>,
    #[serde(default)]
    pub input_schema: Option<Value>,
    #[serde(default)]
    pub output_schema: Option<Value>,
    #[serde(default)]
    pub config_schema: Option<Value>,
    #[serde(default)]
    pub default_config: Option<Value>,
    #[serde(default)]
    pub security_profile_id: NullablePatch<String>,
    #[serde(default)]
    pub status: Option<SkillArtifactStatus>,
    #[serde(default)]
    pub capability_keys: Option<Vec<String>>,
}

/// Backend-api archive upload command (`skillPackages.uploadArchive`).
///
/// Stores one ZIP archive and returns its verified descriptor; it creates no
/// package or artifact row. The admin form attaches the returned descriptor
/// to the package it creates, so identity, visibility, and lifecycle stay
/// administrator-chosen instead of being derived from the archive contents.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadSkillArchiveCommand {
    /// Original archive file name, echoed back for the operator's confirmation.
    pub file_name: String,
    /// Base64 of the ZIP archive bytes; the decoded archive is capped at
    /// `MAX_UPLOADED_ARCHIVE_BYTES`.
    pub archive: String,
}

/// Backend-api package aggregate creation command.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSkillPackageCommand {
    pub skill_key: String,
    #[serde(default)]
    pub package_key: Option<String>,
    pub code: String,
    pub display_name: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// IAM role codes allowed to see the package; empty means every role.
    #[serde(default)]
    pub allowed_role_codes: Vec<String>,
    /// Single cover image reference; omitted or empty means no cover.
    #[serde(default)]
    pub cover_ref: Option<String>,
    /// Ordered screenshot references; at most eight entries.
    #[serde(default)]
    pub screenshot_refs: Vec<String>,
    #[serde(default)]
    pub status: Option<SkillLifecycleStatus>,
    #[serde(default)]
    pub visibility: Option<SkillVisibility>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub sort_weight: i32,
    pub initial_artifact: CreateSkillArtifactCommand,
}

impl CreateSkillPackageCommand {
    pub fn resolved_package_key(&self) -> String {
        self.package_key
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| self.code.clone())
    }
}

/// Backend-api partial package update. Immutable keys are intentionally absent.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSkillPackageCommand {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub summary: NullablePatch<String>,
    #[serde(default)]
    pub description: NullablePatch<String>,
    #[serde(default)]
    pub categories: Option<Vec<String>>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Full replacement list; omitted leaves the assignment unchanged.
    #[serde(default)]
    pub allowed_role_codes: Option<Vec<String>>,
    /// Omitted leaves the cover unchanged; an empty string clears it.
    #[serde(default)]
    pub cover_ref: Option<String>,
    /// Full replacement list; omitted leaves it unchanged and an empty array
    /// clears the gallery.
    #[serde(default)]
    pub screenshot_refs: Option<Vec<String>>,
    #[serde(default)]
    pub status: Option<SkillLifecycleStatus>,
    #[serde(default)]
    pub visibility: Option<SkillVisibility>,
    #[serde(default)]
    pub featured: Option<bool>,
    #[serde(default)]
    pub sort_weight: Option<i32>,
}

/// Backend-api tenant policy update for the Skill catalog.
///
/// `expected_version = 0` means "create the tenant's first policy row"; any
/// other value must match the stored version or the request is a `409`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateVisibilityPolicyCommand {
    pub role_restriction_enabled: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub expected_version: u64,
}

/// App-api self-service package update. Marketplace publication fields
/// (status, visibility, featured, sort_weight) are admin-managed through the
/// backend surface and intentionally absent from the user self-service path.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateOwnSkillPackageCommand {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub summary: NullablePatch<String>,
    #[serde(default)]
    pub description: NullablePatch<String>,
    #[serde(default)]
    pub categories: Option<Vec<String>>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Omitted leaves the cover unchanged; an empty string clears it.
    #[serde(default)]
    pub cover_ref: Option<String>,
    /// Full replacement list; omitted leaves it unchanged and an empty array
    /// clears the gallery.
    #[serde(default)]
    pub screenshot_refs: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSkillCategoryCommand {
    #[serde(default)]
    pub category_type: Option<SkillCategoryType>,
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, with = "sdkwork_utils_rust::serde_uint64::option")]
    pub parent_id: Option<u64>,
    #[serde(default)]
    pub sort_weight: i32,
    #[serde(default)]
    pub icon_ref: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default)]
    pub permission_code: Option<String>,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub status: Option<i16>,
}

/// Backend-api partial category update. Category type and code are immutable.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSkillCategoryCommand {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: NullablePatch<String>,
    #[serde(default)]
    pub parent_id: NullableSnowflakeIdPatch,
    #[serde(default)]
    pub sort_weight: Option<i32>,
    #[serde(default)]
    pub icon_ref: NullablePatch<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub attributes: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub permission_code: Option<String>,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub status: Option<i16>,
}

/// Which sibling a category move swaps the category with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillCategoryMoveDirection {
    Up,
    Down,
}

/// Backend-api sibling-move command for a skill category.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveSkillCategoryCommand {
    pub direction: SkillCategoryMoveDirection,
}

/// Backend-api tenant-wide bulk package status command
/// (`POST /backend/v3/api/skill_packages/bulk_status`).
///
/// `status` is the target (`active` enables every disabled package,
/// `disabled` disables every active one); the source status is derived from
/// the target, never sent. Drafts and archived packages never move.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetSkillPackagesStatusCommand {
    pub status: SkillLifecycleStatus,
}

/// Backend-api tenant-wide bulk category status command
/// (`POST /backend/v3/api/skill_categories/bulk_status`).
///
/// `status` is the stored category code target (`1` enables, `0` disables);
/// `categoryType` narrows the flip to one category type when named.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetSkillCategoriesStatusCommand {
    pub status: i16,
    #[serde(default)]
    pub category_type: Option<SkillCategoryType>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSkillCapabilityCommand {
    pub capability_key: String,
    pub display_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub risk_level: Option<SkillCapabilityRiskLevel>,
    #[serde(default)]
    pub status: Option<i16>,
}

/// Backend-api partial capability update. Capability key is immutable.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSkillCapabilityCommand {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub description: NullablePatch<String>,
    #[serde(default)]
    pub risk_level: Option<SkillCapabilityRiskLevel>,
    #[serde(default)]
    pub status: Option<i16>,
}
