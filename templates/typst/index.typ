#import sys: inputs, version
#import "@preview/in-dexter:0.7.2": *
#import "feature.typ": *
#import "styles.typ": *

#let runinfo = inputs.at("runinfo", default: {})
#let is-html = inputs.at("is_html", default: false)
#let report-styles = runinfo.at("styles", default: (:))
#let page-styles = report-styles.at("page", default: (:))
#let page-margin = page-styles.at("margin", default: (:))
#let text-styles = report-styles.at("text", default: (:))
#let heading-styles = report-styles.at("heading", default: (:))
#let color-styles = report-styles.at("colors", default: (:))
#let style-length(value) = eval(value, mode: "code")
#let style-color(value) = {
  if type(value) == str and value.starts-with("#") {
    rgb(value)
  } else {
    eval(value, mode: "code")
  }
}
#let render_runinfo_content(field) = {
  let content = runinfo.at(field, default: none)
  let format = runinfo.at(field + "_format", default: "markdown")
  if content == none {
    []
  } else if format == "typst" {
    eval(content, mode: "markup")
  } else {
    render_markdown(content)
  }
}
#let render_page_content(field) = context {
  let page_number = counter(page).get().first()
  if page_number > 1 { render_runinfo_content(field) } else { [] }
}
#let render_page_footer() = context {
  let page_number = counter(page).get().first()
  if page_number > 1 {
    if runinfo.at("footer", default: none) == none {
      [Page #page_number of #counter(page).final().first()]
    } else {
      render_runinfo_content("footer")
    }
  } else {
    []
  }
}

#set page(
  paper: page-styles.at("paper", default: "a4"),
  margin: (
    top: style-length(page-margin.at("top", default: "1.5cm")),
    bottom: style-length(page-margin.at("bottom", default: "1.5cm")),
    left: style-length(page-margin.at("left", default: "1.2cm")),
    right: style-length(page-margin.at("right", default: "1.2cm")),
  ),
  header: if is-html { [] } else { render_page_content("header") },
  footer: if is-html { [] } else { render_page_footer() },
)

#set text(
  font: text-styles.at("font", default: "New Computer Modern"),
  size: style-length(text-styles.at("size", default: "11pt")),
)
#set heading(numbering: heading-styles.at("numbering", default: "1."))

#show table.cell: set text(hyphenate: true)
#show regex("<[^>]+>"): placeholder => {
  show "<": ""
  show ">": ""
  text(
    style: "italic",
    fill: style-color(color-styles.at("placeholder", default: "gray")),
  )[#placeholder]
}

#if runinfo != none {
  set document(
    title: [#runinfo.title],
    author: runinfo.author,
  )

  let title-page = runinfo.at("title_page", default: none)
  if title-page == none {
    align(center)[
      #title([#runinfo.title])
      #runinfo.author
    ]
  } else if runinfo.at("title_page_format", default: "markdown") == "typst" {
    eval(title-page, mode: "markup")
  } else {
    render_markdown(title-page)
  }

  pagebreak()
}

#let headings = runinfo.at("headings", default: (:))
#outline(title: [#headings.at("contents", default: "Contents")])
#pagebreak()

#if is-html and runinfo.at("header", default: none) != none [
  #render_runinfo_content("header")
]

#let features = inputs.at("features", default: ())
#let table_headers = runinfo.at("table_headers", default: (:))

#render_overview_title(headings.at("features", default: "Features"), is-html: is-html)

#let feature-introduction = runinfo.at("feature_introduction", default: none)
#if feature-introduction != none [
  #if runinfo.feature_introduction_format == "markdown" [
    #render_markdown(feature-introduction)
  ] else if runinfo.feature_introduction_format == "typst" [
    #eval(feature-introduction, mode: "markup")
  ] else [
    #feature-introduction
  ]
]

#if features != none and features.len() > 0 [
  #let summary_rows = features.map(item => {
    (
      [#link(label(item.id))[#item.name]],
      if item.outcome != none {
        [#outcome(item.outcome)]
      } else {
        []
      },
      item.passed_step_percentage,
    )
  })
  #table(
    columns: (1fr, auto, auto),
    inset: style_length(table_styles.at("inset", default: "4pt")),
    align: left,
    stroke: table_stroke,
    render_table_header(table_headers.at("feature", default: "Feature")),
    render_table_header(table_headers.at("result", default: "Result")),
    render_table_header(table_headers.at("passed_step_percentage", default: "Passed")),
    ..summary_rows.flatten(),
  )
  #pagebreak()
]

#if features != none {
  for (index, item) in features.enumerate() [
    #render_feature(item, headings: headings, table_headers: table_headers)
    #if index < features.len() - 1 [
      #pagebreak()
    ]
  ]
}

#pagebreak()
= #headings.at("tag_index", default: "Tag index")
#columns(2)[
  #make-index(title: none,outlined: true )
]

#if is-html and runinfo.at("footer", default: none) != none [
  #render_runinfo_content("footer")
]