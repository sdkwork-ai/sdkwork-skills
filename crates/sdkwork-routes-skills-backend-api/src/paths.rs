pub const SKILLS: &str = "/backend/v3/api/skills";
pub const PUBLIC_SKILLS: &str = "/backend/v3/api/skills/public";
pub const PUBLIC_SKILL_IMPORT: &str = "/backend/v3/api/skills/public/{packageId}/import";
pub const SKILL_PACKAGES: &str = "/backend/v3/api/skill_packages";
pub const SKILL_PACKAGES_SUMMARY: &str = "/backend/v3/api/skill_packages/summary";
pub const SKILL_PACKAGES_BULK_STATUS: &str = "/backend/v3/api/skill_packages/bulk_status";
pub const SKILL_PACKAGES_UPLOAD_ARCHIVE: &str = "/backend/v3/api/skill_packages/upload_archive";
pub const SKILL_CATEGORIES_BULK_STATUS: &str = "/backend/v3/api/skill_categories/bulk_status";
pub const SKILL_PACKAGE: &str = "/backend/v3/api/skill_packages/{packageId}";
pub const PACKAGE_ARTIFACTS: &str = "/backend/v3/api/skill_packages/{packageId}/artifacts";
pub const SKILL_CAPABILITIES: &str = "/backend/v3/api/skill_capabilities";
pub const SKILL_CAPABILITY: &str = "/backend/v3/api/skill_capabilities/{capabilityId}";
pub const SKILL_CATEGORIES: &str = "/backend/v3/api/skill_categories";
pub const PUBLIC_SKILL_CATEGORIES: &str = "/backend/v3/api/skill_categories/public";
pub const PUBLIC_SKILL_CATEGORY_IMPORT: &str =
    "/backend/v3/api/skill_categories/public/{categoryId}/import";
pub const PUBLIC_FEATURED_SHELVES: &str = "/backend/v3/api/skills/featured_shelves/public";
pub const PUBLIC_FEATURED_SHELF_IMPORT: &str =
    "/backend/v3/api/skills/featured_shelves/public/{shelfCode}/import";
pub const SKILL_CATEGORY: &str = "/backend/v3/api/skill_categories/{categoryId}";
pub const SKILL_CATEGORY_MOVE: &str = "/backend/v3/api/skill_categories/{categoryId}/move";
pub const VISIBILITY_POLICY: &str = "/backend/v3/api/skills/visibility_policy";
pub const FEATURED_SHELVES: &str = "/backend/v3/api/skills/featured_shelves";
pub const FEATURED_SHELF: &str = "/backend/v3/api/skills/featured_shelves/{scope}/{shelfCode}";
