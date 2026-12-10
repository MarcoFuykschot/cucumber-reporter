#import "styles.typ": *

#show table.cell: set text(hyphenate: true)

#let render_step_details(step) = {
  if step.error_message != none [
    #linebreak()
    #box(
      inset: (
        left: style_length(step_styles.at("error_inset_left", default: "2em")),
        top: style_length(step_styles.at("error_inset_top", default: "0.3em")),
      ),
      text(
        size: style_length(step_styles.at("error_size", default: "0.8em")),
        fill: style_color(color_styles.at("error", default: "red")),
      )[#step.error_message],
    )
  ]
  if step.table != none {
    let tab = step.table
    table(
      columns: table_columns(tab.columns),
      stroke: table_stroke,
      inset: style_length(step_styles.at("table_inset", default: "2pt")),
      ..tab.rows.flatten().map(cell => render_wrapped_cell(cell))
    )
  }
  if step.doc_string != none [
    #render_description(step.doc_string)
    #linebreak()
  ]
}

#let render_steps_table(steps, table_headers, title: "Scenario", show_outcome: true) = {
  let columns = if show_outcome { (auto, 1.8fr, auto) } else { (auto, 1.8fr) }
  let headers = if show_outcome {
    (
      table.cell(
        colspan: 2,
        render_table_header(table_headers.at("step", default: "Step")),
      ),
      render_table_header(table_headers.at("result", default: "Result")),
    )
  } else {
    (
      table.cell(
        colspan: 2,
        render_table_header(table_headers.at("step", default: "Step")),
      ),
    )
  }
  let rows = if title == none {
    headers
  } else {
    (
      render_table_title_cell(title, if show_outcome { 3 } else { 2 }),
      ..headers,
    )
  }

  {
    set text(size: style_length(step_styles.at("table_size", default: "0.9em")))
    table(
      columns: columns,
      stroke: table_stroke,
      inset: style_length(table_styles.at("inset", default: "4pt")),
      align: if show_outcome { (left, left, right) } else { (left, left) },
      ..rows,
      ..steps
        .map(step => {
          let keyword = [#text(
            size: style_length(step_styles.at("keyword_size", default: "0.95em")),
            fill: style_color(color_styles.at("keyword", default: "blue")),
            weight: "bold",
          )[#step.keyword]]
          let description = [
            #text(size: style_length(step_styles.at("text_size", default: "0.95em")))[#step.text]
            #render_step_details(step)
          ]
          if show_outcome {
            (keyword, description, [#outcome(step.outcome)])
          } else {
            (keyword, description)
          }
        })
        .flatten(),
    )
  }
}

#let render_background(background, table_headers: (:), title: "Background") = {
  if background.steps.len() > 0 [
    #render_steps_table(background.steps, table_headers, title: title)
  ]
}

#let render_background_chapter(background, level, background_label) = {
  if background != none and background.description != none and background.description.len() > 0 [
    #heading(level: level)[#background_label]
    #label(background.id)
    #render_description(background.description)
  ]
}

#let render_scenario(
  scenario,
  level: 2,
  show_step_outcome: true,
  target: none,
  table_headers: (:),
  background_label: "Background",
) = {
  [
    #heading(level: level)[#scenario.name]
    #if target != none { label(target) }
  ]

  if scenario.description != none [
    #render_description(scenario.description)
  ]

  if scenario.tags.len() > 0 [
    #render_tags(scenario.tags)
  ]

  for background in scenario.backgrounds {
    if (background.description != none and background.description.len() > 0) or background.steps.len() > 0 [
      #if background.steps.len() > 0 [
        #let title = if background.description != none and background.description.len() > 0 {
          link(label(background.id))[#background_label]
        } else {
          background_label
        }
        #render_background(background, table_headers: table_headers, title: title)
      ] else [
        #if background.description != none and background.description.len() > 0 [
          #text(
            fill: style_color(color_styles.at("section", default: "gray")).darken(color_styles.at("section_darken", default: 30)),
            weight: "bold",
            size: style_length(step_styles.at("section_size", default: "0.8em")),
          )[
            #link(label(background.id))[#background_label:]
          ]
          #v(style_length(table_styles.at("section_gap", default: "2pt")))
        ] else [
          #render_section_label(background_label)
        ]
      ]
    ]
  }

  if scenario.steps.len() > 0 [
    #render_steps_table(
      scenario.steps,
      table_headers,
      show_outcome: show_step_outcome,
    )
  ] else [
    #emph[No steps defined for this scenario.]
  ]
}
