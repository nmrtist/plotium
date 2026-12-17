use super::{afm_fit::command, afm_hertz_preview as preview};
use crate::ui::commands::AfmFitCommand as Fit;
use egui::{Context, Ui};
use plotium_core::state::{
    AfmBatchDraft, AfmBatchRow, AfmHertzReference, DatasetId, PlotiumApp, afm_batch_figure,
};
use std::io::Write;

pub(super) fn gate(app: &PlotiumApp, choice: Fit) -> Result<(), &'static str> {
    if choice == Fit::OpenHertzBatch {
        return (!selected_sources(app).is_empty())
            .then_some(())
            .ok_or("Select single-point SPM datasets in the Data browser.");
    }
    if choice == Fit::ReviewHertzBatch {
        return active_batch(app)
            .map(|_| ())
            .ok_or("Select a Batch Hertz Fit sheet in the Data browser.");
    }
    let task = app
        .session
        .ui
        .afm_batch_task
        .as_ref()
        .ok_or("Open Batch Hertz Fit first.")?;
    match choice {
        Fit::PreviewHertzBatch | Fit::RunHertzBatch | Fit::RefitHertzBatch => {
            task.settings()?;
            match choice {
                Fit::PreviewHertzBatch if task.selected.is_some() => Ok(()),
                Fit::RunHertzBatch if task.sheet.is_none() && !task.sources.is_empty() => Ok(()),
                Fit::RefitHertzBatch if task.sheet.is_some() && task.selected.is_some() => Ok(()),
                _ => Err("Select an input curve or open the batch result sheet."),
            }
        }
        Fit::ExportHertzBatchCsv | Fit::ExportHertzBatchSvg => task
            .sheet
            .filter(|&id| app.is_afm_hertz_batch(id))
            .map(|_| ())
            .ok_or("Calculate a batch or open a Batch Hertz Fit sheet."),
        _ => Err("Choose a Batch Hertz Fit command."),
    }
}

pub(super) fn run(app: &mut PlotiumApp, choice: Fit) {
    if let Err(error) = execute(app, choice) {
        if let Some(task) = &mut app.session.ui.afm_batch_task {
            task.error = Some(error.clone());
        }
        app.session.status = error;
    }
}

fn execute(app: &mut PlotiumApp, choice: Fit) -> Result<(), String> {
    gate(app, choice)?;
    match choice {
        Fit::OpenHertzBatch => {
            let sources = selected_sources(app);
            let selected = sources.last().copied();
            app.session.ui.afm_batch_task = Some(AfmBatchDraft {
                sources,
                selected,
                ..Default::default()
            });
            return Ok(());
        }
        Fit::ReviewHertzBatch => {
            let id = active_batch(app).ok_or("Select a Batch Hertz Fit sheet.")?;
            return review(app, id);
        }
        _ => {}
    }
    let task = app
        .session
        .ui
        .afm_batch_task
        .as_ref()
        .ok_or("Open Batch Hertz Fit first.")?;
    match choice {
        Fit::PreviewHertzBatch => {
            let source = task.selected.ok_or("Select a curve.")?;
            let row = app.preview_afm_batch(source, task.settings()?);
            if let Some(task) = &mut app.session.ui.afm_batch_task {
                task.preview = Some(row);
                task.error = None;
            }
        }
        Fit::RunHertzBatch => {
            let id = app.run_afm_batch(&task.sources.clone(), task.settings()?)?;
            if let Some(index) = app.doc.dataset_index(id) {
                app.focus_single(index);
            }
            review(app, id)?;
        }
        Fit::RefitHertzBatch => {
            let id = task.sheet.ok_or("Open the batch result sheet.")?;
            let source = task.selected.ok_or("Select a curve.")?;
            app.refit_afm_batch_row(id, source, task.settings()?)?;
            if let Some(task) = &mut app.session.ui.afm_batch_task {
                task.preview = None;
                task.error = None;
            }
        }
        Fit::ExportHertzBatchCsv => {
            export_csv(app, task.sheet.ok_or("Open the batch result sheet.")?)?
        }
        Fit::ExportHertzBatchSvg => {
            export_svg(app, task.sheet.ok_or("Open the batch result sheet.")?)?
        }
        _ => {}
    }
    Ok(())
}

