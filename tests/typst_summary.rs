use std::path::PathBuf;

use cucumber_reporter::{ReportFormat, ReportGenerator, ReportInfo};

#[test]
fn formats_error_captures_in_report_and_keeps_unmatched_errors() {
    let base = format!("cucumber-reporter-error-format-{}", std::process::id());
    let spec_path = std::env::temp_dir().join(format!("{base}.feature"));
    let results_path = std::env::temp_dir().join(format!("{base}.json"));
    let output_path = std::env::temp_dir().join(format!("{base}.html"));
    std::fs::write(&spec_path, "\
Feature: Error formatting
  Scenario: Test
    Given first
    And second
  Scenario Outline: Outline <value>
    Given a value
    Examples:
      | value |
      | one   |
").unwrap();
    let step = |line, name, message| serde_json::json!({
        "keyword": "Given ", "line": line, "name": name,
        "result": { "status": "failed", "error_message": message }
    });
    let results = serde_json::json!([{
        "uri": spec_path.file_name().unwrap().to_string_lossy(),
        "keyword": "Feature", "name": "Error formatting", "elements": [
            {"keyword": "Scenario", "type": "scenario", "line": 2, "name": "Test",
             "steps": [step(3, "first", "failure: alpha / 42"), step(4, "second", "unmatched error")]},
            {"keyword": "Scenario Outline", "type": "scenario", "line": 9, "name": "Outline one",
             "steps": [step(6, "a value", "failure: beta / 7")]}
        ]
    }]);
    std::fs::write(&results_path, results.to_string()).unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(
        "errors:\n  filter: 'failure: (\\w+) / (\\d+)'\n  format: 'Custom {} = {}'\n"
    ).unwrap();
    ReportGenerator::generate_report(
        &vec![spec_path.clone()], &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(), ReportFormat::Html, &run_info,
    ).unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Custom alpha = 42"));
    assert!(!html.contains("Error: Custom alpha = 42"));
    assert!(html.contains("unmatched error"));
    assert!(!html.contains("Error: unmatched error"));
    assert!(!html.contains("failure: alpha / 42"));
    assert!(html.contains("<td>one</td><td>failed</td><td>Custom beta = 7</td>"));
    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn formats_result_errors_but_not_parse_diagnostics() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-error-format-parse-{}.html",
        std::process::id()
    ));
    let spec_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("features/feature-syntaxt-error.feature");
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-error-format-parse-{}.json",
        std::process::id()
    ));
    let results = serde_json::json!([{
        "uri": "features/feature-syntaxt-error.feature",
        "keyword": "Feature", "name": "Invalid feature", "elements": [{
            "keyword": "Scenario", "type": "scenario", "line": 0, "name": "Result scenario",
            "steps": [{
                "keyword": "Given ", "line": 0, "name": "step",
                "result": { "status": "failed", "error_message": "Result error" }
            }]
        }]
    }]);
    std::fs::write(&results_path, results.to_string()).unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(
        "errors:\n  filter: '(?s)(.+)'\n  format: 'Formatted: {}'\n"
    ).unwrap();
    ReportGenerator::generate_report(
        &vec![spec_path], &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(), ReportFormat::Html, &run_info,
    ).unwrap();
    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Feature parse error: "));
    assert!(!html.contains("Feature parse error: Formatted: "));
    assert!(html.contains("Result scenario: Formatted: Result error"));
    assert!(html.contains("feature-syntaxt-error.feature"));
    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn rejects_invalid_error_settings_before_generating_report() {
    let run_info: ReportInfo = serde_yaml::from_str(
        "errors:\n  filter: '('\n  format: '{}'\n"
    ).unwrap();
    let error = ReportGenerator::generate_report(
        &vec![], &None, "", ReportFormat::Html, &run_info,
    ).unwrap_err();
    assert!(error.to_string().contains("errors.filter"));
}

