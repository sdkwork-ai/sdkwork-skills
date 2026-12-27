pub const SKILLS: &str = "/app/v3/api/skills";
pub const SKILL: &str = "/app/v3/api/skills/{skillKey}";
/// Curated skill shelves for the authenticated consumer, addressed by scope
/// (fixed to `skill`) plus the standard list window.
pub const SKILL_FEATURED_SHELVES: &str = "/app/v3/api/skills/featured_shelves";
pub const SKILL_PACKAGES: &str = "/app/v3/api/skill_packages";
pub const SKILL_PACKAGES_OWNED: &str = "/app/v3/api/skill_packages/owned";
/// One-shot ZIP upload that creates a package and its published artifact.
pub const SKILL_PACKAGE_UPLOAD: &str = "/app/v3/api/skill_packages/upload";
pub const SKILL_PACKAGE: &str = "/app/v3/api/skill_packages/{packageId}";
pub const PACKAGE_ARTIFACTS: &str = "/app/v3/api/skill_packages/{packageId}/artifacts";
/// Raw bytes of the archive stored for one uploaded artifact.
pub const ARTIFACT_DOWNLOAD: &str =
    "/app/v3/api/skill_packages/{packageId}/artifacts/{artifactId}/download";
pub const SKILL_CATEGORIES: &str = "/app/v3/api/skill_categories";
pub const PACKAGE_INSTALLATIONS: &str = "/app/v3/api/skill_packages/{packageId}/installations";
pub const SKILL_INSTALLATIONS: &str = "/app/v3/api/skill_installations";
pub const SKILL_INSTALLATION: &str = "/app/v3/api/skill_installations/{installationId}";
