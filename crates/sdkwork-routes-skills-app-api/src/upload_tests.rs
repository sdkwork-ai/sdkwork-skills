//! Upload/download handler tests over a recording in-memory repository.
//!
//! The repository double answers exactly the operations the upload and download
//! handlers reach, so an unexpected path fails loudly instead of returning an
//! empty record. Every test uses its own archive root under the system temp
//! directory and removes it on drop.

use std::io::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::to_bytes;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use base64::Engine as _;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_intelligence_skills_service::{
    FeaturedShelfAdminRecord, SkillsRepository, SkillsResult, SkillsService, SkillsServiceError,
};
use sdkwork_skills_contract::{
    PublicMarketPublicationRecord, SkillArtifactRecord, SkillCapabilityRecord,
    SkillCategoryRecord, SkillInstallationRecord, SkillPackageRecord, SkillPackageSummary,
    SkillRecord, SkillVisibility, VisibilityPolicyRecord, MAX_UPLOADED_ARCHIVE_BYTES,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams};
use sdkwork_web_core::{
    ServerRequestId, WebApiSurface, WebAuthMode, WebRequestContext, WebTransportFacts,
};

use sdkwork_routes_skills_common::SkillArchiveStore;

use crate::handlers::AppState;
use crate::upload::{download_package_artifact, upload_package, UploadSkillPackageCommand};
use crate::{DenyExternalInstallationTargets, SkillsAppRequestContext};

const TENANT_ID: u64 = 7;
const ORGANIZATION_ID: u64 = 11;
const ACTOR_ID: u64 = 9;
const PACKAGE_ID: u64 = 4242;
const ARTIFACT_ID: u64 = 555;
const CREATED_AT: &str = "2026-01-01T00:00:00Z";

fn unused<T>() -> SkillsResult<T> {
    Err(SkillsServiceError::Repository(
        "stub repository method is not expected in this test".to_string(),
    ))
}

#[derive(Clone, Default)]
struct StubSkillsRepository {
    package: Arc<Mutex<Option<SkillPackageRecord>>>,
    artifact: Arc<Mutex<Option<SkillArtifactRecord>>>,
    package_writes: Arc<AtomicU64>,
    artifact_writes: Arc<AtomicU64>,
}

impl StubSkillsRepository {
    fn created_package(&self) -> Option<SkillPackageRecord> {
        self.package.lock().expect("read package stub").clone()
    }

    fn created_artifact(&self) -> Option<SkillArtifactRecord> {
        self.artifact.lock().expect("read artifact stub").clone()
    }
}

