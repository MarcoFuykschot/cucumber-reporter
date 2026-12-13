use chrono::{DateTime, Utc};
use gherkin::{Background, Table};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};
use typst::foundations::{Array, Dict, IntoValue, Value, dict};

use crate::generator::cucumber_json::ElementType;
use crate::generator::{GherkinToDict, cucumber_json};
use crate::typst_world::ReportGenerator;

#[derive(Debug, Clone, Copy)]
pub(crate) enum ReportOutcome {
    Step(cucumber_json::Status),
    ParseError,
}

impl std::fmt::Display for ReportOutcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Step(status) => write!(formatter, "{status}"),
            Self::ParseError => formatter.write_str("parse error"),
        }
    }
}

pub(crate) fn feature_id(index: usize) -> String {
    format!("feature-{index}")
}

#[derive(Debug, Clone)]
pub(crate) struct FeatureInfo {
    pub feature: gherkin::Feature,
    pub results: Option<cucumber_json::Feature>,
    pub index: usize,
    pub step_error_prefix: String,
}

impl FeatureInfo {
    fn id(&self) -> String {
        feature_id(self.index)
    }

    fn scenario_id(&self, scenario: &gherkin::Scenario) -> String {
        format!("{}-scenario-{}", self.id(), scenario.position.line)
    }

    pub fn outcome(&self) -> Option<ReportOutcome> {
        self.results.as_ref().map(|results| ReportOutcome::Step(results
                .elements
                .iter()
                .flat_map(|s| s.steps.iter())
                .fold(cucumber_json::Status::Passed, |acc, step| {
                    combine_outcomes(acc, step.result.status)
                })))
    }

    fn passed_step_percentage(&self) -> String {
        let (passed, failed) = self
            .results
            .iter()
            .flat_map(|results| &results.elements)
            .flat_map(|element| &element.steps)
            .fold((0usize, 0usize), |(passed, failed), step| {
                match step.result.status {
                    cucumber_json::Status::Passed => (passed + 1, failed),
                    cucumber_json::Status::Failed | cucumber_json::Status::Skipped => {
                        (passed, failed + 1)
                    }
                    _ => (passed, failed),
                }
            });
        if passed + failed == 0 {
            "0%".to_string()
        } else {
            format!("{:.0}%", 100.0 * passed as f64 / (passed + failed) as f64)
        }
    }

