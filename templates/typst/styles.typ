#import "@preview/cmarker:0.1.10"
#import "@preview/in-dexter:0.7.2": *
#import sys: inputs

#let report_styles = inputs.at("runinfo", default: (:)).at("styles", default: (:))
#let page_styles = report_styles.at("page", default: (:))
#let text_styles = report_styles.at("text", default: (:))
#let heading_styles = report_styles.at("heading", default: (:))
#let color_styles = report_styles.at("colors", default: (:))
#let table_styles = report_styles.at("table", default: (:))
#let overview_styles = report_styles.at("overview", default: (:))
#let step_styles = report_styles.at("step", default: (:))
#let tag_styles = report_styles.at("tag", default: (:))
#let description_styles = report_styles.at("description", default: (:))

#let style_length(value) = eval(value, mode: "code")
#let style_color(value) = {
  if type(value) == str and value.starts-with("#") {
    rgb(value)
  } else {
    eval(value, mode: "code")
  }
}

#let table_stroke = (
  paint: style_color(color_styles.at("table_stroke", default: "luma(200)")),
  thickness: style_length(table_styles.at("stroke_thickness", default: "0.4pt")),
)

#let render_markdown(markdown) = cmarker.render(markdown)

#let render_overview_title(title, is-html: false) = {
  if is-html {
    html.elem("div", attrs: (
      style: "font-size: " + overview_styles.at("html_font_size", default: "1.5em") + "; font-weight: bold; margin-block: " + overview_styles.at("html_margin", default: "0.83em"),
    ))[#title]
  } else {
    block(
      above: style_length(overview_styles.at("above", default: "1.8em")),
      below: style_length(overview_styles.at("below", default: "0.75em")),
      sticky: true,
    )[ 
      #text(size: style_length(overview_styles.at("size", default: "1.4em")), weight: "bold")[#title]
    ]
  }
}

#let render_table_header(cell) = text(weight: "bold", hyphenate: true)[#cell]

#let render_table_title(title) = text(
  fill: style_color(color_styles.at("table_title", default: "#29465B")),
  weight: "bold",
  size: style_length(table_styles.at("title_size", default: "0.85em")),
)[#title]

#let render_table_title_cell(title, colspan) = table.cell(
  colspan: colspan,
  fill: style_color(color_styles.at("table_title_background", default: "#EDF2F7")),
  inset: (
    x: style_length(table_styles.at("title_inset_x", default: "6pt")),
    y: style_length(table_styles.at("title_inset_y", default: "5pt")),
  ),
  render_table_title(title),
)

#let table_columns(count) = range(count).map(_ => 1fr)

#let render_wrapped_cell(value, render: value => value) = {
  if inputs.at("is_html", default: false) {
    render(value)
  } else {
    layout(size => {
      let wrapped = value.replace(regex("\S+"), matched => {
        let word = matched.text
        if measure([#word]).width > size.width {
          word.clusters().join("\u{200b}")
        } else {
          word
        }
      })
      render(wrapped)
    })
  }
}

#let outcome(value) = {
  show "passed": outcome => text(fill: style_color(color_styles.at("passed", default: "green")), weight: "bold")[#outcome]
  show "failed": outcome => text(fill: style_color(color_styles.at("failed", default: "red")), weight: "bold")[#outcome]
  show "parse error": outcome => text(fill: style_color(color_styles.at("parse_error", default: "red")), weight: "bold")[#outcome]
  show "skipped": outcome => text(fill: style_color(color_styles.at("skipped", default: "gray")), weight: "bold")[#outcome]
  [#value]
}

#let render_tags(tags) = {
  if tags.len() > 0 {
    tags
      .map(tag => box(
        fill: style_color(color_styles.at("tag", default: "gray")),
        inset: (
          x: style_length(tag_styles.at("inset_x", default: "4pt")),
          y: style_length(tag_styles.at("inset_y", default: "2pt")),
        ),
      )[
        #tag #index[#tag]
      ])
      .join(h(style_length(tag_styles.at("gap", default: "3pt"))))
    parbreak()
  }
}

#let render_description(description) = {
  if description != none {
    v(style_length(description_styles.at("vertical_spacing", default: "0.3em")))
    block(inset: (left: style_length(description_styles.at("inset_left", default: "6pt"))), [
      #context {
        set heading(bookmarked: false, outlined: false, numbering: none)
        show heading: set text(weight: "bold", size: style_length(description_styles.at("heading_size", default: "8pt")))
        show heading.where(level: 1): set text(size: style_length(description_styles.at("heading_level_1_size", default: "10pt")))
        show heading.where(level: 2): set text(size: style_length(description_styles.at("heading_level_2_size", default: "9pt")))
        cmarker.render(description)
      }
    ])
    v(style_length(description_styles.at("vertical_spacing", default: "0.3em")))
  }
}

#let render_section_label(title) = {
  text(
    fill: style_color(color_styles.at("section", default: "gray")).darken(color_styles.at("section_darken", default: 30)),
    weight: "bold",
    size: style_length(step_styles.at("section_size", default: "0.8em")),
  )[#title:]
  v(style_length(table_styles.at("section_gap", default: "2pt")))
}
