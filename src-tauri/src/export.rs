//! 諮商紀錄匯出：Word、PDF 與純文字。
//!
//! 先由資料庫整理出要寫進檔案的文字（[`Content`]），三種格式都用同一份，內容才會一致。
//! 心理師札記預設不讀取：沒有選擇時根本不會進到 [`Content`]，任何格式都不可能帶出去。
//! 欄位名稱、選項與固定的文字依介面的語言；使用者自己寫的內容不翻譯。

use std::path::Path;

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::attachments::{self, AttachmentError};
use crate::preferences::DateFormat;
use crate::strings::Locale;
use crate::{docx, pdf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Docx,
    Pdf,
    Txt,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    pub case_id: i64,
    pub session_ids: Vec<i64>,
    pub format: Format,
    pub include_case_info: bool,
    /// 沒有給時視為不含
    #[serde(default)]
    pub include_private_notes: bool,
    /// 設定裡關閉、但有內容的欄位，以及紀錄標籤也匯出。刪除個案前的留存用：這些資料刪除後就找不回來
    #[serde(default)]
    pub include_hidden_fields: bool,
    /// 介面的語言
    #[serde(default)]
    pub locale: Locale,
    pub output_path: String,
}

/// 要寫進檔案的內容，日期已換成設定的格式
#[derive(Debug, PartialEq)]
pub struct Content {
    pub locale: Locale,
    /// 不匯出個案基本資料時沒有
    pub case: Option<CaseInfo>,
    /// 由舊到新
    pub sessions: Vec<Entry>,
    /// 匯出的日期與時間
    pub exported_at: String,
}

#[derive(Debug, PartialEq)]
pub struct CaseInfo {
    pub client_id: String,
    /// 欄位名稱與內容，沒填的不列
    pub fields: Vec<(&'static str, String)>,
}

/// 一次晤談
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub date: String,
    pub time: String,
    pub notes: String,
    /// 沒有內容，或沒有選擇匯出札記時是空字串
    pub private_notes: String,
    /// 紀錄標籤。供自己整理用，只有刪除個案前的留存才匯出，其他時候是空字串
    pub tags: String,
}