fn selected_sources(app: &PlotiumApp) -> Vec<DatasetId> {
    app.session
        .ui
        .data_selection
        .iter()
        .filter_map(|&index| {
            let id = app.doc.datasets.get(index)?.resource_id();
            app.afm_batch_source(id).map(|_| id)
        })
        .collect()
}

fn active_batch(app: &PlotiumApp) -> Option<DatasetId> {
    let id = app.doc.datasets.get(app.active_dataset()?)?.resource_id();
    app.is_afm_hertz_batch(id).then_some(id)
}

fn review(app: &mut PlotiumApp, sheet: DatasetId) -> Result<(), String> {
    let batch = app.afm_hertz_batch(sheet)?;
    let selected = batch
        .rows
        .iter()
        .find(|row| row.status() != "Candidate")
        .or_else(|| batch.rows.first());
    let mut draft = AfmBatchDraft {
        selected: selected.map(|row| row.source),
        sheet: Some(sheet),
        ..Default::default()
    };
    if let Some(row) = selected {
        draft.load_settings(row.settings);
    }
    app.session.ui.afm_batch_task = Some(draft);
    Ok(())
}

pub(super) fn render(app: &mut PlotiumApp, ctx: &Context) {
    if app.session.ui.afm_batch_task.is_none() {
        return;
    }
    let mut open = true;
    egui::Window::new("Batch Hertz Fit")
        .id(egui::Id::new("afm_batch_hertz"))
        .open(&mut open)
        .default_width(690.0)
        .default_height(625.0)
        .vscroll(true)
        .show(ctx, |ui| body(app, ui));
    if !open {
        app.session.ui.afm_batch_task = None;
    }
}

fn body(app: &mut PlotiumApp, ui: &mut Ui) {
    let Some(task) = &app.session.ui.afm_batch_task else {
        return;
    };
    let batch = match task.sheet.map(|id| app.afm_hertz_batch(id)).transpose() {
        Ok(batch) => batch,
        Err(error) => {
            ui.label(error);
            return;
        }
    };
    let selected = task.selected;
    let mut selection = None;
    ui.label(if batch.is_some() {
        "Select a result to inspect or adjust its fit."
    } else {
        "Select a representative curve and preview the settings before calculating the batch."
    });
    egui::ScrollArea::vertical()
        .id_salt("hertz_batch_rows")
        .max_height(155.0)
        .show(ui, |ui| {
            if let Some(batch) = &batch {
                egui::Grid::new("afm_hertz_batch_results")
                    .striped(true)
                    .show(ui, |ui| {
                        for label in ["Source", "Status", "E (MPa)", "E* (MPa)", "Points"] {
                            ui.strong(label);
                        }
                        ui.end_row();
                        for row in &batch.rows {
                            if ui
                                .selectable_label(selected == Some(row.source), &row.name)
                                .clicked()
                            {
                                selection = Some(row.source);
                            }
                            ui.label(row.status()).on_hover_text(&row.reason);
                            ui.label(modulus(row.young_modulus()));
                            ui.label(modulus(row.fit.as_ref().map(|fit| fit.reduced_modulus_mpa)));
                            ui.label(
                                row.fit
                                    .as_ref()
                                    .map_or_else(|| "—".into(), |fit| fit.rows.len().to_string()),
                            );
                            ui.end_row();
                        }
                    });
            } else {
                ui.horizontal_wrapped(|ui| {
                    for &source in &task.sources {
                        let name = app.afm_batch_source(source).map_or_else(
                            || source.to_string(),
                            |afm| afm.acquisition_identity.source_label.clone(),
                        );
                        if ui
                            .selectable_label(selected == Some(source), name)
                            .clicked()
                        {
                            selection = Some(source);
                        }
                    }
                });
            }
        });
    let Some(task) = &mut app.session.ui.afm_batch_task else {
        return;
    };
    if let Some(source) = selection.filter(|&source| task.selected != Some(source)) {
        task.selected = Some(source);
        task.preview = None;
        task.error = None;
        if let Some(row) = batch
            .as_ref()
            .and_then(|batch| batch.rows.iter().find(|row| row.source == source))
        {
            task.load_settings(row.settings);
        }
    }
    let saved = batch.as_ref().and_then(|batch| {
        batch
            .rows
            .iter()
            .find(|row| Some(row.source) == task.selected)
    });
    ui.separator();
    ui.weak("Approach / Extend · Linearized spherical Hertz");
    settings_ui(ui, task);
    ui.horizontal_wrapped(|ui| {
        command(app, ui, Fit::PreviewHertzBatch, false);
        if batch.is_some() {
            command(app, ui, Fit::RefitHertzBatch, true);
        } else {
            command(app, ui, Fit::RunHertzBatch, true);
        }
    });
    let Some(task) = &app.session.ui.afm_batch_task else {
        return;
    };
    if let Some(error) = &task.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if let Some(source) = task.selected {
        let candidate = task
            .preview
            .as_ref()
            .filter(|row| Some(row.settings) == task.settings().ok());
        let current = candidate.or(saved);
        let fit_by_z = task.fit_by_z;
        ui.small(if fit_by_z {
            "Drag on the curve to set the fit Z interval."
        } else {
            "Drag on the curve to set the baseline Z interval."
        });
        if let Some(bounds) = show_curve(app, ui, source, current, candidate.is_some())
            && let Some(task) = &mut app.session.ui.afm_batch_task
        {
            let values = bounds.map(|bound| bound.to_string());
            if fit_by_z {
                task.fit_bounds = values;
            } else {
                task.baseline = values;
            }
            task.error = None;
        }
    }
    if batch.is_some() {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            command(app, ui, Fit::ExportHertzBatchCsv, false);
            command(app, ui, Fit::ExportHertzBatchSvg, false);
        });
    }
}

