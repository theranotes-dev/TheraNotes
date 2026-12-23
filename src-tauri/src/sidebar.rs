//! 側欄的釘選、自訂群組與最近開啟。
//!
//! - 釘選：`cases.pin_order`，`NULL` 表示未釘選，數字小的排前面。
//! - 自訂群組：`case_groups` 與 `case_group_members`。一位個案可以在多個群組裡。
//! - 最近開啟：`cases.last_opened_at`（UTC，精確到毫秒，只用來排先後），`NULL` 表示不在清單上。
//!
//! 資料庫沒有開啟外鍵，刪除群組或個案時由這裡自行清掉相關的資料列。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// 最近開啟最多記幾位（設定裡可選的顯示筆數最大是 8）
pub const RECENT_MAX: usize = 8;
/// 群組名稱最多幾個字
pub const GROUP_NAME_MAX: usize = 30;

#[derive(Debug)]
pub enum SidebarError {
    /// 群組名稱是空的
    NameEmpty,
    /// 群組名稱太長
    NameTooLong,
    /// 已有同名的群組
    NameTaken,
    /// 找不到這個群組或個案
    NotFound,
    Db(rusqlite::Error),
}

impl SidebarError {
    /// 給前端對應文字用的代碼
    pub fn code(&self) -> String {
        match self {
            SidebarError::NameEmpty => "GROUP_NAME_EMPTY".into(),
            SidebarError::NameTooLong => "GROUP_NAME_TOO_LONG".into(),
            SidebarError::NameTaken => "GROUP_NAME_TAKEN".into(),
            SidebarError::NotFound => "SIDEBAR_NOT_FOUND".into(),
            SidebarError::Db(error) => error.to_string(),
        }
    }
}

impl From<rusqlite::Error> for SidebarError {
    fn from(error: rusqlite::Error) -> Self {
        SidebarError::Db(error)
    }
}

