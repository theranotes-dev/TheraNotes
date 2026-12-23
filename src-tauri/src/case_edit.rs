//! 在個案頁點選資料直接修改：只寫入修改的欄位，其他欄位不動。
//!
//! 寫回整筆資料的話，另一個畫面剛存入的內容會被舊的內容蓋掉。這裡一次只更新指定的欄位，
//! 並回傳修改前的內容，復原時原樣寫回。
//! 個案狀態有自己的規則（結案日期），在 `case_status`。

use std::collections::BTreeMap;

use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde_json::Value;

use crate::attachments;

/// 欄位名稱與內容
pub type Fields = BTreeMap<String, Value>;

#[derive(Debug)]
pub enum CaseEditError {
    NotFound,
    /// 個案代號是空的
    ClientIdEmpty,
    /// 個案代號已被其他個案使用
    ClientIdTaken,
    NameEmpty,
    /// 要放回家庭圖的附件已經刪除（復原時可能發生）
    AttachmentMissing,
    /// 不能這樣修改的欄位，或內容的型別不對（程式錯誤，使用者碰不到）
    Invalid(String),
    Db(rusqlite::Error),
}

impl CaseEditError {
    pub fn code(&self) -> String {
        match self {
            CaseEditError::NotFound => "CASE_NOT_FOUND".into(),
            CaseEditError::ClientIdEmpty => "CASE_CLIENT_ID_EMPTY".into(),
            CaseEditError::ClientIdTaken => "CASE_CLIENT_ID_TAKEN".into(),
            CaseEditError::NameEmpty => "CASE_NAME_EMPTY".into(),
            CaseEditError::AttachmentMissing => "CASE_ATTACHMENT_MISSING".into(),
            CaseEditError::Invalid(field) => format!("CASE_FIELD_INVALID: {field}"),
            CaseEditError::Db(error) => error.to_string(),
        }
    }
}

impl From<rusqlite::Error> for CaseEditError {
    fn from(error: rusqlite::Error) -> Self {
        CaseEditError::Db(error)
    }
}

type Result<T> = std::result::Result<T, CaseEditError>;

/// 欄位裡放什麼
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// 必填的文字
    Required,
    /// 沒填時存空字串的文字（讀取個案時不能是 NULL）
    Blank,
    /// 沒填時存 NULL 的文字
    Text,
    /// 範圍內的整數
    Number(i64, i64),
    /// 範圍內的整數，可以沒有
    OptionalNumber(i64, i64),
}

/// 可以直接修改的欄位。欄位名稱會組進 SQL，所以只接受這裡列出的
const FIELDS: &[(&str, Kind)] = &[
    ("client_id", Kind::Required),
    ("name", Kind::Required),
    ("gender", Kind::Blank),
    ("birth_date", Kind::Blank),
    ("identifier_no", Kind::Blank),
    ("department", Kind::Text),
    ("phone", Kind::Text),
    ("email", Kind::Text),
    ("address", Kind::Text),
    ("risk_level", Kind::Text),
    ("report_status", Kind::Text),
    ("case_source", Kind::Text),
    ("case_manager", Kind::Text),
    ("case_open_date", Kind::Text),
    ("case_close_date", Kind::Text),
    ("case_close_reason", Kind::Text),
    ("is_recorded", Kind::Number(0, 1)),
    ("recurr_day_of_week", Kind::OptionalNumber(0, 7)),
    ("recurr_start_time", Kind::Text),
    ("recurr_interval_weeks", Kind::Number(1, 2)),
    ("recurr_anchor_date", Kind::Text),
    ("is_flexible_time", Kind::Number(0, 1)),
    ("counseling_location", Kind::Text),
    ("emergency_contact_name", Kind::Text),
    ("emergency_contact_relation", Kind::Text),
    ("emergency_contact_phone", Kind::Text),
    ("occupation", Kind::Text),
    ("education_level", Kind::Text),
    ("family_situation", Kind::Text),
    ("family_genogram", Kind::Text),
    ("service_plan", Kind::Text),
    ("case_conceptualization", Kind::Text),
    ("psychiatric_diagnosis", Kind::Text),
    ("medication", Kind::Text),
    ("medical_history", Kind::Text),
    ("related_person_name", Kind::Text),
    ("related_person_role", Kind::Text),
    ("professional_contact", Kind::Text),
    ("case_tags", Kind::Text),
    ("remarks", Kind::Text),
];