fn settings_ui(ui: &mut Ui, task: &mut AfmBatchDraft) {
    egui::Grid::new("afm_batch_settings").show(ui, |ui| {
        ui.label("Baseline relative Z (nm)");
        field(ui, &mut task.baseline[0], "Min");
        field(ui, &mut task.baseline[1], "Max");
        ui.end_row();

        let window_label = |by_z| {
            if by_z {
                "Fit relative Z (nm)"
            } else {
                "Fit force (%)"
            }
        };
        egui::ComboBox::from_id_salt("afm_batch_fit_window")
            .selected_text(window_label(task.fit_by_z))
            .show_ui(ui, |ui| {
                let before = task.fit_by_z;
                for by_z in [false, true] {
                    ui.selectable_value(&mut task.fit_by_z, by_z, window_label(by_z));
                }
                if task.fit_by_z != before {
                    task.fit_bounds = Default::default();
                }
            });
        field(ui, &mut task.fit_bounds[0], "Min");
        field(ui, &mut task.fit_bounds[1], "Max");
        ui.end_row();
        for (label, value) in [
            ("Probe radius (nm)", &mut task.radius),
            ("Sample Poisson ratio", &mut task.poisson),
        ] {
            ui.label(label);
            field(ui, value, "From file");
            ui.end_row();
        }
        ui.label("Minimum force reference");
        let label = |reference| match reference {
            AfmHertzReference::Zero => "Corrected zero",
            AfmHertzReference::Automatic => "Automatic",
            AfmHertzReference::Manual => "Manual (nN)",
        };
        egui::ComboBox::from_id_salt("afm_batch_force_reference")
            .selected_text(label(task.reference))
            .show_ui(ui, |ui| {
                for reference in [
                    AfmHertzReference::Zero,
                    AfmHertzReference::Automatic,
                    AfmHertzReference::Manual,
                ] {
                    ui.selectable_value(&mut task.reference, reference, label(reference));
                }
            });
        if task.reference == AfmHertzReference::Manual {
            field(ui, &mut task.reference_nn, "Force");
        }
        ui.end_row();
    });
}

fn field(ui: &mut Ui, value: &mut String, hint: &str) {
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(80.0)
            .hint_text(hint),
    );
}

fn modulus(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), preview::value)
}

