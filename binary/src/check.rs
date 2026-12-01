use crate::{
    read_ts_exports::read_ts_exports, render::{render, use_color},
    rule_filename_matches_export::rule_filename_matches_export,
    rule_no_default_export::rule_no_default_export,
    rule_result::{Diagnostic, RuleResult, Suggestion},
    rule_single_named_export::rule_single_named_export,
    rule_star_export_index::rule_star_export_index,
    src_file::SrcFile, wasi_src_file_repository::create_file_iterator,
};
use std::process;

/// Runs every rule on one file. A read or parse failure is returned as an error message.
fn collect_diagnostics(file: &SrcFile) -> Result<Vec<Diagnostic>, String> {
    let exports = read_ts_exports(file).map_err(|err| err.to_string())?;

    let rules = [
        rule_single_named_export(&exports, file),
        rule_star_export_index(&exports, file),
        rule_filename_matches_export(&exports, file),
        rule_no_default_export(&exports, file),
    ];
    Ok(rules.into_iter()
        .flat_map(|rule| match rule {
            RuleResult::Error(diags) => diags,
            RuleResult::Ok => Vec::new(),
        })
        .collect())
}

/// Escapes a string as a JSON string literal.
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn suggestion_json(suggestion: &Option<Suggestion>) -> String {
    match suggestion {
        Some(Suggestion::Replace { before, after }) => format!(
            "{{\"type\":\"replace\",\"before\":{},\"after\":{}}}",
            json_string(before), json_string(after)
        ),
        Some(Suggestion::Move { from, to }) => format!(
            "{{\"type\":\"move\",\"from\":{},\"to\":{}}}",
            json_string(from), json_string(to)
        ),
        None => "null".to_string(),
    }
}

fn diagnostic_json(file: &SrcFile, d: &Diagnostic) -> String {
    format!(
        "{{\"file\":{},\"line\":{},\"column\":{},\"rule\":{},\"problem\":{},\"why\":{},\"fix\":{},\"suggestion\":{}}}",
        json_string(&file.path), d.pos.line, d.pos.col, json_string(d.rule),
        json_string(&d.problem), json_string(&d.why), json_string(&d.fix),
        suggestion_json(&d.suggestion)
    )
}

fn error_json(file: Option<&str>, message: &str) -> String {
    let file = file.map_or("null".to_string(), json_string);
    format!("{{\"file\":{},\"message\":{}}}", file, json_string(message))
}

pub fn check_command(directory: Option<String>, files: Option<Vec<String>>, json: bool) {
    let color = use_color();
    let mut file_count = 0;
    let mut files_with_errors = 0;
    let mut problem_count = 0;
    let mut diagnostics_json: Vec<String> = Vec::new();
    let mut errors_json: Vec<String> = Vec::new();

    for file_result in create_file_iterator(directory, files) {
        match file_result {
            Ok(file) => {
                file_count += 1;
                match collect_diagnostics(&file) {
                    Err(message) => {
                        files_with_errors += 1;
                        problem_count += 1;
                        if json {
                            errors_json.push(error_json(Some(&file.path), &message));
                        } else {
                            println!("{}  error  {}\n", file.path, message);
                        }
                    }
                    Ok(diagnostics) => {
                        if !diagnostics.is_empty() {
                            files_with_errors += 1;
                            problem_count += diagnostics.len();
                        }
                        for d in &diagnostics {
                            if json {
                                diagnostics_json.push(diagnostic_json(&file, d));
                            } else {
                                println!("{}", render(&file, d, color));
                            }
                        }
                    }
                }
            },
            Err(err) => {
                problem_count += 1;
                if json {
                    errors_json.push(error_json(None, &err.to_string()));
                } else {
                    println!("error  {}\n", err);
                }
            }
        }
    }

    if json {
        println!(
            "{{\"filesChecked\":{},\"filesWithErrors\":{},\"problemCount\":{},\"diagnostics\":[{}],\"errors\":[{}]}}",
            file_count, files_with_errors, problem_count,
            diagnostics_json.join(","), errors_json.join(",")
        );
    } else if file_count == 0 && problem_count == 0 {
        println!("No TypeScript files found.");
        return;
    } else if problem_count == 0 {
        println!("✅ {} files checked, no problems found", file_count);
    } else {
        println!(
            "❌ Found {} problems in {} files ({} checked)",
            problem_count, files_with_errors, file_count
        );
    }

    if problem_count > 0 {
        process::exit(1);
    }
}
