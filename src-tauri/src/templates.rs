//! 使用者自訂的紀錄範本：諮商紀錄與心理師札記各一段文字。
//!
//! - 範本存在加密資料庫的 `record_templates`，名稱必填、不可重複；兩段文字都可以是空的。
//! - 新增紀錄時預設用哪一份存在 `app_meta`，沒有設定（或那份範本已刪除）就從空白開始。
//!
//! 錯誤回傳代碼，由前端對應成介面文字。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// 範本名稱最多幾個字
pub const TEMPLATE_NAME_MAX: usize = 30;
/// 新增紀錄時使用的範本編號
pub const DEFAULT_TEMPLATE_KEY: &str = "record.default_template";

#[derive(Debug)]
pub enum TemplateError {
    NameEmpty,
    NameTooLong,
    NameTaken,
    NotFound,
    Db(rusqlite::Error),
}

impl TemplateError {
    pub fn code(&self) -> String {
        match self {
            TemplateError::NameEmpty => "TEMPLATE_NAME_EMPTY".into(),
            TemplateError::NameTooLong => "TEMPLATE_NAME_TOO_LONG".into(),
            TemplateError::NameTaken => "TEMPLATE_NAME_TAKEN".into(),
            TemplateError::NotFound => "TEMPLATE_NOT_FOUND".into(),
            TemplateError::Db(error) => error.to_string(),
        }
    }
}

impl From<rusqlite::Error> for TemplateError {
    fn from(error: rusqlite::Error) -> Self {
        TemplateError::Db(error)
    }
}

type Result<T> = std::result::Result<T, TemplateError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordTemplate {
    pub id: i64,
    pub name: String,
    pub notes: String,
    pub psychologist_notes: String,
}

/// 新增或修改時送來的內容
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TemplateInput {
    pub name: String,
    pub notes: String,
    pub psychologist_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordTemplates {
    pub templates: Vec<RecordTemplate>,
    /// 新增紀錄時使用的範本；`None` 是從空白開始
    pub default_id: Option<i64>,
}

/// 刪掉的範本，連同位置與是否為預設，供復原
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedTemplate {
    pub template: RecordTemplate,
    pub sort_order: i64,
    pub was_default: bool,
}

fn template_from_row(row: &rusqlite::Row) -> rusqlite::Result<RecordTemplate> {
    Ok(RecordTemplate {
        id: row.get(0)?,
        name: row.get(1)?,
        notes: row.get(2)?,
        psychologist_notes: row.get(3)?,
    })
}

fn get(conn: &Connection, id: i64) -> Result<RecordTemplate> {
    conn.query_row(
        "SELECT id, name, notes, psychologist_notes FROM record_templates WHERE id = ?1",
        params![id],
        template_from_row,
    )
    .optional()?
    .ok_or(TemplateError::NotFound)
}

fn default_id(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    // 對應的範本已不存在時視為沒有設定
    conn.query_row(
        "SELECT t.id FROM app_meta m
         JOIN record_templates t ON t.id = CAST(m.value AS INTEGER)
         WHERE m.key = ?1",
        params![DEFAULT_TEMPLATE_KEY],
        |row| row.get(0),
    )
    .optional()
}

pub fn list(conn: &Connection) -> Result<RecordTemplates> {
    let templates = conn
        .prepare(
            "SELECT id, name, notes, psychologist_notes FROM record_templates
             ORDER BY sort_order, id",
        )?
        .query_map([], template_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(RecordTemplates {
        templates,
        default_id: default_id(conn)?,
    })
}

/// 去掉名稱前後的空白並檢查；`own_id` 是正在修改的範本，可以沿用自己的名稱。
fn clean_name(conn: &Connection, name: &str, own_id: Option<i64>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(TemplateError::NameEmpty);
    }
    if name.chars().count() > TEMPLATE_NAME_MAX {
        return Err(TemplateError::NameTooLong);
    }
    let taken = conn
        .query_row(
            "SELECT 1 FROM record_templates WHERE name = ?1 AND id <> ?2",
            params![name, own_id.unwrap_or(0)],
            |_| Ok(()),
        )
        .optional()?;
    if taken.is_some() {
        return Err(TemplateError::NameTaken);
    }
    Ok(name.to_string())
}

/// 新增範本，排在最後面
pub fn add(conn: &Connection, input: &TemplateInput) -> Result<RecordTemplate> {
    let name = clean_name(conn, &input.name, None)?;
    conn.execute(
        "INSERT INTO record_templates (name, notes, psychologist_notes, sort_order)
         VALUES (?1, ?2, ?3, (SELECT ifnull(MAX(sort_order), -1) + 1 FROM record_templates))",
        params![name, input.notes, input.psychologist_notes],
    )?;
    get(conn, conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, input: &TemplateInput) -> Result<RecordTemplate> {
    let name = clean_name(conn, &input.name, Some(id))?;
    let changed = conn.execute(
        "UPDATE record_templates SET name = ?2, notes = ?3, psychologist_notes = ?4,
             updated_at = datetime('now', 'localtime')
         WHERE id = ?1",
        params![id, name, input.notes, input.psychologist_notes],
    )?;
    if changed == 0 {
        return Err(TemplateError::NotFound);
    }
    get(conn, id)
}

/// 刪除範本。它是新增紀錄時使用的那一份時，改回從空白開始。
pub fn delete(conn: &Connection, id: i64) -> Result<DeletedTemplate> {
    let template = get(conn, id)?;
    let was_default = default_id(conn)? == Some(id);
    let tx = conn.unchecked_transaction()?;
    let sort_order = tx.query_row(
        "SELECT sort_order FROM record_templates WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    tx.execute("DELETE FROM record_templates WHERE id = ?1", params![id])?;
    if was_default {
        write_default(&tx, None)?;
    }
    tx.commit()?;
    Ok(DeletedTemplate {
        template,
        sort_order,
        was_default,
    })
}

/// 復原刪除：放回原本的位置。期間另外選了預設的範本時，以新選的為準。
pub fn restore(conn: &Connection, deleted: &DeletedTemplate) -> Result<()> {
    let template = &deleted.template;
    let name = clean_name(conn, &template.name, None)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO record_templates (id, name, notes, psychologist_notes, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            template.id,
            name,
            template.notes,
            template.psychologist_notes,
            deleted.sort_order,
        ],
    )?;
    if deleted.was_default && default_id(&tx)?.is_none() {
        write_default(&tx, Some(template.id))?;
    }
    tx.commit()?;
    Ok(())
}

fn write_default(conn: &Connection, id: Option<i64>) -> rusqlite::Result<()> {
    match id {
        Some(id) => conn.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value,
                 updated_at = datetime('now', 'localtime')",
            params![DEFAULT_TEMPLATE_KEY, id.to_string()],
        )?,
        None => conn.execute(
            "DELETE FROM app_meta WHERE key = ?1",
            params![DEFAULT_TEMPLATE_KEY],
        )?,
    };
    Ok(())
}

/// 設定新增紀錄時使用的範本；`None` 是從空白開始
pub fn set_default(conn: &Connection, id: Option<i64>) -> Result<()> {
    if let Some(id) = id {
        get(conn, id)?;
    }
    write_default(conn, id)?;
    Ok(())
}
