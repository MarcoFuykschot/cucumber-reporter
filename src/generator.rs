use std::path::{Path, PathBuf};

use anyhow::anyhow;
use regex::Regex;
use tracing::{info, warn};
use typst::{
    foundations::{
        Array, Content, Dict, IntoValue, NativeElement, dict,
        Value,
    },
    layout::BoxElem,
    syntax::{RootedPath, Source, VirtualPath, VirtualRoot},
    text::TextElem,
};

fn literal_error_text(value: &str) -> Content {
    let mut parts = Vec::new();
    let mut start = 0;
    // Keep diagnostic angle brackets out of the report's placeholder styling rule.
    for (index, _) in value.match_indices('<') {
        parts.push(TextElem::packed(&value[start..index]));
        parts.push(BoxElem::new().with_body(Some(TextElem::packed("<"))).pack());
        start = index + 1;
    }
    parts.push(TextElem::packed(&value[start..]));
    Content::sequence(parts)
}

fn parse_error_diagnostic(error: &gherkin::ParseFileError) -> String {
    match error {
        gherkin::ParseFileError::Parsing { source, error: detail, .. } => {
            let mut diagnostic = format!("{error}: {source}");
            if let Some(detail) = detail {
                diagnostic.push_str(&format!("; {detail}"));
            }
            diagnostic
        }
        gherkin::ParseFileError::Reading { source, .. } => format!("{error}: {source}"),
    }
}

#[derive(Debug)]
struct ErrorFormatter {
    filter: Regex,
    parts: Vec<String>,
}

impl ErrorFormatter {
    fn new(settings: &crate::info_types::ReportErrors) -> anyhow::Result<Self> {
        let filter = Regex::new(&settings.filter)
            .map_err(|error| anyhow!("Invalid errors.filter regex: {error}"))?;
        let parts: Vec<_> = settings.format.split("{}").map(str::to_owned).collect();
        if parts.len() - 1 > filter.captures_len() - 1 {
            return Err(anyhow!(
                "errors.format has more placeholders than errors.filter has capture groups"
            ));
        }
        Ok(Self { filter, parts })
    }

    fn format(&self, message: &str) -> String {
        let Some(captures) = self.filter.captures(message) else {
            return message.to_string();
        };
        let mut output = self.parts[0].clone();
        for (index, part) in self.parts.iter().enumerate().skip(1) {
            if let Some(group) = captures.get(index) {
                output.push_str(group.as_str());
            }
            output.push_str(part);
        }
        output
    }
}

fn parse_error_feature_to_dict(
    spec_file: &Path,
    results: Option<&cucumber_json::Feature>,
    parse_error: &str,
    index: usize,
) -> Value {
    let mut error_details = vec![("Feature parse error".to_string(), parse_error.to_string())];
    for element in results.into_iter().flat_map(|results| &results.elements) {
        let scenario_name = if element.name.trim().is_empty() {
            "Feature parse error".to_string()
        } else {
            element.name.clone()
        };

        for step in &element.steps {
            if let Some(message) = step.result.error_message.as_ref() {
                error_details.push((scenario_name.clone(), message.clone()));
            }
        }
    }

    let mut feature = Dict::new();
    feature.insert("id".into(), feature_id(index).into_value());
    feature.insert("name".into(), spec_file.file_name().map_or_else(|| "Feature parse error".to_string(), |name| name.to_string_lossy().to_string()).into_value());
    feature.insert("description".into(), Value::None);
    feature.insert("background".into(), Value::None);
    feature.insert("outcome".into(), ReportOutcome::ParseError.to_string().into_value());
    feature.insert("passed_step_percentage".into(), "0%".into_value());
    feature.insert("scenarios".into(), Value::Array(Array::new()));
    feature.insert("path".into(), spec_file.to_string_lossy().into_value());
    feature.insert("rules".into(), Value::Array(Array::new()));
    feature.insert("tags".into(), Value::Array(Array::new()));
    feature.insert(
        "errors".into(),
        Array::from_iter(error_details.iter().map(|(scenario, message)| {
            dict! {
                "scenario" => scenario.clone(),
                "message" => message.clone(),
            }
            .into_value()
        })).into_value(),
    );
    feature.insert("error_message".into(), error_details[0].1.clone().into_value());
    feature.insert(
        "messages".into(),
        Array::from_iter(error_details.iter().map(|(scenario, message)| {
            literal_error_text(&format!("{scenario}: {message}")).into_value()
        })).into_value(),
    );
    feature.insert("has_rule_scenarios".into(), false.into_value());
    feature.insert("summary_rows".into(), Value::Array(Array::new()));

    feature.into_value()
}

