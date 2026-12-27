-- Skills curation seed: the shelves a fresh deployment shows.
--
-- Same model as the plugins catalog (migrations/postgres/0002_skills_featured_
-- curation): a shelf is a single placement or a collection, and members are
-- package keys the catalog resolves. Installing the collection adds every member
-- whose `install_with_collection` is true.
--
-- Idempotent: the insert targets each shelf's natural key, so re-running the seed
-- never duplicates a shelf or a member, and an operator's edits survive.

INSERT INTO skills_featured_shelf (
    id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, description,
    title_locales_json, description_locales_json, sort_order, visibility,
    allowed_role_codes_json, attributes_json, lifecycle_status
)
VALUES
    (
        9210000000001, 'featured.skills.video-starter', 100001, 0, 'video-starter', 'skill', 'collection',
        '短视频创作三件套',
        '从分镜到成片：三个高频视频技能一次装齐。',
        '{"zh-CN":"短视频创作三件套","en-US":"Short-video starter set"}'::jsonb,
        '{"zh-CN":"从分镜到成片：三个高频视频技能一次装齐。","en-US":"From storyboard to finished cut: three everyday video skills in one pass."}'::jsonb,
        10, 'public', '[]'::jsonb, '{"surface":"marketplace"}'::jsonb, 1
    ),
    (
        9210000000002, 'featured.skills.pop-ad', 100001, 0, 'pop-ad', 'skill', 'item',
        '波普视觉广告导演',
        '高频闪切、节奏明确的快消品短视频分镜。',
        '{"zh-CN":"波普视觉广告导演","en-US":"Pop-visual ad director"}'::jsonb,
        '{"zh-CN":"高频闪切、节奏明确的快消品短视频分镜。","en-US":"Fast-cut, tightly paced storyboards for consumer ads."}'::jsonb,
        20, 'public', '[]'::jsonb, '{"surface":"marketplace"}'::jsonb, 1
    )
ON CONFLICT (tenant_id, organization_id, scope, shelf_code) DO NOTHING;

INSERT INTO skills_featured_shelf_item (
    id, uuid, tenant_id, featured_id, item_key, sort_order, install_with_collection,
    display_name, display_description, lifecycle_status
)
VALUES
    (9211000000001, 'featured.skills.video-starter.1', 100001, 9210000000001, 'agents-storyboard', 10, TRUE,
     '叙事短片导演分镜', '从创意到镜头表，生成可执行的短片分镜方案。', 1),
    (9211000000002, 'featured.skills.video-starter.2', 100001, 9210000000001, 'agents-image-to-film', 20, TRUE,
     '一图成片导演', '基于参考图片生成电影短片与品牌视频方案。', 1),
    (9211000000003, 'featured.skills.video-starter.3', 100001, 9210000000001, 'agents-series-images', 30, TRUE,
     '系列套图生成', '把参考图和品牌资料抽象为稳定的系列视觉规则。', 1),
    (9211000000004, 'featured.skills.pop-ad.1', 100001, 9210000000002, 'agents-pop-ad', 10, TRUE,
     '波普视觉广告导演', '输出高频闪切、节奏明确的快消品短视频分镜。', 1)
ON CONFLICT (featured_id, item_key) DO NOTHING;
