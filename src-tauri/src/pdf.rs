//! PDF 匯出：用 Typst 排版引擎把資料套進固定的版面。
//!
//! 字型內附在程式裡，不讀系統字型，所以各平台匯出的結果相同。
//! 個案內容以 JSON 資料傳給版面，不會被當成排版語法解讀。

use serde::Serialize;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

const TEMPLATE: &str = include_str!("export_template.typ");
const LOGO_PNG: &[u8] = include_bytes!("../icons/128x128@2x.png");
const FONTS: [&[u8]; 2] = [
    include_bytes!("../fonts/NotoSansTC-Regular.otf"),
    include_bytes!("../fonts/NotoSansTC-Bold.otf"),
];

/// 個案資訊的一個欄位
#[derive(Debug, Serialize, PartialEq)]
pub struct Field {
    pub name: String,
    pub lines: Vec<String>,
    /// 內容較長或有多行時獨占一列
    pub wide: bool,
}

/// 一次晤談
#[derive(Debug, Serialize, PartialEq)]
pub struct SessionBlock {
    pub title: String,
    pub when: String,
    pub notes: Vec<String>,
    pub psychologist_notes: Vec<String>,
}

/// 固定的標題，依介面的語言
#[derive(Debug, Serialize, PartialEq)]
pub struct Labels {
    pub title: String,
    pub client: String,
    pub notes: String,
    pub psychologist_notes: String,
}

/// 整份匯出文件的內容
#[derive(Debug, Serialize, PartialEq)]
pub struct ExportData {
    pub labels: Labels,
    pub summary: String,
    pub header_left: String,
    pub header_right: String,
    pub footer_left: String,
    /// `{page}` 與 `{pages}` 換成目前頁碼與總頁數
    pub footer_page: String,
    pub fields: Vec<Field>,
    pub sessions: Vec<SessionBlock>,
}

/// 把一段文字切成行。行首的空白與定位字元換成不會被排版引擎吃掉的空白，
/// 讓使用者自己打的縮排保留下來。
pub fn split_lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| {
            let rest = line.trim_start_matches([' ', '\t']);
            let mut out = String::new();
            for ch in line[..line.len() - rest.len()].chars() {
                out.push_str(if ch == '\t' {
                    "\u{a0}\u{a0}\u{a0}\u{a0}"
                } else {
                    "\u{a0}"
                });
            }
            out.push_str(rest.trim_end());
            out
        })
        .collect()
}

struct ExportWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    data: Bytes,
}

fn file_id(path: &str) -> FileId {
    RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(path).expect("固定的檔名"),
    )
    .intern()
}

impl World for ExportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    // 版面只能讀到這兩個檔案，讀不到磁碟上的任何東西
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == file_id("data.json") {
            Ok(self.data.clone())
        } else if id == file_id("logo.png") {
            Ok(Bytes::new(LOGO_PNG))
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn describe(errors: &[typst::diag::SourceDiagnostic]) -> String {
    errors
        .iter()
        .map(|error| error.message.to_string())
        .collect::<Vec<_>>()
        .join("；")
}

/// 把資料排成頁面
fn layout(data: &ExportData) -> Result<PagedDocument, String> {
    let json = serde_json::to_vec(data).map_err(|e| format!("整理匯出資料失敗：{e}"))?;
    let fonts: Vec<Font> = FONTS
        .iter()
        .flat_map(|bytes| Font::iter(Bytes::new(*bytes)))
        .collect();
    let world = ExportWorld {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        main: Source::new(file_id("main.typ"), TEMPLATE.to_string()),
        data: Bytes::new(json),
    };
    typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|errors| format!("PDF 排版失敗：{}", describe(&errors)))
}

/// 產生 PDF 的內容
pub fn render(data: &ExportData) -> Result<Vec<u8>, String> {
    let result = layout(data).and_then(|document| {
        typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
            .map_err(|errors| format!("產生 PDF 失敗：{}", describe(&errors)))
    });
    // 排版引擎會暫存中間結果；匯出不常發生，做完就釋放
    typst::comemo::evict(0);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ExportData {
        ExportData {
            labels: Labels {
                title: "諮商紀錄".into(),
                client: "個案資訊".into(),
                notes: "諮商紀錄".into(),
                psychologist_notes: "心理師札記".into(),
            },
            summary: "個案代號 A-0001　　共 2 次晤談　　匯出於 2026-01-06 09:00".into(),
            header_left: "TheraNotes　諮商紀錄".into(),
            header_right: "個案代號 A-0001".into(),
            footer_left: "由 TheraNotes 匯出　2026-01-06 09:00".into(),
            footer_page: "第 {page} 頁，共 {pages} 頁".into(),
            fields: vec![
                Field {
                    name: "個案代號".into(),
                    lines: vec!["A-0001".into()],
                    wide: false,
                },
                Field {
                    name: "姓名".into(),
                    lines: vec!["測試個案".into()],
                    wide: false,
                },
                Field {
                    name: "備註".into(),
                    lines: vec!["第一行".into(), "第二行".into()],
                    wide: true,
                },
            ],
            sessions: vec![
                SessionBlock {
                    title: "第一次晤談".into(),
                    when: "2026-01-05　14:00".into(),
                    notes: split_lines("（範例）第一段。\n\n\t1. 縮排的項目"),
                    psychologist_notes: split_lines("（範例）札記。"),
                },
                SessionBlock {
                    title: "第二次晤談".into(),
                    when: "2026-01-12".into(),
                    notes: vec![],
                    psychologist_notes: vec![],
                },
            ],
        }
    }

    #[test]
    fn renders_a_pdf_with_the_bundled_fonts() {
        let pdf = render(&sample()).expect("應能產生 PDF");
        assert!(pdf.starts_with(b"%PDF"));
        assert!(pdf.len() > 10_000);
    }

    #[test]
    fn every_session_starts_on_its_own_page() {
        // 個案資訊一頁，兩次晤談各一頁
        let document = compile_for_tests(&sample());
        assert_eq!(document, 3);
    }

    #[test]
    fn markup_characters_in_the_content_are_plain_text() {
        let mut data = sample();
        data.sessions[0].title = "#strong[x] $1 + 2$ <label> @ref *星* _線_ `碼` \\ //".into();
        data.sessions[0].notes =
            split_lines("#import \"x.typ\"\n#read(\"/etc/passwd\")\n= 不是標題\n<A&B> \"引號\"");
        data.fields[1].lines = vec!["#pagebreak()".into()];
        // 內容若被當成語法，#import 與 #read 會讓排版失敗，#pagebreak 會多出一頁
        assert_eq!(compile_for_tests(&data), 3);
    }

    #[test]
    fn long_text_flows_onto_more_pages() {
        let mut data = sample();
        let paragraph = "（範例）這是一段用來測試分頁的長段落，內容為虛構文字。".repeat(12);
        data.sessions[0].notes = (0..40).map(|_| paragraph.clone()).collect();
        assert!(compile_for_tests(&data) > 4);
    }

    #[test]
    fn empty_export_still_renders() {
        let mut data = sample();
        data.fields.clear();
        data.sessions.clear();
        assert_eq!(compile_for_tests(&data), 1);
    }

    #[test]
    fn leading_whitespace_is_kept_and_line_endings_are_normalised() {
        assert_eq!(
            split_lines("a\r\n  b\r\tc  \n"),
            vec!["a", "\u{a0}\u{a0}b", "\u{a0}\u{a0}\u{a0}\u{a0}c", ""]
        );
    }

    /// 排版後回傳頁數
    fn compile_for_tests(data: &ExportData) -> usize {
        layout(data).expect("應能排版").pages().len()
    }
}