use crate::info_types::{FeatureInfo, ReportInfo, ReportOutcome, feature_id};
use crate::typst_world::{ReportGenerator, TypstTemplates};

#[derive(Debug, Clone, PartialEq, Eq, clap::ValueEnum)]
pub enum ReportFormat {
    Pdf,
    #[value(help = "Experimental Typst HTML export; output may be incomplete")]
    Html,
}

#[allow(dead_code)]
#[allow(clippy::all, warnings)]
pub(crate) mod cucumber_json {
    include!(concat!(env!("OUT_DIR"), "/cucumber_json.rs"));
}

pub(crate) trait GherkinToDict {
    fn to_dict(&self) -> Dict;
}

fn read_report_template(
    field_name: &str,
    path: Option<&str>,
) -> anyhow::Result<Option<(String, &'static str)>> {
    let Some(path) = path else {
        return Ok(None);
    };

    let path = Path::new(path);
    if !path.is_file() {
        return Err(anyhow!(
            "{field_name} must be a path to an existing Markdown (.md) or Typst (.typ) file: {}",
            path.display()
        ));
    }

    let format = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let format = match format.as_deref() {
        Some("md") => "markdown",
        Some("typ") => "typst",
        _ => {
            return Err(anyhow!(
                "{field_name} must be a Markdown (.md) or Typst (.typ) file: {}",
                path.display()
            ));
        }
    };

    Ok(Some((std::fs::read_to_string(path)?, format)))
}

fn feature_to_dict(
    spec_file: &Path,
    results: Option<cucumber_json::Feature>,
    index: usize,
    error_formatter: Option<&ErrorFormatter>,
) -> Option<Value> {
    match gherkin::Feature::parse_path(spec_file, gherkin::GherkinEnv::default()) {
        Ok(feature) => Some(FeatureInfo {
            feature,
            results,
            index,
            step_error_prefix: if error_formatter.is_some() { "" } else { "Error: " }.to_string(),
        }.to_dict().into_value()),
        Err(error) => {
            let diagnostic = parse_error_diagnostic(&error);
            eprintln!("Error parsing feature file {spec_file:?}: {diagnostic}");
            Some(parse_error_feature_to_dict(
                spec_file, results.as_ref(), &diagnostic, index,
            ))
        }
    }
}

impl ReportGenerator {
    pub fn generate_report(
        spec_files: &Vec<PathBuf>,
        result_files: &Option<Vec<PathBuf>>,
        output_document: &str,
        report_format: ReportFormat,
        run_info : &ReportInfo
    ) -> anyhow::Result<()> {
        let error_formatter = run_info.errors.as_ref().map(ErrorFormatter::new).transpose()?;
        let mut features_dict = Array::new();
        if let Some(results) = result_files {
            for json_results_file in results {
                info!("Processing JSON results file: {:?}", json_results_file);

                let file = std::fs::File::open(json_results_file)?;
                let reader = std::io::BufReader::new(file);
                let features: Vec<cucumber_json::Feature> = serde_json::from_reader(reader)?;

                // Process each feature
                for mut feature in features {
                    if let Some(formatter) = &error_formatter {
                        for step in feature.elements.iter_mut().flat_map(|element| &mut element.steps) {
                            if let Some(message) = &mut step.result.error_message {
                                *message = formatter.format(message);
                            }
                        }
                    }
                    let feature_path = feature.uri.clone();

                    if let Some(spec_file) = spec_files
                        .iter()
                        .find(|spec_file| spec_file.ends_with(&feature_path))
                    {
                        info!("Processing feature file: {:?}", spec_file);
                        if let Some(feature_input) =
                            feature_to_dict(
                                spec_file, Some(feature), features_dict.len(), error_formatter.as_ref(),
                            )
                        {
                            features_dict.push(feature_input);
                        }
                    };
                }
            }
        } else {
            info!("No JSON results file provided, generating report without test results.");
            for spec_file in spec_files {
                info!("Processing feature file: {:?}", spec_file);

                if let Some(feature_input) =
                    feature_to_dict(spec_file, None, features_dict.len(), error_formatter.as_ref())
                {
                    features_dict.push(feature_input);
                }
            }
        };

        let mut inputs = Dict::new();
        let mut run_info_dict = run_info.to_dict();
        if let Some(introduction) = &run_info.feature_introduction {
            let introduction_path = Path::new(introduction);
            if !introduction_path.is_file() {
                return Err(anyhow!(
                    "Feature introduction must be a path to an existing .md, .typ, or .txt file: {}",
                    introduction_path.display()
                ));
            }
            let extension = introduction_path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase);
            let format = match extension.as_deref() {
                Some("md") => "markdown",
                Some("typ") => "typst",
                Some("txt") => "text",
                _ => {
                    return Err(anyhow!(
                        "Unsupported feature introduction file extension: {}",
                        introduction_path.display()
                    ));
                }
            };
            let content = std::fs::read_to_string(introduction_path)?;
            run_info_dict.insert("feature_introduction".into(), content.into_value());
            run_info_dict.insert(
                "feature_introduction_format".into(),
                format.into_value(),
            );
        }
        for (field_name, path) in [
            ("title_page", run_info.title_page.as_deref()),
            ("header", run_info.header.as_deref()),
            ("footer", run_info.footer.as_deref()),
        ] {
            if let Some((content, format)) = read_report_template(field_name, path)? {
                run_info_dict.insert(field_name.into(), content.into_value());
                run_info_dict.insert(
                    format!("{field_name}_format").into(),
                    format.into_value(),
                );
            }
        }
        inputs.insert("runinfo".into(), run_info_dict.into_value());

