use sdkwork_routes_skills_common::SkillPackageSummaryQuery;
use sdkwork_skills_contract::SkillLifecycleStatus;
use serde_json::json;

#[test]
fn summary_query_carries_only_the_catalog_filters() {
    let query: SkillPackageSummaryQuery = serde_json::from_value(json!({
        "q": " code ",
        "category_code": "CODING",
        "role_codes": "Org_Admin,ORG_AUDITOR",
        "lifecycle_status": "DISABLED",
        "page": 2,
        "page_size": 1,
    }))
    .expect("deserialize the summary query");

    assert_eq!(query.search_keyword(), Some("code"));
    assert_eq!(query.catalog_filter().category_code(), Some("coding"));
    assert_eq!(
        query.catalog_filter().role_codes(),
        ["org_admin".to_string(), "org_auditor".to_string()].as_slice()
    );
    assert_eq!(
        query.lifecycle_status_filter().expect("disabled"),
        Some(SkillLifecycleStatus::Disabled)
    );
}

#[test]
fn summary_query_rejects_non_listable_lifecycle_statuses() {
    for raw in ["deleted", "bogus"] {
        let query: SkillPackageSummaryQuery = serde_json::from_value(json!({
            "lifecycle_status": raw,
        }))
        .expect("deserialize the summary query");
        assert!(
            query.lifecycle_status_filter().is_err(),
            "summary must reject {raw}"
        );
    }
}

#[test]
fn summary_query_defaults_to_the_unfiltered_catalog() {
    let query: SkillPackageSummaryQuery =
        serde_json::from_value(json!({})).expect("deserialize an empty summary query");

    assert_eq!(query.search_keyword(), None);
    assert!(query.catalog_filter().is_all_data());
    assert_eq!(query.lifecycle_status_filter().expect("omitted"), None);
}
