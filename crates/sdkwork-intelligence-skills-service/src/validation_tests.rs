use sdkwork_skills_contract::{
    SkillArtifactRecord, SkillArtifactSource, SkillArtifactStatus, SkillCategoryRecord,
    SkillInvocationKind, SkillLifecycleStatus, SkillPackageRecord, SkillVisibility,
    MAX_UPLOADED_ARCHIVE_BYTES,
};

use super::validation::{
    descendant_category_ids, normalize_category_attributes, normalize_category_tags,
    validate_artifact_record, validate_artifact_status_transition, validate_category_placement,
    validate_installation_subject, validate_skill_package_record, MAX_CATEGORY_DEPTH,
};

const SHA256: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn artifact(source: SkillArtifactSource) -> SkillArtifactRecord {
    SkillArtifactRecord {
        id: 0,
        uuid: String::new(),
        tenant_id: 1,
        package_id: 0,
        version_label: "1.0.0".to_string(),
        source,
        invocation_kind: SkillInvocationKind::LocalWorkflow,
        entrypoint: "run".to_string(),
        input_schema: serde_json::json!({}),
        output_schema: serde_json::json!({}),
        config_schema: serde_json::json!({}),
        default_config: serde_json::json!({}),
        security_profile_id: None,
        status: SkillArtifactStatus::Published,
        capability_keys: Vec::new(),
        published_at: None,
        yanked_at: None,
        created_at: String::new(),
    }
}

fn drive_file(drive_uri: &str, checksum: &str) -> SkillArtifactRecord {
    artifact(SkillArtifactSource::DriveFile {
        drive_uri: drive_uri.to_string(),
        checksum_sha256: checksum.to_string(),
        size_bytes: Some(42),
    })
}

fn git(repository_url: &str, repository_path: &str, git_ref: Option<&str>) -> SkillArtifactRecord {
    artifact(SkillArtifactSource::Git {
        repository_url: repository_url.to_string(),
        repository_path: repository_path.to_string(),
        git_ref: git_ref.map(str::to_string),
    })
}

fn upload_archive(
    storage_key: impl Into<String>,
    checksum: &str,
    size_bytes: u64,
) -> SkillArtifactRecord {
    artifact(SkillArtifactSource::Upload {
        storage_key: storage_key.into(),
        checksum_sha256: checksum.to_string(),
        size_bytes,
    })
}

fn package() -> SkillPackageRecord {
    SkillPackageRecord {
        id: 0,
        uuid: String::new(),
        tenant_id: 1,
        organization_id: 0,
        owner_user_id: 1,
        skill_key: "skill.demo.run".to_string(),
        package_key: "demo-run".to_string(),
        code: "demo-run".to_string(),
        display_name: "Demo Run".to_string(),
        summary: None,
        description: None,
        categories: Vec::new(),
        tags: Vec::new(),
        allowed_role_codes: Vec::new(),
        cover_ref: String::new(),
        screenshot_refs: Vec::new(),
        status: SkillLifecycleStatus::Active,
        visibility: SkillVisibility::Tenant,
        featured: false,
        sort_weight: 0,
        version: 1,
        created_at: String::new(),
        updated_at: String::new(),
        deleted_at: None,
    }
}

#[test]
fn accepts_drive_file_artifact_with_sha256() {
    let record = drive_file("drive://spaces/skills-dev/nodes/demo-package", SHA256);
    validate_artifact_record(&record).expect("valid drive file artifact");
    validate_skill_package_record(&package()).expect("valid package");
}

#[test]
fn rejects_drive_file_with_non_drive_uri_or_invalid_checksum() {    assert!(validate_artifact_record(&drive_file("https://example.com/demo.zip", SHA256)).is_err());
    assert!(
        validate_artifact_record(&drive_file("drive://spaces/skills-dev/nodes/demo", "bad"))
            .is_err()
    );
}

#[test]
fn accepts_drive_directory_artifact() {
    let record = artifact(SkillArtifactSource::DriveDirectory {
        drive_uri: "drive://spaces/skills-dev/nodes/skill-directory".to_string(),
    });
    validate_artifact_record(&record).expect("valid drive directory artifact");
}

#[test]
fn rejects_drive_directory_with_invalid_uri() {
    let record = artifact(SkillArtifactSource::DriveDirectory {
        drive_uri: "https://example.com/skill-directory".to_string(),
    });
    assert!(validate_artifact_record(&record).is_err());
}

#[test]
fn accepts_git_repository_artifact() {
    let record = git(
        "https://github.com/sdkwork/skills.git",
        "skills/demo",
        Some("main"),
    );
    validate_artifact_record(&record).expect("valid git repository artifact");

    let without_ref = git("https://github.com/sdkwork/skills.git", ".", None);
    validate_artifact_record(&without_ref).expect("valid git repository root artifact");
}

