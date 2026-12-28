use sdkwork_skills_contract::{
    OP_APPLY_CATEGORY_TEMPLATE, OP_APPLY_DATA_TEMPLATE, OP_CREATE_ARTIFACT, OP_CREATE_CAPABILITY,
    OP_CREATE_CATEGORY,
    OP_CREATE_SKILL_PACKAGE, OP_DELETE_CATEGORY, OP_DELETE_FEATURED_SHELF, OP_DELETE_SKILL_PACKAGE,
    OP_GET_CAPABILITY, OP_GET_CATEGORY, OP_GET_SKILL_PACKAGE, OP_GET_VISIBILITY_POLICY,
    OP_IMPORT_PUBLIC_CATEGORY, OP_IMPORT_PUBLIC_FEATURED_SHELF, OP_IMPORT_PUBLIC_SKILL,
    OP_LIST_ARTIFACTS, OP_LIST_CAPABILITIES, OP_LIST_CATEGORIES, OP_RETRIEVE_CATEGORY_TEMPLATES,
    OP_LIST_FEATURED_SHELVES, OP_LIST_PUBLIC_CATEGORIES, OP_LIST_PUBLIC_FEATURED_SHELVES,
    OP_LIST_PUBLIC_SKILL_PUBLICATIONS, OP_LIST_PUBLIC_SKILLS, OP_LIST_SKILLS, OP_LIST_SKILL_PACKAGES,
    OP_MOVE_CATEGORY, OP_PUBLISH_PUBLIC_SKILL, OP_RETRIEVE_DATA_TEMPLATES,
    OP_RETRIEVE_SKILL_PACKAGES_SUMMARY,
    OP_SET_SKILL_CATEGORIES_STATUS, OP_SET_SKILL_PACKAGES_STATUS, OP_UNPUBLISH_PUBLIC_SKILL,
    OP_DOWNLOAD_ARTIFACT_ADMIN, OP_UPDATE_ARTIFACT, OP_UPDATE_CAPABILITY, OP_UPDATE_CATEGORY,
    OP_UPDATE_SKILL_PACKAGE,
    OP_UPDATE_VISIBILITY_POLICY,
    OP_UPLOAD_SKILL_ARCHIVE, OP_UPSERT_FEATURED_SHELF, PERM_ARTIFACTS_MANAGE,
    PERM_CAPABILITIES_MANAGE, PERM_CATEGORIES_MANAGE, PERM_MARKETPLACE_READ, PERM_PACKAGES_MANAGE,
};
use sdkwork_web_core::{HttpMethod, HttpRoute, HttpRouteManifest, RateLimitTier};

const fn skills_admin_route(
    method: HttpMethod,
    path: &'static str,
    operation_id: &'static str,
    permission: &'static str,
) -> HttpRoute {
    HttpRoute::dual_token(method, path, "skills", operation_id).with_required_permission(permission)
}

const fn sensitive_skills_admin_route(
    method: HttpMethod,
    path: &'static str,
    operation_id: &'static str,
    permission: &'static str,
) -> HttpRoute {
    skills_admin_route(method, path, operation_id, permission)
        .with_rate_limit_tier(RateLimitTier::AuthCritical)
}