#[async_trait]
impl SkillsRepository for StubSkillsRepository {
    async fn list_skill_packages_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unused()
    }

    async fn summarize_skill_packages(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _lifecycle_status: Option<sdkwork_skills_contract::SkillLifecycleStatus>,
    ) -> SkillsResult<SkillPackageSummary> {
        unused()
    }

    async fn list_owned_skill_packages_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _owner_user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unused()
    }

    async fn get_skill_package(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        unused()
    }

    async fn list_marketplace_skill_packages_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
        unused()
    }

    async fn get_marketplace_skill_package(
        &self,
        tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        package_id: u64,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillPackageRecord> {
        self.package
            .lock()
            .expect("read package stub")
            .clone()
            .filter(|record| record.tenant_id == tenant_id && record.id == package_id)
            .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))
    }

    async fn catalog_skill_package_visible(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _package_key: &str,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<bool> {
        unused()
    }

    async fn create_skill_package(
        &self,
        mut package: SkillPackageRecord,
        mut initial_artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        self.package_writes.fetch_add(1, Ordering::SeqCst);
        self.artifact_writes.fetch_add(1, Ordering::SeqCst);
        package.id = PACKAGE_ID;
        package.uuid = "00000000-0000-0000-0000-000000004242".to_string();
        package.version = 1;
        package.created_at = CREATED_AT.to_string();
        package.updated_at = CREATED_AT.to_string();
        initial_artifact.id = ARTIFACT_ID;
        initial_artifact.uuid = "00000000-0000-0000-0000-000000000555".to_string();
        initial_artifact.package_id = PACKAGE_ID;
        initial_artifact.created_at = CREATED_AT.to_string();
        initial_artifact.published_at = Some(CREATED_AT.to_string());
        *self.package.lock().expect("write package stub") = Some(package.clone());
        *self.artifact.lock().expect("write artifact stub") = Some(initial_artifact);
        Ok(package)
    }

    async fn update_skill_package(
        &self,
        _package: SkillPackageRecord,
    ) -> SkillsResult<SkillPackageRecord> {
        unused()
    }

    async fn delete_skill_package(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_id: u64,
    ) -> SkillsResult<()> {
        unused()
    }

    async fn has_published_artifact(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_id: u64,
    ) -> SkillsResult<bool> {
        unused()
    }

    async fn set_skill_packages_status(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _source_status: sdkwork_skills_contract::SkillLifecycleStatus,
        _target_status: sdkwork_skills_contract::SkillLifecycleStatus,
    ) -> SkillsResult<u64> {
        unused()
    }

    async fn list_skills_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        unused()
    }

    async fn get_skill(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _skill_key: &str,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<SkillRecord> {
        unused()
    }

    async fn list_public_skills_page(
        &self,
        _tenant_id: u64,
        _user_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _filter: &CatalogViewFilter,
        _visibility: &VisibilityFilter,
    ) -> SkillsResult<(Vec<SkillRecord>, i64)> {
        unused()
    }

    async fn get_public_skill_package(
        &self,
        _tenant_id: u64,
        _package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        unused()
    }

    async fn import_public_skill_package(
        &self,
        _package: SkillPackageRecord,
        _source_tenant_id: u64,
        _source_package_id: u64,
    ) -> SkillsResult<SkillPackageRecord> {
        unused()
    }

    async fn publish_public_skill_package(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _operator_id: u64,
        _package_id: u64,
    ) -> SkillsResult<PublicMarketPublicationRecord> {
        unused()
    }

    async fn unpublish_public_skill_package(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_id: u64,
    ) -> SkillsResult<()> {
        unused()
    }

    async fn list_public_skill_publications(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
    ) -> SkillsResult<Vec<PublicMarketPublicationRecord>> {
        unused()
    }

    async fn list_public_categories_page(
        &self,
        _tenant_id: u64,
        _category_type: &str,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _visible_only: bool,
        _status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        unused()
    }

    async fn get_public_category(
        &self,
        _tenant_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unused()
    }

    async fn list_public_featured_shelves(
        &self,
        _tenant_id: u64,
        _scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
        unused()
    }

    async fn get_public_featured_shelf(
        &self,
        _tenant_id: u64,
        _scope: &str,
        _shelf_code: &str,
    ) -> SkillsResult<FeaturedShelfAdminRecord> {
        unused()
    }

    async fn get_organization_skill_package_by_key(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _package_key: &str,
    ) -> SkillsResult<Option<SkillPackageRecord>> {
        unused()
    }

    async fn get_public_skill_package_by_key(
        &self,
        _tenant_id: u64,
        _package_key: &str,
    ) -> SkillsResult<SkillPackageRecord> {
        unused()
    }

    async fn get_visibility_policy(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        Ok(VisibilityPolicyRecord {
            role_restriction_enabled: false,
            version: 1,
            updated_at: String::new(),
            updated_by: 0,
        })
    }

    async fn update_visibility_policy(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _role_restriction_enabled: bool,
        _expected_version: u64,
        _updated_by: u64,
    ) -> SkillsResult<VisibilityPolicyRecord> {
        unused()
    }

    async fn get_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unused()
    }

    async fn list_featured_shelves(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _scope: &str,
    ) -> SkillsResult<Vec<FeaturedShelfRecord>> {
        unused()
    }

    async fn list_featured_shelves_admin(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _scope: &str,
    ) -> SkillsResult<Vec<sdkwork_intelligence_skills_service::FeaturedShelfAdminRecord>> {
        unused()
    }

    async fn upsert_featured_shelf(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _operator_id: u64,
        _command: &sdkwork_intelligence_skills_service::UpsertFeaturedShelfCommand,
    ) -> SkillsResult<sdkwork_intelligence_skills_service::FeaturedShelfAdminRecord> {
        unused()
    }

    async fn delete_featured_shelf(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _scope: &str,
        _shelf_code: &str,
    ) -> SkillsResult<()> {
        unused()
    }

    async fn list_categories_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_type: &str,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
        _visible_only: bool,
        _status: Option<i16>,
    ) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
        unused()
    }

    async fn set_skill_categories_status(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_type: Option<&str>,
        _source_status: i16,
        _target_status: i16,
    ) -> SkillsResult<u64> {
        unused()
    }

    async fn upsert_category(
        &self,
        _record: SkillCategoryRecord,
    ) -> SkillsResult<SkillCategoryRecord> {
        unused()
    }

    async fn delete_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_id: u64,
    ) -> SkillsResult<SkillCategoryRecord> {
        unused()
    }

    async fn apply_category_order(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _orders: &[(u64, i32)],
    ) -> SkillsResult<()> {
        unused()
    }

    async fn count_skills_in_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_id: u64,
    ) -> SkillsResult<i64> {
        unused()
    }

    async fn list_capabilities_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _params: OffsetListPageParams,
        _keyword: Option<&str>,
    ) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)> {
        unused()
    }

    async fn get_capability(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _capability_id: u64,
    ) -> SkillsResult<SkillCapabilityRecord> {
        unused()
    }

    async fn upsert_capability(
        &self,
        _record: SkillCapabilityRecord,
    ) -> SkillsResult<SkillCapabilityRecord> {
        unused()
    }

    async fn list_artifacts_page(
        &self,
        tenant_id: u64,
        _organization_id: u64,
        package_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        let artifact = self
            .created_artifact()
            .filter(|record| record.tenant_id == tenant_id && record.package_id == package_id);
        match artifact {
            Some(record) => Ok((vec![record], 1)),
            None => unused(),
        }
    }

    async fn get_artifact(
        &self,
        tenant_id: u64,
        _organization_id: u64,
        package_id: u64,
        artifact_id: u64,
    ) -> SkillsResult<SkillArtifactRecord> {
        self.created_artifact()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.package_id == package_id
                    && record.id == artifact_id
            })
            .ok_or_else(|| SkillsServiceError::NotFound(format!("skill artifact {artifact_id}")))
    }

    async fn list_installable_artifacts_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _package_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
        unused()
    }

    async fn create_artifact(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        unused()
    }

    async fn update_artifact(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _artifact: SkillArtifactRecord,
    ) -> SkillsResult<SkillArtifactRecord> {
        unused()
    }

    async fn install_skill(
        &self,
        _record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        unused()
    }

    async fn get_installation(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _subject_kind: &str,
        _subject_id: u64,
        _installation_id: u64,
    ) -> SkillsResult<SkillInstallationRecord> {
        unused()
    }

    async fn update_installation(
        &self,
        _record: SkillInstallationRecord,
    ) -> SkillsResult<SkillInstallationRecord> {
        unused()
    }

    async fn list_installations_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _subject_kind: &str,
        _subject_id: u64,
        _params: OffsetListPageParams,
    ) -> SkillsResult<(Vec<SkillInstallationRecord>, i64)> {
        unused()
    }
}