#[test]
fn artifact_source_wire_shape_is_a_camel_case_discriminated_union() {
    let drive = SkillArtifactSource::DriveFile {
        drive_uri: "drive://spaces/skills-dev/nodes/demo".to_string(),
        checksum_sha256: SHA256.to_string(),
        size_bytes: Some(42),
    };
    let drive_json = serde_json::to_value(&drive).expect("serialize drive source");
    assert_eq!(drive_json["kind"], "drive_file");
    assert_eq!(
        drive_json["driveUri"],
        "drive://spaces/skills-dev/nodes/demo"
    );
    assert_eq!(drive_json["sizeBytes"], "42");
    let parsed: SkillArtifactSource =
        serde_json::from_value(drive_json).expect("deserialize drive source");
    assert_eq!(parsed, drive);

    let git = SkillArtifactSource::Git {
        repository_url: "https://github.com/sdkwork/skills.git".to_string(),
        repository_path: "skills/demo".to_string(),
        git_ref: Some("main".to_string()),
    };
    let git_json = serde_json::to_value(&git).expect("serialize git source");
    assert_eq!(git_json["kind"], "git");
    assert_eq!(
        git_json["repositoryUrl"],
        "https://github.com/sdkwork/skills.git"
    );
    assert_eq!(git_json["repositoryPath"], "skills/demo");
    assert_eq!(git_json["gitRef"], "main");
    let parsed: SkillArtifactSource =
        serde_json::from_value(git_json).expect("deserialize git source");
    assert_eq!(parsed, git);

    let upload = SkillArtifactSource::Upload {
        storage_key: format!("{SHA256}.zip"),
        checksum_sha256: SHA256.to_string(),
        size_bytes: 1024,
    };
    let upload_json = serde_json::to_value(&upload).expect("serialize upload source");
    assert_eq!(upload_json["kind"], "upload");
    assert_eq!(upload_json["storageKey"], format!("{SHA256}.zip"));
    assert_eq!(upload_json["checksumSha256"], SHA256);
    // The int64 wire contract carries `sizeBytes` as a decimal string.
    assert_eq!(upload_json["sizeBytes"], "1024");
    let parsed: SkillArtifactSource =
        serde_json::from_value(upload_json).expect("deserialize upload source");
    assert_eq!(parsed, upload);
}

#[test]
fn rejects_unsafe_git_repository_artifact() {
    assert!(validate_artifact_record(&git(
        "http://github.com/sdkwork/skills.git",
        "skills/demo",
        None
    ))
    .is_err());
    assert!(validate_artifact_record(&git(
        "https://user:secret@github.com/sdkwork/skills.git",
        "skills/demo",
        None
    ))
    .is_err());
    assert!(validate_artifact_record(&git(
        "https://github.com/sdkwork/skills.git",
        "/skills/demo",
        None
    ))
    .is_err());
    assert!(validate_artifact_record(&git(
        "https://github.com/sdkwork/skills.git",
        "skills/../demo",
        None
    ))
    .is_err());
    assert!(validate_artifact_record(&git(
        "https://github.com/sdkwork/skills.git",
        "skills/demo",
        Some("bad ref")
    ))
    .is_err());
}

#[test]
fn accepts_uploaded_archive_artifact() {
    let record = upload_archive(format!("{SHA256}.zip"), SHA256, 1024);
    validate_artifact_record(&record).expect("valid uploaded archive artifact");
}

#[test]
fn rejects_unscoped_or_oversized_uploaded_archive_artifact() {
    // The storage key is a bare file name; anything that could address a path
    // outside the archive root is not a storable descriptor.
    for record in [
        upload_archive("../escape.zip", SHA256, 1024),
        upload_archive(format!("{SHA256}.ZIP"), SHA256, 1024),
        upload_archive(format!("{SHA256}.zip"), "bad", 1024),
        upload_archive(format!("{SHA256}.zip"), SHA256, 0),
        upload_archive(
            format!("{SHA256}.zip"),
            SHA256,
            MAX_UPLOADED_ARCHIVE_BYTES + 1,
        ),
    ] {
        assert!(validate_artifact_record(&record).is_err());
    }
}

#[test]
fn rejects_artifact_created_directly_in_yanked_state() {
    let mut record = drive_file("drive://spaces/skills-dev/nodes/yanked-package", SHA256);
    record.status = SkillArtifactStatus::Yanked;

    assert!(validate_artifact_record(&record).is_err());
}

#[test]
fn installation_subjects_use_iam_and_agents_authorities() {
    for subject_kind in ["user", "organization", "project", "agent"] {
        validate_installation_subject(subject_kind, 1).expect("canonical installation subject");
    }
    assert!(validate_installation_subject("workspace", 1).is_err());
    assert!(validate_installation_subject("project", 0).is_err());
}

#[test]
fn validates_allowed_role_codes() {
    let mut record = package();
    record.allowed_role_codes = vec![
        "org_admin".to_string(),
        "skills_marketplace_user".to_string(),
    ];
    validate_skill_package_record(&record).expect("canonical role codes");

    record.allowed_role_codes = vec!["Org Admin".to_string()];
    assert!(validate_skill_package_record(&record).is_err());

    record.allowed_role_codes = (0..65).map(|index| format!("role_{index}")).collect();
    assert!(validate_skill_package_record(&record).is_err());
}

