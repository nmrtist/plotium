use plotium_analysis::afm_hertz::{HertzReference, HertzWindow};
use plotium_core::{
    data_export::{
        DataExportContent, DataExportRequest, DataExportSnapshot, IntensityChannel, TableShape,
    },
    delimited::Delimiter,
    project,
    state::{AfmBatchSettings, AfmDataset, Dataset, DatasetId, PlotiumApp, afm_batch_figure},
};
use plotium_io::{AfmData, AfmForceSet, AfmScale};

fn insert_curve(app: &mut PlotiumApp, name: &str, spring: Option<f64>) -> DatasetId {
    let z = 0i32..=100;
    let samples = z.clone().count();
    let afm = AfmDataset::load(AfmData {
        images: Vec::new(),
        forces: Some(AfmForceSet {
            grid_width: 1,
            grid_height: 1,
            samples_per_curve: samples,
            raw: z
                .clone()
                .map(|value| 1000 + (40 - value).max(0).pow(2))
                .collect(),
            signal_scale: AfmScale {
                multiplier: 0.001,
                offset: 0.0,
                unit: "nm".into(),
            },
            sample_period_s: None,
            z_positions: Some(z.map(f64::from).collect()),
            display_order: (0..samples).collect(),
            approach_samples: samples,
            deflection_sensitivity_m_per_v: None,
            spring_constant_n_per_m: spring,
            tip_radius_nm: Some(1000.0),
            sample_poisson_ratio: Some(0.3),
        }),
        source: format!("{name}.spm"),
        import_warnings: Vec::new(),
    });
    let source = afm.resource_id;
    app.doc.datasets.push(Dataset::Afm(Box::new(afm)));
    source
}

#[test]
fn fit_review_round_trips_with_each_rows_inputs_and_used_points() {
    let mut app = PlotiumApp::default();
    let first = insert_curve(&mut app, "first", Some(1.0));
    let second = insert_curve(&mut app, "second", Some(2.0));
    let failed = insert_curve(&mut app, "uncalibrated", None);
    let settings = AfmBatchSettings {
        baseline_nm: [72.0, 100.0],
        window: HertzWindow::ForcePercent([10.0, 75.0]),
        reference: HertzReference::Zero,
        radius_override_nm: None,
        poisson_override: None,
    };
    let id = app
        .run_afm_batch(&[first, second, failed], settings)
        .unwrap();
    let original = app.afm_hertz_batch(id).unwrap();
    let first_fit = original.rows[0].fit.as_ref().unwrap();
    assert_eq!(
        original.rows[0].young_modulus(),
        Some(first_fit.reduced_modulus_mpa * 0.91)
    );
    assert_eq!(
        original.rows[1]
            .fit
            .as_ref()
            .unwrap()
            .options
            .spring_constant_n_per_m,
        2.0
    );
    assert_eq!(original.rows[2].status(), "Failed");
    assert!(original.rows[2].reason.contains("spring constant"));
    let table_ids = |app: &PlotiumApp| {
        app.doc
            .dataset_by_id(id)
            .unwrap()
            .as_table()
            .unwrap()
            .typed_rows(3, &[])
            .unwrap()
            .row_ids
    };
    let original_ids = table_ids(&app);
    let updated_settings = AfmBatchSettings {
        window: HertzWindow::RelativeZ([8.0, 28.0]),
        poisson_override: Some(0.25),
        ..settings
    };
    app.refit_afm_batch_row(id, first, updated_settings)
        .unwrap();
    let updated = app.afm_hertz_batch(id).unwrap();
    assert_eq!(&updated.rows[1..], &original.rows[1..]);
    assert_eq!(table_ids(&app), original_ids);
    assert_eq!(updated.rows[0].settings, updated_settings);
    app.undo();
    assert_eq!(app.afm_hertz_batch(id).unwrap(), original);
    app.redo();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("batch.plotium");
    project::save_project(&app, &path, false).unwrap();
    let app = project::load_project(&path).unwrap();
    let restored = app.afm_hertz_batch(id).unwrap();
    let row = &restored.rows[0];
    let fit = row.fit.as_ref().unwrap();
    let points = app.afm_batch_points(first).unwrap();
    let figure = afm_batch_figure(&row.name, &points, Some(fit)).unwrap();
    let highlighted: Vec<_> = figure
        .series
        .iter()
        .filter(|trace| trace.name == "Samples used")
        .flat_map(|trace| trace.points.iter().copied())
        .collect();
    assert_eq!(
        highlighted,
        fit.sample_indices
            .iter()
            .map(|&index| points[index])
            .collect::<Vec<_>>()
    );
    assert!(plotium_render::svg::export(&figure).contains("#2c81cd"));
    assert_eq!(row.settings, updated_settings);
    let csv = DataExportSnapshot::capture(
        app.doc.dataset_by_id(id).unwrap(),
        DataExportRequest {
            content: DataExportContent::TypedTable,
            channel: IntensityChannel::Real,
            shape: TableShape::Matrix,
        },
    )
    .unwrap()
    .to_text(Delimiter::Comma)
    .unwrap();
    assert!(csv.contains("Young’s modulus E (rigid tip) (MPa)"));
    assert!(csv.contains("first,"));
    assert!(csv.contains("uncalibrated,Failed"));
}