struct TestStore {
    store: Arc<SkillArchiveStore>,
    root: std::path::PathBuf,
}

impl TestStore {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "skills-upload-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&root);
        Self {
            store: Arc::new(SkillArchiveStore::new(&root)),
            root,
        }
    }

    fn state(&self, repository: &StubSkillsRepository) -> AppState<StubSkillsRepository> {
        AppState {
            service: Arc::new(SkillsService::new(repository.clone())),
            target_authorizer: Arc::new(DenyExternalInstallationTargets),
            archive_store: self.store.clone(),
        }
    }
}

impl Drop for TestStore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn request_context(method: &str) -> WebRequestContext {
    WebRequestContext {
        request_id: ServerRequestId("skills-upload-test".to_owned()),
        api_surface: WebApiSurface::AppApi,
        auth_mode: WebAuthMode::DualToken,
        principal: None,
        transport: WebTransportFacts {
            path: "/app/v3/api/skill_packages/upload".to_owned(),
            method: method.to_owned(),
            auth_token_present: true,
            access_token_present: true,
            api_key_present: false,
            ingress_token_present: false,
            oauth_bearer_present: false,
            agent_token_present: false,
        },
        locale: None,
        client_kind: None,
        operation: None,
        trace_id: Some("skills-upload-trace".to_owned()),
        idempotency_key: None,
    }
}

fn app_context() -> SkillsAppRequestContext {
    SkillsAppRequestContext {
        tenant_id: TENANT_ID,
        actor_id: ACTOR_ID,
        organization_id: ORGANIZATION_ID,
        viewer_role_codes: Vec::new(),
    }
}

fn skill_md(frontmatter: &str) -> Vec<u8> {
    format!("---\n{frontmatter}\n---\n\n# Skill\n").into_bytes()
}