/// 檢查內容，轉成要寫入的值
fn checked(field: &str, value: &Value) -> Result<(&'static str, Sql)> {
    let invalid = || CaseEditError::Invalid(field.to_string());
    let (column, kind) = FIELDS
        .iter()
        .find(|(name, _)| *name == field)
        .ok_or_else(invalid)?;
    let number = |min: i64, max: i64| match value.as_i64() {
        Some(number) if (min..=max).contains(&number) => Ok(Sql::Integer(number)),
        _ => Err(invalid()),
    };
    let sql = match (kind, value) {
        (Kind::Number(min, max), _) => number(*min, *max)?,
        (Kind::OptionalNumber(..) | Kind::Text, Value::Null) => Sql::Null,
        (Kind::OptionalNumber(min, max), _) => number(*min, *max)?,
        (Kind::Blank, Value::Null) => Sql::Text(String::new()),
        (Kind::Text | Kind::Blank | Kind::Required, Value::String(text)) => Sql::Text(text.clone()),
        _ => return Err(invalid()),
    };
    if *kind == Kind::Required {
        let empty = matches!(&sql, Sql::Text(text) if text.trim().is_empty());
        if empty {
            return Err(match *column {
                "name" => CaseEditError::NameEmpty,
                _ => CaseEditError::ClientIdEmpty,
            });
        }
    }
    Ok((column, sql))
}

fn to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Integer(number) => number.into(),
        ValueRef::Real(number) => number.into(),
        ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned().into(),
        ValueRef::Null | ValueRef::Blob(_) => Value::Null,
    }
}

/// 寫入 `changes` 列出的欄位，回傳這些欄位修改前的內容。復原時把它再傳回來即可。
pub fn save(conn: &Connection, case_id: i64, changes: &Fields) -> Result<Fields> {
    let new = changes
        .iter()
        .map(|(field, value)| checked(field, value))
        .collect::<Result<Vec<_>>>()?;
    if new.is_empty() {
        return Ok(Fields::new());
    }
    let columns: Vec<&str> = new.iter().map(|(column, _)| *column).collect();

    let before = conn
        .query_row(
            &format!("SELECT {} FROM cases WHERE id = ?1", columns.join(", ")),
            params![case_id],
            |row| {
                columns
                    .iter()
                    .enumerate()
                    .map(|(index, column)| Ok((column.to_string(), to_json(row.get_ref(index)?))))
                    .collect::<rusqlite::Result<Fields>>()
            },
        )
        .optional()?
        .ok_or(CaseEditError::NotFound)?;

    if let Some(Value::String(client_id)) = changes.get("client_id") {
        let taken = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM cases WHERE client_id = ?1 AND id <> ?2)",
            params![client_id, case_id],
            |row| row.get::<_, bool>(0),
        )?;
        if taken {
            return Err(CaseEditError::ClientIdTaken);
        }
    }

    // 舊版的檔案路徑與空白的內容照舊寫入，只檢查指向附件的
    if let Some(Value::String(genogram)) = changes.get("family_genogram") {
        if attachments::is_ref(genogram) {
            let exists = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM attachments WHERE id = ?1 AND case_id = ?2)",
                params![attachments::parse_ref(genogram), case_id],
                |row| row.get::<_, bool>(0),
            )?;
            if !exists {
                return Err(CaseEditError::AttachmentMissing);
            }
        }
    }

    let assignments: Vec<String> = columns
        .iter()
        .enumerate()
        .map(|(index, column)| format!("{column} = ?{}", index + 1))
        .collect();
    let values = new
        .into_iter()
        .map(|(_, value)| value)
        .chain([Sql::Integer(case_id)]);
    conn.execute(
        &format!(
            "UPDATE cases SET {} WHERE id = ?{}",
            assignments.join(", "),
            columns.len() + 1
        ),
        params_from_iter(values),
    )?;
    Ok(before)
}
