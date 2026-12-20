//! 產生 Word（.docx）檔。
//!
//! .docx 是一個 ZIP 檔，裡面放幾份 XML。這裡直接寫出需要的 XML 與 ZIP 結構，不依賴外部套件：
//! 匯出的內容只有文字段落、簡單的表格與一張標誌圖，自己寫比較容易掌握編碼、字型與特殊字元的處理。
//!
//! - 文字一律經過 [`escape_text`]：跳脫 XML 特殊字元，並移除 XML 不允許的控制字元
//!   （含有這些字元的檔案 Word 會直接拒絕開啟）。
//! - 內文中的換行會拆成獨立的段落，定位字元轉成 Word 的定位點。
//! - 明確指定東亞字型與語言，中文不會落到西文字型。
//! - ZIP 以「不壓縮」方式儲存。內容以文字為主，檔案大小的差異可以忽略，換來的是不需要壓縮程式庫。
//!
//! 長度單位：字級是半點（21 = 10.5pt），間距與寬度是 twip（1/20 pt，567 約 1 公分），
//! 框線粗細是 1/8 pt。顏色是不含 # 的十六進位色碼。

use std::io::{self, Write};

/// 一段連續、格式相同的文字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub size: Option<u32>,
    pub bold: bool,
    pub color: Option<&'static str>,
    /// 字距（twip），用於小標題
    pub spacing: i32,
}

impl Run {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            size: None,
            bold: false,
            color: None,
            spacing: 0,
        }
    }

    pub fn size(mut self, size: u32) -> Self {
        self.size = Some(size);
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn color(mut self, color: &'static str) -> Self {
        self.color = Some(color);
        self
    }

    pub fn spacing(mut self, spacing: i32) -> Self {
        self.spacing = spacing;
        self
    }
}

/// 段落的一側框線
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Border {
    pub color: &'static str,
    /// 粗細，1/8 pt
    pub width: u32,
    /// 與文字的距離，pt
    pub space: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    pub centered: bool,
    pub before: u32,
    pub after: u32,
    /// 行距（240 = 單行）；0 表示沿用預設
    pub line: u32,
    pub indent_left: u32,
    pub indent_right: u32,
    pub border_left: Option<Border>,
    pub border_bottom: Option<Border>,
    pub shade: Option<&'static str>,
    /// 與下一段留在同一頁，避免標題落在頁尾
    pub keep_next: bool,
    /// 在段落最前面放標誌圖
    pub logo: bool,
    /// 從新的一頁開始
    pub page_break_before: bool,
    /// 大綱階層（1 為最上層），會出現在 Word 的功能窗格與目錄
    pub outline_level: Option<u8>,
}

impl Paragraph {
    pub fn new(run: Run) -> Self {
        Self {
            runs: vec![run],
            ..Self::default()
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self::new(Run::new(text))
    }

    pub fn space(mut self, before: u32, after: u32) -> Self {
        self.before = before;
        self.after = after;
        self
    }

    pub fn line(mut self, line: u32) -> Self {
        self.line = line;
        self
    }

    pub fn indent(mut self, left: u32, right: u32) -> Self {
        self.indent_left = left;
        self.indent_right = right;
        self
    }

    pub fn border_left(mut self, border: Border) -> Self {
        self.border_left = Some(border);
        self
    }

    pub fn border_bottom(mut self, border: Border) -> Self {
        self.border_bottom = Some(border);
        self
    }

    pub fn shade(mut self, color: &'static str) -> Self {
        self.shade = Some(color);
        self
    }

    pub fn keep_next(mut self) -> Self {
        self.keep_next = true;
        self
    }

    pub fn page_break_before(mut self) -> Self {
        self.page_break_before = true;
        self
    }

    pub fn outline_level(mut self, level: u8) -> Self {
        self.outline_level = Some(level.clamp(1, 9));
        self
    }

    pub fn with_logo(mut self) -> Self {
        self.logo = true;
        self
    }
}

/// 表格的一格。`span` 是橫跨的欄數。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub paragraph: Paragraph,
    pub span: usize,
}

impl Cell {
    pub fn new(paragraph: Paragraph) -> Self {
        Self { paragraph, span: 1 }
    }

    pub fn span(mut self, span: usize) -> Self {
        self.span = span;
        self
    }
}

