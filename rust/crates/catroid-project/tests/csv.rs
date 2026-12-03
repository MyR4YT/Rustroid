use std::path::PathBuf;

use catroid_project::{load_catrobat, StepRunner};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn projetos_reais_store_csv_passam_com_todas_as_assercoes() {
    for name in [
        "csv_testEmptyLists.catrobat",
        "csv_testIncompleteRows.catrobat",
        "csv_testMultiplications.catrobat",
        "csv_testSeparators.catrobat",
        "csv_testStringOperations.catrobat",
    ] {
        let project = load_catrobat(fixture(name)).expect("carregar projeto oficial de CSV");
        let report = StepRunner::seeded(42).run(&project, None, 100_000, 2_000);
        println!(
            "{name}: assertions={} bricks={} steps={} frames={}",
            report.assertions.len(), report.executed_bricks, report.steps, report.frames
        );
        assert!(!report.assertions.is_empty(), "{name}: sem asserções");
        assert!(report.assertions.iter().all(|assertion| assertion.passed), "{name}: {report:#?}");
        assert!(report.errors.is_empty(), "{name}: {report:#?}");
        assert!(report.unsupported_bricks.is_empty(), "{name}: {report:#?}");
        assert!(report.finished, "{name}: {report:#?}");
        assert!(report.succeeded(), "{name}: {report:#?}");
    }
}