const HTTP_ROUTES: &[HttpRoute] = &[
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skills",
        OP_LIST_SKILLS,
        PERM_MARKETPLACE_READ,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skills/public",
        OP_LIST_PUBLIC_SKILLS,
        PERM_MARKETPLACE_READ,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skills/public/{packageId}/import",
        OP_IMPORT_PUBLIC_SKILL,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skills/public/{packageId}/publish",
        OP_PUBLISH_PUBLIC_SKILL,
        PERM_PACKAGES_MANAGE,
    ),
    sensitive_skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skills/public/{packageId}/unpublish",
        OP_UNPUBLISH_PUBLIC_SKILL,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skills/public/publications",
        OP_LIST_PUBLIC_SKILL_PUBLICATIONS,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skills/visibility_policy",
        OP_GET_VISIBILITY_POLICY,
        PERM_PACKAGES_MANAGE,
    ),
    sensitive_skills_admin_route(
        HttpMethod::Put,
        "/backend/v3/api/skills/visibility_policy",
        OP_UPDATE_VISIBILITY_POLICY,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_packages",
        OP_LIST_SKILL_PACKAGES,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_packages/summary",
        OP_RETRIEVE_SKILL_PACKAGES_SUMMARY,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_packages",
        OP_CREATE_SKILL_PACKAGE,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_packages/{packageId}",
        OP_GET_SKILL_PACKAGE,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Patch,
        "/backend/v3/api/skill_packages/{packageId}",
        OP_UPDATE_SKILL_PACKAGE,
        PERM_PACKAGES_MANAGE,
    ),
    sensitive_skills_admin_route(
        HttpMethod::Delete,
        "/backend/v3/api/skill_packages/{packageId}",
        OP_DELETE_SKILL_PACKAGE,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_packages/bulk_status",
        OP_SET_SKILL_PACKAGES_STATUS,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_packages/upload_archive",
        OP_UPLOAD_SKILL_ARCHIVE,
        PERM_ARTIFACTS_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_packages/{packageId}/artifacts",
        OP_LIST_ARTIFACTS,
        PERM_ARTIFACTS_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_packages/{packageId}/artifacts",
        OP_CREATE_ARTIFACT,
        PERM_ARTIFACTS_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Patch,
        "/backend/v3/api/skill_packages/{packageId}/artifacts/{artifactId}",
        OP_UPDATE_ARTIFACT,
        PERM_ARTIFACTS_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_packages/{packageId}/artifacts/{artifactId}/download",
        OP_DOWNLOAD_ARTIFACT_ADMIN,
        PERM_ARTIFACTS_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_capabilities",
        OP_LIST_CAPABILITIES,
        PERM_CAPABILITIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_capabilities",
        OP_CREATE_CAPABILITY,
        PERM_CAPABILITIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_capabilities/{capabilityId}",
        OP_GET_CAPABILITY,
        PERM_CAPABILITIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Patch,
        "/backend/v3/api/skill_capabilities/{capabilityId}",
        OP_UPDATE_CAPABILITY,
        PERM_CAPABILITIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_categories",
        OP_LIST_CATEGORIES,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_categories/public",
        OP_LIST_PUBLIC_CATEGORIES,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_categories/public/{categoryId}/import",
        OP_IMPORT_PUBLIC_CATEGORY,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_categories/templates",
        OP_RETRIEVE_CATEGORY_TEMPLATES,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_categories/templates/{templateCode}/apply",
        OP_APPLY_CATEGORY_TEMPLATE,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_packages/templates",
        OP_RETRIEVE_DATA_TEMPLATES,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_packages/templates/{templateCode}/apply",
        OP_APPLY_DATA_TEMPLATE,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_categories",
        OP_CREATE_CATEGORY,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skill_categories/{categoryId}",
        OP_GET_CATEGORY,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Patch,
        "/backend/v3/api/skill_categories/{categoryId}",
        OP_UPDATE_CATEGORY,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Delete,
        "/backend/v3/api/skill_categories/{categoryId}",
        OP_DELETE_CATEGORY,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_categories/{categoryId}/move",
        OP_MOVE_CATEGORY,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skill_categories/bulk_status",
        OP_SET_SKILL_CATEGORIES_STATUS,
        PERM_CATEGORIES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skills/featured_shelves",
        OP_LIST_FEATURED_SHELVES,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Get,
        "/backend/v3/api/skills/featured_shelves/public",
        OP_LIST_PUBLIC_FEATURED_SHELVES,
        PERM_PACKAGES_MANAGE,
    ),
    skills_admin_route(
        HttpMethod::Post,
        "/backend/v3/api/skills/featured_shelves/public/{shelfCode}/import",
        OP_IMPORT_PUBLIC_FEATURED_SHELF,
        PERM_PACKAGES_MANAGE,
    ),
    sensitive_skills_admin_route(
        HttpMethod::Put,
        "/backend/v3/api/skills/featured_shelves/{scope}/{shelfCode}",
        OP_UPSERT_FEATURED_SHELF,
        PERM_PACKAGES_MANAGE,
    ),
    sensitive_skills_admin_route(
        HttpMethod::Delete,
        "/backend/v3/api/skills/featured_shelves/{scope}/{shelfCode}",
        OP_DELETE_FEATURED_SHELF,
        PERM_PACKAGES_MANAGE,
    ),
];