#[derive(Debug)]
pub enum ExportError {
    Database(rusqlite::Error),
    /// 找不到個案，或選擇的紀錄都不存在
    NothingToExport,
    /// 產生檔案內容時失敗
    Render(String),
    /// 寫入檔案時失敗
    File(AttachmentError),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::Database(error) => write!(f, "讀取紀錄失敗：{error}"),
            ExportError::NothingToExport => write!(f, "沒有要匯出的紀錄"),
            ExportError::Render(reason) => write!(f, "產生匯出檔失敗：{reason}"),
            ExportError::File(error) => write!(f, "寫入匯出檔失敗：{error}"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<rusqlite::Error> for ExportError {
    fn from(error: rusqlite::Error) -> Self {
        ExportError::Database(error)
    }
}

impl From<AttachmentError> for ExportError {
    fn from(error: AttachmentError) -> Self {
        ExportError::File(error)
    }
}

impl ExportError {
    /// 給畫面用的錯誤代碼。說明不含個案內容，可以寫進記錄
    pub fn code(&self) -> String {
        match self {
            ExportError::File(error) => match error.code().as_str() {
                "ATTACHMENT_ACCESS" => "EXPORT_ACCESS",
                "ATTACHMENT_DISK_FULL" => "EXPORT_DISK_FULL",
                "ATTACHMENT_NOT_FOUND" => "EXPORT_FOLDER",
                _ => "EXPORT_FAILED",
            },
            _ => "EXPORT_FAILED",
        }
        .into()
    }
}

/// 個案基本資料的欄位：資料表的欄位名稱與名稱的字串鍵。個案頁有區塊標題，有些欄位用較短的名稱
/// （例如「緊急聯絡人」底下的「姓名」），這裡沒有標題，所以另外寫全名。
/// 代號與姓名一律匯出，其他的依設定頁的「表單欄位」。
const CASE_FIELDS: &[(&str, &str)] = &[
    ("client_id", "caseForm.client_id"),
    ("name", "caseForm.name"),
    ("gender", "caseField.gender"),
    ("birth_date", "caseField.birth_date"),
    ("identifier_no", "caseForm.identifier_no"),
    ("department", "caseField.department"),
    ("phone", "caseField.phone"),
    ("email", "caseField.email"),
    ("address", "caseField.address"),
    ("case_status", "caseField.case_status"),
    ("risk_level", "caseField.risk_level"),
    ("report_status", "caseField.report_status"),
    ("case_manager", "caseField.case_manager"),
    ("case_open_date", "caseField.case_open_date"),
    ("case_close_date", "caseField.case_close_date"),
    ("case_close_reason", "caseField.case_close_reason"),
    ("case_source", "caseField.case_source"),
    ("recurr_day_of_week", "caseField.schedule"),
    ("counseling_location", "caseField.counseling_location"),
    ("is_recorded", "caseForm.recorded"),
    (
        "emergency_contact_name",
        "exportFile.emergency_contact_name",
    ),
    (
        "emergency_contact_relation",
        "exportFile.emergency_contact_relation",
    ),
    (
        "emergency_contact_phone",
        "exportFile.emergency_contact_phone",
    ),
    ("occupation", "caseField.occupation"),
    ("education_level", "caseField.education_level"),
    ("family_situation", "caseField.family_situation"),
    ("family_genogram", "caseField.family_genogram"),
    ("service_plan", "caseField.service_plan"),
    ("case_conceptualization", "caseField.case_conceptualization"),
    ("psychiatric_diagnosis", "caseField.psychiatric_diagnosis"),
    ("medication", "caseField.medication"),
    ("medical_history", "caseField.medical_history"),
    ("related_person_name", "exportFile.related_person_name"),
    ("related_person_role", "exportFile.related_person_role"),
    ("professional_contact", "exportFile.professional_contact"),
    ("case_tags", "caseField.case_tags"),
    ("remarks", "caseField.remarks"),
    ("attachments", "settings.form.attachments"),
];

/// 讀出要匯出的內容。
///
/// `shown_fields` 是表單欄位的設定（鍵為 `show_<欄位>`）；設定裡關閉的欄位不匯出，
/// 除非 `include_hidden_fields`。
pub fn collect(
    conn: &Connection,
    request: &Request,
    shown_fields: &Map<String, Value>,
    dates: DateFormat,
    now: chrono::NaiveDateTime,
) -> Result<Content, ExportError> {
    let sessions = read_sessions(conn, request, dates)?;
    if sessions.is_empty() {
        return Err(ExportError::NothingToExport);
    }
    let case = if request.include_case_info {
        Some(read_case(conn, request, shown_fields, dates)?)
    } else {
        None
    };
    Ok(Content {
        locale: request.locale,
        case,
        sessions,
        exported_at: format!(
            "{} {}",
            dates.format(&now.format("%Y-%m-%d").to_string()),
            now.format("%H:%M")
        ),
    })
}

fn read_sessions(
    conn: &Connection,
    request: &Request,
    dates: DateFormat,
) -> Result<Vec<Entry>, ExportError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, session_date, session_time, notes,
                CASE WHEN ?2 THEN psychologist_notes END, CASE WHEN ?3 THEN session_tags END
         FROM sessions WHERE case_id = ?1
         ORDER BY session_date, COALESCE(session_time, ''), id",
    )?;
    let mut rows = stmt.query((
        request.case_id,
        request.include_private_notes,
        request.include_hidden_fields,
    ))?;
    let mut sessions = Vec::new();
    while let Some(row) = rows.next()? {
        if !request.session_ids.contains(&row.get(0)?) {
            continue;
        }
        let text = |index: usize| -> rusqlite::Result<String> {
            Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
        };
        let title = text(1)?;
        sessions.push(Entry {
            title: if title.trim().is_empty() {
                request.locale.text("case.records.untitled").to_string()
            } else {
                title
            },
            date: dates.format(&text(2)?),
            time: text(3)?.chars().take(5).collect(),
            notes: filled(text(4)?),
            private_notes: filled(text(5)?),
            tags: filled(text(6)?),
        });
    }
    Ok(sessions)
}

/// 只有空白的內容視為沒填
fn filled(text: String) -> String {
    if text.trim().is_empty() {
        String::new()
    } else {
        text
    }
}

fn read_case(
    conn: &Connection,
    request: &Request,
    shown_fields: &Map<String, Value>,
    dates: DateFormat,
) -> Result<CaseInfo, ExportError> {
    let case_id = request.case_id;
    let locale = request.locale;
    let attachment_names = attachments::names_for_case(conn, case_id)?.join(locale.comma());
    let mut stmt = conn.prepare("SELECT * FROM cases WHERE id = ?1")?;
    let mut rows = stmt.query([case_id])?;
    let row = rows.next()?.ok_or(ExportError::NothingToExport)?;
    // 欄位可能是文字或整數，一律換成文字；NULL 是空字串
    let text = |column: &str| -> rusqlite::Result<String> {
        use rusqlite::types::ValueRef;
        Ok(match row.get_ref(column)? {
            ValueRef::Text(bytes) => String::from_utf8_lossy(bytes).trim().to_string(),
            ValueRef::Integer(number) => number.to_string(),
            _ => String::new(),
        })
    };

    let mut fields = Vec::new();
    for (column, name) in CASE_FIELDS {
        let hidden = shown_fields.get(&format!("show_{column}")) == Some(&Value::Bool(false));
        if hidden && !request.include_hidden_fields {
            continue;
        }
        let value = match *column {
            "birth_date" | "case_open_date" | "case_close_date" => dates.format(&text(column)?),
            "is_recorded" => {
                let yes = text(column)? == "1";
                let key = if yes {
                    "case.value.yes"
                } else {
                    "case.value.no"
                };
                locale.text(key).to_string()
            }
            "recurr_day_of_week" => schedule(
                locale,
                text("is_flexible_time")? == "1",
                &text("recurr_day_of_week")?,
                &text("recurr_start_time")?,
                text("recurr_interval_weeks")? == "2" && !text("recurr_anchor_date")?.is_empty(),
            ),
            "family_genogram" => {
                let reference = text(column)?;
                if reference.is_empty() {
                    reference
                } else {
                    attachments::display_name(&reference)
                }
            }
            "attachments" => attachment_names.clone(),
            _ => locale.option(column, &text(column)?).to_string(),
        };
        if !value.is_empty() {
            fields.push((locale.text(name), value));
        }
    }
    Ok(CaseInfo {
        client_id: text("client_id")?,
        fields,
    })
}

