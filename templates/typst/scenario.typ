#import "styles.typ": *

#show table.cell: set text(hyphenate: true)

#let render_step_details(step) = {
  if step.error_message != none [
    #linebreak()
    #box(
      inset: (left: 2em, top: 0.3em),
      text(size: 0.8em, fill: red)[Error: #step.error_message],
    )
  ]
  if step.table != none {
    let tab = step.table
    table(
      columns: table_columns(tab.columns),
      stroke: table_stroke,
      inset: 2pt,
      ..tab.rows.flatten().map(cell => render_wrapped_cell(cell))
    )
  }
  if step.doc_string != none [
    #render_description(step.doc_string)
    #linebreak()
  ]
}

#let render_steps_table(steps, table_headers, show_outcome: true) = {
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

  {
    set text(size: 0.9em)
    table(
      columns: columns,
      stroke: table_stroke,
      inset: 4pt,
      align: if show_outcome { (left, left, right) } else { (left, left) },
      ..headers,
      ..steps
        .map(step => {
          let keyword = [#text(size: 0.95em, fill: blue, weight: "bold")[#step.keyword]]
          let description = [
            #text(size: 0.95em)[#step.text]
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

#let render_background(background, table_headers: (:)) = {
  if background.steps.len() > 0 [
    #render_steps_table(background.steps, table_headers)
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
      #if background.description != none and background.description.len() > 0 [
        #text(fill: gray.darken(30%), weight: "bold", size: 0.8em)[
          #link(label(background.id))[#background_label:]
        ]
        #v(2pt)
      ] else [
        #render_section_label(background_label)
      ]
      #render_background(background, table_headers: table_headers)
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
