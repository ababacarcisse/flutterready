//! material_ui / cupertino_ui migration: finds imports and re-exports of the
//! in-SDK libraries in Dart code. It does not rewrite code (`dart fix` does).
//!
//! Source: docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui.
//! Material and Cupertino were frozen in the SDK in Flutter 3.44, shipped as
//! standalone packages in 3.47, and the in-SDK libraries are deprecated in 3.50.
//! `dart fix --apply --code=migrate_design_widgets` rewrites the imports.

use crate::files::PackageFiles;
use crate::model::{Evidence, Finding, Migration, Status};
use crate::pubspec::Pubspec;
use crate::rules::MAX_EVIDENCE;

const LEGACY: &[&str] = &["package:flutter/material.dart", "package:flutter/cupertino.dart"];

/// Import or export directives of the legacy libraries in one Dart file.
pub fn legacy_directives(src: &str) -> Vec<(u32, bool, String)> {
    let mut out = Vec::new();
    let mut in_block_comment = false;
    for (i, line) in src.lines().enumerate() {
        let mut t = line.trim_start();
        if in_block_comment {
            match t.find("*/") {
                Some(end) => {
                    in_block_comment = false;
                    t = t[end + 2..].trim_start();
                }
                None => continue,
            }
        }
        if t.starts_with("/*") && !t.contains("*/") {
            in_block_comment = true;
            continue;
        }
        let is_export = t.starts_with("export ") || t.starts_with("export'") || t.starts_with("export\"");
        let is_import = t.starts_with("import ") || t.starts_with("import'") || t.starts_with("import\"");
        if !(is_import || is_export) {
            continue;
        }
        if LEGACY.iter().any(|l| t.contains(&format!("'{l}'")) || t.contains(&format!("\"{l}\""))) {
            out.push(((i + 1) as u32, is_export, t.trim_end().to_string()));
        }
    }
    out
}

/// `1 import`, `2 imports`.
fn count(n: usize, word: &str) -> String {
    if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") }
}

/// The replacement packages themselves import the in-SDK libraries on
/// purpose (the compatibility bridges): they are never a finding.
const REPLACEMENTS: &[&str] = &["material_ui", "cupertino_ui"];

/// material_ui findings: imports and re-exports of the in-SDK libraries under lib/.
pub fn check(files: &dyn PackageFiles, pubspec: &Pubspec) -> Vec<Finding> {
    if REPLACEMENTS.contains(&pubspec.name.as_str()) {
        return vec![];
    }
    let dart_files: Vec<&String> = files.under("lib/").filter(|p| p.ends_with(".dart")).collect();
    if dart_files.is_empty() {
        return vec![];
    }
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    // Files are counted per directive kind: a file that only re-exports the
    // library is not an importing file.
    let mut import_files = 0usize;
    let mut export_files = 0usize;
    for path in &dart_files {
        let Some(src) = files.read_text(path) else { continue };
        let found = legacy_directives(&src);
        if found.iter().any(|d| !d.1) {
            import_files += 1;
        }
        if found.iter().any(|d| d.1) {
            export_files += 1;
        }
        for (line, is_export, text) in found {
            let ev = Evidence::at(path.as_str(), line, text);
            if is_export { exports.push(ev) } else { imports.push(ev) }
        }
    }
    let migrated = pubspec.depends_on("material_ui") || pubspec.depends_on("cupertino_ui");
    let mut out = Vec::new();
    if !exports.is_empty() {
        let total = exports.len();
        exports.truncate(MAX_EVIDENCE);
        out.push(Finding {
            rule: "MUI-LEGACY-EXPORT".into(),
            migration: Migration::MaterialUi,
            status: Status::Warning,
            title: format!(
                "Re-exports Material/Cupertino from the SDK ({} in {})",
                count(total, "export"),
                count(export_files, "file")
            ),
            detail: "Apps that use this package get the deprecated library through it. Its public API also \
                     carries SDK Material types, so it must migrate before apps can fully move to material_ui."
                .into(),
            evidence: exports,
        });
    }
    if !imports.is_empty() {
        let total = imports.len();
        imports.truncate(MAX_EVIDENCE);
        out.push(Finding {
            rule: "MUI-LEGACY-IMPORT".into(),
            migration: Migration::MaterialUi,
            status: Status::Warning,
            title: format!(
                "Imports Material/Cupertino from the SDK ({} in {})",
                count(total, "import"),
                count(import_files, "file")
            ),
            detail: "package:flutter/material.dart and cupertino.dart are deprecated since Flutter 3.50 in favour \
                     of package:material_ui and package:cupertino_ui. It still builds; an app can bridge it with \
                     MaterialUiCompatibilityBridge until the package migrates."
                .into(),
            evidence: imports,
        });
    }
    if out.is_empty() && migrated {
        out.push(Finding {
            rule: "MUI-MIGRATED".into(),
            migration: Migration::MaterialUi,
            status: Status::Ready,
            title: "Uses material_ui / cupertino_ui".into(),
            detail: String::new(),
            evidence: vec![],
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_real_directives_only() {
        let src = r#"
// import 'package:flutter/material.dart';
/*
import 'package:flutter/cupertino.dart';
*/
import 'package:flutter/material.dart' show Colors;
import "package:flutter/cupertino.dart";
export 'package:flutter/material.dart';
import 'package:flutter/widgets.dart';
final s = "import 'package:flutter/material.dart';";
"#;
        let d = legacy_directives(src);
        assert_eq!(d.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(6, false), (7, false), (8, true)]);
    }

    #[test]
    fn counts_importing_and_exporting_files_separately() {
        let mut map = std::collections::BTreeMap::new();
        for i in 0..5 {
            map.insert(format!("lib/screen_{i}.dart"), b"import 'package:flutter/material.dart';\n".to_vec());
        }
        map.insert("lib/ui.dart".to_string(), b"export 'package:flutter/material.dart';\n".to_vec());
        map.insert("lib/theme.dart".to_string(), b"export 'package:flutter/cupertino.dart';\n".to_vec());
        map.insert(
            "lib/both.dart".to_string(),
            b"import 'package:flutter/material.dart';\nimport 'package:flutter/cupertino.dart';\n".to_vec(),
        );
        let files = crate::files::MemFiles::from_map(map);
        let out = check(&files, &Pubspec::default());
        let import = out.iter().find(|f| f.rule == "MUI-LEGACY-IMPORT").unwrap();
        assert_eq!(import.title, "Imports Material/Cupertino from the SDK (7 imports in 6 files)");
        assert_eq!(import.evidence.len(), MAX_EVIDENCE);
        let export = out.iter().find(|f| f.rule == "MUI-LEGACY-EXPORT").unwrap();
        assert_eq!(export.title, "Re-exports Material/Cupertino from the SDK (2 exports in 2 files)");
    }

    #[test]
    fn the_replacement_packages_are_never_flagged() {
        let mut map = std::collections::BTreeMap::new();
        map.insert(
            "lib/src/migration_utility.dart".to_string(),
            b"import 'package:flutter/material.dart' as legacy;\n".to_vec(),
        );
        let files = crate::files::MemFiles::from_map(map);
        for name in ["material_ui", "cupertino_ui"] {
            let p = Pubspec { name: name.into(), ..Pubspec::default() };
            assert!(check(&files, &p).is_empty(), "{name}");
        }
        let other = Pubspec { name: "sentry_flutter".into(), ..Pubspec::default() };
        assert_eq!(check(&files, &other).len(), 1);
    }
}
