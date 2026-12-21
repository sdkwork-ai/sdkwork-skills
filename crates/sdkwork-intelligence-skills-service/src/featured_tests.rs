use crate::featured::{FeaturedShelfMemberCommand, UpsertFeaturedShelfCommand};
use crate::in_memory::InMemorySkillsRepository;
use crate::{SkillsService, SkillsServiceError};

fn member(item_key: &str, sort_order: i32) -> FeaturedShelfMemberCommand {
    FeaturedShelfMemberCommand {
        item_key: item_key.to_string(),
        sort_order,
        install_with_collection: true,
        display_name: None,
        display_description: None,
    }
}

fn command(kind: &str, members: Vec<FeaturedShelfMemberCommand>) -> UpsertFeaturedShelfCommand {
    UpsertFeaturedShelfCommand {
        scope: "skill".to_string(),
        shelf_code: "editor-picks".to_string(),
        kind: kind.to_string(),
        title: "Editor picks".to_string(),
        description: Some("Curated by the operator".to_string()),
        title_locales: serde_json::json!({ "zh-CN": "编辑精选" }),
        description_locales: serde_json::json!({ "zh-CN": "运营精选" }),
        artwork_url: None,
        sort_order: 10,
        visibility: Some("organization".to_string()),
        allowed_role_codes: vec![
            "org_operations".to_string(),
            " Org_Admin ".to_string(),
            "org_admin".to_string(),
        ],
        members,
    }
}

fn service() -> SkillsService<InMemorySkillsRepository> {
    SkillsService::new(InMemorySkillsRepository::new())
}

#[tokio::test]
async fn item_shelf_requires_exactly_one_member() {
    let service = service();

    let empty = service
        .upsert_featured_shelf(7, 0, 1, &command("item", Vec::new()))
        .await;
    assert!(matches!(
        empty,
        Err(SkillsServiceError::InvalidArgument(message))
            if message == "an item shelf holds exactly one member"
    ));

    let two = service
        .upsert_featured_shelf(
            7,
            0,
            1,
            &command("item", vec![member("alpha", 10), member("beta", 20)]),
        )
        .await;
    assert!(matches!(
        two,
        Err(SkillsServiceError::InvalidArgument(message))
            if message == "an item shelf holds exactly one member"
    ));

    let one = service
        .upsert_featured_shelf(7, 0, 1, &command("item", vec![member("alpha", 10)]))
        .await
        .expect("an item shelf with one member is accepted");
    assert_eq!(one.shelf.items.len(), 1);
    assert_eq!(one.shelf.items[0].item_key, "alpha");
}

#[tokio::test]
async fn collection_keeps_member_order_and_override_copy() {
    let service = service();
    let mut second = member("beta", 20);
    second.display_name = Some("Beta on this shelf".to_string());
    second.display_description = Some("The beta summary".to_string());
    second.install_with_collection = false;
    let mut first = member("alpha", 10);
    first.display_name = Some("Alpha on this shelf".to_string());
    let third = member("gamma", 30);

    service
        .upsert_featured_shelf(
            7,
            0,
            1,
            &command("collection", vec![third, first.clone(), second.clone()]),
        )
        .await
        .expect("a collection is accepted");

    let shelves = service
        .list_featured_shelves(7, 0, "skill")
        .await
        .expect("read the shelves");
    assert_eq!(shelves.len(), 1);
    let items = &shelves[0].items;
    assert_eq!(
        items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        ["alpha", "beta", "gamma"]
    );
    assert_eq!(
        items[0].display_name.as_deref(),
        Some("Alpha on this shelf")
    );
    assert_eq!(items[1].display_name.as_deref(), Some("Beta on this shelf"));
    assert_eq!(
        items[1].display_description.as_deref(),
        Some("The beta summary")
    );
    assert!(!items[1].install_with_collection);
    assert!(items[2].install_with_collection);
}

#[tokio::test]
async fn repeated_put_replaces_the_member_set_idempotently() {
    let service = service();
    let first = service
        .upsert_featured_shelf(
            7,
            0,
            1,
            &command("collection", vec![member("alpha", 10), member("beta", 20)]),
        )
        .await
        .expect("first put");
    let replacement = service
        .upsert_featured_shelf(
            7,
            0,
            1,
            &command("collection", vec![member("beta", 10), member("gamma", 20)]),
        )
        .await
        .expect("replacement put");

    assert_eq!(replacement.shelf.id, first.shelf.id);
    assert_eq!(replacement.shelf.uuid, first.shelf.uuid);
    assert_eq!(
        replacement
            .shelf
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        ["beta", "gamma"]
    );

    let shelves = service
        .list_featured_shelves_admin(7, 0, "skill")
        .await
        .expect("read the shelves");
    assert_eq!(shelves.len(), 1, "a repeated put never duplicates a shelf");
    assert_eq!(
        shelves[0]
            .shelf
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        ["beta", "gamma"]
    );
}

#[tokio::test]
async fn delete_removes_the_shelf_and_its_members() {
    let service = service();
    service
        .upsert_featured_shelf(
            7,
            0,
            1,
            &command("collection", vec![member("alpha", 10), member("beta", 20)]),
        )
        .await
        .expect("seed one shelf");

    service
        .delete_featured_shelf(7, 0, "skill", "editor-picks")
        .await
        .expect("delete the shelf");
    assert!(service
        .list_featured_shelves(7, 0, "skill")
        .await
        .expect("read after delete")
        .is_empty());

    // A delete is idempotent: the shelf is already gone.
    service
        .delete_featured_shelf(7, 0, "skill", "editor-picks")
        .await
        .expect("deleting a missing shelf is not an error");
}

#[tokio::test]
async fn admin_record_exposes_normalized_visibility_and_roles() {
    let service = service();
    let record = service
        .upsert_featured_shelf(7, 0, 1, &command("item", vec![member("alpha", 10)]))
        .await
        .expect("store one shelf");
    assert_eq!(record.visibility, "organization");
    assert_eq!(
        record.allowed_role_codes,
        ["org_admin".to_string(), "org_operations".to_string()]
    );
}

#[tokio::test]
async fn invalid_scope_title_and_duplicate_members_are_rejected() {
    let service = service();

    let mut wrong_scope = command("item", vec![member("alpha", 10)]);
    wrong_scope.scope = "widget".to_string();
    assert!(matches!(
        service.upsert_featured_shelf(7, 0, 1, &wrong_scope).await,
        Err(SkillsServiceError::InvalidArgument(_))
    ));

    let mut untitled = command("item", vec![member("alpha", 10)]);
    untitled.title = "   ".to_string();
    assert!(matches!(
        service.upsert_featured_shelf(7, 0, 1, &untitled).await,
        Err(SkillsServiceError::InvalidArgument(_))
    ));

    let duplicate = command("collection", vec![member("alpha", 10), member("alpha", 20)]);
    assert!(matches!(
        service.upsert_featured_shelf(7, 0, 1, &duplicate).await,
        Err(SkillsServiceError::InvalidArgument(message))
            if message == "duplicate featured member: alpha"
    ));
}

#[tokio::test]
async fn list_rejects_an_unknown_scope() {
    let service = service();
    assert!(matches!(
        service.list_featured_shelves(7, 0, "widget").await,
        Err(SkillsServiceError::InvalidArgument(_))
    ));
    assert!(matches!(
        service.list_featured_shelves_admin(7, 0, "widget").await,
        Err(SkillsServiceError::InvalidArgument(_))
    ));
}