#[test]
fn exports_typst_as_html() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-html-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("Scenario 1"));
    assert!(html.contains("<td>Scenario</td><td>Result</td>"));
    assert!(html.contains("<td>Feature</td><td>Result</td><td>Passed</td>"));
    assert!(html.contains("<td><a href=\"#feature-0\">simple</a></td><td></td><td>0%</td>"));
    assert!(!html.contains("<td>Rule</td><td>Scenario</td>"));
    assert!(html.contains("<td><a href=\"#feature-0-scenario-5\">Scenario 1</a></td>"));
    assert!(html.contains("<h2 id=\"feature-0\">1. simple</h2>"));
    assert!(html.contains("<h3 id=\"feature-0-scenario-5\">1.3. Scenario 1</h3>"));

    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn feature_overview_shows_passed_step_percentages() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-percentage-{}.html",
        std::process::id()
    ));
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-percentage-{}.json",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    let cases: &[(&str, &[&str])] = &[
        ("mixed", &["passed", "passed", "failed", "skipped", "undefined", "pending", "unknown"]),
        ("passed", &["passed", "skipped"]),
        ("all-passed", &["passed"]),
        ("rounding", &["passed", "passed", "skipped"]),
        ("failed", &["failed"]),
        ("skipped", &["skipped"]),
        ("empty", &[]),
    ];
    let results: Vec<_> = cases
        .iter()
        .map(|(name, statuses)| {
            let steps: Vec<_> = statuses
                .iter()
                .map(|status| serde_json::json!({
                    "keyword": "Given ",
                    "line": 6,
                    "name": "a fact",
                    "result": { "status": status, "duration": 0 }
                }))
                .collect();
            serde_json::json!({
                "uri": "features/feature-simple.feature",
                "keyword": "Feature",
                "name": name,
                "tags": [],
                "elements": [
                    {
                        "keyword": "Background",
                        "type": "background",
                        "id": format!("{name}-background"),
                        "line": 4,
                        "name": "",
                        "tags": [],
                        "steps": &steps[..steps.len() / 2]
                    },
                    {
                        "keyword": "Scenario",
                        "type": "scenario",
                        "id": name,
                        "line": 5,
                        "name": "Scenario 1",
                        "tags": [],
                        "steps": &steps[steps.len() / 2..]
                    }
                ]
            })
        })
        .collect();
    std::fs::write(&results_path, serde_json::to_vec(&results).unwrap()).unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    for (index, outcome, percentage) in [
        (0, "failed", "50%"),
        (1, "skipped", "50%"),
        (2, "passed", "100%"),
        (3, "skipped", "67%"),
        (4, "failed", "0%"),
        (5, "skipped", "0%"),
        (6, "passed", "0%"),
    ] {
        assert!(html.contains(&format!(
            "<td><a href=\"#feature-{index}\">simple</a></td><td>{outcome}</td><td>{percentage}</td>"
        )));
    }

    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn links_repeated_features_and_scenarios_to_unique_targets() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-html-unique-targets-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-with-rules.feature");

    ReportGenerator::generate_report(
        &vec![spec_path.clone(), spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    for feature_index in 0..2 {
        for id in [
            format!("feature-{feature_index}"),
            format!("feature-{feature_index}-scenario-6"),
            format!("feature-{feature_index}-scenario-37"),
        ] {
            assert!(html.contains(&format!("<td><a href=\"#{id}\"")));
            assert_eq!(html.matches(&format!("id=\"{id}\"")).count(), 1);
        }
    }

    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn links_parse_error_features_without_linking_missing_scenarios() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-html-parse-targets-{}.html",
        std::process::id()
    ));
    let features = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features");
    let invalid = features.join("feature-syntaxt-error.feature");
    let valid = features.join("feature-simple.feature");
    let rules = features.join("feature-with-rules.feature");

    ReportGenerator::generate_report(
        &vec![invalid, valid, rules],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("<td><a href=\"#feature-0\">feature-syntaxt-error.feature</a>"));
    assert!(html.contains("</a></td><td>parse error</td><td>0%</td>"));
    assert!(html.contains("id=\"feature-0\""));
    let invalid_feature = html
        .split("<h2 id=\"feature-0\">")
        .nth(1)
        .unwrap()
        .split("<h2 id=\"feature-1\">")
        .next()
        .unwrap();
    assert!(invalid_feature.contains("Feature parse error: Could not parse feature file"));
    assert!(!invalid_feature.contains("Scenario summary"));
    assert!(!invalid_feature.contains("Rules summary"));
    assert!(!invalid_feature.contains("Rules and scenarios summary"));
    assert!(!html.contains("href=\"#feature-0-scenario-"));
    assert!(html.contains("<td><a href=\"#feature-1-scenario-5\">Scenario 1</a>"));
    assert!(html.contains("id=\"feature-1-scenario-5\""));
    assert!(html.contains("Scenario summary"));
    assert!(html.contains("Rules and scenarios summary"));

    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-html-parse-targets-{}.json",
        std::process::id()
    ));
    let mut results = serde_json::json!([{
        "uri": "features/feature-syntaxt-error.feature",
        "keyword": "",
        "name": "",
        "tags": [],
        "elements": [{
            "keyword": "",
            "type": "scenario",
            "id": "parse-error",
            "line": 0,
            "name": "",
            "tags": [],
            "steps": [
                {
                    "keyword": "",
                    "line": 0,
                    "name": "parse error",
                    "result": { "status": "failed", "error_message": "Parse failed <token>" }
                },
                {
                    "keyword": "",
                    "line": 0,
                    "name": "parse error",
                    "result": { "status": "failed", "error_message": "Second error" }
                }
            ]
        }]
    }]);
    std::fs::write(&results_path, serde_json::to_vec(&results).unwrap()).unwrap();
    ReportGenerator::generate_report(
        &vec![features.join("feature-syntaxt-error.feature")],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();
    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("</a></td><td>parse error</td><td>0%</td>"));
    assert_eq!(html.matches("Feature parse error: Could not parse feature file").count(), 1);
    assert_eq!(html.matches("Error at ").count(), 1);
    assert_eq!(html.matches("Feature parse error: Parse failed <span style=\"display: inline-block\">&lt;</span>token>").count(), 1);
    assert_eq!(html.matches("Feature parse error: Second error").count(), 1);
    assert!(!html.contains("Scenario summary"));
    assert!(!html.contains("Rules summary"));
    assert!(!html.contains("Rules and scenarios summary"));

    results[0]["elements"] = serde_json::json!([]);
    std::fs::write(&results_path, serde_json::to_vec(&results).unwrap()).unwrap();
    ReportGenerator::generate_report(
        &vec![features.join("feature-syntaxt-error.feature")],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();
    let html = std::fs::read_to_string(&output_path).unwrap();
    assert_eq!(html.matches("Feature parse error: Could not parse feature file").count(), 1);
    assert!(html.contains("</a></td><td>parse error</td><td>0%</td>"));

    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn feature_parse_error_includes_parser_diagnostics() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-parser-diagnostic-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-parser-diagnostic-{}.feature",
        std::process::id()
    ));
    std::fs::write(&spec_path, "# language: invalid-language\nFeature: Test\n").unwrap();
    let error = gherkin::Feature::parse_path(&spec_path, gherkin::GherkinEnv::default())
        .unwrap_err();
    let (position, detail) = match error {
        gherkin::ParseFileError::Parsing { source, error: Some(detail), .. } => (
            source.to_string().split(": ").next().unwrap().to_string(),
            detail.to_string(),
        ),
        error => panic!("Expected a parser diagnostic, got {error:?}"),
    };

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();
    let html = std::fs::read_to_string(&output_path).unwrap();
    assert_eq!(html.matches(&position).count(), 1);
    assert_eq!(html.matches(&detail).count(), 1);
    assert!(html.contains("<td>parse error</td>"));

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn feature_read_error_includes_io_diagnostic() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-read-diagnostic-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-missing-{}.feature",
        std::process::id()
    ));
    let error = gherkin::Feature::parse_path(&spec_path, gherkin::GherkinEnv::default())
        .unwrap_err();
    let detail = match error {
        gherkin::ParseFileError::Reading { source, .. } => source.to_string(),
        error => panic!("Expected a read error, got {error:?}"),
    };

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();
    let html = std::fs::read_to_string(&output_path).unwrap();
    assert_eq!(html.matches(&detail).count(), 1);
    assert!(html.contains("<td>parse error</td>"));
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn hides_rule_cell_for_standalone_scenarios_in_mixed_summary() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-html-mixed-summary-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-mixed-summary-{}.feature",
        std::process::id()
    ));
    std::fs::write(
        &spec_path,
        "Feature: mixed scenarios\n\
         Scenario: Standalone scenario\n\
           Given a fact\n\
         Rule: A rule\n\
           Scenario: Nested scenario\n\
             Given a fact\n",
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("<td>Rule</td><td>Scenario</td><td>Result</td>"));
    assert!(html.contains(
        "<td><a href=\"#feature-0-scenario-2\">Standalone scenario</a></td><td></td>"
    ));
    assert!(html.contains("<td colspan=\"2\">A rule</td>"));
    assert!(html.contains(
        "<td></td><td><a href=\"#feature-0-scenario-5\">Nested scenario</a></td>"
    ));
    assert!(html.contains("Scenario summary"));

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn includes_feature_summary_and_rules_list_in_html() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-html-summary-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-with-rules.feature");

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Rules and scenarios summary"));
    assert!(!html.contains("Scenario summary"));
    assert!(html.contains("<td>Result</td>"));
    assert!(html.contains("rule 1</td>"));
    assert!(html.contains("<td>Rule</td><td>Scenario</td><td>Result</td>"));
    assert!(html.contains("<td colspan=\"2\">rule 1</td>"));
    assert!(html.contains("<td colspan=\"2\">rule 2</td>"));
    assert!(html.contains("<a href=\"#feature-0-scenario-6\">Scenario 1</a>"));
    assert!(html.contains("<a href=\"#feature-0-scenario-34\">Scenario 1</a>"));
    assert!(!html.contains("<td>Number</td>"));
    assert!(!html.contains("<td>1</td><td>Scenario 1</td>"));
    assert!(html.contains("Scenario description"));
    assert!(html.contains("Description test scenario"));
    assert!(html.contains("Description of a rule"));

    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn matches_rule_prefixed_results_without_error_details_in_summary() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-rule-outcomes-{}.html",
        std::process::id()
    ));
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-rule-outcomes-{}.json",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-with-rules.feature");

    std::fs::write(
        &results_path,
        r#"[
            {
              "uri": "features/feature-with-rules.feature",
              "keyword": "Feature",
              "name": "rules",
              "tags": [],
              "elements": [
                {
                  "keyword": "Scenario",
                  "type": "scenario",
                  "id": "scenario-1",
                  "line": 6,
                  "name": "rule 1 Scenario 1",
                  "tags": [],
                  "steps": [
                    {
                      "keyword": "Given",
                      "line": 7,
                      "name": "a fact",
                      "result": {
                        "status": "failed",
                        "duration": 0,
                        "error_message": "First rule failure"
                      }
                    }
                  ]
                },
                {
                  "keyword": "Scenario",
                  "type": "scenario",
                  "id": "scenario-2",
                  "line": 34,
                  "name": "rule 2 Scenario 1",
                  "tags": [],
                  "steps": [
                    {
                      "keyword": "Given",
                      "line": 35,
                      "name": "a fact",
                      "result": {
                        "status": "skipped",
                        "duration": 0,
                        "error_message": "Second rule skipped"
                      }
                    }
                  ]
                }
              ]
            }
        ]"#,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("<td colspan=\"2\">rule 1</td><td>failed</td>"));
    assert!(html.contains("<td colspan=\"2\">rule 2</td><td>skipped</td>"));
    let summary = html
        .split("Rules and scenarios summary</h3>")
        .nth(1)
        .unwrap()
        .split("</table>")
        .next()
        .unwrap();
    assert!(summary.contains("<td colspan=\"2\">rule 1</td><td>failed</td>"));
    assert!(summary.contains(
        "<td><a href=\"#feature-0-scenario-6\">Scenario 1</a></td><td>failed</td>"
    ));
    assert!(summary.contains("<td colspan=\"2\">rule 2</td><td>skipped</td>"));
    assert!(summary.contains(
        "<td><a href=\"#feature-0-scenario-34\">Scenario 1</a></td><td>skipped</td>"
    ));
    assert_eq!(summary.matches("<tr>").count(), 6);
    assert!(!summary.contains("First rule failure"));
    assert!(!summary.contains("Second rule skipped"));

    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn groups_outline_results_without_error_details_in_summary() {
    let base_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-outline-summary-{}",
        std::process::id()
    ));
    let spec_path = base_path.with_extension("feature");
    let results_path = base_path.with_extension("json");
    let output_path = base_path.with_extension("html");
    std::fs::write(
        &spec_path,
        "Feature: Outline summary\n\
         Scenario: Shared name\n\
           Given a fact\n\
         Scenario Outline: Standalone <value>\n\
           Given value <value>\n\
           Examples:\n\
             | value |\n\
             | <other> |\n\
         Rule: A rule\n\
           Scenario Outline: Shared <value>\n\
             Given value <value>\n\
             Examples:\n\
               | value |\n\
               | first |\n\
               | second |\n",
    )
    .unwrap();
    let elements = [
        (2, "Shared name", "Standalone failure"),
        (14, "A rule Shared name", "First example failure"),
        (15, "A rule Shared name", "Second example failure"),
        (0, "Shared name", "Unmatched failure"),
    ]
    .map(|(line, name, message)| {
        serde_json::json!({
            "keyword": "Scenario",
            "type": "scenario",
            "id": format!("scenario-{line}"),
            "line": line,
            "name": name,
            "tags": [],
            "future_element_field": true,
            "steps": [{
                "keyword": "Given",
                "line": line,
                "name": "a fact",
                "future_step_field": "ignored",
                "result": {
                    "status": "failed",
                    "duration": 0,
                    "error_message": message,
                    "future_result_field": null
                }
            }]
        })
    });
    let results = serde_json::json!([{
        "uri": spec_path.file_name().unwrap().to_str().unwrap(),
        "keyword": "Feature",
        "name": "Outline summary",
        "future_feature_field": {"ignored": true},
        "tags": [],
        "elements": elements
    }]);
    std::fs::write(&results_path, results.to_string()).unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    let contents = html.split("</nav>").next().unwrap();
    assert!(contents.contains("Shared value"));
    assert!(!contents.contains("&lt;value>"));
    let rule_summary = html
        .split("Rules and scenarios summary</h3>")
        .nth(1)
        .unwrap()
        .split("</table>")
        .next()
        .unwrap();
    assert!(rule_summary.contains("<td colspan=\"2\">A rule</td><td>failed</td>"));
    assert!(rule_summary.contains(
        "<td></td><td><a href=\"#feature-0-scenario-10\">Shared value</a></td><td>failed</td>"
    ));
    let scenario_summary = html
        .split("Scenario summary</h3>")
        .nth(1)
        .unwrap()
        .split("</table>")
        .next()
        .unwrap();
    assert!(scenario_summary.contains(
        "<td><a href=\"#feature-0-scenario-4\">Standalone value</a></td><td>passed</td>"
    ));
    assert!(!scenario_summary.contains("&lt;value&gt;"));
    assert!(!html.contains("&lt;value>"));
    assert!(html.contains("<td>other</td>"));
    assert!(
        scenario_summary
            .contains("<td><a href=\"#feature-0-scenario-2\">Shared name</a></td><td>failed</td>")
    );
    assert_eq!(scenario_summary.matches("<tr>").count(), 4);
    assert!(!scenario_summary.contains("Standalone failure"));
    assert!(!scenario_summary.contains("First example failure"));
    assert!(!scenario_summary.contains("Second example failure"));
    assert!(!scenario_summary.contains("Unmatched failure"));

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn renders_feature_introduction_from_markdown_file() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-{}.html",
        std::process::id()
    ));
    let introduction_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-{}.md",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    std::fs::write(&introduction_path, "**Markdown introduction**").unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(&format!(
        "feature_introduction: '{}'",
        introduction_path.display()
    ))
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Markdown introduction"));
    assert!(!html.contains("**"));

    std::fs::remove_file(introduction_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn customizes_section_headings_from_report_info_yaml() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-custom-headings-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-with-rules.feature");
    let run_info: ReportInfo = serde_yaml::from_str(
        r#"headings:
  contents: "Index"
  features: "Feature overview"
  rules_and_scenarios_summary: "Rule summary"
  requirements: "Rule details"
  tag_index: "Tags""#,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    let (contents, body) = html.split_once("</nav>").unwrap();
    assert!(contents.contains("Index"));
    assert!(!contents.contains(">Contents<"));
    assert!(!contents.contains("Feature overview"));
    assert!(body.contains("font-weight: bold; margin-block: 0.83em\">Feature overview</div>"));
    assert!(body.contains("<h2 id=\"feature-0\">1. rules</h2>"));
    assert!(body.contains("<h4 id=\"feature-0-scenario-6\">1.3.1. Scenario 1</h4>"));
    assert!(html.contains("Rule summary"));
    assert!(html.contains("Rule details"));
    assert!(html.contains("Tags"));
    assert!(!html.contains("Features"));
    assert!(!html.contains("Rules and scenarios summary"));
    assert!(!html.contains("Requirements"));
    assert!(!html.contains("Tag index"));

    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn customizes_report_styles_from_report_info_yaml() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-custom-styles-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    let run_info: ReportInfo = serde_yaml::from_str(
        r##"styles:
  overview:
    size: "2.1em"
  colors:
    passed: "#123456"
    table_title: "#654321"
"##,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("font-size:2.1em"));
    assert!(html.contains("#123456"));
    assert!(html.contains("#654321"));
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn customizes_summary_and_step_table_headers_from_report_info_yaml() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-custom-table-headers-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-with-rules.feature");
    let run_info: ReportInfo = serde_yaml::from_str(
        r#"table_headers:
  feature: "Capability"
  rule: "Requirement"
  scenario: "Example"
  result: "Status"
  passed_step_percentage: "Success rate"
  step: "Action""#,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("<td>Capability</td><td>Status</td><td>Success rate</td>"));
    assert!(html.contains("<td>Requirement</td><td>Example</td><td>Status</td>"));
    assert!(html.contains("<td colspan=\"2\">Action</td><td>Status</td>"));
    assert!(!html.contains("<td>Feature</td><td>Result</td>"));
    assert!(!html.contains("<td>Rule</td><td>Scenario</td><td>Result</td>"));
    assert!(!html.contains("<td colspan=\"2\">Step</td><td>Result</td>"));

    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn exposes_custom_fields_to_typst_templates_as_a_dictionary() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-custom-fields-{}.html",
        std::process::id()
    ));
    let header_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-custom-fields-{}.typ",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    std::fs::write(
        &header_path,
        concat!(
            "#import sys: inputs\n",
            "#let custom-fields = inputs.at(\"runinfo\").at(\"custom_fields\")\n",
            "#custom-fields.at(\"status\") / #custom-fields.at(\"version\") / ",
            "#custom-fields.at(\"details\").at(\"reviewed\")",
        ),
    )
    .unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(&format!(
        "header: '{}'\ncustom_fields:\n  status: Draft\n  version: '1.2'\n  details:\n    reviewed: ready",
        header_path.display()
    ))
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Draft / 1.2 / ready"));

    std::fs::remove_file(header_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn renders_header_and_footer_from_markdown_files() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-header-footer-{}.html",
        std::process::id()
    ));
    let header_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-header-{}.md",
        std::process::id()
    ));
    let footer_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-footer-{}.md",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    std::fs::write(&header_path, "**Markdown header**").unwrap();
    std::fs::write(&footer_path, "*Markdown footer*").unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(&format!(
        "header: '{}'\nfooter: '{}'",
        header_path.display(),
        footer_path.display()
    ))
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Markdown header"));
    assert!(html.contains("Markdown footer"));
    assert!(!html.contains("**Markdown header**"));
    assert!(!html.contains("*Markdown footer*"));
    let header_position = html.find("Markdown header").unwrap();
    let contents_end = html.find("</nav>").unwrap();
    let features_position = html.find(">Features</div>").unwrap();
    assert!(contents_end < header_position);
    assert!(header_position < features_position);

    std::fs::remove_file(header_path).unwrap();
    std::fs::remove_file(footer_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn renders_custom_title_page_from_markdown_file() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-title-page-{}.html",
        std::process::id()
    ));
    let title_page_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-title-page-{}.md",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    std::fs::write(&title_page_path, "# Custom title page\n\n**Custom author**").unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(&format!(
        "title: 'Default report title'\nauthor: 'Default report author'\ntitle_page: '{}'",
        title_page_path.display()
    ))
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Custom title page"));
    assert!(html.contains("Custom author"));
    assert!(!html.contains("<h1>Default report title</h1>"));
    assert!(!html.contains("<p>Default report author</p>"));

    std::fs::remove_file(title_page_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn renders_typst_templates_from_reportinfo_yaml() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-typst-templates-{}.html",
        std::process::id()
    ));
    let pdf_output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-typst-templates-{}.pdf",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    let report_info_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/reportinfo-typst.yaml");
    let run_info: ReportInfo =
        serde_yaml::from_str(&std::fs::read_to_string(report_info_path).unwrap()).unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("<strong>Typst title page example</strong>"));
    assert!(html.contains("Status: Approved"));
    assert!(html.contains("Version 1.0"));
    assert!(html.contains("<strong>Typst header example</strong>"));
    assert!(html.contains("<strong>Typst footer example</strong>"));
    let history = html
        .split("Document history</h2>")
        .nth(1)
        .unwrap()
        .split("</table>")
        .next()
        .unwrap();
    assert!(history.contains("<strong>Author</strong>"));
    assert!(history.contains("<strong>Version</strong>"));
    assert!(history.contains("<strong>Changes</strong>"));
    assert!(history.contains("Initial draft"));
    assert!(history.contains("Reviewed and approved for publication"));

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        pdf_output_path.to_str().unwrap(),
        ReportFormat::Pdf,
        &run_info,
    )
    .unwrap();
    assert!(std::fs::metadata(&pdf_output_path).unwrap().len() > 0);

    std::fs::remove_file(output_path).unwrap();
    std::fs::remove_file(pdf_output_path).unwrap();
}