/// Builds a ZIP with the requested entries; the `deflated` flag exercises both
/// stored and compressed entries.
fn zip_bytes(entries: &[(&str, &[u8])], deflated: bool) -> Vec<u8> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let mut options = zip::write::SimpleFileOptions::default();
        if deflated {
            options = options.compression_method(zip::CompressionMethod::Deflated);
        }
        for (name, content) in entries {
            writer.start_file(*name, options).expect("start zip entry");
            writer.write_all(content).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    buffer.into_inner()
}

fn encoded(archive: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(archive)
}

fn command(file_name: &str, archive: &[u8]) -> UploadSkillPackageCommand {
    UploadSkillPackageCommand {
        file_name: file_name.to_string(),
        archive: encoded(archive),
        display_name: None,
        summary: None,
        categories: Vec::new(),
        tags: Vec::new(),
        visibility: Some(SkillVisibility::Tenant),
    }
}

async fn response_json(response: axum::response::Response) -> serde_json::Value {
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body");
    serde_json::from_slice(&body).expect("response JSON")
}

#[tokio::test]
async fn uploads_a_root_skill_md_and_publishes_its_artifact() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let archive = zip_bytes(
        &[
            (
                "SKILL.md",
                &skill_md("name: My Demo Skill\ndescription: Demo description"),
            ),
            ("notes.txt", b"extra content"),
        ],
        false,
    );

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("fallback-name.zip", &archive)),
    )
    .await;

    assert_eq!(StatusCode::OK, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(0), payload["code"].as_i64());
    assert_eq!("skills-upload-trace", payload["traceId"].as_str().unwrap());
    let package = &payload["data"]["package"];
    assert_eq!("4242", package["id"].as_str().unwrap());
    assert_eq!("skill.my-demo-skill", package["skillKey"].as_str().unwrap());
    assert_eq!(
        "skill.my-demo-skill",
        package["packageKey"].as_str().unwrap()
    );
    assert_eq!("My Demo Skill", package["displayName"].as_str().unwrap());
    assert_eq!("Demo description", package["summary"].as_str().unwrap());
    assert_eq!("active", package["status"].as_str().unwrap());
    assert_eq!(TENANT_ID.to_string(), package["tenantId"].as_str().unwrap());

    let artifact = &payload["data"]["artifact"];
    assert_eq!("555", artifact["id"].as_str().unwrap());
    assert_eq!("1.0.0", artifact["versionLabel"].as_str().unwrap());
    assert_eq!("SKILL.md", artifact["entrypoint"].as_str().unwrap());
    assert_eq!(
        "local-workflow",
        artifact["invocationKind"].as_str().unwrap()
    );
    assert_eq!("published", artifact["status"].as_str().unwrap());
    assert_eq!("upload", artifact["source"]["kind"].as_str().unwrap());
    assert_eq!(
        archive.len().to_string(),
        artifact["source"]["sizeBytes"].as_str().unwrap()
    );
    let storage_key = artifact["source"]["storageKey"].as_str().unwrap();
    let checksum = artifact["source"]["checksumSha256"].as_str().unwrap();
    assert_eq!(64, checksum.len());
    assert_eq!(format!("{checksum}.zip"), storage_key);
    assert_eq!(1, repository.package_writes.load(Ordering::SeqCst));
    assert_eq!(1, repository.artifact_writes.load(Ordering::SeqCst));

    let stored = std::fs::read(store.root.join(storage_key)).expect("stored archive");
    assert_eq!(archive, stored);
    assert!(repository.created_package().is_some());
}

#[tokio::test]
async fn uploads_a_skill_md_inside_one_top_level_directory() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let archive = zip_bytes(
        &[
            ("my-skill/SKILL.md", &skill_md("name: Nested Skill")),
            ("my-skill/references/readme.md", b"reference"),
        ],
        true,
    );

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("my-skill.zip", &archive)),
    )
    .await;

    assert_eq!(StatusCode::OK, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(0), payload["code"].as_i64());
    assert_eq!(
        "skill.nested-skill",
        payload["data"]["package"]["skillKey"].as_str().unwrap()
    );
    assert_eq!(
        "Nested Skill",
        payload["data"]["package"]["displayName"].as_str().unwrap()
    );
}

#[tokio::test]
async fn rejects_an_archive_without_skill_md() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let archive = zip_bytes(&[("README.md", b"no skill here")], false);

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("missing.zip", &archive)),
    )
    .await;

    assert_eq!(StatusCode::BAD_REQUEST, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(40001), payload["code"].as_i64());
    assert_eq!(0, repository.package_writes.load(Ordering::SeqCst));
}

