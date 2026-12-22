// PDF 匯出的版面。資料由程式以 data.json 提供，這裡不放任何個案內容。
#let data = json("data.json")
#let brand = rgb("#C85243")
#let muted = rgb("#8A7F76")
#let hairline = rgb("#E5E2DE")
#let subtle = rgb("#F7F5F2")

#set document(title: data.labels.title, author: "TheraNotes")
// 內文多半是中文，英文介面匯出時也用中文的斷行與標點規則
#set text(font: "Noto Sans TC", lang: "zh", region: "TW", size: 10.5pt, fill: rgb("#2A2622"))
#set par(leading: 0.8em, spacing: 0.8em, justify: true)
#set page(
  paper: "a4",
  margin: (x: 2.2cm, top: 2.4cm, bottom: 2.4cm),
  header: context if counter(page).get().first() > 1 {
    set text(size: 8pt, fill: muted)
    grid(columns: (1fr, auto), data.header_left, data.header_right)
    v(-0.5em)
    line(length: 100%, stroke: 0.5pt + hairline)
  },
  footer: context {
    set text(size: 8pt, fill: muted)
    grid(
      columns: (1fr, auto),
      data.footer_left,
      data.footer_page
        .replace("{page}", str(counter(page).get().first()))
        .replace("{pages}", str(counter(page).final().first())),
    )
  },
)

// 標題用 heading，PDF 閱讀器的書籤才會列出各次晤談
#show heading.where(level: 1): it => block(below: 1em, text(size: 22pt, weight: "bold", it.body))
#show heading.where(level: 2): it => text(size: 14pt, weight: "bold", it.body)

#let section-label(body) = block(
  above: 1.4em,
  below: 0.9em,
  sticky: true,
  text(size: 9pt, weight: "bold", fill: brand, tracking: 0.5pt, body),
)

// 每一行各自成段；空行保留為間距
#let lines(items) = for item in items {
  if item == "" { v(0.8em) } else { par(item) }
}

#grid(
  columns: (auto, auto),
  gutter: 6pt,
  align: horizon,
  image("logo.png", height: 20pt),
  text(size: 11pt, weight: "bold", fill: brand)[TheraNotes],
)
#v(0.2em)
#heading(level: 1, data.labels.title)
#text(size: 9pt, fill: muted, data.summary)
#v(-0.2em)
#line(length: 100%, stroke: 0.8pt + brand)

#if data.fields.len() > 0 {
  section-label(data.labels.client)
  let name(body) = text(size: 9pt, fill: muted, body)
  let value(items) = items.join(linebreak())
  // 表格內不左右對齊，避免欄位名稱被拉開
  set par(justify: false)
  let cells = ()
  let pending = none
  for field in data.fields {
    if field.wide {
      if pending != none {
        cells += (name(pending.name), table.cell(colspan: 3, value(pending.lines)))
        pending = none
      }
      cells += (name(field.name), table.cell(colspan: 3, value(field.lines)))
    } else if pending == none {
      pending = field
    } else {
      cells += (name(pending.name), value(pending.lines), name(field.name), value(field.lines))
      pending = none
    }
  }
  if pending != none {
    cells += (name(pending.name), table.cell(colspan: 3, value(pending.lines)))
  }
  table(
    columns: (3cm, 1fr, 3cm, 1fr),
    stroke: (x: none, y: 0.5pt + hairline),
    inset: (x: 4pt, y: 6pt),
    ..cells,
  )
}

#for session in data.sessions {
  pagebreak(weak: true)
  block(
    below: 1em,
    sticky: true,
    stroke: (left: 2.5pt + brand),
    inset: (left: 8pt, y: 2pt),
    {
      heading(level: 2, session.title)
      v(-0.5em)
      text(size: 9pt, fill: muted, session.when)
    },
  )
  if session.notes.len() > 0 {
    section-label(data.labels.notes)
    lines(session.notes)
  }
  if session.psychologist_notes.len() > 0 {
    section-label(data.labels.psychologist_notes)
    block(fill: subtle, inset: 8pt, width: 100%, lines(session.psychologist_notes))
  }
}