#[test]
fn renders_feature_introduction_from_typst_file() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-typst-{}.html",
        std::process::id()
    ));
    let introduction_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-{}.typ",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    std::fs::write(&introduction_path, "#strong[Typst introduction]").unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(&format!(
        "feature_introduction: '{}'",
        introduction_path.display()
    ))
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("<strong>Typst introduction</strong>"));

    std::fs::remove_file(introduction_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn renders_feature_introduction_from_txt_file_as_plain_text() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-plain-{}.html",
        std::process::id()
    ));
    let introduction_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-{}.txt",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    std::fs::write(&introduction_path, "**Plain-text file introduction**").unwrap();
    let run_info: ReportInfo = serde_yaml::from_str(&format!(
        "feature_introduction: '{}'",
        introduction_path.display()
    ))
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("**Plain-text file introduction**"));

    std::fs::remove_file(introduction_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn rejects_feature_introduction_that_is_not_a_file() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-introduction-string-{}.html",
        std::process::id()
    ));
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features/feature-simple.feature");
    let run_info: ReportInfo =
        serde_yaml::from_str("feature_introduction: 'Literal **introduction**'").unwrap();

    let result = ReportGenerator::generate_report(
        &vec![spec_path],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &run_info,
    );

    assert!(result.unwrap_err().to_string().contains("existing .md, .typ, or .txt file"));
}

