//! 側欄的釘選、自訂群組與最近開啟的測試。

use rusqlite::{params, Connection};
use theranotes_lib::sidebar::{
    arrange_blocks, clear_recent, create_group, delete_group, forget_case, load, placement_of,
    record_recent, rename_group, reorder_groups, restore_spot, set_case_groups,
    set_group_collapsed, set_pinned, spot_of, BlockCases, SidebarError, RECENT_MAX,
};

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    theranotes_lib::migrations::run_migrations(&conn).unwrap();
    conn
}

fn add_case(conn: &Connection, client_id: &str) -> i64 {
    conn.execute(
        "INSERT INTO cases (client_id, name, gender, birth_date, identifier_no, case_status)
         VALUES (?1, ?1, '女', '1990-01-01', ?1, '晤談中')",
        params![client_id],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn ids(cases: &[theranotes_lib::sidebar::SidebarCase]) -> Vec<i64> {
    cases.iter().map(|item| item.id).collect()
}

#[test]
fn a_new_database_has_an_empty_sidebar() {
    let conn = db();
    add_case(&conn, "T001");
    let data = load(&conn).unwrap();
    assert!(data.pinned.is_empty());
    assert!(data.groups.is_empty());
    assert!(data.recent.is_empty());
}

#[test]
fn pinned_cases_keep_the_order_they_were_pinned_in() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    let c = add_case(&conn, "T003");
    set_pinned(&conn, c, true).unwrap();
    set_pinned(&conn, a, true).unwrap();
    // 再釘一次不會改變順序
    set_pinned(&conn, c, true).unwrap();
    assert_eq!(ids(&load(&conn).unwrap().pinned), vec![c, a]);
    assert!(placement_of(&conn, a).unwrap().pinned);
    assert!(!placement_of(&conn, b).unwrap().pinned);

    set_pinned(&conn, c, false).unwrap();
    set_pinned(&conn, b, true).unwrap();
    assert_eq!(ids(&load(&conn).unwrap().pinned), vec![a, b]);
}

#[test]
fn pinning_a_missing_case_is_reported() {
    let conn = db();
    assert!(matches!(
        set_pinned(&conn, 99, true),
        Err(SidebarError::NotFound)
    ));
    assert!(matches!(
        placement_of(&conn, 99),
        Err(SidebarError::NotFound)
    ));
}

#[test]
fn group_names_are_trimmed_and_checked() {
    let conn = db();
    let id = create_group(&conn, "  週六個案 ").unwrap();
    assert_eq!(load(&conn).unwrap().groups[0].name, "週六個案");

    assert!(matches!(
        create_group(&conn, "   "),
        Err(SidebarError::NameEmpty)
    ));
    assert!(matches!(
        create_group(&conn, "週六個案"),
        Err(SidebarError::NameTaken)
    ));
    assert!(matches!(
        create_group(&conn, &"長".repeat(31)),
        Err(SidebarError::NameTooLong)
    ));
    assert!(create_group(&conn, &"長".repeat(30)).is_ok());

    // 改成自己原本的名稱可以，改成別的群組的名稱不行
    rename_group(&conn, id, "週六個案").unwrap();
    let other = create_group(&conn, "督導討論").unwrap();
    assert!(matches!(
        rename_group(&conn, other, "週六個案"),
        Err(SidebarError::NameTaken)
    ));
    rename_group(&conn, other, "督導").unwrap();
    assert!(matches!(
        rename_group(&conn, 999, "不存在"),
        Err(SidebarError::NotFound)
    ));
    assert_eq!(SidebarError::NameTaken.code(), "GROUP_NAME_TAKEN");
}

#[test]
fn groups_can_be_reordered_and_collapsed() {
    let conn = db();
    let a = create_group(&conn, "甲").unwrap();
    let b = create_group(&conn, "乙").unwrap();
    let c = create_group(&conn, "丙").unwrap();
    let order = |conn: &Connection| -> Vec<i64> {
        load(conn).unwrap().groups.iter().map(|g| g.id).collect()
    };
    assert_eq!(order(&conn), vec![a, b, c]);

    // 沒列到的群組排在後面；不存在與重複的編號略過
    reorder_groups(&conn, &[c, 999, c, a]).unwrap();
    assert_eq!(order(&conn), vec![c, a, b]);

    set_group_collapsed(&conn, a, true).unwrap();
    let groups = load(&conn).unwrap().groups;
    assert!(groups.iter().find(|g| g.id == a).unwrap().is_collapsed);
    assert!(!groups.iter().find(|g| g.id == b).unwrap().is_collapsed);
}

#[test]
fn a_case_can_belong_to_several_groups() {
    let conn = db();
    let x = add_case(&conn, "T001");
    let y = add_case(&conn, "T002");
    let a = create_group(&conn, "甲").unwrap();
    let b = create_group(&conn, "乙").unwrap();

    set_case_groups(&conn, x, &[a, b, 999]).unwrap();
    set_case_groups(&conn, y, &[a]).unwrap();
    assert_eq!(placement_of(&conn, x).unwrap().group_ids, vec![a, b]);
    let data = load(&conn).unwrap();
    assert_eq!(ids(&data.groups[0].members), vec![x, y]);
    assert_eq!(ids(&data.groups[1].members), vec![x]);

    // 重新設定時，沒列到的群組會移出
    set_case_groups(&conn, x, &[b]).unwrap();
    let data = load(&conn).unwrap();
    assert_eq!(ids(&data.groups[0].members), vec![y]);
    assert_eq!(ids(&data.groups[1].members), vec![x]);

    assert!(matches!(
        set_case_groups(&conn, 99, &[a]),
        Err(SidebarError::NotFound)
    ));
}

#[test]
fn deleting_a_group_keeps_its_cases() {
    let conn = db();
    let x = add_case(&conn, "T001");
    let a = create_group(&conn, "甲").unwrap();
    set_case_groups(&conn, x, &[a]).unwrap();

    delete_group(&conn, a).unwrap();
    assert!(load(&conn).unwrap().groups.is_empty());
    assert!(placement_of(&conn, x).unwrap().group_ids.is_empty());
    let left: i64 = conn
        .query_row("SELECT COUNT(*) FROM case_group_members", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(left, 0);
    let cases: i64 = conn
        .query_row("SELECT COUNT(*) FROM cases", [], |row| row.get(0))
        .unwrap();
    assert_eq!(cases, 1);
}

/// 最近開啟以毫秒排先後；測試裡連續開啟要隔一點時間，才不會落在同一毫秒。
fn open(conn: &Connection, case_id: i64) -> Result<(), SidebarError> {
    std::thread::sleep(std::time::Duration::from_millis(3));
    record_recent(conn, case_id)
}

#[test]
fn recent_cases_are_newest_first_without_repeats() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    open(&conn, a).unwrap();
    open(&conn, b).unwrap();
    open(&conn, a).unwrap();
    assert_eq!(ids(&load(&conn).unwrap().recent), vec![a, b]);

    assert!(matches!(
        record_recent(&conn, 99),
        Err(SidebarError::NotFound)
    ));

    clear_recent(&conn).unwrap();
    assert!(load(&conn).unwrap().recent.is_empty());
}

#[test]
fn recent_cases_are_capped() {
    let conn = db();
    let mut all = Vec::new();
    for index in 0..(RECENT_MAX + 3) {
        let id = add_case(&conn, &format!("T{index:03}"));
        open(&conn, id).unwrap();
        all.push(id);
    }
    let recent = ids(&load(&conn).unwrap().recent);
    assert_eq!(recent.len(), RECENT_MAX);
    assert_eq!(recent[0], *all.last().unwrap());
}

#[test]
fn a_deleted_case_leaves_no_trace_in_the_sidebar() {
    let conn = db();
    let x = add_case(&conn, "T001");
    let y = add_case(&conn, "T002");
    let a = create_group(&conn, "甲").unwrap();
    set_case_groups(&conn, x, &[a]).unwrap();
    set_case_groups(&conn, y, &[a]).unwrap();
    set_pinned(&conn, x, true).unwrap();
    open(&conn, x).unwrap();
    open(&conn, y).unwrap();

    // 刪除個案的指令會先呼叫 forget_case，再刪除個案
    forget_case(&conn, x).unwrap();
    conn.execute("DELETE FROM cases WHERE id = ?1", params![x])
        .unwrap();

    let data = load(&conn).unwrap();
    assert!(data.pinned.is_empty());
    assert_eq!(ids(&data.groups[0].members), vec![y]);
    assert_eq!(ids(&data.recent), vec![y]);
}

#[test]
fn clearing_recent_cases_keeps_pins_and_groups() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let group = create_group(&conn, "甲").unwrap();
    set_case_groups(&conn, a, &[group]).unwrap();
    set_pinned(&conn, a, true).unwrap();
    open(&conn, a).unwrap();

    clear_recent(&conn).unwrap();

    let data = load(&conn).unwrap();
    assert!(data.recent.is_empty());
    assert_eq!(ids(&data.pinned), vec![a]);
    assert_eq!(ids(&data.groups[0].members), vec![a]);
}