/// 只有橫向細線的表格，用來排列「欄位名稱、內容」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// 各欄寬度（twip）
    pub widths: Vec<u32>,
    pub rows: Vec<Vec<Cell>>,
    pub line_color: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

impl From<Paragraph> for Block {
    fn from(paragraph: Paragraph) -> Self {
        Block::Paragraph(paragraph)
    }
}

/// 一份文件。頁首只出現在第二頁之後（第一頁有自己的標題區），頁尾每頁都有。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub header_left: String,
    pub header_right: String,
    pub footer_left: String,
    /// 頁碼的寫法，`{page}` 與 `{pages}` 會換成目前頁碼與總頁數
    pub footer_page: String,
    /// 標誌圖（PNG）。有段落要求放標誌時才會寫進檔案。
    pub logo_png: Option<&'static [u8]>,
}

/// 西文字型與東亞字型。使用者電腦上沒有這個字型時，Word 會自動改用系統的預設字型。
const LATIN_FONT: &str = "Calibri";
const EAST_ASIA_FONT: &str = "Microsoft JhengHei";

/// 預設文字：10.5pt、深色
const DEFAULT_SIZE: u32 = 21;
const DEFAULT_COLOR: &str = "2A2622";
const MUTED_COLOR: &str = "8A7F76";
const HAIRLINE_COLOR: &str = "E5E2DE";

/// A4 直式，四邊 2.2 公分
const PAGE_WIDTH: u32 = 11906;
const PAGE_HEIGHT: u32 = 16838;
const MARGIN: u32 = 1247;
/// 版心寬度
pub const TEXT_WIDTH: u32 = PAGE_WIDTH - 2 * MARGIN;

/// 標誌圖的邊長（EMU，360000 = 1 公分）
const LOGO_SIZE: u32 = 288_000;

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const XML_HEADER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// 跳脫 XML 特殊字元，並移除 XML 1.0 不允許出現的字元。
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 允許的字元範圍；其餘（多數控制字元、U+FFFE、U+FFFF）直接略過
            '\t'
            | '\n'
            | '\r'
            | '\u{20}'..='\u{D7FF}'
            | '\u{E000}'..='\u{FFFD}'
            | '\u{10000}'..='\u{10FFFF}' => out.push(c),
            _ => {}
        }
    }
    out
}

fn content_types(with_logo: bool) -> String {
    let png = if with_logo {
        r#"<Default Extension="png" ContentType="image/png"/>"#
    } else {
        ""
    };
    format!(
        r#"{XML_HEADER}
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{png}<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>"#
    )
}

