# 內附字型

PDF 匯出使用這裡的字型，編譯時會包進程式，不讀使用者電腦上的字型。

- `NotoSansTC-Regular.otf`、`NotoSansTC-Bold.otf`：Noto Sans TC（思源黑體繁體中文），
  取自 <https://github.com/notofonts/noto-cjk> 的 `Sans/SubsetOTF/TC`。
- 授權：SIL Open Font License 1.1，全文見 `OFL.txt`。

更換或新增字型時，請同步更新 `src/pdf.rs` 的 `FONTS` 與版面 `src/export_template.typ` 的字族名稱。