#[test]
fn includes_feature_parse_errors_in_typst_output() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-parse-error-{}.html",
        std::process::id()
    ));
    let spec_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("features/feature-syntaxt-error.feature");
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-results-{}-{}.json",
        std::process::id(),
        std::thread::current().name().unwrap_or("main").len()
    ));

    std::fs::write(
        &results_path,
        r#"[
            {
              "uri": "features/feature-syntaxt-error.feature",
              "keyword": "",
              "name": "",
              "tags": [],
              "elements": [
                {
                  "keyword": "",
                  "type": "scenario",
                  "id": "failed-to-parsefeatures/feature-syntaxt-error.feature",
                  "line": 0,
                  "name": "",
                  "tags": [],
                  "steps": [
                    {
                      "keyword": "",
                      "line": 0,
                      "name": "scenario",
                      "result": {
                        "status": "failed",
                        "duration": 0,
                        "error_message": "Could not parse feature file: /tmp/feature-syntaxt-error.feature"
                      }
                    }
                  ]
                }
              ]
            }
        ]"#,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(!html.contains("<td>Errors</td>"));
    assert!(html.contains("Could not parse feature file"));
    assert!(html.contains("feature-syntaxt-error"));

    std::fs::remove_file(&results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn includes_multiple_feature_errors_in_typst_output() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-multi-error-{}.html",
        std::process::id()
    ));
    let spec_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("features/feature-simple.feature");
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-multi-error-results-{}-{}.json",
        std::process::id(),
        std::thread::current().name().unwrap_or("main").len()
    ));

    std::fs::write(
        &results_path,
        r#"[
            {
              "uri": "features/feature-simple.feature",
              "keyword": "Feature",
              "name": "simple",
              "tags": [],
              "elements": [
                {
                  "keyword": "Scenario",
                  "type": "scenario",
                  "id": "simple/scenario-1",
                  "line": 5,
                  "name": "Scenario 1",
                  "tags": [],
                  "steps": [
                    {
                      "keyword": "Given ",
                      "line": 6,
                      "name": "a fact",
                      "result": {
                        "status": "failed",
                        "duration": 0,
                        "error_message": "First error message"
                      }
                    },
                    {
                      "keyword": "When ",
                      "line": 7,
                      "name": "something is executed",
                      "result": {
                        "status": "failed",
                        "duration": 0,
                        "error_message": "Second error message"
                      }
                    }
                  ]
                }
              ]
            }
        ]"#,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(!html.contains("<td>Errors</td>"));
    assert!(html.contains("First error message"));
    assert!(html.contains("Second error message"));
    let summary = html
        .split("Scenario summary</h3>")
        .nth(1)
        .unwrap()
        .split("</table>")
        .next()
        .unwrap();
    assert_eq!(
        summary
            .matches("<a href=\"#feature-0-scenario-5\">Scenario 1</a>")
            .count(),
        1
    );
    assert!(!summary.contains("First error message"));
    assert!(!summary.contains("Second error message"));

    std::fs::remove_file(&results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn omits_step_outcome_column_for_outline_in_typst_output() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-outline-error-{}.html",
        std::process::id()
    ));
    let spec_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("features/feature-with-outline.feature");
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-outline-results-{}-{}.json",
        std::process::id(),
        std::thread::current().name().unwrap_or("main").len()
    ));

    std::fs::write(
        &results_path,
        r#"[
            {
              "uri": "features/feature-with-outline.feature",
              "keyword": "Feature",
              "name": "outline",
              "tags": [],
              "elements": [
                {
                  "keyword": "Scenario Outline",
                  "type": "scenario",
                  "id": "outline/scenario-outline-name-test",
                  "line": 3,
                  "name": "Scenario Outline name <test>",
                  "tags": [],
                  "steps": [
                    {
                      "keyword": "Given ",
                      "line": 5,
                      "name": "a fact with '<Header1>'",
                      "result": {
                        "status": "failed",
                        "duration": 0,
                        "error_message": "Example row failed: Header1=Value 2"
                      }
                    }
                  ]
                }
              ]
            }
        ]"#,
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains("Error"));
    assert!(html.contains("Example row failed: Header1=Value 2"));
    assert!(html.contains("<td>Keyword</td><td>Step</td>"));
    assert!(!html.contains("<td>Keyword</td><td>Step</td><td>Outcome</td>"));

    std::fs::remove_file(&results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn replaces_underscores_in_table_cells() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-table-cells-{}.pdf",
        std::process::id()
    ));
    let html_output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-table-cells-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-table-cells-{}.feature",
        std::process::id()
    ));
    std::fs::write(
        &spec_path,
        "Feature: Wide table headers\n\
         Scenario: Step table\n\
         Given values\n\
         | Header1 | Header2 | test | a long column name | col2 | a bit longer column name | very long column name | an other very long column name | A other exta long column name to test formating | a_very_long_unbreakable_column_name_to_force_wrapping |\n\
         | Value 1 | Value 2 | 3 | aaaaaaaaaaaaaaaaaaaaaaaaaaa1 | | | | | | a_value_without_spaces |\n\
         Scenario Outline: Examples table\n\
         Given a value\n\
         Examples:\n\
         | Header1 | Header2 | test | a long column name | col2 | a bit longer column name | very long column name | an other very long column name | A other exta long column name to test formating | a_very_long_unbreakable_column_name_to_force_wrapping |\n\
         | Value 1 | Value 2 | 3 | aaaaaaaaaaaaaaaaaaaaaaaaaaa1 | | | | | | |\n",
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Pdf,
        &ReportInfo::default(),
    )
    .unwrap();

    let pdf = std::fs::read(&output_path).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        html_output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&html_output_path).unwrap();
    assert!(html.matches("A other exta long column name to test formating").count() >= 2);
    assert!(
        html.matches("a very long unbreakable column name to force wrapping")
            .count()
            >= 2
    );
    assert!(html.contains("a value without spaces"));
    assert_eq!(html.matches("aaaaaaaaaaaaaaaaaaaaaaaaaaa1").count(), 2);

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
    std::fs::remove_file(html_output_path).unwrap();
}

