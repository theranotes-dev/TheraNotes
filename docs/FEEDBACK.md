# 回饋管道與處理方式

_English summary at the end._

這份文件給維護者看：使用者從哪裡回饋、收到的回饋怎麼整理成 Issue。

## 兩個管道

| 管道 | 給誰用 | 在哪裡 |
| --- | --- | --- |
| GitHub Discussions | 熟悉 GitHub 的人：提問、功能想法、分享使用方式 | [Discussions](https://github.com/theranotes-dev/TheraNotes/discussions) |
| 官網回饋表單（Google 表單） | 一般使用者，不需要 GitHub 帳號 | 官網功能頁的「告訴我們你的想法」、頁尾「意見回饋」、隱私權政策的聯絡方式 |

可重現的錯誤與已經確定要做的功能才開 Issue。README、貢獻指南與官網都列出這兩個管道（Issue 範本選單只列 Discussions），改連結時要一起改：

- `README.md`、`README.zh-TW.md` 的「參與貢獻」
- `.github/CONTRIBUTING.md`、`.github/CONTRIBUTING.zh-TW.md` 的「參與的方式」
- `.github/ISSUE_TEMPLATE/config.yml`
- 官網倉庫（TheraNotes_site）的 `TheraNotes.html`、`en/TheraNotes.html`、`roadmap.html`、`en/roadmap.html`、`PrivacyPolicy.html` 與 `assets/site.js` 的頁尾

## Discussions 的分類

| 分類 | 用途 |
| --- | --- |
| Announcements | 只有維護者能發文：新版本、預發布版、重要消息。歡迎貼文釘選在這裡。 |
| Q&A | 使用問題。回答者可以把對的回覆標成解答。 |
| Ideas | 功能想法。 |
| Show and tell | 分享使用方式或工作流程。 |
| General | 其他。 |

Discussion 裡的想法有共識、準備要做時，用 Discussion 右側的「Create issue from discussion」開 Issue，兩邊會互相連結。

## 表單回饋轉成 Issue

表單的回覆只有維護者看得到，可能含有填表人的姓名、信箱或工作情境。轉成公開的 Issue 時：

1. **整理的時間**：每週看一次新的回覆；發布新版前再看一次。
2. **先找有沒有重複**：搜尋 Issue 與 Discussions。已經有的，在那個 Issue 留言補充需求（例如「官網表單又有一位使用者提到」），不另開。
3. **分類**：
   - 錯誤：用「問題回報」範本開 Issue。資訊不夠重現時，填表人有留信箱就回信詢問，沒有就先開 Issue 並貼 `needs-info`。
   - 功能想法：用「功能需求」範本開 Issue，貼 `needs-triage`，決定要不要做時再換標籤或排進里程碑。
   - 使用問題：有留信箱就回信。同樣的問題出現兩次以上，考慮寫進官網的常見問題。
   - 稱讚或心得：不開 Issue。
4. **用自己的話重寫，不貼原文**。拿掉姓名、信箱、服務機構，以及任何可能指向個案的描述。Issue 不寫填表人的身分。
5. **註明來源**：Issue 內文最後加一行「來源：官網回饋表單（YYYY-MM-DD）」，之後才知道需求從哪裡來。
6. **記錄處理狀態**：在表單的回覆試算表加一欄「處理」，填 Issue 編號、「已回信」或「不處理」，下次只看空白的列。
7. **回覆填表人**（有留信箱時）：告訴對方已經記下來，並附上 Issue 連結。

表單本身若要改題目，記得保留「請勿填寫個案資料」的提醒。

---

## English summary

- Two feedback channels: GitHub Discussions for people who use GitHub, and the Google feedback form on the website for everyone else (no GitHub account needed). Issues are for reproducible bugs and agreed features. The README, contributing guide and website list both channels (the issue template chooser lists Discussions only); update them together when a link changes (list above).
- Discussion categories: Announcements (maintainer only, welcome post pinned), Q&A (answers can be marked), Ideas, Show and tell, General. When an idea is agreed, use "Create issue from discussion".
- Turning form responses into issues: review new responses weekly and before each release; look for an existing issue or discussion first and add to it; file bugs with the bug template (`needs-info` if it cannot be reproduced yet) and ideas with the feature template (`needs-triage`); answer usage questions by email. Rewrite in your own words and remove names, emails, workplaces and anything that could point to a client. End the issue with "Source: website feedback form (YYYY-MM-DD)". Track each response in a "handled" column of the response sheet, and reply to the sender with the issue link when they left an email.