#[test]
fn undoing_puts_a_case_back_where_it_was() {
    let mut conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    let c = add_case(&conn, "T003");
    for id in [a, b, c] {
        set_pinned(&conn, id, true).unwrap();
    }
    let kept = create_group(&conn, "週六個案").unwrap();
    let gone = create_group(&conn, "督導討論").unwrap();
    for id in [a, b, c] {
        set_case_groups(&conn, id, &[kept, gone]).unwrap();
    }

    // 取消釘選並移出群組，復原後回到原本的位置，不是排到最後
    let spot = spot_of(&conn, b).unwrap();
    set_pinned(&conn, b, false).unwrap();
    set_case_groups(&conn, b, &[]).unwrap();
    // 期間刪除的群組不會因為復原而出現
    delete_group(&conn, gone).unwrap();
    restore_spot(&mut conn, b, &spot).unwrap();

    let data = load(&conn).unwrap();
    assert_eq!(ids(&data.pinned), vec![a, b, c]);
    assert_eq!(data.groups.len(), 1);
    assert_eq!(ids(&data.groups[0].members), vec![a, b, c]);
    assert_eq!(placement_of(&conn, b).unwrap().group_ids, vec![kept]);
}

#[test]
fn undoing_on_a_deleted_case_is_reported() {
    let mut conn = db();
    let a = add_case(&conn, "T001");
    let spot = spot_of(&conn, a).unwrap();
    conn.execute("DELETE FROM cases WHERE id = ?1", params![a])
        .unwrap();
    assert!(matches!(
        restore_spot(&mut conn, a, &spot),
        Err(SidebarError::NotFound)
    ));
    assert!(matches!(spot_of(&conn, a), Err(SidebarError::NotFound)));
}

