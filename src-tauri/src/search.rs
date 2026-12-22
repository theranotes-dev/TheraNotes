//! 搜尋所有個案的諮商紀錄（Ctrl F 的「紀錄內容」）。
//!
//! 逐筆讀出來在記憶體裡比對，不建立索引：索引等於把紀錄內容再存一份，刪除紀錄後也可能殘留。
//! 不分大小寫；連續的空白與換行視為一個空白，所以找得到跨行的句子。
//! 搜尋的文字不寫進記錄檔。

use rusqlite::Connection;
use serde::Serialize;

/// 一次最多回傳幾筆，其餘只計入總數
pub const MAX_HITS: usize = 50;

/// 找到的文字前後各顯示幾個字
const BEFORE: usize = 12;
const AFTER: usize = 18;

/// 在紀錄的哪個部分找到
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Title,
    Notes,
    Tags,
    /// 心理師札記
    Private,
}

/// 找到的文字與前後文；前後還有內容時加上「⋯」
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snippet {
    pub before: String,
    pub hit: String,
    pub after: String,
}

/// 一筆符合的紀錄
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub id: i64,
    pub case_id: i64,
    pub case_name: String,
    pub date: String,
    pub title: String,
    pub part: Part,
    pub snippet: Snippet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// 符合的紀錄總數，可能多於 `hits`
    pub total: usize,
    /// 由新到舊
    pub hits: Vec<Hit>,
}

/// 搜尋紀錄。以 # 開頭時只找紀錄標籤；其他依標題、諮商紀錄、標籤、心理師札記的順序比對，
/// 一筆紀錄只列一次。
pub fn records(conn: &Connection, query: &str) -> rusqlite::Result<Found> {
    let query = squeeze(query);
    let tags_only = query.starts_with('#');
    let needle: Vec<char> = query.trim_start_matches('#').chars().map(fold).collect();
    let mut found = Found {
        total: 0,
        hits: Vec::new(),
    };
    if needle.is_empty() {
        return Ok(found);
    }

    let mut statement = conn.prepare(
        "SELECT sessions.id, sessions.case_id, cases.name, session_date, title, notes,
                session_tags, psychologist_notes
         FROM sessions JOIN cases ON cases.id = sessions.case_id
         ORDER BY session_date DESC, COALESCE(session_time, '') DESC, sessions.id DESC",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let parts: &[(usize, Part)] = if tags_only {
            &[(6, Part::Tags)]
        } else {
            &[
                (4, Part::Title),
                (5, Part::Notes),
                (6, Part::Tags),
                (7, Part::Private),
            ]
        };
        for &(column, part) in parts {
            let Some(text) = row.get::<_, Option<String>>(column)? else {
                continue;
            };
            // 標籤全部列出，不從中間截斷
            let around = if part == Part::Tags {
                (usize::MAX, usize::MAX)
            } else {
                (BEFORE, AFTER)
            };
            let Some(snippet) = find(&text, &needle, around) else {
                continue;
            };
            found.total += 1;
            if found.hits.len() < MAX_HITS {
                found.hits.push(Hit {
                    id: row.get(0)?,
                    case_id: row.get(1)?,
                    case_name: row.get(2)?,
                    date: row.get(3)?,
                    title: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    part,
                    snippet,
                });
            }
            break;
        }
    }
    Ok(found)
}

/// 所有紀錄的標籤欄位原文（`#睡眠 #家庭`），一筆紀錄一個，沒有標籤的不列
pub fn record_tags(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT session_tags FROM sessions WHERE COALESCE(session_tags, '') <> ''")?;
    let rows = statement.query_map([], |row| row.get(0))?;
    rows.collect()
}

/// 連續的空白與換行縮成一個空白
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 比對用的小寫。一個字換成一個字，位置才對得回原文
fn fold(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}

/// 找第一處符合的文字。`around` 是前後各留幾個字
fn find(text: &str, needle: &[char], around: (usize, usize)) -> Option<Snippet> {
    let text: Vec<char> = squeeze(text).chars().collect();
    let start = text.windows(needle.len()).position(|part| {
        part.iter()
            .zip(needle)
            .all(|(own, want)| fold(*own) == *want)
    })?;
    let end = start + needle.len();
    let from = start.saturating_sub(around.0);
    let to = end.saturating_add(around.1).min(text.len());
    let mut before: String = text[from..start].iter().collect();
    let mut after: String = text[end..to].iter().collect();
    if from > 0 {
        before.insert(0, '⋯');
    }
    if to < text.len() {
        after.push('⋯');
    }
    Some(Snippet {
        before,
        hit: text[start..end].iter().collect(),
        after,
    })
}