        inputs.insert(
            "is_html".into(),
            (report_format == ReportFormat::Html).into_value(),
        );
        inputs.insert("features".into(), Value::Array(features_dict));
        let mut typst_world = ReportGenerator::new(inputs);

        let mut template_paths = TypstTemplates::iter()
            .filter(|path| path.ends_with(".typ"))
            .map(|path| path.to_string())
            .collect::<Vec<_>>();
        template_paths.sort_by_key(|path| path != "index.typ");

        for template_path in template_paths {
            let template = TypstTemplates::get(&template_path)
                .ok_or_else(|| anyhow!("Embedded Typst template not found: {template_path}"))?;
            let content = String::from_utf8(template.data.into_owned())?;
            let virtual_path = VirtualPath::new(&template_path)?;
            let template_id = RootedPath::new(VirtualRoot::Project, virtual_path).intern();
            typst_world.sources.push(Source::new(template_id, content));
        }

        match report_format {
            ReportFormat::Pdf => {
                let compilation = typst::compile(&typst_world);
                for warning in &compilation.warnings {
                    warn!("Typst warning: {} ({:?})", warning.message, warning.span);
                }
                match compilation.output {
                    Ok(doc) => {
                        let output_file_path = PathBuf::from(output_document);
                        if let Ok(pdf_bytes) =
                            typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default())
                        {
                            std::fs::write(output_file_path, pdf_bytes)?;
                        } else {
                            eprintln!("Error generating PDF");
                        }
                    }
                    Err(errors) => {
                        eprint!("Error compiling Typst template ");
                        for error in errors {
                            eprintln!("{} {:?}", error.message, error.hints);
                        }
                    }
                }
            }
            ReportFormat::Html => {
                let compilation = typst::compile::<typst_html::HtmlDocument>(&typst_world);
                for warning in &compilation.warnings {
                    warn!("Typst warning: {} ({:?})", warning.message, warning.span);
                }
                match compilation.output {
                    Ok(doc) => match typst_html::html(&doc, &typst_html::HtmlOptions::default()) {
                        Ok(html) => std::fs::write(output_document, html)?,
                        Err(errors) => {
                            eprintln!("Error exporting Typst HTML");
                            for error in errors {
                                eprintln!("{} {:?}", error.message, error.hints);
                            }
                        }
                    },
                    Err(errors) => {
                        eprint!("Error compiling Typst template ");
                        for error in errors {
                            eprintln!("{} {:?}", error.message, error.hints);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::ErrorFormatter;
    use crate::info_types::ReportErrors;

    #[test]
    fn formats_captures_and_preserves_unmatched_messages() {
        let settings = ReportErrors {
            filter: r"(?s)failure: (.+?) / (\d+)(?: / (extra))?$".into(),
            format: "{}: {} [{}]".into(),
        };
        let formatter = ErrorFormatter::new(&settings).unwrap();
        assert_eq!(formatter.format("failure: first\nline / 42"), "first\nline: 42 []");
        assert_eq!(formatter.format("failure: test / 7 / extra"), "test: 7 [extra]");
        assert_eq!(formatter.format("other\nerror"), "other\nerror");
    }

    #[test]
    fn rejects_invalid_error_configuration() {
        let invalid_regex = ReportErrors { filter: "(".into(), format: "{}".into() };
        assert!(ErrorFormatter::new(&invalid_regex).unwrap_err().to_string().contains("errors.filter"));
        let too_many = ReportErrors { filter: "(.*)".into(), format: "{} {}".into() };
        assert!(ErrorFormatter::new(&too_many).unwrap_err().to_string().contains("errors.format"));
    }
}