#[test]
fn validates_package_cover_and_screenshot_references() {
    let mut record = package();
    record.cover_ref = "drive://spaces/skills/nodes/cover".to_string();
    record.screenshot_refs = vec![
        "drive://spaces/skills/nodes/shot-1".to_string(),
        "https://cdn.example.com/skill/shot-2.png".to_string(),
    ];
    validate_skill_package_record(&record).expect("Drive and http(s) media references");

    record.cover_ref = "https://cdn.example.com/skill/cover.png".to_string();
    validate_skill_package_record(&record).expect("an http(s) cover is allowed");

    record.cover_ref = "covers/skill.png".to_string();
    assert!(validate_skill_package_record(&record).is_err());

    record.cover_ref = String::new();
    record.screenshot_refs = vec!["ftp://cdn.example.com/shot.png".to_string()];
    assert!(validate_skill_package_record(&record).is_err());

    record.screenshot_refs = vec![String::new()];
    assert!(validate_skill_package_record(&record).is_err());

    record.screenshot_refs = (0..9)
        .map(|index| format!("drive://spaces/skills/nodes/shot-{index}"))
        .collect();
    assert!(validate_skill_package_record(&record).is_err());

    record.screenshot_refs = vec![format!("https://cdn.example.com/{}", "a".repeat(512))];
    assert!(validate_skill_package_record(&record).is_err());
}

#[test]
fn artifact_status_transition_is_monotonic() {
    use SkillArtifactStatus::{Draft, Published, Yanked};
    assert!(validate_artifact_status_transition(Draft, Draft).is_ok());
    assert!(validate_artifact_status_transition(Draft, Published).is_ok());
    assert!(validate_artifact_status_transition(Draft, Yanked).is_err());
    assert!(validate_artifact_status_transition(Published, Published).is_ok());
    assert!(validate_artifact_status_transition(Published, Yanked).is_ok());
    assert!(validate_artifact_status_transition(Published, Draft).is_err());
    assert!(validate_artifact_status_transition(Yanked, Published).is_ok());
    assert!(validate_artifact_status_transition(Yanked, Yanked).is_ok());
    assert!(validate_artifact_status_transition(Yanked, Draft).is_err());
}

fn category(id: u64, parent_id: Option<u64>) -> SkillCategoryRecord {
    SkillCategoryRecord {
        id,
        uuid: String::new(),
        tenant_id: 1,
        organization_id: 0,
        category_type: "skill_market".to_string(),
        code: format!("category-{id}"),
        name: format!("Category {id}"),
        description: None,
        parent_id,
        sort_weight: 0,
        icon_ref: None,
        tags: Vec::new(),
        attributes: std::collections::BTreeMap::new(),
        permission_code: "skills.market.read".to_string(),
        visible: true,
        status: 1,
        version: 1,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

#[test]
fn category_tags_and_attributes_are_normalized() {
    let tags = vec![
        " Tools ".to_string(),
        "tools".to_string(),
        "Data".to_string(),
        String::new(),
    ];
    assert_eq!(
        vec!["Tools".to_string(), "Data".to_string()],
        normalize_category_tags(&tags)
    );

    let mut attributes = std::collections::BTreeMap::new();
    attributes.insert(" Owner ".to_string(), " Platform ".to_string());
    attributes.insert("  ".to_string(), "ignored".to_string());
    let normalized = normalize_category_attributes(attributes);
    assert_eq!(1, normalized.len());
    assert_eq!(
        Some("Platform"),
        normalized.get("Owner").map(String::as_str)
    );
}

#[test]
fn category_placement_rejects_cycles_and_excessive_depth() {
    let mut categories = vec![category(1, None)];
    for id in 2..=u64::try_from(MAX_CATEGORY_DEPTH).expect("depth fits") {
        categories.push(category(id, Some(id - 1)));
    }

    let deepest = u64::try_from(MAX_CATEGORY_DEPTH).expect("depth fits");
    let level_before_deepest = deepest - 1;
    // A child of the deepest allowed level would exceed the cap.
    assert!(validate_category_placement(&categories, 0, Some(deepest)).is_err());
    // A child of the level before it is still allowed.
    assert!(validate_category_placement(&categories, 0, Some(level_before_deepest)).is_ok());

    // Moving a root under its own descendant is a cycle.
    assert!(validate_category_placement(&categories, 1, Some(deepest)).is_err());
    // Self-parenting is rejected for an existing category.
    assert!(validate_category_placement(&categories, 2, Some(2)).is_err());

    let mut descendants = descendant_category_ids(&categories, 1);
    descendants.sort_unstable();
    assert_eq!(
        (2..=u64::try_from(MAX_CATEGORY_DEPTH).expect("depth fits")).collect::<Vec<_>>(),
        descendants
    );
}