    fn error_details(&self) -> Vec<(String, String)> {
        self.results
            .as_ref()
            .map(|results| {
                results
                    .elements
                    .iter()
                    .flat_map(|element| {
                        let scenario_name = result_scenario_name(&element.name).to_string();

                        element.steps.iter().filter_map(move |step| {
                            step.result
                                .error_message
                                .clone()
                                .map(|message| (scenario_name.clone(), message))
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn scenario_infos(&self) -> Vec<(Option<usize>, ScenarioInfo)> {
        let mut scenarios = self
            .feature
            .scenarios
            .iter()
            .map(|scenario| (None, self.scenario_info(scenario)))
            .collect::<Vec<_>>();

        for (index, rule) in self.feature.rules.iter().enumerate() {
            for scenario in &rule.scenarios {
                scenarios.push((Some(index), self.scenario_info(scenario)));
            }
        }

        scenarios
    }

    fn summary_rows(
        &self,
        scenario_infos: &[(Option<usize>, ScenarioInfo)],
    ) -> (Vec<Value>, Vec<Vec<Value>>) {
        let mut rows = Vec::new();
        let mut rule_rows = vec![Vec::new(); self.feature.rules.len()];
        for (rule_index, info) in scenario_infos {
            let errors = info
                .results
                .iter()
                .flatten()
                .flat_map(|result| &result.steps)
                .filter_map(|step| step.result.error_message.as_deref())
                .collect::<Vec<_>>()
                .join("\n");
            let row = scenario_summary_row(
                Some(self.scenario_id(&info.scenario)),
                &info.scenario.name,
                info.outcome(),
                errors,
            );
            if let Some(index) = rule_index {
                rule_rows[*index].push(row);
            } else {
                rows.push(row);
            }
        }

        if let Some(results) = &self.results {
            for element in &results.elements {
                let matches_scenario = scenario_infos
                    .iter()
                    .any(|(_, info)| info.result_line_matches(element.line));
                if matches_scenario {
                    continue;
                }

                let scenario_name = result_scenario_name(&element.name);
                for step in &element.steps {
                    if let Some(message) = &step.result.error_message {
                        rows.push(scenario_summary_row(
                            None,
                            scenario_name,
                            Some(cucumber_json::Status::Failed),
                            message.clone(),
                        ));
                    }
                }
            }
        }

        (rows, rule_rows)
    }

    fn get_scenario_info(
        &self,
        info: &gherkin::Scenario,
        rule_background: Option<&Background>,
    ) -> Value {
        let scenario_info = self.scenario_info(info);
        let mut scenario = scenario_info.to_dict();
        scenario.insert("id".into(), self.scenario_id(info).into_value());
        scenario.insert(
            "backgrounds".into(),
            Array::from_iter(
                self.feature
                    .background
                    .iter()
                    .map(|background| {
                        self.background_to_dict(
                            background,
                            &scenario_info,
                            format!("{}-background", self.id()),
                        )
                    })
                    .chain(rule_background.map(|background| {
                        self.background_to_dict(
                            background,
                            &scenario_info,
                            self.rule_background_id(background),
                        )
                    }))
                    .map(IntoValue::into_value),
            )
            .into_value(),
        );
        scenario.into_value()
    }

    fn rule_background_id(&self, background: &Background) -> String {
        format!("{}-rule-{}-background", self.id(), background.position.line)
    }

    fn background_chapter_to_dict(&self, background: &Background, id: String) -> Dict {
        dict! {
            "id" => id,
            "description" => background.description.as_ref().map(|description| description.replace("\n", "\r\n")),
        }
    }

    fn background_to_dict(
        &self,
        background: &Background,
        scenario: &ScenarioInfo,
        id: String,
    ) -> Dict {
        let steps = background.steps.iter().map(|step| {
            let mut matching_results = self
                .results
                .iter()
                .flat_map(|results| &results.elements)
                .filter(|element| scenario.result_line_matches(element.line))
                .flat_map(|element| &element.steps)
                .filter(|result| result.line == step.position.line as f64);
            let mut combined = matching_results.next().cloned();
            if let Some(combined) = &mut combined {
                let mut errors = combined.result.error_message.iter().cloned().collect::<Vec<_>>();
                for next in matching_results {
                    if background_status_priority(next.result.status)
                        > background_status_priority(combined.result.status)
                    {
                        combined.result.status = next.result.status;
                    }
                    if let Some(message) = &next.result.error_message
                        && !errors.contains(message) {
                            errors.push(message.clone());
                        }
                }
                combined.result.error_message = if errors.is_empty() {
                    None
                } else {
                    Some(errors.join("\n"))
                };
            }
            StepInfo {
                step: step.clone(),
                result: combined,
                error_prefix: self.step_error_prefix.clone(),
            }
            .to_dict()
            .into_value()
        });
        dict! {
            "id" => id,
            "description" => background.description.as_ref().map(|description| description.replace("\n", "\r\n")),
            "steps" => Array::from_iter(steps),
        }
    }

    fn scenario_info(&self, scenario: &gherkin::Scenario) -> ScenarioInfo {
        let matcher = ScenarioInfo {
            scenario: scenario.clone(),
            results: None,
            step_error_prefix: self.step_error_prefix.clone(),
        };
        let results = self.results.as_ref().map(|results| {
            results
                .elements
                .iter()
                .filter(|result| matcher.result_line_matches(result.line))
                .cloned()
                .collect()
        });

        ScenarioInfo {
            scenario: scenario.clone(),
            results,
            step_error_prefix: self.step_error_prefix.clone(),
        }
    }
}

fn result_scenario_name(name: &str) -> &str {
    if name.trim().is_empty() {
        "Feature parse error"
    } else {
        name
    }
}

fn combine_outcomes(
    current: cucumber_json::Status,
    next: cucumber_json::Status,
) -> cucumber_json::Status {
    match (current, next) {
        (cucumber_json::Status::Failed, _) | (_, cucumber_json::Status::Failed) => {
            cucumber_json::Status::Failed
        }
        (cucumber_json::Status::Skipped, _) | (_, cucumber_json::Status::Skipped) => {
            cucumber_json::Status::Skipped
        }
        _ => cucumber_json::Status::Passed,
    }
}

fn background_status_priority(status: cucumber_json::Status) -> u8 {
    match status {
        cucumber_json::Status::Passed => 0,
        cucumber_json::Status::Skipped => 1,
        cucumber_json::Status::Unknown => 2,
        cucumber_json::Status::Pending => 3,
        cucumber_json::Status::Undefined => 4,
        cucumber_json::Status::Failed => 5,
    }
}

fn replace_table_cell_characters(cell: &str, characters: &[char]) -> String {
    characters.iter().fold(cell.to_string(), |cell, character| {
        cell.replace(*character, " ")
    })
}

fn scenario_summary_row(
    id: Option<String>,
    scenario: &str,
    outcome: Option<cucumber_json::Status>,
    errors: String,
) -> Value {
    dict! {
        "id" => id.map_or_else(|| Value::None, |id| id.into_value()),
        "scenario" => scenario.to_string(),
        "outcome" => outcome.map_or_else(|| Value::None, |status| status.to_string().into_value()),
        "errors" => errors,
    }
    .into_value()
}

impl GherkinToDict for FeatureInfo {
    fn to_dict(&self) -> Dict {
        let scenarios_dict = Array::from_iter(
            self.feature
                .scenarios
                .iter()
                .map(|info| self.get_scenario_info(info, None)),
        );

        let error_details = self.error_details();
        let error_message = error_details.first().map(|(_, message)| message.clone());
        let has_rule_scenarios = self
            .feature
            .rules
            .iter()
            .any(|rule| !rule.scenarios.is_empty());
        let scenario_infos = self.scenario_infos();
        let (summary_rows, rule_summary_rows) = self.summary_rows(&scenario_infos);

        dict! {
            "id" => self.id(),
            "name" => self.feature.name.clone(),
            "description" => self.feature.description.clone(),
            "background" => self.feature.background.as_ref().map_or_else(
                || Value::None,
                |background| self.background_chapter_to_dict(
                    background,
                    format!("{}-background", self.id()),
                ).into_value(),
            ),
            "outcome" => self.outcome().map_or_else(|| Value::None, |result | result.to_string().into_value()),
            "passed_step_percentage" => self.passed_step_percentage(),
            "scenarios" => scenarios_dict,
            "path" => self.feature.path.clone().map_or(Value::None, |p| p.to_str().into_value()),
            "rules" => Array::from_iter(self.feature.rules.iter().zip(rule_summary_rows).map(|(rule, rows)| {
                let mut rule = RuleInfo { rule: rule.clone(), feature: self.clone() }.to_dict();
                rule.insert("summary_rows".into(), Array::from_iter(rows).into_value());
                rule.into_value()
            })),
            "tags" => self.feature.tags.clone(),
            "errors" => Array::from_iter(error_details.iter().map(|(scenario, message)| {
                dict! {
                    "scenario" => scenario.clone(),
                    "message" => message.clone(),
                }
                .into_value()
            })),
            "error_message" => error_message.map_or_else(|| Value::None, |message| message.into_value()),
            "messages" => Array::new(),
            "has_rule_scenarios" => has_rule_scenarios,
            "summary_rows" => Array::from_iter(summary_rows),
        }
    }
}

#[derive(Debug)]
pub(crate) struct ScenarioInfo {
    pub scenario: gherkin::Scenario,
    pub results: Option<Vec<cucumber_json::Element>>,
    pub step_error_prefix: String,
}

impl ScenarioInfo {
    fn is_outline(&self) -> bool {
        self.scenario.keyword == "Scenario Outline" && !self.scenario.examples.is_empty()
    }

    fn outcome(&self) -> Option<cucumber_json::Status> {
        let results = self.results.as_ref()?;
        Some(
            results
                .iter()
                .flat_map(|result| result.steps.iter())
                .fold(cucumber_json::Status::Passed, |outcome, step| {
                    combine_outcomes(outcome, step.result.status)
                }),
        )
    }

    fn result_matches(&self, result: &cucumber_json::Element) -> bool {
        if result.type_ != ElementType::Scenario {
            return false;
        }

        self.result_line_matches(result.line)
    }

    fn result_line_matches(&self, line: f64) -> bool {
        if self.is_outline() {
            self.scenario.examples.iter().any(|examples| {
                examples.table.as_ref().is_some_and(|table| {
                    table
                        .rows
                        .iter()
                        .skip(1)
                        .enumerate()
                        .any(|(row, _)| (examples.position.line + 2 + row) as f64 == line)
                })
            })
        } else {
            line == self.scenario.position.line as f64
        }
    }

    fn get_result_for_step(&self, step: &gherkin::Step) -> Option<cucumber_json::Step> {
        if self.is_outline() {
            None
        } else {
            if let Some(results) = &self.results {
                results
                    .iter()
                    .find(|e| self.result_matches(e))
                    .and_then(|e| e.steps.iter().find(|s| s.name == step.value))
                    .cloned()
            } else {
                None
            }
        }
    }
}

impl GherkinToDict for ScenarioInfo {
    fn to_dict(&self) -> Dict {
        dict! {
            "name" => self.scenario.name.clone(),
            "line" => self.scenario.position.line,
            "keyword" => self.scenario.keyword.clone(),
            "description" => self.scenario.description.clone(),
            "outcome" => self.outcome().map_or_else(|| Value::None, |result| result.to_string().into_value()),
            "steps" => Array::from_iter(self.scenario.steps.iter().map(|s| {
                StepInfo {
                    step: s.clone(),
                    result: self.get_result_for_step(s),
                    error_prefix: self.step_error_prefix.clone(),
                }
                .to_dict()
                .into_value()
            })),
            "examples" => Array::from_iter(self.scenario.examples.iter().map(|ex| {
                ExampleInfo {
                    example: ex.clone(),
                    result: self.results.clone(),
                }
                .to_dict()
                .into_value()
            })),
            "tags" => self.scenario.tags.clone(),
        }
    }
}

pub(crate) struct RuleInfo {
    pub rule: gherkin::Rule,
    pub feature: FeatureInfo,
}

impl RuleInfo {
    fn outcome(&self) -> Option<cucumber_json::Status> {
        let results = self.feature.results.as_ref()?;
        let mut outcome = cucumber_json::Status::Passed;

        for scenario in &self.rule.scenarios {
            let scenario_info = ScenarioInfo {
                scenario: scenario.clone(),
                results: None,
                step_error_prefix: self.feature.step_error_prefix.clone(),
            };
            for result in results
                .elements
                .iter()
                .filter(|result| scenario_info.result_line_matches(result.line))
            {
                for step in &result.steps {
                    outcome = combine_outcomes(outcome, step.result.status);
                }
            }
        }

        Some(outcome)
    }
}

impl GherkinToDict for RuleInfo {
    fn to_dict(&self) -> Dict {
        debug!("{:?}", self.rule.description);
        dict! {
            "name" => self.rule.name.clone(),
            "description" => self.rule.description.as_ref().map_or_else(|| Value::None, |d| Value::Str(d.clone().into())),
            "background" => self.rule.background.as_ref().map_or_else(
                || Value::None,
                |background| self.feature.background_chapter_to_dict(
                    background,
                    self.feature.rule_background_id(background),
                ).into_value(),
            ),
            "outcome" => self.outcome().map_or_else(|| Value::None, |result| result.to_string().into_value()),
            "scenarios" => Array::from_iter(
                self.rule.scenarios.iter().map(|s| self.feature.get_scenario_info(s, self.rule.background.as_ref()))),
            "tags" => self.rule.tags.clone(),
        }
    }
}

pub(crate) struct StepInfo {
    pub step: gherkin::Step,
    pub result: Option<cucumber_json::Step>,
    pub error_prefix: String,
}

impl GherkinToDict for StepInfo {
    fn to_dict(&self) -> Dict {
        info!(
            keyword = %self.step.keyword,
            step = %self.step.value,
            outcome = ?self.result.as_ref().map(|result| result.result.status),
            "Processing step"
        );

        dict! {
            "keyword" => self.step.keyword.clone(),
            "text" => self.step.value.clone(),
            "doc_string" => self.step.docstring().map_or_else(|| Value::None, |s| s.clone().into_value()),
            "outcome" => self.result.as_ref().map(|result| ReportOutcome::Step(result.result.status).to_string()),
            "table" => self.step.table.as_ref().map_or_else(||Value::None, |t| t.to_dict().into_value()),
            "error_message" => self.result.as_ref().and_then(|result| result.result.error_message.as_ref()).map_or_else(
                || Value::None,
                |message| format!("{}{message}", self.error_prefix).into_value(),
            )
        }
    }
}

pub(crate) struct ExampleInfo {
    pub example: gherkin::Examples,
    pub result: Option<Vec<cucumber_json::Element>>,
}

impl GherkinToDict for ExampleInfo {
    fn to_dict(&self) -> Dict {
        if let Some(table) = &self.example.table {
            let colums = table.row_width();

            let mut headers = table.rows.first().expect("At least one row").clone();
            if self.result.is_some() {
                headers.push("Outcome".into());
                headers.push("Error".into());
            }

            let rows = std::iter::once(headers)
                .chain(table.rows.iter().enumerate().skip(1).map(|(index, row)| {
                    let (outcome, error_message) = if let Some(results) = &self.result {
                        let matching = results
                            .iter()
                            .filter(|result| {
                                result.line == (index as f64 + self.example.position.line as f64) + 1.0
                            })
                            .collect::<Vec<_>>();
                        let outcome = if matching.is_empty() {
                            None
                        } else {
                            Some(matching
                                .iter()
                                .flat_map(|result| &result.steps)
                                .fold(cucumber_json::Status::Passed, |acc, step| {
                                    combine_outcomes(acc, step.result.status)
                                }))
                        };
                        let error_message = matching
                            .iter()
                            .flat_map(|result| &result.steps)
                            .filter_map(|step| step.result.error_message.clone())
                            .collect::<Vec<_>>()
                            .join("\n");
                        (outcome, error_message)
                    } else {
                        (None, String::new())
                    };

                    let mut values = row.to_vec();
                    if self.result.is_some() {
                        values.push(
                            outcome.map_or_else(|| "".to_string(), |status| status.to_string()),
                        );
                        values.push(error_message);
                    }
                    values
                }))
                .collect::<Vec<_>>();

            dict! {
                "name" => self.example.name.clone(),
                "columns" => colums + if self.result.is_some() { 2 } else { 0 },
                "rows" => Array::from_iter(rows.iter().map(|row| {
                    Array::from_iter(row.iter().map(|cell| {
                        replace_table_cell_characters(cell, &['_']).into_value()
                    }))
                    .into_value()
                })),
                "tags" => self.example.tags.clone()
            }
        } else {
            dict! {
                "name" => self.example.name.clone(),
                "columns" => Value::None,
            }
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
#[derive(Default)]
pub(crate) struct ReportHeadings {
    pub(crate) contents: Option<String>,
    pub(crate) features: Option<String>,
    pub(crate) rules_summary: Option<String>,
    pub(crate) rules_and_scenarios_summary: Option<String>,
    pub(crate) scenario_summary: Option<String>,
    pub(crate) requirements: Option<String>,
    pub(crate) background: Option<String>,
    pub(crate) tag_index: Option<String>,
}


#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
#[derive(Default)]
pub(crate) struct ReportTableHeaders {
    pub(crate) feature: Option<String>,
    pub(crate) rule: Option<String>,
    pub(crate) scenario: Option<String>,
    pub(crate) result: Option<String>,
    pub(crate) passed_step_percentage: Option<String>,
    pub(crate) step: Option<String>,
}


#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) struct ReportErrors {
    pub(crate) filter: String,
    pub(crate) format: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct ReportInfo {
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) sub_title: Option<String>,
    pub(crate) time_run: Option<DateTime<Utc>>,
    // A markdown string or filename to a markdown file that will be used as an introduction to the feature chapter
    pub(crate) feature_introduction: Option<String>,
    pub(crate) headings: ReportHeadings,
    pub(crate) table_headers: ReportTableHeaders,
    pub(crate) errors: Option<ReportErrors>,
    // Markdown files used for the title page, page header, and footer
    pub(crate) title_page: Option<String>,
    pub(crate) header: Option<String>,
    pub(crate) footer: Option<String>,
    pub(crate) custom_fields: serde_yaml::Mapping,
    #[serde(default = "default_report_styles")]
    pub(crate) styles: serde_yaml::Value,
}

fn default_report_styles() -> serde_yaml::Value {
    serde_yaml::from_str(
        r##"page:
  paper: "a4"
  margin:
    top: "1.5cm"
    bottom: "1.5cm"
    left: "1.2cm"
    right: "1.2cm"
text:
  font: "New Computer Modern"
  size: "11pt"
heading:
  numbering: "1."
colors:
  table_stroke: "luma(200)"
  table_title: "#29465B"
  table_title_background: "#EDF2F7"
  passed: "green"
  failed: "red"
  parse_error: "red"
  skipped: "gray"
  tag: "gray"
  placeholder: "gray"
  section: "gray"
  section_darken: 30
  keyword: "blue"
  error: "red"
table:
  stroke_thickness: "0.4pt"
  inset: "4pt"
  section_gap: "2pt"
  outline_gap: "6pt"
  title_inset_x: "6pt"
  title_inset_y: "5pt"
  title_size: "0.85em"
  description_inset: "6pt"
overview:
  size: "1.4em"
  above: "1.8em"
  below: "0.75em"
  html_font_size: "1.5em"
  html_margin: "0.83em"
step:
  table_size: "0.9em"
  keyword_size: "0.95em"
  text_size: "0.95em"
  error_size: "0.8em"
  error_inset_left: "2em"
  error_inset_top: "0.3em"
  table_inset: "2pt"
  description_spacing: "0.3em"
  section_size: "0.8em"
tag:
  inset_x: "4pt"
  inset_y: "2pt"
  gap: "3pt"
description:
  heading_size: "8pt"
  heading_level_1_size: "10pt"
  heading_level_2_size: "9pt"
  vertical_spacing: "0.3em"
  inset_left: "6pt"
"##,
    )
    .expect("built-in report style defaults must be valid YAML")
}

fn merge_yaml_defaults(defaults: &mut serde_yaml::Value, configured: &serde_yaml::Value) {
    let (serde_yaml::Value::Mapping(defaults), serde_yaml::Value::Mapping(configured)) =
        (defaults, configured)
    else {
        return;
    };
    for (key, value) in configured {
        if let Some(existing) = defaults.get_mut(key) {
            merge_yaml_defaults(existing, value);
        } else {
            defaults.insert(key.clone(), value.clone());
        }
    }
}

fn yaml_to_typst(value: &serde_yaml::Value) -> Value {
    match value {
        serde_yaml::Value::Null => Value::None,
        serde_yaml::Value::Bool(value) => (*value).into_value(),
        serde_yaml::Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                value.into_value()
            } else if let Some(value) = value.as_u64() {
                value.into_value()
            } else if let Some(value) = value.as_f64() {
                value.into_value()
            } else {
                Value::None
            }
        }
        serde_yaml::Value::String(value) => value.clone().into_value(),
        serde_yaml::Value::Sequence(values) => Array::from_iter(
            values.iter().map(yaml_to_typst),
        )
        .into_value(),
        serde_yaml::Value::Mapping(values) => {
            let mut dict = Dict::new();
            for (key, value) in values {
                if let Some(key) = key.as_str() {
                    dict.insert(key.into(), yaml_to_typst(value));
                }
            }
            dict.into_value()
        }
        serde_yaml::Value::Tagged(value) => yaml_to_typst(&value.value),
    }
}

impl Default for ReportInfo {
    fn default() -> Self {
        Self {
            title: "Gherking reporter".to_string(),
            author: std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or_else(|_| "Unknown".to_string()),
            sub_title: Default::default(),
            time_run: chrono::Local::now().to_utc().into(),
            feature_introduction: None,
            headings: ReportHeadings::default(),
            table_headers: ReportTableHeaders::default(),
            errors: None,
            title_page: None,
            header: None,
            footer: None,
            custom_fields: serde_yaml::Mapping::new(),
            styles: default_report_styles(),
        }
    }
}

impl GherkinToDict for ReportInfo {
    fn to_dict(&self) -> Dict {
        let mut styles = default_report_styles();
        merge_yaml_defaults(&mut styles, &self.styles);
        dict! {
            "title" => self.title.clone(),
            "author" => self.author.clone(),
            "sub_title" => self.sub_title.clone().map_or_else(|| Value::None, |s| s.clone().into_value()),
            "time_run" => self.time_run.map_or_else(|| Value::None, |s| ReportGenerator::typst_datetime(  s).into_value() ),
            "headings" => dict! {
                "contents" => self.headings.contents.as_deref().unwrap_or("Contents"),
                "features" => self.headings.features.as_deref().unwrap_or("Features"),
                "rules_summary" => self.headings.rules_summary.as_deref().unwrap_or("Rules summary"),
                "rules_and_scenarios_summary" => self.headings.rules_and_scenarios_summary
                    .as_deref()
                    .unwrap_or("Rules and scenarios summary"),
                "scenario_summary" => self.headings.scenario_summary.as_deref().unwrap_or("Scenario summary"),
                "requirements" => self.headings.requirements.as_deref().unwrap_or("Requirements"),
                "background" => self.headings.background.as_deref().unwrap_or("Background"),
                "tag_index" => self.headings.tag_index.as_deref().unwrap_or("Tag index"),
            }
            .into_value(),
            "table_headers" => dict! {
                "feature" => self.table_headers.feature.as_deref().unwrap_or("Feature"),
                "rule" => self.table_headers.rule.as_deref().unwrap_or("Rule"),
                "scenario" => self.table_headers.scenario.as_deref().unwrap_or("Scenario"),
                "result" => self.table_headers.result.as_deref().unwrap_or("Result"),
                "passed_step_percentage" => self.table_headers.passed_step_percentage.as_deref().unwrap_or("Passed"),
                "step" => self.table_headers.step.as_deref().unwrap_or("Step"),
            }
            .into_value(),
            "title_page" => self.title_page.clone(),
            "header" => self.header.clone(),
            "footer" => self.footer.clone(),
            "custom_fields" => yaml_to_typst(&serde_yaml::Value::Mapping(
                self.custom_fields.clone(),
            )),
            "styles" => yaml_to_typst(&styles),
        }
    }
}

impl GherkinToDict for Table {
    fn to_dict(&self) -> Dict {
        dict! {
            "columns" => self.row_width(),
            "rows" => Array::from_iter(self.rows.iter().map(|row| {
                Array::from_iter(row.iter().map(|cell| {
                    replace_table_cell_characters(cell, &['_']).into_value()
                }))
                .into_value()
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::replace_table_cell_characters;

    #[test]
    fn replaces_configured_characters_in_table_cells() {
        assert_eq!(
            replace_table_cell_characters("long_cell-with_symbols", &['_', '-']),
            "long cell with symbols"
        );
    }
}