fn document_rels(with_logo: bool) -> String {
    let logo = if with_logo {
        format!(r#"<Relationship Id="rId4" Type="{NS_R}/image" Target="media/logo.png"/>"#)
    } else {
        String::new()
    };
    format!(
        r#"{XML_HEADER}
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{NS_R}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{NS_R}/header" Target="header1.xml"/><Relationship Id="rId3" Type="{NS_R}/footer" Target="footer1.xml"/>{logo}</Relationships>"#
    )
}

fn styles_xml() -> String {
    format!(
        r#"{XML_HEADER}
<w:styles xmlns:w="{NS_W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{LATIN_FONT}" w:hAnsi="{LATIN_FONT}" w:eastAsia="{EAST_ASIA_FONT}" w:cs="{LATIN_FONT}"/><w:color w:val="{DEFAULT_COLOR}"/><w:sz w:val="{DEFAULT_SIZE}"/><w:szCs w:val="{DEFAULT_SIZE}"/><w:lang w:val="en-US" w:eastAsia="zh-TW"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="300" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style></w:styles>"#
    )
}

fn border_xml(side: &str, border: Border) -> String {
    format!(
        r#"<w:{side} w:val="single" w:sz="{}" w:space="{}" w:color="{}"/>"#,
        border.width, border.space, border.color
    )
}

fn paragraph_properties(paragraph: &Paragraph) -> String {
    let mut out = String::new();
    if paragraph.keep_next {
        out.push_str("<w:keepNext/>");
    }
    if paragraph.page_break_before {
        out.push_str("<w:pageBreakBefore/>");
    }
    if paragraph.border_left.is_some() || paragraph.border_bottom.is_some() {
        out.push_str("<w:pBdr>");
        if let Some(border) = paragraph.border_left {
            out.push_str(&border_xml("left", border));
        }
        if let Some(border) = paragraph.border_bottom {
            out.push_str(&border_xml("bottom", border));
        }
        out.push_str("</w:pBdr>");
    }
    if let Some(color) = paragraph.shade {
        out.push_str(&format!(
            r#"<w:shd w:val="clear" w:color="auto" w:fill="{color}"/>"#
        ));
    }
    if paragraph.before > 0 || paragraph.after > 0 || paragraph.line > 0 {
        out.push_str(&format!(
            r#"<w:spacing w:before="{}" w:after="{}""#,
            paragraph.before, paragraph.after
        ));
        if paragraph.line > 0 {
            out.push_str(&format!(
                r#" w:line="{}" w:lineRule="auto""#,
                paragraph.line
            ));
        }
        out.push_str("/>");
    }
    if paragraph.indent_left > 0 || paragraph.indent_right > 0 {
        out.push_str(&format!(
            r#"<w:ind w:left="{}" w:right="{}"/>"#,
            paragraph.indent_left, paragraph.indent_right
        ));
    }
    if paragraph.centered {
        out.push_str(r#"<w:jc w:val="center"/>"#);
    }
    if let Some(level) = paragraph.outline_level {
        // 檔案裡的階層從 0 起算
        out.push_str(&format!(r#"<w:outlineLvl w:val="{}"/>"#, level - 1));
    }
    if out.is_empty() {
        out
    } else {
        format!("<w:pPr>{out}</w:pPr>")
    }
}

fn run_properties(run: &Run) -> String {
    let mut out = String::new();
    if run.bold {
        out.push_str("<w:b/><w:bCs/>");
    }
    if let Some(color) = run.color {
        out.push_str(&format!(r#"<w:color w:val="{color}"/>"#));
    }
    if run.spacing != 0 {
        out.push_str(&format!(r#"<w:spacing w:val="{}"/>"#, run.spacing));
    }
    if let Some(size) = run.size {
        out.push_str(&format!(
            r#"<w:sz w:val="{size}"/><w:szCs w:val="{size}"/>"#
        ));
    }
    if out.is_empty() {
        out
    } else {
        format!("<w:rPr>{out}</w:rPr>")
    }
}

/// 一行文字的內容：定位字元轉成 `<w:tab/>`，其餘放在保留空白的 `<w:t>` 裡。
fn text_xml(line: &str) -> String {
    let mut out = String::new();
    for (i, piece) in line.split('\t').enumerate() {
        if i > 0 {
            out.push_str("<w:tab/>");
        }
        if !piece.is_empty() {
            out.push_str(r#"<w:t xml:space="preserve">"#);
            out.push_str(&escape_text(piece));
            out.push_str("</w:t>");
        }
    }
    out
}

fn logo_xml() -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{LOGO_SIZE}" cy="{LOGO_SIZE}"/><wp:docPr id="1" name="TheraNotes"/><a:graphic xmlns:a="{NS_A}"><a:graphicData uri="{NS_PIC}"><pic:pic xmlns:pic="{NS_PIC}"><pic:nvPicPr><pic:cNvPr id="1" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId4"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{LOGO_SIZE}" cy="{LOGO_SIZE}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

/// 把一個段落寫成 XML。文字中的每一行各自成為一個段落（Windows 的 \r\n 也視為一個換行），
/// 格式相同，所以左側框線與底色在 Word 裡會連成一整塊。
fn paragraph_xml(out: &mut String, paragraph: &Paragraph, with_logo: bool) {
    // 每個 run 依換行切開，再依行重新組合
    let mut lines: Vec<Vec<(usize, String)>> = vec![Vec::new()];
    for (index, run) in paragraph.runs.iter().enumerate() {
        let normalized = run.text.replace("\r\n", "\n").replace('\r', "\n");
        for (i, piece) in normalized.split('\n').enumerate() {
            if i > 0 {
                lines.push(Vec::new());
            }
            if !piece.is_empty() {
                lines.last_mut().unwrap().push((index, piece.to_string()));
            }
        }
    }

    let last = lines.len() - 1;
    for (i, line) in lines.iter().enumerate() {
        // 段前、段後的間距與底線只加在第一行之前與最後一行之後
        let mut piece = paragraph.clone();
        if i > 0 {
            piece.before = 0;
            piece.page_break_before = false;
        }
        if i < last {
            piece.after = 0;
            piece.border_bottom = None;
        }
        out.push_str("<w:p>");
        out.push_str(&paragraph_properties(&piece));
        if i == 0 && paragraph.logo && with_logo {
            out.push_str(&logo_xml());
        }
        for (index, text) in line {
            out.push_str("<w:r>");
            out.push_str(&run_properties(&paragraph.runs[*index]));
            out.push_str(&text_xml(text));
            out.push_str("</w:r>");
        }
        out.push_str("</w:p>");
    }
}

fn table_xml(out: &mut String, table: &Table) {
    let line = format!(
        r#"w:val="single" w:sz="4" w:space="0" w:color="{}""#,
        table.line_color
    );
    out.push_str(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblBorders><w:top {line}/><w:bottom {line}/><w:insideH {line}/></w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="70" w:type="dxa"/><w:left w:w="57" w:type="dxa"/><w:bottom w:w="70" w:type="dxa"/><w:right w:w="113" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#,
        table.widths.iter().sum::<u32>()
    ));
    for width in &table.widths {
        out.push_str(&format!(r#"<w:gridCol w:w="{width}"/>"#));
    }
    out.push_str("</w:tblGrid>");
    for row in &table.rows {
        out.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
        let mut column = 0;
        for cell in row {
            let span = cell.span.max(1);
            let width: u32 = table.widths.iter().skip(column).take(span).sum();
            column += span;
            out.push_str(&format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>"#
            ));
            if span > 1 {
                out.push_str(&format!(r#"<w:gridSpan w:val="{span}"/>"#));
            }
            out.push_str("</w:tcPr>");
            paragraph_xml(out, &cell.paragraph, false);
            out.push_str("</w:tc>");
        }
        out.push_str("</w:tr>");
    }
    out.push_str("</w:tbl>");
}

fn document_xml(document: &Document, with_logo: bool) -> String {
    let mut out = format!(
        r#"{XML_HEADER}
<w:document xmlns:w="{NS_W}" xmlns:r="{NS_R}" xmlns:wp="{NS_WP}"><w:body>"#
    );
    for block in &document.blocks {
        match block {
            Block::Paragraph(paragraph) => paragraph_xml(&mut out, paragraph, with_logo),
            Block::Table(table) => table_xml(&mut out, table),
        }
    }
    // 表格不能是文件的最後一個元素，補一個空段落
    if matches!(document.blocks.last(), Some(Block::Table(_))) {
        out.push_str("<w:p/>");
    }
    out.push_str(&format!(
        r#"<w:sectPr><w:headerReference w:type="default" r:id="rId2"/><w:footerReference w:type="default" r:id="rId3"/><w:footerReference w:type="first" r:id="rId3"/><w:pgSz w:w="{PAGE_WIDTH}" w:h="{PAGE_HEIGHT}"/><w:pgMar w:top="{MARGIN}" w:right="{MARGIN}" w:bottom="{MARGIN}" w:left="{MARGIN}" w:header="624" w:footer="624" w:gutter="0"/><w:titlePg/></w:sectPr></w:body></w:document>"#
    ));
    out
}

fn small_run(text: &str) -> String {
    format!(
        r#"<w:r><w:rPr><w:color w:val="{MUTED_COLOR}"/><w:sz w:val="16"/><w:szCs w:val="16"/></w:rPr>{}</w:r>"#,
        text_xml(text)
    )
}

fn field_xml(instruction: &str) -> String {
    format!(
        r#"<w:fldSimple w:instr=" {instruction} "><w:r><w:rPr><w:color w:val="{MUTED_COLOR}"/><w:sz w:val="16"/><w:szCs w:val="16"/></w:rPr><w:t>1</w:t></w:r></w:fldSimple>"#
    )
}

/// 頁首、頁尾共用的一行：左邊一段文字，右邊靠右對齊另一段。
fn margin_line(left: &str, right: &str, border: &str) -> String {
    format!(
        r#"<w:p><w:pPr>{border}<w:tabs><w:tab w:val="right" w:pos="{TEXT_WIDTH}"/></w:tabs></w:pPr>{}<w:r><w:tab/></w:r>{right}</w:p>"#,
        small_run(left)
    )
}

fn header_xml(document: &Document) -> String {
    let border = format!(
        r#"<w:pBdr><w:bottom w:val="single" w:sz="4" w:space="6" w:color="{HAIRLINE_COLOR}"/></w:pBdr>"#
    );
    format!(
        r#"{XML_HEADER}
<w:hdr xmlns:w="{NS_W}">{}</w:hdr>"#,
        margin_line(
            &document.header_left,
            &small_run(&document.header_right),
            &border
        )
    )
}

fn footer_xml(document: &Document) -> String {
    // 把 {page}、{pages} 換成 Word 的頁碼欄位，其餘照原樣輸出
    let mut right = String::new();
    let mut rest = document.footer_page.as_str();
    while !rest.is_empty() {
        let next = [("{page}", "PAGE"), ("{pages}", "NUMPAGES")]
            .into_iter()
            .filter_map(|(token, field)| rest.find(token).map(|at| (at, token, field)))
            .min_by_key(|(at, _, _)| *at);
        match next {
            Some((at, token, field)) => {
                if at > 0 {
                    right.push_str(&small_run(&rest[..at]));
                }
                right.push_str(&field_xml(field));
                rest = &rest[at + token.len()..];
            }
            None => {
                right.push_str(&small_run(rest));
                rest = "";
            }
        }
    }
    format!(
        r#"{XML_HEADER}
<w:ftr xmlns:w="{NS_W}">{}</w:ftr>"#,
        margin_line(&document.footer_left, &right, "")
    )
}

/// 把文件寫成一份 .docx。
pub fn write_docx<W: Write>(writer: W, document: &Document) -> io::Result<()> {
    let wants_logo = document.blocks.iter().any(|block| match block {
        Block::Paragraph(paragraph) => paragraph.logo,
        Block::Table(_) => false,
    });
    let logo = document.logo_png.filter(|_| wants_logo);

    let mut zip = StoredZip::new(writer);
    // [Content_Types].xml 依慣例放在第一個
    zip.add(
        "[Content_Types].xml",
        content_types(logo.is_some()).as_bytes(),
    )?;
    zip.add("_rels/.rels", ROOT_RELS.as_bytes())?;
    zip.add(
        "word/_rels/document.xml.rels",
        document_rels(logo.is_some()).as_bytes(),
    )?;
    zip.add("word/styles.xml", styles_xml().as_bytes())?;
    zip.add("word/header1.xml", header_xml(document).as_bytes())?;
    zip.add("word/footer1.xml", footer_xml(document).as_bytes())?;
    if let Some(png) = logo {
        zip.add("word/media/logo.png", png)?;
    }
    zip.add(
        "word/document.xml",
        document_xml(document, logo.is_some()).as_bytes(),
    )?;
    zip.finish()
}

/// CRC-32（IEEE 802.3），ZIP 用來檢查每個檔案的內容。
fn crc32(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                k += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = TABLE[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

struct ZipEntry {
    name: &'static str,
    crc: u32,
    size: u32,
    offset: u32,
}

/// 只支援「不壓縮」的 ZIP 寫入器，足以產生合法的 .docx。
struct StoredZip<W: Write> {
    writer: W,
    offset: u32,
    entries: Vec<ZipEntry>,
}

// 固定的時間戳記（1980-01-01 00:00），讓相同內容產生相同的檔案
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = 0x0021;
const VERSION: u16 = 20;

fn too_large() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "內容超過 ZIP 格式的大小上限")
}

impl<W: Write> StoredZip<W> {
    fn new(writer: W) -> Self {
        Self {
            writer,
            offset: 0,
            entries: Vec::new(),
        }
    }

    fn add(&mut self, name: &'static str, data: &[u8]) -> io::Result<()> {
        let size = u32::try_from(data.len()).map_err(|_| too_large())?;
        let crc = crc32(data);
        let mut header = Vec::with_capacity(30 + name.len());
        header.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        header.extend_from_slice(&VERSION.to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes()); // 旗標
        header.extend_from_slice(&0u16.to_le_bytes()); // 壓縮方式：0 = 不壓縮
        header.extend_from_slice(&DOS_TIME.to_le_bytes());
        header.extend_from_slice(&DOS_DATE.to_le_bytes());
        header.extend_from_slice(&crc.to_le_bytes());
        header.extend_from_slice(&size.to_le_bytes()); // 壓縮後大小
        header.extend_from_slice(&size.to_le_bytes()); // 原始大小
        header.extend_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes()); // 額外欄位長度
        header.extend_from_slice(name.as_bytes());

        self.writer.write_all(&header)?;
        self.writer.write_all(data)?;
        self.entries.push(ZipEntry {
            name,
            crc,
            size,
            offset: self.offset,
        });
        self.offset = self
            .offset
            .checked_add(header.len() as u32)
            .and_then(|o| o.checked_add(size))
            .ok_or_else(too_large)?;
        Ok(())
    }

    fn finish(mut self) -> io::Result<()> {
        let mut directory = Vec::new();
        for entry in &self.entries {
            directory.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            directory.extend_from_slice(&VERSION.to_le_bytes()); // 建立時的版本
            directory.extend_from_slice(&VERSION.to_le_bytes()); // 解開所需的版本
            directory.extend_from_slice(&0u16.to_le_bytes()); // 旗標
            directory.extend_from_slice(&0u16.to_le_bytes()); // 壓縮方式
            directory.extend_from_slice(&DOS_TIME.to_le_bytes());
            directory.extend_from_slice(&DOS_DATE.to_le_bytes());
            directory.extend_from_slice(&entry.crc.to_le_bytes());
            directory.extend_from_slice(&entry.size.to_le_bytes());
            directory.extend_from_slice(&entry.size.to_le_bytes());
            directory.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes()); // 額外欄位長度
            directory.extend_from_slice(&0u16.to_le_bytes()); // 註解長度
            directory.extend_from_slice(&0u16.to_le_bytes()); // 起始磁碟編號
            directory.extend_from_slice(&0u16.to_le_bytes()); // 內部屬性
            directory.extend_from_slice(&0u32.to_le_bytes()); // 外部屬性
            directory.extend_from_slice(&entry.offset.to_le_bytes());
            directory.extend_from_slice(entry.name.as_bytes());
        }
        let directory_size = u32::try_from(directory.len()).map_err(|_| too_large())?;
        let count = self.entries.len() as u16;

        self.writer.write_all(&directory)?;
        self.writer.write_all(&0x0605_4b50u32.to_le_bytes())?;
        self.writer.write_all(&0u16.to_le_bytes())?; // 這個磁碟的編號
        self.writer.write_all(&0u16.to_le_bytes())?; // 目錄所在的磁碟
        self.writer.write_all(&count.to_le_bytes())?;
        self.writer.write_all(&count.to_le_bytes())?;
        self.writer.write_all(&directory_size.to_le_bytes())?;
        self.writer.write_all(&self.offset.to_le_bytes())?;
        self.writer.write_all(&0u16.to_le_bytes())?; // 註解長度
        self.writer.flush()
    }
}

/// 測試用：依 ZIP 規格讀回檔案內容並核對檢查碼。
#[cfg(test)]
pub fn read_zip_for_tests(data: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn u16_at(data: &[u8], at: usize) -> usize {
        u16::from_le_bytes([data[at], data[at + 1]]) as usize
    }
    fn u32_at(data: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
    }

    let end = data.len() - 22;
    assert_eq!(u32_at(data, end), 0x0605_4b50, "結尾記錄的標記");
    let count = u16_at(data, end + 10);
    let directory_size = u32_at(data, end + 12) as usize;
    let mut at = u32_at(data, end + 16) as usize;
    assert_eq!(at + directory_size, end, "目錄緊接在結尾記錄之前");

    let mut files = std::collections::BTreeMap::new();
    for _ in 0..count {
        assert_eq!(u32_at(data, at), 0x0201_4b50, "目錄項目的標記");
        assert_eq!(u16_at(data, at + 10), 0, "不壓縮");
        let crc = u32_at(data, at + 16);
        let size = u32_at(data, at + 24) as usize;
        let name_len = u16_at(data, at + 28);
        let local = u32_at(data, at + 42) as usize;
        let name = String::from_utf8(data[at + 46..at + 46 + name_len].to_vec()).unwrap();

        assert_eq!(u32_at(data, local), 0x0403_4b50, "檔案標頭的標記");
        assert_eq!(u32_at(data, local + 14), crc);
        assert_eq!(u32_at(data, local + 18) as usize, size);
        assert_eq!(u16_at(data, local + 26), name_len);
        let start = local + 30 + name_len + u16_at(data, local + 28);
        let content = data[start..start + size].to_vec();
        assert_eq!(crc32(&content), crc, "{name} 的檢查碼");

        files.insert(name, content);
        at += 46 + name_len;
    }
    assert_eq!(at, end);
    files
}

/// 測試用：粗略確認 XML 的標籤成對。足以抓到漏掉結尾標籤或跳脫失敗的情況。
#[cfg(test)]
pub fn assert_balanced_for_tests(xml: &str) {
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        let close = open + rest[open..].find('>').expect("標籤沒有結尾");
        let tag = &rest[open + 1..close];
        rest = &rest[close + 1..];
        if tag.starts_with('?') || tag.ends_with('/') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            assert_eq!(stack.pop(), Some(name), "結尾標籤對不上");
        } else {
            stack.push(tag.split(' ').next().unwrap());
        }
    }
    assert!(stack.is_empty(), "有標籤沒有關閉：{stack:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn document(blocks: Vec<Block>) -> Document {
        Document {
            blocks,
            header_left: "頁首左".to_string(),
            header_right: "頁首右".to_string(),
            footer_left: "頁尾左".to_string(),
            footer_page: "第 {page} 頁，共 {pages} 頁".to_string(),
            logo_png: Some(b"\x89PNG fake image bytes"),
        }
    }

    fn build(blocks: Vec<Block>) -> BTreeMap<String, String> {
        let mut bytes = Vec::new();
        write_docx(&mut bytes, &document(blocks)).unwrap();
        read_zip_for_tests(&bytes)
            .into_iter()
            .map(|(name, content)| (name, String::from_utf8_lossy(&content).into_owned()))
            .collect()
    }

    fn body(paragraph: Paragraph) -> String {
        build(vec![paragraph.into()])["word/document.xml"].clone()
    }

    #[test]
    fn crc32_matches_the_reference_value() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn package_contains_every_required_part() {
        let files = build(vec![Paragraph::text("測試").into()]);
        let names: Vec<&str> = files.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "[Content_Types].xml",
                "_rels/.rels",
                "word/_rels/document.xml.rels",
                "word/document.xml",
                "word/footer1.xml",
                "word/header1.xml",
                "word/styles.xml"
            ]
        );
        for (name, xml) in &files {
            assert!(xml.starts_with("<?xml"), "{name}");
            assert_balanced_for_tests(xml);
        }
    }

    #[test]
    fn content_types_comes_first() {
        let mut bytes = Vec::new();
        write_docx(&mut bytes, &document(Vec::new())).unwrap();
        assert_eq!(&bytes[30..30 + 19], b"[Content_Types].xml");
    }

    #[test]
    fn chinese_text_is_stored_as_utf8() {
        let xml = body(Paragraph::text("諮商紀錄：個案表示近期睡眠改善。"));
        assert!(xml.contains("諮商紀錄：個案表示近期睡眠改善。"));
    }

    #[test]
    fn east_asian_font_and_language_are_declared() {
        let styles = &build(Vec::new())["word/styles.xml"];
        assert!(styles.contains(r#"w:eastAsia="Microsoft JhengHei""#));
        assert!(styles.contains(r#"w:eastAsia="zh-TW""#));
    }

    #[test]
    fn special_characters_are_escaped() {
        let xml = body(Paragraph::text(r#"A & B <c> "d" 'e' ]]>"#));
        assert!(xml.contains("A &amp; B &lt;c&gt; &quot;d&quot; &apos;e&apos; ]]&gt;"));
        assert_balanced_for_tests(&xml);
    }

    #[test]
    fn characters_that_xml_forbids_are_dropped() {
        assert_eq!(
            escape_text("a\u{0}b\u{8}c\u{1F}d\u{FFFE}e\u{FFFF}f"),
            "abcdef"
        );
        assert_eq!(escape_text("表情😀與罕用字𠮷"), "表情😀與罕用字𠮷");
    }

    #[test]
    fn each_line_becomes_its_own_paragraph() {
        let xml = body(Paragraph::text("第一行\n第二行\r\n\r\n第四行"));
        assert_eq!(xml.matches("<w:p>").count(), 4);
        // 空白行是沒有文字的段落
        assert!(xml.contains("第二行</w:t></w:r></w:p><w:p></w:p><w:p>"));
        assert!(!xml.contains('\r'));
    }

    #[test]
    fn spacing_applies_only_around_a_multi_line_paragraph() {
        let xml = body(Paragraph::text("甲\n乙\n丙").space(100, 200));
        assert_eq!(xml.matches(r#"w:before="100""#).count(), 1);
        assert_eq!(xml.matches(r#"w:after="200""#).count(), 1);
    }

    #[test]
    fn tabs_and_surrounding_spaces_are_kept() {
        let xml = body(Paragraph::text("  甲\t乙  "));
        assert!(xml.contains(
            r#"<w:t xml:space="preserve">  甲</w:t><w:tab/><w:t xml:space="preserve">乙  </w:t>"#
        ));
    }

    #[test]
    fn run_and_paragraph_formatting_is_written() {
        let mut paragraph = Paragraph::new(Run::new("標題").size(32).bold().color("C85243"));
        paragraph.centered = true;
        let xml = body(paragraph.keep_next().shade("F7F5F2").border_left(Border {
            color: "C85243",
            width: 18,
            space: 8,
        }));
        assert!(xml.contains(r#"<w:keepNext/>"#));
        assert!(xml.contains(r#"<w:left w:val="single" w:sz="18" w:space="8" w:color="C85243"/>"#));
        assert!(xml.contains(r#"w:fill="F7F5F2""#));
        assert!(xml.contains(r#"<w:jc w:val="center"/>"#));
        assert!(xml.contains(
            r#"<w:rPr><w:b/><w:bCs/><w:color w:val="C85243"/><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr>"#
        ));
    }

    #[test]
    fn table_cells_span_columns() {
        let table = Table {
            widths: vec![1000, 2000, 1000, 2000],
            line_color: "E5E2DE",
            rows: vec![vec![
                Cell::new(Paragraph::text("名稱")),
                Cell::new(Paragraph::text("內容")).span(3),
            ]],
        };
        let xml = build(vec![Block::Table(table)])["word/document.xml"].clone();
        assert!(xml.contains(r#"<w:tcW w:w="5000" w:type="dxa"/><w:gridSpan w:val="3"/>"#));
        // 表格之後一定要有段落
        assert!(xml.contains("</w:tbl><w:p/><w:sectPr>"));
        assert_balanced_for_tests(&xml);
    }

    #[test]
    fn logo_is_embedded_only_when_a_paragraph_asks_for_it() {
        let without = build(vec![Paragraph::text("沒有標誌").into()]);
        assert!(!without.contains_key("word/media/logo.png"));
        assert!(!without["[Content_Types].xml"].contains("image/png"));

        let with = build(vec![Paragraph::text("有標誌").with_logo().into()]);
        assert!(with["word/media/logo.png"].contains("PNG fake image bytes"));
        assert!(with["[Content_Types].xml"].contains("image/png"));
        assert!(with["word/_rels/document.xml.rels"].contains("media/logo.png"));
        assert!(with["word/document.xml"].contains(r#"<a:blip r:embed="rId4"/>"#));
    }

    #[test]
    fn header_and_footer_carry_text_and_page_numbers() {
        let files = build(Vec::new());
        assert!(files["word/header1.xml"].contains("頁首左"));
        assert!(files["word/header1.xml"].contains("頁首右"));
        let footer = &files["word/footer1.xml"];
        assert!(footer.contains("頁尾左"));
        assert!(footer.contains(r#"w:instr=" PAGE ""#));
        assert!(footer.contains(r#"w:instr=" NUMPAGES ""#));
        assert!(footer.contains(r#"<w:t xml:space="preserve">第 </w:t>"#));
        assert!(footer.contains(r#"<w:t xml:space="preserve"> 頁，共 </w:t>"#));
    }

    #[test]
    fn long_text_round_trips() {
        let long = "這是一段很長的紀錄，用來確認大量文字也能正確寫入。".repeat(4000);
        assert!(body(Paragraph::text(long.clone())).contains(&long));
    }

    #[test]
    fn the_same_content_produces_the_same_file() {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        write_docx(&mut a, &document(vec![Paragraph::text("內容").into()])).unwrap();
        write_docx(&mut b, &document(vec![Paragraph::text("內容").into()])).unwrap();
        assert_eq!(a, b);
    }
    #[test]
    fn page_break_and_outline_level_are_written_in_schema_order() {
        let xml = body(
            Paragraph::text("第一次晤談\n副標")
                .keep_next()
                .page_break_before()
                .outline_level(2)
                .space(120, 0),
        );
        assert!(xml.contains(
            r#"<w:pPr><w:keepNext/><w:pageBreakBefore/><w:spacing w:before="120" w:after="0"/><w:outlineLvl w:val="1"/></w:pPr>"#
        ));
        // 換頁只發生一次
        assert_eq!(xml.matches("<w:pageBreakBefore/>").count(), 1);
    }
}
