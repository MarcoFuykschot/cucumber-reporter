#import sys: inputs

#import "outline.typ": *
#import "scenario.typ": *
#import "styles.typ": *

#show table.cell: set text(hyphenate: true)

#let render_summary_scenario(summary) = {
  if summary.id != none {
    link(label(summary.id))[#render_outline_text(summary.scenario)]
  } else {
    render_outline_text(summary.scenario)
  }
}

#let render_feature(feature, headings: (:), table_headers: (:)) = {
  let render_element(element, level: 2) = {
    if element.keyword == "Scenario" {
      render_scenario(element, level: level, target: element.id, table_headers: table_headers, background_label: headings.at("background", default: "Background"))
    } else {
      if element.keyword == "Scenario Outline" {
        render_outline(element, level: level, target: element.id, table_headers: table_headers, background_label: headings.at("background", default: "Background"))
      }
    }
  }

  if feature == none [
    #emph[Feature data is missing in the inputs.]
  ] else {
    [
      #heading(level: 1)[#feature.name]
      #label(feature.id)

      #render_tags(feature.tags)

      #render_description(feature.description)

      #render_background_chapter(
        feature.background,
        2,
        headings.at("background", default: "Background"),
      )

      #for message in feature.messages [
        #block(text(fill: style_color(color_styles.at("error", default: "red")))[#message])
      ]

      #let has-rule-scenarios = feature.has_rule_scenarios
      #let rules_table = feature.rules.map(rule => {
        let rule_result = if rule.outcome != none [#outcome(rule.outcome)] else []
        let rule_row = (table.cell(colspan: 2)[#rule.name], rule_result)
        let scenario_rows = rule.summary_rows.map(summary => {
            let result = if summary.outcome != none [#outcome(summary.outcome)] else []
            ([], render_summary_scenario(summary), result)
          })
        (rule_row, ..scenario_rows)
      }).flatten().flatten()
      #if rules_table.len() > 0 [
        #if has-rule-scenarios [
          == #headings.at("rules_and_scenarios_summary", default: "Rules and scenarios summary")
        ] else [
          == #headings.at("rules_summary", default: "Rules summary")
        ]
        #table(
          columns: (auto, 1fr, auto),
          inset: style_length(table_styles.at("inset", default: "4pt")),
          stroke: table_stroke,
          render_table_header(table_headers.at("rule", default: "Rule")),
          render_table_header(table_headers.at("scenario", default: "Scenario")),
          render_table_header(table_headers.at("result", default: "Result")),
          ..rules_table,
        )
      ]

      #let summary_rows = feature.summary_rows.map(summary => {
        let result = if summary.outcome != none [#outcome(summary.outcome)] else []
        (render_summary_scenario(summary), result)
      })
      #if summary_rows.len() > 0 [
        == #headings.at("scenario_summary", default: "Scenario summary")
        #table(
          columns: (1fr, auto),
          inset: style_length(table_styles.at("inset", default: "4pt")),
          stroke: table_stroke,
          render_table_header(table_headers.at("scenario", default: "Scenario")),
          render_table_header(table_headers.at("result", default: "Result")),
          ..summary_rows.flatten(),
        )
      ]

      #if feature.rules.len() > 0 [
        #for rule in feature.rules [
          == #rule.name
          #if rule.description != none [
            #render_description(rule.description)
          ]
          #if rule.tags.len() > 0 [
            #render_tags(rule.tags)
          ]
          #render_background_chapter(
            rule.background,
            3,
            headings.at("background", default: "Background"),
          )
          #for scenario in rule.scenarios [
            #render_element(scenario, level: 3)
          ]
        ]
      ]

      #if feature.scenarios.len() > 0 [
        == Scenarios
        #for scenario in feature.scenarios [
          #render_element(scenario)
        ]
      ]
    ]
  }
}
