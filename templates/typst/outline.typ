
#import "scenario.typ": *
#import "styles.typ": *

#show table.cell: set text(hyphenate: true)

#let render_outline_text(value) = {
  let matches = value.matches(regex("<([^>]+)>"))
  let cursor = 0
  for placeholder in matches {
    value.slice(cursor, placeholder.start)
    text(style: "italic", fill: gray)[#placeholder.captures.first()]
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
    #render_section_label("Variations")
    #for example in scenario.examples [
      #if example.name != none [
        #text(weight: "bold", fill: gray.darken(30%))[#example.name]
        #v(4pt)
      ]

      #if example.tags.len() > 0 [
        #render_tags(example.tags)
      ]

      #let rows = example.rows
      #context {
        table(
          columns: table_columns(example.columns),
          stroke: table_stroke,
          inset: 4pt,
          ..rows.enumerate().map(((index, row)) => row.map(cell => {
            if index == 0 {
              render_table_header(render_wrapped_cell(cell, render: cell => outcome(render_outline_text(cell))))
            } else {
              render_wrapped_cell(cell, render: cell => outcome(render_outline_text(cell)))
            }
          })).flatten()
        )
      }
      #v(6pt)
    ]
  ]
}
