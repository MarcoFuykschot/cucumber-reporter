
#import "scenario.typ": *
#import "styles.typ": *

#show table.cell: set text(hyphenate: true)

#let render_outline_text(value) = {
  let matches = value.matches(regex("<([^>]+)>"))
  let cursor = 0
  for placeholder in matches {
    value.slice(cursor, placeholder.start)
    text(
      style: "italic",
      fill: style_color(color_styles.at("placeholder", default: "gray")),
    )[#placeholder.captures.first()]
    cursor = placeholder.end
  }
  value.slice(cursor)
}

#let render_outline(scenario, level: 2, target: none, table_headers: (:), background_label: "Background") = {
  render_scenario(
    scenario,
    level: level,
    show_step_outcome: false,
    target: target,
    table_headers: table_headers,
    background_label: background_label,
  )

  if scenario.examples.len() > 0 [
    #for example in scenario.examples [
      #if example.name != none [
        #text(
          weight: "bold",
          fill: style_color(color_styles.at("section", default: "gray")).darken(color_styles.at("section_darken", default: 30)),
        )[#example.name]
        #v(style_length(table_styles.at("section_gap", default: "2pt")))
      ]

      #if example.tags.len() > 0 [
        #render_tags(example.tags)
      ]

      #let rows = example.rows
      #context {
        table(
          columns: table_columns(example.columns),
          stroke: table_stroke,
          inset: style_length(table_styles.at("inset", default: "4pt")),
          render_table_title_cell("Variations", example.columns),
          ..rows.enumerate().map(((index, row)) => row.map(cell => {
            if index == 0 {
              render_table_header(render_wrapped_cell(cell, render: cell => outcome(render_outline_text(cell))))
            } else {
              render_wrapped_cell(cell, render: cell => outcome(render_outline_text(cell)))
            }
          })).flatten()
        )
      }
      #v(style_length(table_styles.at("outline_gap", default: "6pt")))
    ]
  ]
}