fn block(group_id: Option<i64>, case_ids: &[i64]) -> BlockCases {
    BlockCases {
        group_id,
        case_ids: case_ids.to_vec(),
    }
}

#[test]
fn dragging_between_blocks_can_be_undone_exactly() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    let c = add_case(&conn, "T003");
    let first = create_group(&conn, "週六個案").unwrap();
    let second = create_group(&conn, "督導討論").unwrap();
    for case_id in [a, b, c] {
        set_case_groups(&conn, case_id, &[first]).unwrap();
        set_pinned(&conn, case_id, true).unwrap();
    }
    let before = load(&conn).unwrap();

    // b 從第一個群組拖到第二個，釘選改成 c、a，b 移出
    let previous = arrange_blocks(
        &conn,
        &[
            block(Some(first), &[a, c]),
            block(Some(second), &[b]),
            block(None, &[c, a]),
        ],
    )
    .unwrap();
    let after = load(&conn).unwrap();
    assert_eq!(ids(&after.groups[0].members), vec![a, c]);
    assert_eq!(ids(&after.groups[1].members), vec![b]);
    assert_eq!(ids(&after.pinned), vec![c, a]);

    arrange_blocks(&conn, &previous).unwrap();
    assert_eq!(load(&conn).unwrap(), before);
}

#[test]
fn arranging_leaves_other_blocks_and_missing_items_alone() {
    let conn = db();
    let a = add_case(&conn, "T001");
    let b = add_case(&conn, "T002");
    let first = create_group(&conn, "週六個案").unwrap();
    set_case_groups(&conn, a, &[first]).unwrap();
    set_pinned(&conn, b, true).unwrap();

    // 不存在的個案、重複的編號與已刪除的群組都略過
    arrange_blocks(
        &conn,
        &[block(Some(first), &[99, b, b, a]), block(Some(77), &[a])],
    )
    .unwrap();
    let data = load(&conn).unwrap();
    assert_eq!(ids(&data.groups[0].members), vec![b, a]);
    assert_eq!(ids(&data.pinned), vec![b]);
    assert_eq!(placement_of(&conn, a).unwrap().group_ids, vec![first]);
}
