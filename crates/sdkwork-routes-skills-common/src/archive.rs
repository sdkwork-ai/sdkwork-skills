//! Content-addressed storage and inspection of uploaded skill ZIP archives.
//!
//! Both route surfaces share this module: the App API publishes a skill
//! package from an uploaded archive in one shot, while the Backend API stores
//! the archive first (`skillPackages.uploadArchive`) so an administrator can
//! attach it to a package created with admin-chosen identity and settings.
//! The archive arrives as base64 inside a JSON body because neither surface
//! has a multipart pipeline; it is decoded under a hard byte bound, checked
//! for unsafe entry paths and decompression bombs, inspected for `SKILL.md`,
//! and stored under its SHA-256 before any artifact row references it.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use sdkwork_skills_contract::{
    is_valid_archive_storage_key, SkillArtifactRecord, SkillArtifactSource,
    MAX_UPLOADED_ARCHIVE_BYTES,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::response::ApiProblem;

/// Environment variable naming the local root the archives are stored under.
pub const ARCHIVE_STORAGE_ROOT_ENV: &str = "SDKWORK_SKILLS_ARCHIVE_ROOT";
/// Default archive root, relative to the service working directory.
pub const DEFAULT_ARCHIVE_STORAGE_ROOT: &str = "var/skill-uploads";

/// A ZIP this service will store, counted before decompression.
const MAX_ARCHIVE_ENTRIES: usize = 512;
/// Upper bound of the sum of all declared uncompressed entry sizes.
const MAX_EXTRACTED_BYTES: u64 = 64 * 1024 * 1024;
/// Upper bound of one `SKILL.md` frontmatter document.
const MAX_SKILL_MD_BYTES: u64 = 256 * 1024;
/// File name every uploaded skill archive must carry exactly once.
const SKILL_FILE_NAME: &str = "SKILL.md";

/// Local, content-addressed archive storage shared by both route surfaces.
/// A repeated upload of the same bytes keeps one stored file, so storing an
/// archive before its package exists (the Backend API flow) is idempotent and
/// abandoning the surrounding form leaves at most one orphaned object.
#[derive(Clone, Debug)]
pub struct SkillArchiveStore {
    root: PathBuf,
}