#[tokio::test]
async fn rejects_an_archive_above_the_decoded_size_limit() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let oversized = vec![0_u8; usize::try_from(MAX_UPLOADED_ARCHIVE_BYTES).unwrap() + 1];

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("huge.zip", &oversized)),
    )
    .await;

    assert_eq!(StatusCode::BAD_REQUEST, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(40003), payload["code"].as_i64());
}

#[tokio::test]
async fn rejects_an_archive_that_is_not_base64() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let mut command = command("broken.zip", b"placeholder");
    command.archive = "%%% not base64 %%%".to_string();

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command),
    )
    .await;

    assert_eq!(StatusCode::BAD_REQUEST, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(40003), payload["code"].as_i64());
}

#[tokio::test]
async fn rejects_a_zip_slip_entry() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let archive = zip_bytes(
        &[
            ("SKILL.md", &skill_md("name: Slip Skill")),
            ("../escaped.txt", b"escaped"),
        ],
        false,
    );

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("slip.zip", &archive)),
    )
    .await;

    assert_eq!(StatusCode::BAD_REQUEST, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(40001), payload["code"].as_i64());
    assert_eq!(0, repository.package_writes.load(Ordering::SeqCst));
}

#[tokio::test]
async fn rejects_skill_md_in_more_than_one_top_level_directory() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let archive = zip_bytes(
        &[
            ("first/SKILL.md", &skill_md("name: First Skill")),
            ("second/SKILL.md", &skill_md("name: Second Skill")),
        ],
        false,
    );

    let response = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("ambiguous.zip", &archive)),
    )
    .await;

    assert_eq!(StatusCode::BAD_REQUEST, response.status());
    let payload = response_json(response).await;
    assert_eq!(Some(40001), payload["code"].as_i64());
}

#[tokio::test]
async fn download_returns_the_exact_uploaded_bytes() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let archive = zip_bytes(&[("SKILL.md", &skill_md("name: Download Skill"))], false);

    let upload = upload_package(
        request_context("POST"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        Json(command("download.zip", &archive)),
    )
    .await;
    assert_eq!(StatusCode::OK, upload.status());

    let response = download_package_artifact(
        request_context("GET"),
        State(store.state(&repository)),
        axum::extract::Extension(app_context()),
        AxumPath((PACKAGE_ID.to_string(), ARTIFACT_ID.to_string())),
    )
    .await;

    assert_eq!(StatusCode::OK, response.status());
    assert_eq!(
        Some("application/zip"),
        response
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
    );
    assert_eq!(
        Some(archive.len().to_string()),
        response
            .headers()
            .get(axum::http::header::CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    );
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("download body");
    assert_eq!(archive, body.to_vec());
}

#[test]
fn derives_a_stable_slug_from_the_frontmatter_name() {
    let name = "Hello, World!! 2026";
    // Guard the helper directly: the upload tests above only assert the
    // resulting `skill_key`, this one keeps the punctuation rules visible.
    let package = crate::upload::skill_slug_for_test(name, &"a".repeat(64));
    assert_eq!("hello-world-2026", package);
    assert_eq!(
        "upload-aaaaaaaaaaaa",
        crate::upload::skill_slug_for_test("技能包", &"a".repeat(64))
    );
}

/// The Web Framework rejects a whole request body above its configured policy
/// before any handler runs. The decoded archive budget must therefore stay
/// inside that limit after base64 expansion, so an oversized archive is
/// answered by this operation with `400`/`40003` instead of the platform `413`.
#[test]
fn upload_payload_budget_stays_inside_the_framework_request_limit() {
    let framework_limit = sdkwork_web_core::SecurityPolicy::default()
        .request_size_limit
        .max_content_length
        .expect("the default framework request-size policy sets a limit");
    let decoded = usize::try_from(MAX_UPLOADED_ARCHIVE_BYTES).expect("archive limit fits usize");
    let max_base64 = decoded / 3 * 4 + 4;
    // The JSON envelope, file name, and optional text fields share the budget.
    let body_budget = u64::try_from(max_base64).expect("base64 length fits u64") + 64 * 1024;
    assert!(body_budget < framework_limit);
}

/// Building the router registers every route registration at once; axum
/// panics when two registrations conflict. The literal
/// `/skill_packages/upload` must therefore coexist with the parameterized
/// `/skill_packages/{packageId}` route.
#[test]
fn router_registers_upload_and_download_beside_parameterized_routes() {
    let repository = StubSkillsRepository::default();
    let store = TestStore::new();
    let _router = crate::routes::router(store.state(&repository));
}