fn show_curve(
    app: &PlotiumApp,
    ui: &mut Ui,
    source: DatasetId,
    row: Option<&AfmBatchRow>,
    candidate: bool,
) -> Option<[f64; 2]> {
    let fit = row.and_then(|row| row.fit.as_ref());
    if let Some(row) = row {
        ui.strong(if candidate { "Preview" } else { "Saved fit" });
        if !row.reason.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, &row.reason);
        }
        if let Some(fit) = fit {
            ui.label(format!(
                "E {} MPa (rigid tip) · E* {} MPa · {} fitted points",
                modulus(row.young_modulus()),
                modulus(Some(fit.reduced_modulus_mpa)),
                fit.rows.len()
            ));
            if let Some([low, high]) = fit.force_bounds_nn {
                ui.small(format!(
                    "Corrected force window {:.4}–{:.4} nN · reference {:.4} nN",
                    low, high, fit.reference_nn
                ));
            }
            if let Some(zero) = fit.extrapolated_zero_z_nm {
                ui.small(format!("Fitted extrapolated zero {:.3} nm", zero));
            }
        }
    }
    match app.afm_batch_points(source) {
        Ok(points) => {
            if let Some(figure) = afm_batch_figure("Approach force", &points, fit) {
                if fit.is_some() {
                    ui.small(
                        "Blue · samples used    Green · Hertz fit    Orange · extrapolated zero",
                    );
                }
                return preview::batch(
                    ui,
                    &figure,
                    row.map(|row| row.settings.baseline_nm),
                    fit.and_then(|fit| fit.extrapolated_zero_z_nm),
                );
            }
        }
        Err(error) => {
            ui.label(error);
        }
    }
    None
}

fn export_csv(app: &mut PlotiumApp, sheet: DatasetId) -> Result<(), String> {
    use plotium_core::data_export::{
        DataExportContent, DataExportRequest, DataExportSnapshot, IntensityChannel, TableShape,
    };
    let dataset = app
        .doc
        .dataset_by_id(sheet)
        .ok_or("Open the batch result sheet.")?;
    let snapshot = DataExportSnapshot::capture(
        dataset,
        DataExportRequest {
            content: DataExportContent::TypedTable,
            channel: IntensityChannel::Real,
            shape: TableShape::Matrix,
        },
    )
    .map_err(|error| error.to_string())?;
    let Some(path) = rfd::FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name("hertz-results.csv")
        .save_file()
    else {
        return Ok(());
    };
    let csv = snapshot
        .to_text(plotium_core::delimited::Delimiter::Comma)
        .map_err(|error| error.to_string())?;
    std::fs::write(&path, csv)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    app.session.status = format!("Exported Hertz results to {}", path.display());
    Ok(())
}

fn export_svg(app: &mut PlotiumApp, sheet: DatasetId) -> Result<(), String> {
    let batch = app.afm_hertz_batch(sheet)?;
    let figures = batch
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            row.fit.as_ref().map(|fit| {
                let points = app.afm_batch_points(row.source)?;
                let figure = afm_batch_figure(&row.name, &points, Some(fit))
                    .ok_or("Could not render the selected samples.")?;
                Ok::<_, String>((
                    format!("hertz-{:03}.svg", index + 1),
                    plotium_render::svg::export(&figure),
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if figures.is_empty() {
        return Err("Calculate at least one fitted curve before exporting SVGs.".into());
    }
    let Some(folder) = rfd::FileDialog::new()
        .set_title("Export Hertz fitted curves")
        .pick_folder()
    else {
        return Ok(());
    };
    let mut output = folder.join("Hertz fits");
    let mut suffix = 2;
    loop {
        match std::fs::create_dir(&output) {
            Ok(()) => break,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                output = folder.join(format!("Hertz fits {suffix}"));
                suffix += 1;
            }
            Err(error) => return Err(format!("Could not create {}: {error}", output.display())),
        }
    }
    for (name, svg) in &figures {
        let path = output.join(name);
        std::fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(svg.as_bytes()))
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    }
    app.session.status = format!(
        "Exported {} fitted curves to {}",
        figures.len(),
        output.display()
    );
    Ok(())
}