#[test]
fn renders_background_and_rule_sections() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-background-{}.pdf",
        std::process::id()
    ));
    let html_output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-background-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-background-{}.feature",
        std::process::id()
    ));
    std::fs::write(
        &spec_path,
        "Feature: Background styling\n\
         Background:\n\
         **Feature setup**\n\
         This is shared feature setup.\n\
         Given a shared state\n\
         Scenario: Background styling\n\
         When an action is performed\n\
         Then a result is shown\n\
         @RuleTag\n\
         Rule: Rule styling\n\
         A rule description\n\
         Background:\n\
         **Rule setup**\n\
         This is shared rule setup.\n\
         Given a rule-specific state\n\
         Scenario: Rule scenario\n\
         Given a rule scenario-specific state\n",
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Pdf,
        &ReportInfo::default(),
    )
    .unwrap();

    let pdf = std::fs::read(&output_path).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        html_output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&html_output_path).unwrap();
    assert!(html.contains("<h3 id=\"feature-0-background\">1.1. Background</h3>"));
    assert!(html.contains("<h4 id=\"feature-0-rule-12-background\">1.4.1. Background</h4>"));
    assert!(html.contains("href=\"#feature-0-background\">Background</a>"));
    assert!(html.contains("href=\"#feature-0-rule-12-background\">Background</a>"));
    assert!(html.contains("Feature setup"));
    assert!(html.contains("Rule setup"));
    assert!(html.contains("a shared state"));
    assert!(html.contains("a rule-specific state"));
    assert!(html.contains("a rule scenario-specific state"));
    let direct = html.split("id=\"feature-0-scenario-6\"").nth(1).unwrap()
        .split("<h").next().unwrap();
    assert!(direct.contains("colspan=\"3\">Scenario"));
    assert!(direct.contains("colspan=\"3\"><a href=\"#feature-0-background\">Background</a>"));
    assert!(direct.find("a shared state").unwrap() < direct.find("an action is performed").unwrap());
    assert_eq!(direct.matches("<table").count(), 2);
    let rule = html.split("id=\"feature-0-scenario-16\"").nth(1).unwrap()
        .split("<h").next().unwrap();
    assert!(rule.contains("colspan=\"3\">Scenario"));
    assert!(rule.contains("colspan=\"3\"><a href=\"#feature-0-rule-12-background\">Background</a>"));
    assert!(rule.find("a shared state").unwrap() < rule.find("a rule-specific state").unwrap());
    assert!(rule.find("a rule-specific state").unwrap() < rule.find("a rule scenario-specific state").unwrap());
    assert_eq!(rule.matches("<table").count(), 3);

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
    std::fs::remove_file(html_output_path).unwrap();
}