impl SkillArchiveStore {
    /// Uses `SDKWORK_SKILLS_ARCHIVE_ROOT`, falling back to `var/skill-uploads`
    /// under the service working directory.
    pub fn from_env() -> Self {
        let root = std::env::var(ARCHIVE_STORAGE_ROOT_ENV)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_ARCHIVE_STORAGE_ROOT));
        Self { root }
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Stores `bytes` under their SHA-256 and returns the bare storage key.
    ///
    /// The write is atomic: the archive is written to a temporary sibling file
    /// and renamed into place, so a concurrent download never sees a partially
    /// written archive.
    pub fn write(&self, bytes: &[u8], checksum_sha256: &str) -> Result<String, SkillArchiveError> {
        let storage_key = format!("{checksum_sha256}.zip");
        std::fs::create_dir_all(&self.root).map_err(SkillArchiveError::StorageWrite)?;
        let target = self.root.join(&storage_key);
        if target.is_file() {
            return Ok(storage_key);
        }
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let temporary = self.root.join(format!(
            ".{checksum_sha256}.{}.{nonce}.tmp",
            std::process::id()
        ));
        std::fs::write(&temporary, bytes).map_err(SkillArchiveError::StorageWrite)?;
        match std::fs::rename(&temporary, &target) {
            Ok(()) => Ok(storage_key),
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                if target.is_file() {
                    Ok(storage_key)
                } else {
                    Err(SkillArchiveError::StorageWrite(error))
                }
            }
        }
    }

    pub fn read(&self, storage_key: &str) -> Result<Vec<u8>, SkillArchiveError> {
        if !is_valid_archive_storage_key(storage_key) {
            return Err(SkillArchiveError::StoredArchiveMissing);
        }
        match std::fs::read(self.root.join(storage_key)) {
            Ok(bytes) => Ok(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(SkillArchiveError::StoredArchiveMissing)
            }
            Err(error) => Err(SkillArchiveError::StorageRead(error)),
        }
    }

    /// Byte length of one stored archive without reading it.
    pub fn stored_len(&self, storage_key: &str) -> Result<u64, SkillArchiveError> {
        if !is_valid_archive_storage_key(storage_key) {
            return Err(SkillArchiveError::StoredArchiveMissing);
        }
        match std::fs::metadata(self.root.join(storage_key)) {
            Ok(metadata) => Ok(metadata.len()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(SkillArchiveError::StoredArchiveMissing)
            }
            Err(error) => Err(SkillArchiveError::StorageRead(error)),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SkillArchiveError {
    #[error("archive exceeds the {MAX_UPLOADED_ARCHIVE_BYTES} byte limit")]
    ArchiveTooLarge,
    #[error("archive payload is not valid base64")]
    InvalidBase64,
    #[error("archive is not a readable ZIP file")]
    InvalidZip,
    #[error("archive contains more than {MAX_ARCHIVE_ENTRIES} entries")]
    TooManyEntries,
    #[error("archive contains an unsafe entry path")]
    UnsafeEntry,
    #[error("archive expands beyond {MAX_EXTRACTED_BYTES} bytes")]
    ExtractsTooFar,
    #[error("archive does not contain SKILL.md at its root or in one top-level directory")]
    MissingSkillFile,
    #[error("archive contains SKILL.md in more than one top-level directory")]
    AmbiguousSkillFile,
    #[error("SKILL.md exceeds {MAX_SKILL_MD_BYTES} bytes")]
    SkillFileTooLarge,
    #[error("SKILL.md is not readable UTF-8 text")]
    InvalidSkillFile,
    #[error("SKILL.md frontmatter is not a valid YAML mapping")]
    InvalidFrontmatter,
    #[error("skill archive could not be written to local storage")]
    StorageWrite(#[source] std::io::Error),
    #[error("skill archive could not be read from local storage")]
    StorageRead(#[source] std::io::Error),
    #[error("stored skill archive is missing")]
    StoredArchiveMissing,
}

impl From<SkillArchiveError> for ApiProblem {
    fn from(error: SkillArchiveError) -> Self {
        let message = error.to_string();
        match error {
            // An oversized or undecodable payload is a rejected request value,
            // not a malformed ZIP; both render the identifiable 40003 code.
            SkillArchiveError::ArchiveTooLarge | SkillArchiveError::InvalidBase64 => {
                ApiProblem::invalid_parameter(message)
            }
            SkillArchiveError::StorageWrite(_)
            | SkillArchiveError::StorageRead(_)
            | SkillArchiveError::StoredArchiveMissing => ApiProblem::internal_server_error(message),
            _ => ApiProblem::bad_request(message),
        }
    }
}

/// Facts read from one inspected archive: the `SKILL.md` location inside the
/// ZIP and the `name` / `description` pair of its YAML frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillArchiveMetadata {
    pub name: Option<String>,
    pub description: Option<String>,
    /// `SKILL.md` at the ZIP root, or `<top-level-directory>/SKILL.md` when the
    /// archive packs one folder — exactly how desktop ZIP tools produce it.
    pub skill_file_path: String,
    pub entry_count: usize,
}

/// One decoded, inspected, and stored archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSkillArchive {
    pub storage_key: String,
    pub checksum_sha256: String,
    pub size_bytes: u64,
    pub metadata: SkillArchiveMetadata,
}

/// Decodes, inspects, and stores one base64 ZIP archive. Runs synchronously;
/// callers doing request work place it on a blocking worker.
pub fn prepare_stored_archive(
    store: &SkillArchiveStore,
    encoded_archive: &str,
) -> Result<StoredSkillArchive, SkillArchiveError> {
    let archive = decode_skill_archive(encoded_archive)?;
    let metadata = inspect_skill_archive(&archive)?;
    let checksum_sha256 = sha256_hex(&archive);
    let size_bytes =
        u64::try_from(archive.len()).map_err(|_| SkillArchiveError::ArchiveTooLarge)?;
    let storage_key = store.write(&archive, &checksum_sha256)?;
    Ok(StoredSkillArchive {
        storage_key,
        checksum_sha256,
        size_bytes,
        metadata,
    })
}

/// Rejects an `upload` artifact source whose archive bytes were never stored.
///
/// Artifact creation must not be able to reference a phantom archive by
/// typing a plausible checksum: an upload source is only meaningful after
/// `prepare_stored_archive` (or the App API one-shot upload) put the bytes in
/// the store. Other source kinds carry no local bytes and pass untouched.
pub fn ensure_uploaded_archive_stored(
    store: &SkillArchiveStore,
    source: &SkillArtifactSource,
) -> Result<(), ApiProblem> {
    let SkillArtifactSource::Upload {
        storage_key,
        checksum_sha256: _,
        size_bytes,
    } = source
    else {
        return Ok(());
    };
    match store.stored_len(storage_key) {
        Ok(stored_bytes) if stored_bytes == *size_bytes => Ok(()),
        Ok(stored_bytes) => Err(ApiProblem::internal_server_error(format!(
            "stored skill archive {storage_key} is {stored_bytes} bytes but the artifact records {size_bytes} bytes"
        ))),
        Err(SkillArchiveError::StoredArchiveMissing) => Err(ApiProblem::invalid_parameter(
            "the uploaded skill archive has not been stored; upload the ZIP archive before creating the artifact",
        )),
        Err(error) => Err(ApiProblem::from(error)),
    }
}

/// Reads and verifies the stored ZIP bytes for one uploaded artifact source.
///
/// Other source kinds own no local bytes and answer the same 404 the retrieve
/// operation uses. The recorded checksum and size are re-verified against the
/// stored bytes before they are returned.
pub fn read_uploaded_artifact_archive(
    store: &SkillArchiveStore,
    artifact: &SkillArtifactRecord,
) -> Result<Vec<u8>, ApiProblem> {
    let (storage_key, expected_checksum, expected_size) = match &artifact.source {
        SkillArtifactSource::Upload {
            storage_key,
            checksum_sha256,
            size_bytes,
        } => (storage_key.as_str(), checksum_sha256.as_str(), *size_bytes),
        _ => {
            return Err(ApiProblem::not_found(
                "skill artifact is not an uploaded archive",
            ))
        }
    };
    let bytes = store.read(storage_key).map_err(ApiProblem::from)?;
    let size = u64::try_from(bytes.len())
        .map_err(|_| ApiProblem::internal_server_error("stored archive size overflowed"))?;
    if size != expected_size {
        return Err(ApiProblem::internal_server_error(
            "stored skill archive does not match its recorded size",
        ));
    }
    if sha256_hex(&bytes) != expected_checksum {
        return Err(ApiProblem::internal_server_error(
            "stored skill archive does not match its recorded checksum",
        ));
    }
    Ok(bytes)
}

/// Response payload of `skillPackages.uploadArchive`: the stored archive and
/// the metadata the admin form needs to attach it without manual typing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedSkillArchive {
    pub storage_key: String,
    pub checksum_sha256: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub size_bytes: u64,
    /// Original file name as supplied by the operator.
    pub file_name: String,
    /// Detected `SKILL.md` path inside the ZIP; the suggested entrypoint.
    pub skill_file_path: String,
    /// Frontmatter `name`, when the skill file declares one.
    pub name: Option<String>,
    /// Frontmatter `description`, when the skill file declares one.
    pub description: Option<String>,
}

impl From<(&str, StoredSkillArchive)> for UploadedSkillArchive {
    fn from((file_name, stored): (&str, StoredSkillArchive)) -> Self {
        Self {
            storage_key: stored.storage_key,
            checksum_sha256: stored.checksum_sha256,
            size_bytes: stored.size_bytes,
            file_name: file_name.to_string(),
            skill_file_path: stored.metadata.skill_file_path,
            name: stored.metadata.name,
            description: stored.metadata.description,
        }
    }
}

pub fn decode_skill_archive(encoded: &str) -> Result<Vec<u8>, SkillArchiveError> {
    let compact: String = encoded
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect();
    let max_encoded = MAX_UPLOADED_ARCHIVE_BYTES
        .checked_add(2)
        .map(|value| value / 3)
        .and_then(|value| value.checked_mul(4))
        .and_then(|value| value.checked_add(4))
        .unwrap_or(u64::MAX);
    let encoded_length = u64::try_from(compact.len()).unwrap_or(u64::MAX);
    if encoded_length > max_encoded {
        return Err(SkillArchiveError::ArchiveTooLarge);
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .map_err(|_| SkillArchiveError::InvalidBase64)?;
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size == 0 {
        return Err(SkillArchiveError::InvalidBase64);
    }
    if size > MAX_UPLOADED_ARCHIVE_BYTES {
        return Err(SkillArchiveError::ArchiveTooLarge);
    }
    Ok(bytes)
}

pub fn inspect_skill_archive(bytes: &[u8]) -> Result<SkillArchiveMetadata, SkillArchiveError> {
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|_| SkillArchiveError::InvalidZip)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(SkillArchiveError::TooManyEntries);
    }
    let entry_count = archive.len();

    let mut extracted_bytes: u64 = 0;
    let mut root_skill_md: Option<usize> = None;
    // Top-level directory name -> entry index of its `SKILL.md`.
    let mut nested_skill_md: BTreeMap<String, usize> = BTreeMap::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| SkillArchiveError::InvalidZip)?;
        let components = safe_entry_components(entry.name())?;
        extracted_bytes = extracted_bytes
            .checked_add(entry.size())
            .filter(|total| *total <= MAX_EXTRACTED_BYTES)
            .ok_or(SkillArchiveError::ExtractsTooFar)?;
        if entry.is_dir() {
            continue;
        }
        match components.as_slice() {
            [file] if file == SKILL_FILE_NAME => root_skill_md = Some(index),
            [directory, file] if file == SKILL_FILE_NAME => {
                nested_skill_md.insert(directory.clone(), index);
            }
            _ => {}
        }
    }

    let (skill_md_index, skill_file_path) = match (root_skill_md, nested_skill_md.len()) {
        (Some(index), _) => (index, SKILL_FILE_NAME.to_string()),
        (None, 1) => {
            let (directory, index) = nested_skill_md
                .into_iter()
                .next()
                .ok_or(SkillArchiveError::MissingSkillFile)?;
            (index, format!("{directory}/{SKILL_FILE_NAME}"))
        }
        (None, 0) => return Err(SkillArchiveError::MissingSkillFile),
        (None, _) => return Err(SkillArchiveError::AmbiguousSkillFile),
    };

    let entry = archive
        .by_index(skill_md_index)
        .map_err(|_| SkillArchiveError::InvalidZip)?;
    if entry.size() > MAX_SKILL_MD_BYTES {
        return Err(SkillArchiveError::SkillFileTooLarge);
    }
    // The read is capped independently of the declared size, so a lying entry
    // cannot make the process decompress past the frontmatter budget.
    let mut content = Vec::new();
    entry
        .take(MAX_SKILL_MD_BYTES.saturating_add(1))
        .read_to_end(&mut content)
        .map_err(|_| SkillArchiveError::InvalidSkillFile)?;
    if u64::try_from(content.len()).unwrap_or(u64::MAX) > MAX_SKILL_MD_BYTES {
        return Err(SkillArchiveError::SkillFileTooLarge);
    }
    let content = String::from_utf8(content).map_err(|_| SkillArchiveError::InvalidSkillFile)?;
    let mut metadata = parse_frontmatter(&content)?;
    metadata.skill_file_path = skill_file_path;
    metadata.entry_count = entry_count;
    Ok(metadata)
}

