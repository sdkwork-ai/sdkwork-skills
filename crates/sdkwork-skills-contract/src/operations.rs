pub const OP_LIST_SKILLS: &str = "marketplace.list";
/// Read-only public-market catalog: the tenant-global (`organization_id = 0`)
/// tier of the verified tenant plus the platform-global (`tenant_id = 0`)
/// tier, declared as a base-data fallback under `API_SPEC.md` section 10.4.2
/// so an `ORGANIZATION` login can browse the public market without widening
/// its own organization scope.
pub const OP_LIST_PUBLIC_SKILLS: &str = "marketplace.public.list";
/// Clones one public-market package (and its artifacts) into the caller's
/// organization as a new organization-owned package.
pub const OP_IMPORT_PUBLIC_SKILL: &str = "marketplace.public.import";
pub const OP_GET_SKILL: &str = "marketplace.retrieve";
pub const OP_LIST_SKILL_PACKAGES: &str = "skillPackages.list";
/// Tenant-and-organization scoped aggregate of the backend-admin package
/// catalog under the same filters as `skillPackages.list`.
pub const OP_RETRIEVE_SKILL_PACKAGES_SUMMARY: &str = "skillPackages.summary.retrieve";
pub const OP_GET_SKILL_PACKAGE: &str = "skillPackages.retrieve";
pub const OP_LIST_OWNED_SKILL_PACKAGES: &str = "skillPackages.owned.list";
pub const OP_CREATE_SKILL_PACKAGE: &str = "skillPackages.create";
pub const OP_UPDATE_SKILL_PACKAGE: &str = "skillPackages.update";
pub const OP_DELETE_SKILL_PACKAGE: &str = "skillPackages.delete";
pub const OP_SET_SKILL_PACKAGES_STATUS: &str = "skillPackages.bulkStatus";
pub const OP_SET_SKILL_CATEGORIES_STATUS: &str = "skillCategories.bulkStatus";
pub const OP_LIST_CATEGORIES: &str = "skillCategories.list";
pub const OP_GET_CATEGORY: &str = "skillCategories.retrieve";
pub const OP_CREATE_CATEGORY: &str = "skillCategories.create";
pub const OP_UPDATE_CATEGORY: &str = "skillCategories.update";
pub const OP_DELETE_CATEGORY: &str = "skillCategories.delete";
pub const OP_MOVE_CATEGORY: &str = "skillCategories.move";
pub const OP_LIST_ARTIFACTS: &str = "skillPackages.artifacts.list";
pub const OP_CREATE_ARTIFACT: &str = "skillPackages.artifacts.create";
pub const OP_UPDATE_ARTIFACT: &str = "skillPackages.artifacts.update";
/// One-shot upload of a skill package ZIP archive.
pub const OP_UPLOAD_SKILL_PACKAGE: &str = "skillPackages.upload";
/// Store-only ZIP archive upload for the Backend API admin form; the returned
/// descriptor is attached to a package created separately.
pub const OP_UPLOAD_SKILL_ARCHIVE: &str = "skillPackages.uploadArchive";
/// Raw download of an artifact archive uploaded through the App API.
pub const OP_DOWNLOAD_ARTIFACT: &str = "skillArtifactContent.retrieve";
/// Raw download of an uploaded artifact archive from the Backend API admin surface.
pub const OP_DOWNLOAD_ARTIFACT_ADMIN: &str = "skillPackages.artifactContent.retrieve";
pub const OP_LIST_CAPABILITIES: &str = "skillCapabilities.list";
pub const OP_GET_CAPABILITY: &str = "skillCapabilities.retrieve";
pub const OP_CREATE_CAPABILITY: &str = "skillCapabilities.create";
pub const OP_UPDATE_CAPABILITY: &str = "skillCapabilities.update";
pub const OP_CREATE_INSTALLATION: &str = "skillPackages.installations.create";
pub const OP_UPDATE_INSTALLATION: &str = "skillInstallations.update";
pub const OP_LIST_INSTALLATIONS: &str = "skillInstallations.list";
pub const OP_GET_VISIBILITY_POLICY: &str = "visibilityPolicy.retrieve";
pub const OP_UPDATE_VISIBILITY_POLICY: &str = "visibilityPolicy.update";

/// Curated shelves of one catalog scope.
pub const OP_LIST_FEATURED_SHELVES: &str = "featuredShelves.list";
/// Place or replace one curated shelf and its whole member set.
pub const OP_UPSERT_FEATURED_SHELF: &str = "featuredShelves.update";
/// Remove one curated shelf and its members.
pub const OP_DELETE_FEATURED_SHELF: &str = "featuredShelves.delete";
/// Read-only public-market skill category listing (tenant-global tiers).
pub const OP_LIST_PUBLIC_CATEGORIES: &str = "skillCategories.public.list";
/// Clones one public-market skill category into the caller's organization.
pub const OP_IMPORT_PUBLIC_CATEGORY: &str = "skillCategories.public.import";
/// Backend-maintained industry category template catalog.
pub const OP_RETRIEVE_CATEGORY_TEMPLATES: &str = "skillCategories.templates.retrieve";
/// Initializes one industry category template into the caller's login scope.
pub const OP_APPLY_CATEGORY_TEMPLATE: &str = "skillCategories.templates.apply";
/// Backend-maintained industry data template catalog.
pub const OP_RETRIEVE_DATA_TEMPLATES: &str = "skillPackages.templates.retrieve";
/// Initializes one industry data template into the caller's login scope after
/// the matching category template exists.
pub const OP_APPLY_DATA_TEMPLATE: &str = "skillPackages.templates.apply";
/// Read-only public-market featured shelf listing (tenant-global tier).
pub const OP_LIST_PUBLIC_FEATURED_SHELVES: &str = "featuredShelves.public.list";
/// Clones one public-market featured shelf into the caller's organization.
pub const OP_IMPORT_PUBLIC_FEATURED_SHELF: &str = "featuredShelves.public.import";
/// Publishes one organization-owned package into the verified tenant's shared
/// public-market bucket (`organization_id = 0`).
pub const OP_PUBLISH_PUBLIC_SKILL: &str = "marketplace.public.publish";
/// Withdraws one organization package's public-market clone.
pub const OP_UNPUBLISH_PUBLIC_SKILL: &str = "marketplace.public.unpublish";
/// Lists the caller organization's active public-market publications.
pub const OP_LIST_PUBLIC_SKILL_PUBLICATIONS: &str = "marketplace.public.publications.list";