pub fn backend_route_manifest() -> HttpRouteManifest {
    HttpRouteManifest::new(HTTP_ROUTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The featured-shelf admin routes belong to the skills catalog segment and
    /// keep the operation ids and permissions they already declared.
    #[test]
    fn featured_shelf_routes_keep_their_contract_under_the_skills_segment() {
        let manifest = backend_route_manifest();
        for (method, path, operation_id, permission) in [
            (
                "GET",
                "/backend/v3/api/skills/featured_shelves",
                OP_LIST_FEATURED_SHELVES,
                PERM_PACKAGES_MANAGE,
            ),
            (
                "PUT",
                "/backend/v3/api/skills/featured_shelves/skill/featured-picks",
                OP_UPSERT_FEATURED_SHELF,
                PERM_PACKAGES_MANAGE,
            ),
            (
                "DELETE",
                "/backend/v3/api/skills/featured_shelves/skill/featured-picks",
                OP_DELETE_FEATURED_SHELF,
                PERM_PACKAGES_MANAGE,
            ),
        ] {
            let route = manifest
                .match_route(method, path)
                .unwrap_or_else(|| panic!("{method} {path} must be registered"));
            assert_eq!(operation_id, route.operation_id, "{method} {path}");
            assert_eq!(
                Some(permission),
                route.required_permission,
                "{method} {path}"
            );
        }
    }

    /// Every featured-shelf route belongs to the skills segment, so no route
    /// keeps the retired catalog-wide prefix and no alias is registered.
    #[test]
    fn featured_shelf_routes_share_only_the_skills_segment() {
        let manifest = backend_route_manifest();
        let featured: Vec<_> = manifest
            .routes()
            .iter()
            .filter(|route| route.path.contains("featured_shelves"))
            .collect();
        assert_eq!(5, featured.len());
        for route in featured {
            assert!(
                route
                    .path
                    .starts_with("/backend/v3/api/skills/featured_shelves"),
                "{:?} {} is not namespaced under the skills segment",
                route.method,
                route.path
            );
        }
    }

    #[test]
    fn artifact_update_route_is_registered_with_artifact_permission() {
        let manifest = backend_route_manifest();
        let route = manifest
            .match_route(
                "PATCH",
                "/backend/v3/api/skill_packages/42/artifacts/99",
            )
            .expect("artifact update route must be registered");
        assert_eq!(OP_UPDATE_ARTIFACT, route.operation_id);
        assert_eq!(Some(PERM_ARTIFACTS_MANAGE), route.required_permission);
        assert!(manifest
            .match_route(
                "PATCH",
                "/backend/v3/api/skill_packages/{packageId}/artifacts/{artifactId}",
            )
            .is_some());
    }

    #[test]
    fn artifact_download_route_is_registered_with_artifact_permission() {
        let manifest = backend_route_manifest();
        let route = manifest
            .match_route(
                "GET",
                "/backend/v3/api/skill_packages/42/artifacts/99/download",
            )
            .expect("artifact download route must be registered");
        assert_eq!(OP_DOWNLOAD_ARTIFACT_ADMIN, route.operation_id);
        assert_eq!(Some(PERM_ARTIFACTS_MANAGE), route.required_permission);
        assert!(manifest
            .match_route(
                "GET",
                "/backend/v3/api/skill_packages/{packageId}/artifacts/{artifactId}/download",
            )
            .is_some());
    }

    /// The store-only archive upload is registered on the package collection
    /// with the artifact-manage permission, so the admin form can stage a ZIP
    /// before creating its package without widening package permissions.
    #[test]
    fn upload_archive_route_is_registered_with_artifact_permission() {
        let manifest = backend_route_manifest();
        let route = manifest
            .match_route("POST", "/backend/v3/api/skill_packages/upload_archive")
            .expect("upload_archive route must be registered");
        assert_eq!(OP_UPLOAD_SKILL_ARCHIVE, route.operation_id);
        assert_eq!(Some(PERM_ARTIFACTS_MANAGE), route.required_permission,);
        assert_eq!(
            "/backend/v3/api/skill_packages/upload_archive",
            crate::paths::SKILL_PACKAGES_UPLOAD_ARCHIVE
        );
    }

    /// The aggregate summary is a read-only package operation under the same
    /// permission and static path as the list it mirrors.
    #[test]
    fn package_summary_route_keeps_the_package_read_contract() {
        let manifest = backend_route_manifest();
        let route = manifest
            .match_route("GET", "/backend/v3/api/skill_packages/summary")
            .expect("skill package summary route must be registered");
        assert_eq!(OP_RETRIEVE_SKILL_PACKAGES_SUMMARY, route.operation_id);
        assert_eq!(Some(PERM_PACKAGES_MANAGE), route.required_permission);
        assert_eq!(
            "/backend/v3/api/skill_packages/summary",
            crate::paths::SKILL_PACKAGES_SUMMARY
        );
    }

    /// The public-market routes stay under the skills segment: listing keeps
    /// the marketplace-read permission, and importing is a package-management
    /// write that clones into the caller's organization.
    #[test]
    fn public_market_routes_keep_their_contract() {
        let manifest = backend_route_manifest();
        let list_route = manifest
            .match_route("GET", "/backend/v3/api/skills/public")
            .expect("public market list route must be registered");
        assert_eq!(OP_LIST_PUBLIC_SKILLS, list_route.operation_id);
        assert_eq!(Some(PERM_MARKETPLACE_READ), list_route.required_permission);
        assert_eq!("/backend/v3/api/skills/public", crate::paths::PUBLIC_SKILLS);

        let import_route = manifest
            .match_route("POST", "/backend/v3/api/skills/public/123/import")
            .expect("public market import route must be registered");
        assert_eq!(OP_IMPORT_PUBLIC_SKILL, import_route.operation_id);
        assert_eq!(Some(PERM_PACKAGES_MANAGE), import_route.required_permission);
        assert_eq!(
            "/backend/v3/api/skills/public/{packageId}/import",
            crate::paths::PUBLIC_SKILL_IMPORT
        );

        for (method, path, operation_id, permission) in [
            (
                "POST",
                "/backend/v3/api/skills/public/123/publish",
                OP_PUBLISH_PUBLIC_SKILL,
                PERM_PACKAGES_MANAGE,
            ),
            (
                "POST",
                "/backend/v3/api/skills/public/123/unpublish",
                OP_UNPUBLISH_PUBLIC_SKILL,
                PERM_PACKAGES_MANAGE,
            ),
            (
                "GET",
                "/backend/v3/api/skills/public/publications",
                OP_LIST_PUBLIC_SKILL_PUBLICATIONS,
                PERM_PACKAGES_MANAGE,
            ),
        ] {
            let route = manifest
                .match_route(method, path)
                .unwrap_or_else(|| panic!("{method} {path} must be registered"));
            assert_eq!(operation_id, route.operation_id, "{method} {path}");
            assert_eq!(
                Some(permission),
                route.required_permission,
                "{method} {path}"
            );
        }
        assert_eq!(
            "/backend/v3/api/skills/public/{packageId}/publish",
            crate::paths::PUBLIC_SKILL_PUBLISH
        );
        assert_eq!(
            "/backend/v3/api/skills/public/{packageId}/unpublish",
            crate::paths::PUBLIC_SKILL_UNPUBLISH
        );
        assert_eq!(
            "/backend/v3/api/skills/public/publications",
            crate::paths::PUBLIC_SKILL_PUBLICATIONS
        );

        for (method, path, operation_id, permission) in [
            (
                "GET",
                "/backend/v3/api/skill_categories/public",
                OP_LIST_PUBLIC_CATEGORIES,
                PERM_CATEGORIES_MANAGE,
            ),
            (
                "POST",
                "/backend/v3/api/skill_categories/public/77/import",
                OP_IMPORT_PUBLIC_CATEGORY,
                PERM_CATEGORIES_MANAGE,
            ),
            (
                "GET",
                "/backend/v3/api/skills/featured_shelves/public",
                OP_LIST_PUBLIC_FEATURED_SHELVES,
                PERM_PACKAGES_MANAGE,
            ),
            (
                "POST",
                "/backend/v3/api/skills/featured_shelves/public/editor-picks/import",
                OP_IMPORT_PUBLIC_FEATURED_SHELF,
                PERM_PACKAGES_MANAGE,
            ),
        ] {
            let route = manifest
                .match_route(method, path)
                .unwrap_or_else(|| panic!("{method} {path} must be registered"));
            assert_eq!(operation_id, route.operation_id, "{method} {path}");
            assert_eq!(
                Some(permission),
                route.required_permission,
                "{method} {path}"
            );
        }
    }

    /// The path constants mirror the manifest so no featured-shelf handler can
    /// fall back to the catalog-wide shared prefix.
    #[test]
    fn featured_shelf_path_constants_are_prefixed_with_the_skills_segment() {
        assert_eq!(
            "/backend/v3/api/skills/featured_shelves",
            crate::paths::FEATURED_SHELVES
        );
        assert_eq!(
            "/backend/v3/api/skills/featured_shelves/{scope}/{shelfCode}",
            crate::paths::FEATURED_SHELF
        );
    }
}