/// 固定時段的文字，與個案頁相同；還沒設定時是空字串
fn schedule(locale: Locale, flexible: bool, day: &str, time: &str, fortnightly: bool) -> String {
    if flexible {
        return locale.text("case.line.flexible").to_string();
    }
    match day.parse::<usize>() {
        Ok(day @ 1..=7) if !time.is_empty() => {
            let time: String = time.chars().take(5).collect();
            let weekday = locale.text(&format!("exportFile.weekday.{day}"));
            let key = if fortnightly {
                "case.line.fortnightly"
            } else {
                "case.line.fixed"
            };
            locale.fill(key, &[("weekday", weekday), ("time", &time)])
        }
        _ => String::new(),
    }
}

/// 寫成檔案。先在記憶體產生完整的內容，再換上檔案，失敗時不會動到原本同名的檔案。
pub fn write(content: &Content, format: Format, target: &Path) -> Result<(), ExportError> {
    let bytes = match format {
        Format::Docx => to_docx(content)?,
        Format::Pdf => to_pdf(content)?,
        Format::Txt => to_text(content).into_bytes(),
    };
    attachments::save_as(target, |writer| {
        writer.write_all(&bytes)?;
        Ok(bytes.len() as u64)
    })?;
    Ok(())
}

/// 標題下面那一行：代號、筆數與匯出時間
fn summary(content: &Content) -> String {
    let locale = content.locale;
    let mut parts = vec![
        locale.plural("exportFile.sessions", content.sessions.len()),
        locale.fill("exportFile.exportedAt", &[("date", &content.exported_at)]),
    ];
    if content.case.is_some() {
        parts.insert(0, header_right(content));
    }
    // 三段資訊之間空得比日期與時間之間開
    let gap = match locale {
        Locale::ZhTw => locale.gap().repeat(2),
        Locale::En => locale.gap().to_string(),
    };
    parts.join(&gap)
}

/// 晤談的日期與時間
fn when(entry: &Entry, locale: Locale) -> String {
    [&entry.date, &entry.time, &entry.tags]
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(locale.gap())
}

/// 個案資料表裡獨占一列的欄位：內容較長或有換行
fn is_wide(value: &str) -> bool {
    value.contains('\n') || value.chars().count() > 16
}

fn header_right(content: &Content) -> String {
    let code = |case: &CaseInfo| {
        content
            .locale
            .fill("exportFile.clientCode", &[("code", &case.client_id)])
    };
    content.case.as_ref().map(code).unwrap_or_default()
}

fn footer_left(content: &Content) -> String {
    content
        .locale
        .fill("exportFile.footer", &[("date", &content.exported_at)])
}

// --- 純文字 ---

fn to_text(content: &Content) -> String {
    const LINE: &str = "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━";
    let locale = content.locale;
    let text = |key: &str| locale.text(key);
    let field = |name: &str, value: &str| {
        let line = locale.fill("exportFile.field", &[("name", name), ("value", value)]);
        line + "\n"
    };
    let section = |title: &str| locale.fill("exportFile.section", &[("title", title)]);
    // 開頭的 BOM 讓 Windows 的記事本認得 UTF-8
    let mut out = format!(
        "\u{FEFF}{LINE}\n  {}\n{LINE}\n{}\n\n",
        text("exportFile.textTitle"),
        locale.fill("exportFile.exportDate", &[("date", &content.exported_at)]),
    );
    if let Some(case) = &content.case {
        out.push_str(&format!("{}\n", section(text("exportFile.client"))));
        for (label, value) in &case.fields {
            out.push_str(&field(label, value));
        }
        out.push('\n');
    }
    for entry in &content.sessions {
        out.push_str(&format!("{LINE}\n{}\n{LINE}\n", entry.title));
        for (key, value) in [
            ("exportFile.date", &entry.date),
            ("exportFile.time", &entry.time),
            ("record.tags", &entry.tags),
        ] {
            if !value.is_empty() {
                out.push_str(&field(text(key), value));
            }
        }
        out.push('\n');
        for (key, notes) in [
            ("record.notes", &entry.notes),
            ("record.psychologist", &entry.private_notes),
        ] {
            if !notes.is_empty() {
                out.push_str(&format!("{}\n{notes}\n\n", section(text(key))));
            }
        }
    }
    out
}