/// Normalizes one ZIP entry path into components, rejecting anything that could
/// address a path outside the archive root.
fn safe_entry_components(raw_name: &str) -> Result<Vec<String>, SkillArchiveError> {
    if raw_name.is_empty()
        || raw_name.contains('\0')
        || raw_name.contains('\\')
        || raw_name.starts_with('/')
        || raw_name.as_bytes().get(1) == Some(&b':')
    {
        return Err(SkillArchiveError::UnsafeEntry);
    }
    if raw_name.chars().any(char::is_control) {
        return Err(SkillArchiveError::UnsafeEntry);
    }
    let mut components = Vec::new();
    for component in raw_name.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." {
            return Err(SkillArchiveError::UnsafeEntry);
        }
        components.push(component.to_string());
    }
    Ok(components)
}

/// Reads the YAML frontmatter mapping of `SKILL.md`.
///
/// Only `name` and `description` are consumed. A document without frontmatter
/// is valid and simply carries no metadata.
fn parse_frontmatter(content: &str) -> Result<SkillArchiveMetadata, SkillArchiveError> {
    let text = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut lines = text.lines();
    let Some(opening) = lines.next() else {
        return Ok(SkillArchiveMetadata {
            name: None,
            description: None,
            skill_file_path: SKILL_FILE_NAME.to_string(),
            entry_count: 0,
        });
    };
    if opening.trim() != "---" {
        return Ok(SkillArchiveMetadata {
            name: None,
            description: None,
            skill_file_path: SKILL_FILE_NAME.to_string(),
            entry_count: 0,
        });
    }
    let mut yaml = String::new();
    let mut closed = false;
    for line in lines {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    if !closed {
        // An unclosed document carries no readable mapping; the original
        // App API behavior treats it as metadata-free rather than invalid.
        return Ok(SkillArchiveMetadata {
            name: None,
            description: None,
            skill_file_path: SKILL_FILE_NAME.to_string(),
            entry_count: 0,
        });
    }
    let value: serde_yaml::Value =
        serde_yaml::from_str(&yaml).map_err(|_| SkillArchiveError::InvalidFrontmatter)?;
    let mut metadata = SkillArchiveMetadata {
        name: None,
        description: None,
        skill_file_path: SKILL_FILE_NAME.to_string(),
        entry_count: 0,
    };
    let Some(mapping) = value.as_mapping() else {
        return Ok(metadata);
    };
    metadata.name = mapping
        .get("name")
        .and_then(serde_yaml::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    metadata.description = mapping
        .get("description")
        .and_then(serde_yaml::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    Ok(metadata)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Base name of an uploaded file without a `.zip` extension.
pub fn archive_file_stem(file_name: &str) -> String {
    let normalized = file_name.trim().replace('\\', "/");
    let base = normalized.rsplit('/').next().unwrap_or("").trim();
    if base.to_ascii_lowercase().ends_with(".zip") {
        base[..base.len() - 4].trim().to_string()
    } else {
        base.to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default();
            for (name, content) in entries {
                writer.start_file(*name, options).expect("start zip entry");
                writer.write_all(content).expect("write zip entry");
            }
            writer.finish().expect("finish zip");
        }
        buffer.into_inner()
    }

    fn skill_md(name: &str, description: &str) -> Vec<u8> {
        format!("---\nname: {name}\ndescription: {description}\n---\n# Skill\n").into_bytes()
    }

    #[test]
    fn stores_a_root_skill_archive_under_its_checksum() {
        let root = std::env::temp_dir().join(format!(
            "sdkwork-skills-archive-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default()
        ));
        let store = SkillArchiveStore::new(&root);
        let archive = zip_bytes(&[("SKILL.md", &skill_md("Demo Skill", "Does things"))]);
        let encoded = base64::engine::general_purpose::STANDARD.encode(&archive);

        let stored = prepare_stored_archive(&store, &encoded).expect("archive stored");
        assert_eq!(
            format!("{}.zip", stored.checksum_sha256),
            stored.storage_key
        );
        assert_eq!(stored.size_bytes, u64::try_from(archive.len()).unwrap());
        assert_eq!("SKILL.md", stored.metadata.skill_file_path);
        assert_eq!(Some("Demo Skill".to_string()), stored.metadata.name);
        assert_eq!(1, stored.metadata.entry_count);

        let source = SkillArtifactSource::Upload {
            storage_key: stored.storage_key.clone(),
            checksum_sha256: stored.checksum_sha256.clone(),
            size_bytes: stored.size_bytes,
        };
        ensure_uploaded_archive_stored(&store, &source).expect("stored archive accepted");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_skill_file_inside_one_top_level_directory() {
        let archive = zip_bytes(&[("my-skill/SKILL.md", &skill_md("Nested", "Nested skill"))]);
        let metadata = inspect_skill_archive(&archive).expect("archive inspected");
        assert_eq!("my-skill/SKILL.md", metadata.skill_file_path);
        assert_eq!(Some("Nested".to_string()), metadata.name);
    }

    #[test]
    fn rejects_a_phantom_upload_source_that_was_never_stored() {
        let root = std::env::temp_dir().join(format!(
            "sdkwork-skills-archive-phantom-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default()
        ));
        let store = SkillArchiveStore::new(&root);
        let checksum = "a".repeat(64);
        let source = SkillArtifactSource::Upload {
            storage_key: format!("{checksum}.zip"),
            checksum_sha256: checksum,
            size_bytes: 1024,
        };
        // The 40003 invalid-parameter rendering is pinned by the response
        // tests; here the rejection itself is the contract.
        assert!(ensure_uploaded_archive_stored(&store, &source).is_err());
    }
}