#[test]
fn background_results_are_scoped_to_scenarios_and_outline_variations() {
    let base = format!("cucumber-reporter-background-results-{}", std::process::id());
    let spec_path = std::env::temp_dir().join(format!("{base}.feature"));
    let results_path = std::env::temp_dir().join(format!("{base}.json"));
    let output_path = std::env::temp_dir().join(format!("{base}.html"));
    let feature = "\
Feature: Background results
  Background:
    Given shared state
  Scenario: First
    Given shared state
  Scenario: Second
    Given second step
  Rule: A rule
    Background:
      Given rule state
    Scenario: Rule scenario
      Given rule step
    Scenario Outline: Outline <value>
      Given outline <value>
      Examples:
        | value |
        | one   |
        | two   |
";
    std::fs::write(&spec_path, feature).unwrap();
    let line = |text: &str| feature.lines().position(|line| line.trim() == text).unwrap() + 1;
    let step = |line: usize, name: &str, status: &str, error: Option<&str>| serde_json::json!({
        "keyword": "Given ", "line": line, "name": name,
        "result": { "status": status, "duration": 0, "error_message": error }
    });
    let element = |kind: &str, line: usize, steps: Vec<serde_json::Value>| serde_json::json!({
        "keyword": kind, "type": kind.to_lowercase(), "line": line,
        "name": "execution", "steps": steps
    });
    let first = line("Scenario: First");
    let second = line("Scenario: Second");
    let rule = line("Scenario: Rule scenario");
    let outline = line("Scenario Outline: Outline <value>");
    let shared = line("Given shared state");
    let rule_step = line("Given rule state");
    let one = line("| one   |");
    let two = line("| two   |");
    let results = serde_json::json!([{
        "uri": spec_path.file_name().unwrap().to_string_lossy(),
        "keyword": "Feature", "name": "Background results", "tags": [],
        "elements": [
            element("Background", first, vec![step(shared, "shared state", "passed", None)]),
            element("Scenario", first, vec![step(first + 1, "shared state", "failed", None)]),
            element("Background", second, vec![step(shared, "shared state", "failed", Some("second background error"))]),
            element("Scenario", second, vec![step(second + 1, "second step", "skipped", None)]),
            element("Scenario", rule, vec![
                step(shared, "shared state", "passed", None),
                step(rule_step, "rule state", "failed", Some("rule background error")),
                step(rule + 1, "rule step", "skipped", None)
            ]),
            element("Background", one, vec![step(shared, "shared state", "passed", None), step(rule_step, "rule state", "passed", None)]),
            element("Scenario", one, vec![step(outline + 1, "outline one", "passed", None)]),
            element("Background", two, vec![step(shared, "shared state", "skipped", None), step(rule_step, "rule state", "failed", Some("variation error"))]),
            element("Scenario", two, vec![step(outline + 1, "outline two", "skipped", None)])
        ]
    }]);
    std::fs::write(&results_path, results.to_string()).unwrap();
    let run_info: ReportInfo = serde_yaml::from_str("headings:\n  background: Common setup").unwrap();
    ReportGenerator::generate_report(
        &vec![spec_path.clone()], &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(), ReportFormat::Html, &run_info,
    ).unwrap();
    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(html.contains(&format!(
        "<td><a href=\"#feature-0-scenario-{second}\">Second</a></td><td>failed</td>"
    )));
    assert!(!html.contains("<td>execution</td><td>failed</td>"));
    let section = |line: usize| {
        let id = format!("id=\"feature-0-scenario-{line}\"");
        html.split(&id).nth(1).unwrap().split("<h").next().unwrap()
    };
    let first_html = section(first);
    assert!(first_html.contains("Common setup"));
    assert_eq!(first_html.matches("shared state").count(), 2);
    assert!(first_html.contains("<td>shared state</td><td>passed</td>"));
    assert!(first_html.contains("<td>shared state</td><td>failed</td>"));
    let second_html = section(second);
    assert!(second_html.contains("Error: second background error"));
    assert!(!second_html.contains("rule background error"));
    let rule_html = section(rule);
    assert!(rule_html.find("shared state").unwrap() < rule_html.find("rule state").unwrap());
    assert!(rule_html.contains("rule background error"));
    let outline_html = section(outline);
    assert!(outline_html.contains("<td>shared state</td><td>skipped</td>"));
    assert!(outline_html.contains("variation error"));
    assert!(outline_html.contains("<td>two</td><td>failed</td><td>variation error</td>"));
    assert!(outline_html.contains("colspan=\"2\">Scenario"));
    assert!(outline_html.contains("colspan=\"3\">Variations"));
    assert!(outline_html.find("rule state").unwrap() < outline_html.find("outline ").unwrap());
    assert_eq!(outline_html.matches("<table").count(), 4);

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn renders_step_error_on_next_line_in_step_cell() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-step-error-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-step-error-{}.feature",
        std::process::id()
    ));
    let results_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-step-error-{}.json",
        std::process::id()
    ));
    std::fs::write(
        &spec_path,
        "Feature: Step errors\n\
         Scenario: Failing step\n\
         Given a value\n",
    )
    .unwrap();

    let results = serde_json::json!([{
        "uri": spec_path.file_name().unwrap().to_string_lossy(),
        "keyword": "Feature",
        "name": "Step errors",
        "tags": [],
        "elements": [{
            "keyword": "Scenario",
            "type": "scenario",
            "line": 2,
            "name": "Failing step",
            "tags": [],
            "steps": [{
                "keyword": "Given ",
                "line": 3,
                "name": "a value",
                "result": {
                    "status": "failed",
                    "duration": 0,
                    "error_message": "step error marker"
                }
            }]
        }]
    }]);
    std::fs::write(&results_path, results.to_string()).unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &Some(vec![results_path.clone()]),
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    let step_position = html.find("a value").unwrap();
    let error_position = step_position + html[step_position..]
        .find("Error: step error marker")
        .unwrap();
    let between = &html[step_position..error_position];
    assert!(between.contains("<br"));
    assert!(!between.contains("</td>"));

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(results_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}

#[test]
fn omits_empty_background_section() {
    let output_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-empty-background-{}.html",
        std::process::id()
    ));
    let spec_path = std::env::temp_dir().join(format!(
        "cucumber-reporter-empty-background-{}.feature",
        std::process::id()
    ));
    std::fs::write(
        &spec_path,
        "Feature: Empty background\n\
         Background:\n\
         Scenario: Has its own step\n\
         Given a value\n",
    )
    .unwrap();

    ReportGenerator::generate_report(
        &vec![spec_path.clone()],
        &None,
        output_path.to_str().unwrap(),
        ReportFormat::Html,
        &ReportInfo::default(),
    )
    .unwrap();

    let html = std::fs::read_to_string(&output_path).unwrap();
    assert!(!html.contains("Background"));

    std::fs::remove_file(spec_path).unwrap();
    std::fs::remove_file(output_path).unwrap();
}