// --- PDF ---

fn to_pdf(content: &Content) -> Result<Vec<u8>, ExportError> {
    pdf::render(&pdf_data(content)).map_err(ExportError::Render)
}

fn pdf_data(content: &Content) -> pdf::ExportData {
    let lines = |text: &str| {
        if text.is_empty() {
            Vec::new()
        } else {
            pdf::split_lines(text)
        }
    };
    let locale = content.locale;
    let text = |key: &str| locale.text(key).to_string();
    pdf::ExportData {
        labels: pdf::Labels {
            title: text("exportFile.title"),
            client: text("exportFile.client"),
            notes: text("record.notes"),
            psychologist_notes: text("record.psychologist"),
        },
        summary: summary(content),
        header_left: text("exportFile.header"),
        header_right: header_right(content),
        footer_left: footer_left(content),
        footer_page: text("exportFile.page"),
        fields: content
            .case
            .iter()
            .flat_map(|case| &case.fields)
            .map(|(label, value)| pdf::Field {
                name: label.to_string(),
                lines: pdf::split_lines(value),
                wide: is_wide(value),
            })
            .collect(),
        sessions: content
            .sessions
            .iter()
            .map(|entry| pdf::SessionBlock {
                title: entry.title.clone(),
                when: when(entry, locale),
                notes: lines(&entry.notes),
                psychologist_notes: lines(&entry.private_notes),
            })
            .collect(),
    }
}

// --- Word ---

// Word 匯出用的顏色（設計系統的品牌色與中性色，不含 #）
const DOCX_BRAND: &str = "C85243";
const DOCX_MUTED: &str = "8A7F76";
const DOCX_HAIRLINE: &str = "E5E2DE";
const DOCX_SUBTLE: &str = "F7F5F2";

// 區塊小標題：品牌色、粗體、略放寬字距
fn docx_section_label(text: &str) -> docx::Paragraph {
    docx::Paragraph::new(
        docx::Run::new(text)
            .size(18)
            .bold()
            .color(DOCX_BRAND)
            .spacing(20),
    )
    .space(0, 80)
    .keep_next()
}

