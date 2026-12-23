//! 搜尋所有個案的諮商紀錄（Ctrl F 的「紀錄內容」）。
//!
//! 逐筆讀出來在記憶體裡比對，不建立索引：索引等於把紀錄內容再存一份，刪除紀錄後也可能殘留。
//! 不分大小寫；連續的空白與換行視為一個空白，所以找得到跨行的句子。
//! 搜尋的文字不寫進記錄檔。
//! 日期與時間的寫法（「12/25」「下午2點」）由前端讀出（src/lib/calendar/whenQuery.ts），這裡只比對。

use rusqlite::{Connection, Row};
use serde::{Deserialize, Serialize};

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
    /// 日期或時間符合，另外輸入的文字是個案的姓名或代號
    Name,
    /// 日期或時間符合，沒有另外輸入文字
    When,
}

/// 搜尋文字裡的日期。year 是 None 表示沒有寫年份，day 是 None 表示整個月
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct DateQuery {
    pub year: Option<u32>,
    pub month: u32,
    pub day: Option<u32>,
}

/// 從零點起算的分鐘數，不含 to
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct TimeSpan {
    pub from: u32,
    pub to: u32,
}

/// 由搜尋文字讀出的日期與時間
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct When {
    pub date: Option<DateQuery>,
    /// 符合其中一段即可
    pub times: Option<Vec<TimeSpan>>,
    /// 日期與時間以外的文字
    pub text: String,
}

impl When {
    fn matches(&self, date: &str, time: Option<&str>, minutes: u32) -> bool {
        self.date.is_none_or(|wanted| wanted.matches(date))
            && self.times.as_ref().is_none_or(|spans| {
                time.and_then(minutes_of_day).is_some_and(|start| {
                    spans
                        .iter()
                        .any(|span| start < span.to && start + minutes.max(1) > span.from)
                })
            })
    }
}

impl DateQuery {
    fn matches(&self, date: &str) -> bool {
        let mut numbers = date.splitn(3, '-').map(|part| part.parse::<u32>().ok());
        let (Some(Some(year)), Some(Some(month)), Some(Some(day))) =
            (numbers.next(), numbers.next(), numbers.next())
        else {
            return false;
        };
        self.year.is_none_or(|wanted| wanted == year)
            && self.month == month
            && self.day.is_none_or(|wanted| wanted == day)
    }
}

/// 「14:00」或「14:00:00」是從零點起算的第幾分鐘
fn minutes_of_day(time: &str) -> Option<u32> {
    let mut parts = time.split(':').map(|part| part.trim().parse::<u32>().ok());
    Some(parts.next()?? * 60 + parts.next()??)
}

/// 找到的文字與前後文；前後還有內容時加上「⋯」。只有日期符合時是空的
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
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
    pub time: Option<String>,
    pub title: String,
    pub part: Part,
    pub snippet: Snippet,
    /// 是不是因為日期、時間符合而找到
    pub by_date: bool,
    pub by_time: bool,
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
///
/// `when` 是搜尋文字裡的日期與時間：先找那個時候的紀錄，其餘的文字可以在紀錄裡，也可以是個案的
/// 姓名或代號；內容本身寫著「12/25」之類文字的紀錄也列出。時間以晤談進行中為準。
pub fn records(conn: &Connection, query: &str, when: Option<&When>) -> rusqlite::Result<Found> {
    let query = squeeze(query);
    let tags_only = query.starts_with('#');
    let needle = self::needle(query.trim_start_matches('#'));
    let mut found = Found {
        total: 0,
        hits: Vec::new(),
    };
    if needle.is_empty() {
        return Ok(found);
    }
    let when = when.filter(|when| !tags_only && (when.date.is_some() || when.times.is_some()));
    let rest = when.map(|when| self::needle(&squeeze(&when.text)));
    let minutes = crate::preferences::load(conn).session_minutes;

    let mut statement = conn.prepare(
        "SELECT sessions.id, sessions.case_id, cases.name, session_date, title, notes,
                session_tags, psychologist_notes, session_time, cases.client_id
         FROM sessions JOIN cases ON cases.id = sessions.case_id
         ORDER BY session_date DESC, COALESCE(session_time, '') DESC, sessions.id DESC",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let date: String = row.get(3)?;
        let time: Option<String> = row.get(8)?;
        let at_that_time = match (when, &rest) {
            (Some(when), Some(rest)) if when.matches(&date, time.as_deref(), minutes) => {
                find_at(row, rest)?
            }
            _ => None,
        };
        let by_when = at_that_time.is_some();
        let Some((part, snippet)) = (match at_that_time {
            Some(hit) => Some(hit),
            None => find_in(row, &needle, tags_only)?,
        }) else {
            continue;
        };
        found.total += 1;
        if found.hits.len() < MAX_HITS {
            found.hits.push(Hit {
                id: row.get(0)?,
                case_id: row.get(1)?,
                case_name: row.get(2)?,
                date,
                time,
                title: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                part,
                snippet,
                by_date: by_when && when.is_some_and(|when| when.date.is_some()),
                by_time: by_when && when.is_some_and(|when| when.times.is_some()),
            });
        }
    }
    Ok(found)
}

/// 日期與時間已經符合的紀錄，其餘的文字在哪裡
fn find_at(row: &Row, rest: &[char]) -> rusqlite::Result<Option<(Part, Snippet)>> {
    if rest.is_empty() {
        return Ok(Some((Part::When, Snippet::default())));
    }
    if let Some(hit) = find_in(row, rest, false)? {
        return Ok(Some(hit));
    }
    for column in [2, 9] {
        let text: String = row.get(column)?;
        if find(&text, rest, (0, 0)).is_some() {
            return Ok(Some((Part::Name, Snippet::default())));
        }
    }
    Ok(None)
}

/// 在紀錄的哪個部分找到這段文字
fn find_in(
    row: &Row,
    needle: &[char],
    tags_only: bool,
) -> rusqlite::Result<Option<(Part, Snippet)>> {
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
        if let Some(snippet) = find(&text, needle, around) {
            return Ok(Some((part, snippet)));
        }
    }
    Ok(None)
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

fn needle(text: &str) -> Vec<char> {
    text.chars().map(fold).collect()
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
