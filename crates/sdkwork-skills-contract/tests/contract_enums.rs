use sdkwork_skills_contract::{SkillInvocationKind, SkillPackageSummary};

#[test]
fn skill_invocation_kind_roundtrip() {
    for value in [
        "local-workflow",
        "process-adapter",
        "mcp-tool",
        "kernel-provider",
    ] {
        let parsed = SkillInvocationKind::parse(value).expect("known kind");
        assert_eq!(parsed.as_str(), value);
    }
}

#[test]
fn skill_package_summary_counts_cross_the_wire_as_int64_strings() {
    let summary = SkillPackageSummary {
        total: i64::MAX,
        active: 9_007_199_254_740_993,
        disabled: 0,
        featured: 2,
    };

    let value = serde_json::to_value(summary).expect("serialize skill package summary");
    let object = value.as_object().expect("summary is a JSON object");
    assert_eq!(object.len(), 4, "summary has exactly the four count fields");
    let max = i64::MAX.to_string();
    assert_eq!(
        object.get("total").and_then(serde_json::Value::as_str),
        Some(max.as_str())
    );
    assert_eq!(
        object.get("active").and_then(serde_json::Value::as_str),
        Some("9007199254740993")
    );
    assert_eq!(
        object.get("disabled").and_then(serde_json::Value::as_str),
        Some("0")
    );
    assert_eq!(
        object.get("featured").and_then(serde_json::Value::as_str),
        Some("2")
    );

    let parsed: SkillPackageSummary =
        serde_json::from_value(value).expect("deserialize int64-string summary");
    assert_eq!(parsed, summary);
}