// 個案資訊表：短欄位兩組並排，內容較長或有換行的欄位獨占一列
fn docx_field_table(fields: &[(&'static str, String)]) -> docx::Table {
    use docx::{Cell, Paragraph, Run};

    let label_width = 1500;
    let value_width = docx::TEXT_WIDTH / 2 - label_width;
    let label = |text: &str| Cell::new(Paragraph::new(Run::new(text).size(18).color(DOCX_MUTED)));
    let value = |text: &str| Cell::new(Paragraph::text(text));

    let mut rows: Vec<Vec<docx::Cell>> = Vec::new();
    let mut pending: Option<(&str, &str)> = None;
    for (name, content) in fields {
        let (name, content) = (*name, content.as_str());
        if is_wide(content) {
            if let Some((n, c)) = pending.take() {
                rows.push(vec![label(n), value(c).span(3)]);
            }
            rows.push(vec![label(name), value(content).span(3)]);
        } else if let Some((n, c)) = pending.take() {
            rows.push(vec![label(n), value(c), label(name), value(content)]);
        } else {
            pending = Some((name, content));
        }
    }
    if let Some((n, c)) = pending {
        rows.push(vec![label(n), value(c).span(3)]);
    }

    docx::Table {
        widths: vec![label_width, value_width, label_width, value_width],
        rows,
        line_color: DOCX_HAIRLINE,
    }
}

fn to_docx(content: &Content) -> Result<Vec<u8>, ExportError> {
    let mut bytes = Vec::new();
    docx::write_docx(&mut bytes, &docx_document(content))
        .map_err(|error| ExportError::Render(error.to_string()))?;
    Ok(bytes)
}

/// Word 匯出的版面：標題區、個案資訊表、逐次的晤談紀錄
fn docx_document(content: &Content) -> docx::Document {
    use docx::{Block, Border, Paragraph, Run};

    let locale = content.locale;
    let mut doc: Vec<Block> = Vec::new();

    // 標題區：標誌與名稱、文件標題、匯出資訊，底下一條品牌色的線
    doc.push(
        Paragraph::new(Run::new("  TheraNotes").size(22).bold().color(DOCX_BRAND))
            .with_logo()
            .space(0, 160)
            .into(),
    );
    doc.push(
        Paragraph::new(Run::new(locale.text("exportFile.title")).size(44).bold())
            .outline_level(1)
            .line(240)
            .space(0, 100)
            .into(),
    );
    doc.push(
        Paragraph::new(Run::new(summary(content)).size(18).color(DOCX_MUTED))
            .border_bottom(Border {
                color: DOCX_BRAND,
                width: 12,
                space: 10,
            })
            .space(0, 360)
            .into(),
    );

    if let Some(case) = &content.case {
        doc.push(docx_section_label(locale.text("exportFile.client")).into());
        doc.push(Block::Table(docx_field_table(&case.fields)));
        doc.push(Paragraph::default().into());
    }

    for entry in &content.sessions {
        // 標題與日期時間，左側一條品牌色的直線
        let bar = Border {
            color: DOCX_BRAND,
            width: 18,
            space: 8,
        };
        doc.push(
            Paragraph::new(Run::new(entry.title.as_str()).size(28).bold())
                .border_left(bar)
                .page_break_before()
                .outline_level(2)
                .keep_next()
                .into(),
        );
        doc.push(
            Paragraph::new(Run::new(when(entry, locale)).size(18).color(DOCX_MUTED))
                .border_left(bar)
                .space(0, 200)
                .keep_next()
                .into(),
        );
        if !entry.notes.is_empty() {
            doc.push(docx_section_label(locale.text("record.notes")).into());
            // 紀錄中的每一行會各自成為一個段落
            doc.push(
                Paragraph::text(entry.notes.as_str())
                    .line(360)
                    .space(0, 200)
                    .into(),
            );
        }
        if !entry.private_notes.is_empty() {
            doc.push(docx_section_label(locale.text("record.psychologist")).into());
            // 札記放在淺色底的區塊裡，與正式紀錄區隔
            doc.push(
                Paragraph::text(entry.private_notes.as_str())
                    .line(360)
                    .shade(DOCX_SUBTLE)
                    .indent(113, 113)
                    .space(0, 200)
                    .into(),
            );
        }
    }

    docx::Document {
        blocks: doc,
        header_left: locale.text("exportFile.header").to_string(),
        header_right: header_right(content),
        footer_left: footer_left(content),
        footer_page: locale.text("exportFile.page").to_string(),
        logo_png: Some(include_bytes!("../icons/128x128@2x.png")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use docx::Block;

    fn database() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::migrations::run_migrations(&conn).unwrap();
        // 虛構的測試資料，不對應任何真實個案
        conn.execute_batch(
            "INSERT INTO cases (id, client_id, name, gender, birth_date, identifier_no, phone,
                 email, case_status, risk_level, medication, case_open_date, is_recorded,
                 is_flexible_time, recurr_day_of_week, recurr_start_time, counseling_location,
                 case_conceptualization, remarks)
             VALUES (1, 'A-0001', '測試個案', '女', '2000-01-01', 'X000000000', '0900-000-000',
                 'sample@example.com', '晤談中', '低', '（範例）睡前藥物', '2026-01-05', 1,
                 0, 6, '14:00', '第一晤談室',
                 '（範例）個案近期因課業壓力出現睡眠困擾。' || char(10) || '初步以壓力調適為方向。',
                 '含特殊字元的備註 <A&B> \"引號\"');
             INSERT INTO cases (id, client_id, name) VALUES (2, 'A-0002', '測試乙');
             INSERT INTO sessions (id, case_id, session_date, session_time, title, notes, psychologist_notes)
             VALUES
                 (1, 1, '2026-01-12', '14:00', '第二次晤談', '（範例）檢視睡眠日誌。', NULL),
                 (2, 1, '2026-01-05', '14:00', '第一次晤談',
                     '（範例）個案準時到達。' || char(10) || char(9) || '1. 記錄就寢時間',
                     '（範例札記）談到家人時停頓較多。'),
                 (3, 1, '2026-01-12', '09:00', '  ', '  ', '（範例札記）無標題的一筆。'),
                 (4, 2, '2026-01-06', '10:00', '別人的紀錄', '（範例）', NULL);
             UPDATE sessions SET session_tags = '#睡眠 #家庭' WHERE id = 2;",
        )
        .unwrap();
        conn
    }

    fn request(session_ids: &[i64]) -> Request {
        Request {
            case_id: 1,
            session_ids: session_ids.to_vec(),
            format: Format::Docx,
            include_case_info: true,
            include_private_notes: false,
            include_hidden_fields: false,
            locale: Locale::ZhTw,
            output_path: String::new(),
        }
    }

    fn content(request: &Request, shown: Value, dates: DateFormat) -> Content {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 2, 1)
            .unwrap()
            .and_hms_opt(9, 5, 0)
            .unwrap();
        collect(&database(), request, shown.as_object().unwrap(), dates, now).unwrap()
    }

    fn everything() -> Content {
        let request = Request {
            include_private_notes: true,
            ..request(&[1, 2, 3])
        };
        content(&request, serde_json::json!({}), DateFormat::Iso)
    }

    /// 解開 Word 檔的內文，供檢查文字
    fn docx_text(content: &Content) -> String {
        let files = docx::read_zip_for_tests(&to_docx(content).unwrap());
        String::from_utf8(files["word/document.xml"].clone()).unwrap()
    }

    #[test]
    fn private_notes_stay_out_unless_they_are_chosen() {
        let without = content(&request(&[1, 2, 3]), serde_json::json!({}), DateFormat::Iso);
        assert!(without.sessions.iter().all(|s| s.private_notes.is_empty()));
        for text in [
            to_text(&without),
            docx_text(&without),
            // 標題文字一律交給版面，有札記才會印出來
            serde_json::to_string(&pdf_data(&without).sessions).unwrap(),
        ] {
            assert!(!text.contains("範例札記"));
            assert!(!text.contains("心理師札記"));
        }

        let with = everything();
        for text in [
            to_text(&with),
            docx_text(&with),
            serde_json::to_string(&pdf_data(&with)).unwrap(),
        ] {
            assert!(text.contains("（範例札記）談到家人時停頓較多。"));
        }
    }

    #[test]
    fn a_request_without_the_choice_leaves_private_notes_out() {
        let request: Request = serde_json::from_value(serde_json::json!({
            "case_id": 1, "session_ids": [2], "format": "txt",
            "include_case_info": false, "output_path": "/tmp/a.txt"
        }))
        .unwrap();
        assert!(!request.include_private_notes);
        assert_eq!(request.format, Format::Txt);
    }

    #[test]
    fn sessions_run_from_the_oldest_and_belong_to_the_client() {
        // 編號 4 是另一位個案的紀錄，不可混進來
        let found = content(
            &request(&[1, 2, 3, 4]),
            serde_json::json!({}),
            DateFormat::Iso,
        );
        let order: Vec<_> = found
            .sessions
            .iter()
            .map(|s| (s.title.as_str(), s.date.as_str(), s.time.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                ("第一次晤談", "2026-01-05", "14:00"),
                ("未命名", "2026-01-12", "09:00"),
                ("第二次晤談", "2026-01-12", "14:00"),
            ]
        );
        // 只選一筆時只有那一筆
        assert_eq!(
            content(&request(&[1]), serde_json::json!({}), DateFormat::Iso)
                .sessions
                .len(),
            1
        );
        let nothing = collect(
            &database(),
            &request(&[4]),
            &Map::new(),
            DateFormat::Iso,
            chrono::NaiveDateTime::default(),
        );
        assert!(matches!(nothing, Err(ExportError::NothingToExport)));
    }

    #[test]
    fn dates_follow_the_chosen_format_everywhere() {
        let found = content(&request(&[2]), serde_json::json!({}), DateFormat::Roc);
        assert_eq!(found.exported_at, "115/02/01 09:05");
        assert_eq!(found.sessions[0].date, "115/01/05");
        let fields = &found.case.as_ref().unwrap().fields;
        assert!(fields.contains(&("出生日期", "89/01/01".to_string())));
        assert!(fields.contains(&("開案日期", "115/01/05".to_string())));
        assert!(!to_text(&found).contains("2026-"));
    }

    #[test]
    fn case_fields_follow_the_form_field_settings() {
        let all = content(&request(&[2]), serde_json::json!({}), DateFormat::Iso);
        let fields = &all.case.as_ref().unwrap().fields;
        assert_eq!(fields[0], ("個案代號", "A-0001".to_string()));
        assert_eq!(fields[1], ("姓名", "測試個案".to_string()));
        assert!(fields.contains(&("固定時段", "每週六 14:00".to_string())));
        assert!(fields.contains(&("同意諮商錄音", "是".to_string())));
        // 沒填的欄位不列
        assert!(!fields.iter().any(|(label, _)| *label == "地址"));

        let hidden = content(
            &request(&[2]),
            serde_json::json!({ "show_phone": false, "show_recurr_day_of_week": false, "show_email": true }),
            DateFormat::Iso,
        );
        let labels: Vec<_> = hidden
            .case
            .as_ref()
            .unwrap()
            .fields
            .iter()
            .map(|f| f.0)
            .collect();
        assert!(!labels.contains(&"電話") && !labels.contains(&"固定時段"));
        assert!(labels.contains(&"Email"));
        assert!(!docx_text(&hidden).contains("0900-000-000"));

        // 刪除個案前的留存：隱藏的欄位也有資料，一併匯出
        let everything = content(
            &Request {
                include_hidden_fields: true,
                ..request(&[2])
            },
            serde_json::json!({ "show_phone": false, "show_recurr_day_of_week": false }),
            DateFormat::Iso,
        );
        assert_eq!(everything.case, all.case);

        // 紀錄標籤供自己整理用，只有這種留存才匯出
        assert_eq!(everything.sessions[0].tags, "#睡眠 #家庭");
        for text in [
            to_text(&everything),
            docx_text(&everything),
            serde_json::to_string(&pdf_data(&everything)).unwrap(),
        ] {
            assert!(text.contains("#睡眠 #家庭"));
        }
        assert!(!to_text(&all).contains("#睡眠"));
        assert!(!docx_text(&all).contains("#睡眠"));

        // 不匯出個案基本資料時，代號也不出現
        let records_only = content(
            &Request {
                include_case_info: false,
                ..request(&[2])
            },
            serde_json::json!({}),
            DateFormat::Iso,
        );
        assert!(!to_text(&records_only).contains("A-0001"));
        assert!(!docx_text(&records_only).contains("A-0001"));
    }

    #[test]
    fn a_client_with_only_a_name_can_be_exported() {
        let found = content(
            &Request {
                case_id: 2,
                ..request(&[4])
            },
            serde_json::json!({}),
            DateFormat::Iso,
        );
        assert_eq!(found.case.unwrap().client_id, "A-0002");
    }

    #[test]
    fn schedules_read_like_the_client_page() {
        assert_eq!(
            schedule(Locale::ZhTw, false, "7", "09:30:00", false),
            "每週日 09:30"
        );
        assert_eq!(
            schedule(Locale::ZhTw, false, "7", "09:30:00", true),
            "隔週日 09:30"
        );
        assert_eq!(
            schedule(Locale::En, false, "7", "09:30:00", false),
            "Every Sun 09:30"
        );
        assert_eq!(
            schedule(Locale::ZhTw, true, "7", "09:30", true),
            "時間不固定"
        );
        assert_eq!(schedule(Locale::ZhTw, false, "", "", false), "");
        assert_eq!(schedule(Locale::ZhTw, false, "0", "09:30", false), "");
    }

    #[test]
    fn word_sessions_are_laid_out_in_order() {
        let document = docx_document(&everything());
        let paragraphs: Vec<String> = document
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(p) => Some(p.runs.iter().map(|r| r.text.as_str()).collect()),
                Block::Table(_) => None,
            })
            .collect();
        assert_eq!(
            paragraphs,
            [
                "  TheraNotes",
                "諮商紀錄",
                "個案代號 A-0001　　共 3 次晤談　　匯出於 2026-02-01 09:05",
                "個案資訊",
                "",
                "第一次晤談",
                "2026-01-05　14:00",
                "諮商紀錄",
                "（範例）個案準時到達。\n\t1. 記錄就寢時間",
                "心理師札記",
                "（範例札記）談到家人時停頓較多。",
                "未命名",
                "2026-01-12　09:00",
                "心理師札記",
                "（範例札記）無標題的一筆。",
                "第二次晤談",
                "2026-01-12　14:00",
                "諮商紀錄",
                "（範例）檢視睡眠日誌。",
            ]
        );
        assert_eq!(document.header_right, "個案代號 A-0001");
        assert_eq!(document.footer_left, "由 TheraNotes 匯出　2026-02-01 09:05");
    }

    #[test]
    fn word_table_pairs_short_fields_and_gives_long_ones_a_row() {
        let document = docx_document(&everything());
        let table = document
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::Table(table) => Some(table),
                Block::Paragraph(_) => None,
            })
            .unwrap();
        let rows: Vec<Vec<String>> = table
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| {
                        cell.paragraph
                            .runs
                            .iter()
                            .map(|r| r.text.as_str())
                            .collect()
                    })
                    .collect()
            })
            .collect();
        assert_eq!(rows[0], ["個案代號", "A-0001", "姓名", "測試個案"]);
        let long = rows.iter().find(|row| row[0] == "個案概念化").unwrap();
        assert_eq!(long.len(), 2);
        assert!(long[1].contains('\n'));
    }

    #[test]
    fn written_files_open_as_their_format() {
        let dir = tempfile::tempdir().unwrap();
        // 設定這個環境變數可留下樣張
        let folder = std::env::var("THERANOTES_EXPORT_SAMPLES")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| dir.path().to_path_buf());
        let content = everything();
        for (format, name) in [
            (Format::Docx, "sample.docx"),
            (Format::Pdf, "sample.pdf"),
            (Format::Txt, "sample.txt"),
        ] {
            write(&content, format, &folder.join(name)).unwrap();
        }
        let read = |name: &str| std::fs::read(folder.join(name)).unwrap();

        let files = docx::read_zip_for_tests(&read("sample.docx"));
        let document = String::from_utf8(files["word/document.xml"].clone()).unwrap();
        docx::assert_balanced_for_tests(&document);
        assert!(document.contains("含特殊字元的備註 &lt;A&amp;B&gt; &quot;引號&quot;"));
        assert!(document.contains("<w:tab/>"));
        assert_eq!(&files["word/media/logo.png"][..8], b"\x89PNG\r\n\x1a\n");
        assert!(read("sample.pdf").starts_with(b"%PDF"));
        let text = String::from_utf8(read("sample.txt")).unwrap();
        assert!(text.starts_with('\u{FEFF}'));
        assert!(text.contains("危機程度：低\n"));
    }

    #[test]
    fn errors_tell_the_screen_what_to_say() {
        use std::io::{Error, ErrorKind};
        let code = |error: AttachmentError| ExportError::File(error).code();
        let io = |kind: ErrorKind| code(AttachmentError::Io(Error::from(kind)));
        assert_eq!(io(ErrorKind::PermissionDenied), "EXPORT_ACCESS");
        assert_eq!(io(ErrorKind::StorageFull), "EXPORT_DISK_FULL");
        assert_eq!(io(ErrorKind::NotFound), "EXPORT_FOLDER");
        assert_eq!(ExportError::NothingToExport.code(), "EXPORT_FAILED");
    }

    #[test]
    fn a_missing_folder_is_reported_and_nothing_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("不存在的資料夾/紀錄.txt");
        let error = write(&everything(), Format::Txt, &missing).unwrap_err();
        assert_eq!(error.code(), "EXPORT_FOLDER");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    /// 固定的文字、欄位名稱與選項換成英文，使用者寫的內容照原樣
    #[test]
    fn english_exports_translate_everything_but_the_written_content() {
        let request = Request {
            include_private_notes: true,
            include_hidden_fields: true,
            locale: Locale::En,
            ..request(&[1, 2, 3])
        };
        let found = content(&request, serde_json::json!({}), DateFormat::Iso);
        let fields = &found.case.as_ref().unwrap().fields;
        for (name, value) in [
            ("Client code", "A-0001"),
            ("Status", "Active"),
            ("Risk level", "Low"),
            ("Gender", "Female"),
            ("Regular time", "Every Sat 14:00"),
            ("Consents to audio recording", "Yes"),
        ] {
            assert!(fields.contains(&(name, value.to_string())), "{name}");
        }
        assert_eq!(found.sessions[1].title, "Untitled");
        assert_eq!(
            summary(&found),
            "Client code A-0001 · 3 sessions · Exported 2026-02-01 09:05"
        );

        // 拿掉使用者寫的內容後，不該還有中文
        let written = [
            "測試個案",
            "（範例）睡前藥物",
            "第一晤談室",
            "（範例）個案近期因課業壓力出現睡眠困擾。",
            "初步以壓力調適為方向。",
            "含特殊字元的備註",
            "引號",
            "第一次晤談",
            "第二次晤談",
            "（範例）檢視睡眠日誌。",
            "（範例）個案準時到達。",
            "記錄就寢時間",
            "（範例札記）談到家人時停頓較多。",
            "（範例札記）無標題的一筆。",
            "#睡眠 #家庭",
        ];
        let document = docx_document(&found);
        let frame = [
            document.header_left,
            document.header_right,
            document.footer_left,
            document.footer_page,
        ]
        .join(" ");
        for mut text in [
            to_text(&found),
            docx_text(&found),
            serde_json::to_string(&pdf_data(&found)).unwrap(),
            frame,
        ] {
            for content in written {
                text = text.replace(content, "");
            }
            let left: String = text
                .chars()
                .filter(|c| ('\u{3000}'..='\u{9fff}').contains(c))
                .collect();
            assert_eq!(left, "");
        }
    }

    #[test]
    fn the_language_defaults_to_chinese() {
        let request: Request = serde_json::from_value(serde_json::json!({
            "case_id": 1, "session_ids": [2], "format": "txt",
            "include_case_info": false, "output_path": "/tmp/a.txt"
        }))
        .unwrap();
        assert_eq!(request.locale, Locale::ZhTw);
    }

    /// 表單新增欄位時，提醒匯出也要加上；欄位名稱兩種語言都要有
    #[test]
    fn every_form_field_is_exported() {
        for (column, key) in CASE_FIELDS {
            for locale in [Locale::ZhTw, Locale::En] {
                assert!(!locale.text(key).is_empty(), "{column}");
            }
        }
        // 個案表單的欄位寫在 FORM_SECTIONS 的 rows: [['a', 'b'], ['c']]
        let form = include_str!("../../src/lib/case/caseForm.ts");
        let start = form.find("FORM_SECTIONS").unwrap();
        let sections = &form[start..start + form[start..].find("\n];").unwrap()];
        let mut found = 0;
        for rows in sections.split("rows: [").skip(1) {
            let mut depth = 1;
            let end = rows
                .find(|c| {
                    depth += match c {
                        '[' => 1,
                        ']' => -1,
                        _ => 0,
                    };
                    depth == 0
                })
                .unwrap();
            for name in rows[..end].split('\'').skip(1).step_by(2) {
                found += 1;
                // 開始時間與時間不固定併入固定時段
                if ["recurr_start_time", "is_flexible_time"].contains(&name) {
                    continue;
                }
                assert!(
                    CASE_FIELDS.iter().any(|(column, _)| *column == name),
                    "{name}"
                );
            }
        }
        assert!(found > 35, "只讀到 {found} 個欄位");
    }
}
