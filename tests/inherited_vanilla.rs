//! Reports about mod lines that were inherited from an overridden vanilla file should say so.
//! This is a separate file because it consumes the global report storage with `emit_reports`.

use std::fs::write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use tiger_lib::{Everything, disable_ansi_colors, emit_reports, suppress_from_json};

const GUI: &str = "gui/inherited_vanilla.gui";

fn validate(json: bool) -> String {
    let vanilla_dir = PathBuf::from("tests/files/ck3");
    let mod_root = PathBuf::from("tests/files/inherited_vanilla");

    let mut everything =
        Everything::new(None, Some(&vanilla_dir), None, None, &mod_root, Vec::new()).unwrap();
    everything.load_all();
    everything.validate_all();

    let mut output = Vec::new();
    emit_reports(&mut output, json, false, false);
    String::from_utf8(output).unwrap()
}

fn hint(line: u32) -> String {
    let path = Path::new("gui").join("inherited_vanilla.gui");
    format!(
        "The same line appears in the base game at {}:{line}. Check whether your mod changes its meaning.",
        path.display()
    )
}

/// Return the info field of the only report at this line of the mod's gui file.
fn info_at(reports: &[Value], line: u32) -> Option<&str> {
    let mut found = reports.iter().filter(|report| {
        let loc = &report["locations"][0];
        Path::new(loc["path"].as_str().unwrap()) == Path::new(GUI) && loc["linenr"] == line
    });
    let report = found.next().unwrap_or_else(|| panic!("no report at line {line}: {reports:#?}"));
    assert!(found.next().is_none(), "multiple reports at line {line}: {reports:#?}");
    // The hint should not change anything about how the report itself is presented.
    assert_eq!(report["severity"], if line == 29 { "warning" } else { "error" });
    assert_eq!(report["locations"].as_array().unwrap().len(), 1);
    report["info"].as_str()
}

#[test]
fn test_inherited_vanilla() {
    disable_ansi_colors();

    let json = validate(true);
    let reports: Vec<Value> = serde_json::from_str(&json).unwrap();
    assert_eq!(reports.len(), 6, "{reports:#?}");

    // Not in vanilla
    assert_eq!(info_at(&reports, 3), None);
    // Shifted, with different whitespace
    assert_eq!(info_at(&reports, 9), Some(hint(4).as_str()));
    // Occurs twice in vanilla, but only once in this context
    assert_eq!(info_at(&reports, 15), Some(hint(15).as_str()));
    // Occurs twice in vanilla in the same context
    assert_eq!(info_at(&reports, 19), None);
    // Occurs in vanilla but in a different context
    assert_eq!(info_at(&reports, 24), None);
    // The report already had its own info
    let info = info_at(&reports, 29).unwrap();
    assert_eq!(info, format!("did you mean GetPlayer?\n{}", hint(33)));

    let text = validate(false);
    assert_eq!(text.matches("The same line appears in the base game").count(), 3, "{text}");
    assert!(text.contains("= Info: did you mean GetPlayer?\n"), "{text}");
    assert!(text.contains(&format!("= Info: {}\n", hint(33))), "{text}");

    // The hint should not interfere with suppressing known reports.
    let baseline = Path::new(env!("CARGO_TARGET_TMPDIR")).join("inherited_vanilla.json");
    write(&baseline, json).unwrap();
    suppress_from_json(&baseline).unwrap();
    assert_eq!(validate(false), "");
}