type Result<T> = std::result::Result<T, SidebarError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SidebarCase {
    pub id: i64,
    pub name: String,
    pub client_id: String,
    /// 目前的狀態，右鍵選單的「變更狀態」用來標示
    pub case_status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SidebarGroup {
    pub id: i64,
    pub name: String,
    pub is_collapsed: bool,
    pub members: Vec<SidebarCase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SidebarData {
    pub pinned: Vec<SidebarCase>,
    pub groups: Vec<SidebarGroup>,
    pub recent: Vec<SidebarCase>,
}

fn case_from_row(row: &rusqlite::Row) -> rusqlite::Result<SidebarCase> {
    Ok(SidebarCase {
        id: row.get(0)?,
        name: row.get(1)?,
        client_id: row.get(2)?,
        case_status: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
    })
}

fn find_case(conn: &Connection, case_id: i64) -> rusqlite::Result<Option<SidebarCase>> {
    conn.query_row(
        "SELECT id, name, client_id, case_status FROM cases WHERE id = ?1",
        params![case_id],
        case_from_row,
    )
    .optional()
}

/// 側欄要顯示的資料：釘選的個案、各群組與成員、最近開啟的個案。
pub fn load(conn: &Connection) -> Result<SidebarData> {
    let pinned = conn
        .prepare(
            "SELECT id, name, client_id, case_status FROM cases
             WHERE pin_order IS NOT NULL ORDER BY pin_order, id",
        )?
        .query_map([], case_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut groups = conn
        .prepare("SELECT id, name, is_collapsed FROM case_groups ORDER BY sort_order, id")?
        .query_map([], |row| {
            Ok(SidebarGroup {
                id: row.get(0)?,
                name: row.get(1)?,
                is_collapsed: row.get::<_, i64>(2)? != 0,
                members: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut members = conn.prepare(
        "SELECT c.id, c.name, c.client_id, c.case_status FROM case_group_members m
         JOIN cases c ON c.id = m.case_id
         WHERE m.group_id = ?1 ORDER BY m.sort_order, m.id",
    )?;
    for group in &mut groups {
        group.members = members
            .query_map(params![group.id], case_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
    }

    let recent = conn
        .prepare(
            "SELECT id, name, client_id, case_status FROM cases
             WHERE last_opened_at IS NOT NULL
             ORDER BY last_opened_at DESC, id DESC LIMIT ?1",
        )?
        .query_map(params![RECENT_MAX as i64], case_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(SidebarData {
        pinned,
        groups,
        recent,
    })
}

/// 釘選或取消釘選。新釘選的排在最後；已經釘選的再釘一次不會改變順序。
pub fn set_pinned(conn: &Connection, case_id: i64, pinned: bool) -> Result<()> {
    let changed = if pinned {
        conn.execute(
            "UPDATE cases SET pin_order = COALESCE(
                 pin_order,
                 (SELECT COALESCE(MAX(pin_order), 0) + 1 FROM cases)
             ) WHERE id = ?1",
            params![case_id],
        )?
    } else {
        conn.execute(
            "UPDATE cases SET pin_order = NULL WHERE id = ?1",
            params![case_id],
        )?
    };
    if changed == 0 {
        return Err(SidebarError::NotFound);
    }
    Ok(())
}

fn clean_name(conn: &Connection, name: &str, except: Option<i64>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(SidebarError::NameEmpty);
    }
    if name.chars().count() > GROUP_NAME_MAX {
        return Err(SidebarError::NameTooLong);
    }
    let taken: Option<i64> = conn
        .query_row(
            "SELECT id FROM case_groups WHERE name = ?1 AND id IS NOT ?2",
            params![name, except],
            |row| row.get(0),
        )
        .optional()?;
    if taken.is_some() {
        return Err(SidebarError::NameTaken);
    }
    Ok(name.to_string())
}

/// 新增群組，排在最後。回傳新群組的編號。
pub fn create_group(conn: &Connection, name: &str) -> Result<i64> {
    let name = clean_name(conn, name, None)?;
    conn.execute(
        "INSERT INTO case_groups (name, sort_order)
         VALUES (?1, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM case_groups))",
        params![name],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_group(conn: &Connection, group_id: i64, name: &str) -> Result<()> {
    let name = clean_name(conn, name, Some(group_id))?;
    let changed = conn.execute(
        "UPDATE case_groups SET name = ?1 WHERE id = ?2",
        params![name, group_id],
    )?;
    if changed == 0 {
        return Err(SidebarError::NotFound);
    }
    Ok(())
}

/// 刪除群組。群組裡的個案不受影響，只是不再屬於這個群組。
pub fn delete_group(conn: &Connection, group_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM case_group_members WHERE group_id = ?1",
        params![group_id],
    )?;
    conn.execute("DELETE FROM case_groups WHERE id = ?1", params![group_id])?;
    Ok(())
}

pub fn set_group_collapsed(conn: &Connection, group_id: i64, collapsed: bool) -> Result<()> {
    conn.execute(
        "UPDATE case_groups SET is_collapsed = ?1 WHERE id = ?2",
        params![collapsed as i64, group_id],
    )?;
    Ok(())
}

/// 依給定的順序重排群組。沒有列到的群組維持原本的相對順序，排在後面。
pub fn reorder_groups(conn: &Connection, group_ids: &[i64]) -> Result<()> {
    let existing = conn
        .prepare("SELECT id FROM case_groups ORDER BY sort_order, id")?
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut order: Vec<i64> = Vec::with_capacity(existing.len());
    for id in group_ids {
        if existing.contains(id) && !order.contains(id) {
            order.push(*id);
        }
    }
    for id in &existing {
        if !order.contains(id) {
            order.push(*id);
        }
    }
    for (index, id) in order.iter().enumerate() {
        conn.execute(
            "UPDATE case_groups SET sort_order = ?1 WHERE id = ?2",
            params![index as i64 + 1, id],
        )?;
    }
    Ok(())
}

/// 這位個案是否釘選、屬於哪些群組。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CasePlacement {
    pub pinned: bool,
    pub group_ids: Vec<i64>,
}

pub fn placement_of(conn: &Connection, case_id: i64) -> Result<CasePlacement> {
    let pinned: Option<Option<i64>> = conn
        .query_row(
            "SELECT pin_order FROM cases WHERE id = ?1",
            params![case_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(pin_order) = pinned else {
        return Err(SidebarError::NotFound);
    };
    let group_ids = conn
        .prepare(
            "SELECT m.group_id FROM case_group_members m
             JOIN case_groups g ON g.id = m.group_id
             WHERE m.case_id = ?1 ORDER BY g.sort_order, g.id",
        )?
        .query_map(params![case_id], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(CasePlacement {
        pinned: pin_order.is_some(),
        group_ids,
    })
}

/// 設定這位個案屬於哪些群組：沒列到的群組會移出，新列到的加在該群組最後。
pub fn set_case_groups(conn: &Connection, case_id: i64, group_ids: &[i64]) -> Result<()> {
    if find_case(conn, case_id)?.is_none() {
        return Err(SidebarError::NotFound);
    }
    let current = placement_of(conn, case_id)?.group_ids;
    for group_id in &current {
        if !group_ids.contains(group_id) {
            conn.execute(
                "DELETE FROM case_group_members WHERE group_id = ?1 AND case_id = ?2",
                params![group_id, case_id],
            )?;
        }
    }
    for group_id in group_ids {
        if current.contains(group_id) {
            continue;
        }
        // 不存在的群組不會加入
        conn.execute(
            "INSERT OR IGNORE INTO case_group_members (group_id, case_id, sort_order)
             SELECT g.id, ?2,
                    (SELECT COALESCE(MAX(sort_order), 0) + 1
                     FROM case_group_members WHERE group_id = g.id)
             FROM case_groups g WHERE g.id = ?1",
            params![group_id, case_id],
        )?;
    }
    Ok(())
}

/// 一位個案在側欄上的位置，用來復原釘選與群組的變更
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseSpot {
    pub pin_order: Option<i64>,
    /// 所屬群組的編號與在群組裡的排序
    pub groups: Vec<(i64, i64)>,
}

pub fn spot_of(conn: &Connection, case_id: i64) -> Result<CaseSpot> {
    let pin_order: Option<Option<i64>> = conn
        .query_row(
            "SELECT pin_order FROM cases WHERE id = ?1",
            params![case_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(pin_order) = pin_order else {
        return Err(SidebarError::NotFound);
    };
    let groups = conn
        .prepare(
            "SELECT group_id, sort_order FROM case_group_members
             WHERE case_id = ?1 ORDER BY group_id",
        )?
        .query_map(params![case_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(CaseSpot { pin_order, groups })
}

/// 放回原本的位置。期間已刪除的群組不會再加入。
pub fn restore_spot(conn: &mut Connection, case_id: i64, spot: &CaseSpot) -> Result<()> {
    let tx = conn.transaction()?;
    let changed = tx.execute(
        "UPDATE cases SET pin_order = ?2 WHERE id = ?1",
        params![case_id, spot.pin_order],
    )?;
    if changed == 0 {
        return Err(SidebarError::NotFound);
    }
    tx.execute(
        "DELETE FROM case_group_members WHERE case_id = ?1",
        params![case_id],
    )?;
    for (group_id, sort_order) in &spot.groups {
        tx.execute(
            "INSERT INTO case_group_members (group_id, case_id, sort_order)
             SELECT id, ?2, ?3 FROM case_groups WHERE id = ?1",
            params![group_id, case_id, sort_order],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// 一個區塊（釘選或某個群組）裡的個案，依顯示順序
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockCases {
    /// `None` 是釘選，否則是群組的編號
    pub group_id: Option<i64>,
    pub case_ids: Vec<i64>,
}

fn cases_in(conn: &Connection, group_id: Option<i64>) -> rusqlite::Result<Vec<i64>> {
    match group_id {
        None => conn
            .prepare("SELECT id FROM cases WHERE pin_order IS NOT NULL ORDER BY pin_order, id")?
            .query_map([], |row| row.get(0))?
            .collect(),
        Some(id) => conn
            .prepare(
                "SELECT case_id FROM case_group_members WHERE group_id = ?1 ORDER BY sort_order, id",
            )?
            .query_map(params![id], |row| row.get(0))?
            .collect(),
    }
}

/// 側欄拖曳：把列出的區塊整個換成新的內容與順序，沒列到的區塊不變。全部寫入成功才算數。
///
/// 回傳這些區塊原本的內容，原樣送回即可復原。已刪除的群組或個案會略過。
pub fn arrange_blocks(conn: &Connection, blocks: &[BlockCases]) -> Result<Vec<BlockCases>> {
    let tx = conn.unchecked_transaction()?;
    let mut previous = Vec::with_capacity(blocks.len());
    for block in blocks {
        previous.push(BlockCases {
            group_id: block.group_id,
            case_ids: cases_in(&tx, block.group_id)?,
        });
        match block.group_id {
            None => {
                tx.execute(
                    "UPDATE cases SET pin_order = NULL WHERE pin_order IS NOT NULL",
                    [],
                )?;
                for (index, case_id) in block.case_ids.iter().enumerate() {
                    tx.execute(
                        "UPDATE cases SET pin_order = ?2 WHERE id = ?1",
                        params![case_id, index as i64 + 1],
                    )?;
                }
            }
            Some(group_id) => {
                tx.execute(
                    "DELETE FROM case_group_members WHERE group_id = ?1",
                    params![group_id],
                )?;
                for (index, case_id) in block.case_ids.iter().enumerate() {
                    tx.execute(
                        "INSERT OR IGNORE INTO case_group_members (group_id, case_id, sort_order)
                         SELECT g.id, c.id, ?3 FROM case_groups g, cases c
                         WHERE g.id = ?1 AND c.id = ?2",
                        params![group_id, case_id, index as i64 + 1],
                    )?;
                }
            }
        }
    }
    tx.commit()?;
    Ok(previous)
}

/// 記下剛開啟的個案，排到最近開啟的最前面。
pub fn record_recent(conn: &Connection, case_id: i64) -> Result<()> {
    let changed = conn.execute(
        "UPDATE cases SET last_opened_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![case_id],
    )?;
    if changed == 0 {
        return Err(SidebarError::NotFound);
    }
    Ok(())
}

pub fn clear_recent(conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE cases SET last_opened_at = NULL WHERE last_opened_at IS NOT NULL",
        [],
    )?;
    Ok(())
}

/// 個案被刪除時，清掉它在群組裡的紀錄（釘選與最近開啟存在個案本身，會跟著刪除）。
pub fn forget_case(conn: &Connection, case_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM case_group_members WHERE case_id = ?1",
        params![case_id],
    )?;
    Ok(())
}
