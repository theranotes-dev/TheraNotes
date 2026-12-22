//! 後端要寫進檔案的文字（匯出檔）。
//!
//! 與介面共用同一份字串檔（`src/lib/i18n/locales/`），翻譯只放一個地方。
//! 給畫面看的說明不在這裡：後端回傳代碼，由前端換成文字（見 docs/I18N.md）。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

type Messages = HashMap<String, String>;

/// 介面的語言，與前端的 `Locale` 相同
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Locale {
    #[default]
    #[serde(rename = "zh-TW")]
    ZhTw,
    #[serde(rename = "en")]
    En,
}

fn parse<T: serde::de::DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).expect("字串檔隨程式編譯，格式由測試檢查")
}

impl Locale {
    fn messages(self) -> &'static Messages {
        static ZH_TW: OnceLock<Messages> = OnceLock::new();
        static EN: OnceLock<Messages> = OnceLock::new();
        match self {
            Locale::ZhTw => {
                ZH_TW.get_or_init(|| parse(include_str!("../../src/lib/i18n/locales/zh-TW.json")))
            }
            Locale::En => {
                EN.get_or_init(|| parse(include_str!("../../src/lib/i18n/locales/en.json")))
            }
        }
    }

    /// 這個語言的文字；沒有翻譯時用繁體中文，與畫面相同
    pub fn text(self, key: &str) -> &'static str {
        self.messages()
            .get(key)
            .or_else(|| Locale::ZhTw.messages().get(key))
            .map_or("", String::as_str)
    }

    /// 把 `{name}` 換成對應的內容
    pub fn fill(self, key: &str, values: &[(&str, &str)]) -> String {
        fill(self.text(key), values)
    }

    /// 有數量的文字，`{count}` 是數量。英文的 1 用單數
    pub fn plural(self, key: &str, count: usize) -> String {
        let category = match (self, count) {
            (Locale::En, 1) => "one",
            _ => "other",
        };
        self.fill(
            &format!("{key}.{category}"),
            &[("count", &count.to_string())],
        )
    }

    /// 資料庫存的選項值（例如「晤談中」）要寫出的文字；不是選項的內容原樣回傳
    pub fn option<'a>(self, column: &str, value: &'a str) -> &'a str {
        static VALUES: OnceLock<HashMap<String, Messages>> = OnceLock::new();
        VALUES
            .get_or_init(|| parse(include_str!("../../src/lib/case/optionValues.json")))
            .get(column)
            .and_then(|options| options.get(value))
            .map_or(value, |key| self.text(key))
    }

    /// 同一行裡幾段資訊之間的間隔
    pub fn gap(self) -> &'static str {
        match self {
            Locale::ZhTw => "　",
            Locale::En => " · ",
        }
    }

    /// 列舉項目之間的標點
    pub fn comma(self) -> &'static str {
        match self {
            Locale::ZhTw => "、",
            Locale::En => ", ",
        }
    }
}

/// 只掃過一次，換上的內容裡若有 `{date}` 之類的字不會再被換掉
fn fill(message: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let found = rest.find('}').and_then(|end| {
            let name = &rest[1..end];
            let (_, value) = values.iter().find(|(key, _)| *key == name)?;
            Some((*value, end + 1))
        });
        let (piece, used) = found.unwrap_or(("{", 1));
        out.push_str(piece);
        rest = &rest[used..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_follows_the_language() {
        assert_eq!(Locale::ZhTw.text("exportFile.title"), "諮商紀錄");
        assert_eq!(Locale::En.text("exportFile.title"), "Session records");
        assert_eq!(Locale::En.text("沒有這個鍵"), "");
        assert_eq!(Locale::En.plural("exportFile.sessions", 1), "1 session");
        assert_eq!(Locale::En.plural("exportFile.sessions", 2), "2 sessions");
        assert_eq!(Locale::ZhTw.plural("exportFile.sessions", 1), "共 1 次晤談");
    }

    #[test]
    fn stored_options_are_translated_and_other_text_is_not() {
        assert_eq!(Locale::En.option("case_status", "晤談中"), "Active");
        assert_eq!(Locale::ZhTw.option("case_status", "晤談中"), "晤談中");
        assert_eq!(Locale::En.option("case_status", "暫停"), "暫停");
        assert_eq!(Locale::En.option("remarks", "晤談中"), "晤談中");
    }

    #[test]
    fn filled_in_content_is_not_filled_again() {
        let filled = fill(
            "{name}：{value}",
            &[("name", "{value}"), ("value", "{name")],
        );
        assert_eq!(filled, "{value}：{name");
        assert_eq!(fill("第 {page} 頁 {", &[]), "第 {page} 頁 {");
    }

    #[test]
    fn the_language_name_matches_the_frontend() {
        assert_eq!(
            serde_json::from_str::<Locale>("\"zh-TW\"").unwrap(),
            Locale::ZhTw
        );
        assert_eq!(
            serde_json::from_str::<Locale>("\"en\"").unwrap(),
            Locale::En
        );
    }
}
