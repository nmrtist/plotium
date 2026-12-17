use super::afm_hertz::{hertz_calibration, hertz_points};
use super::{
    Dataset, DatasetId, DatasetLineage, DerivationKind, PlotiumApp, TableDataset, TypedTableState,
};
use crate::actions::Action;
use plotium_analysis::afm_hertz::{
    HertzMethod, HertzOptions, HertzReference, HertzResult, HertzWindow, fit_hertz_with_options,
    hertz_window_sensitive, rigid_tip_young_modulus,
};
use plotium_data::{
    CodecRegistry, ColumnChunk, ColumnSchema, ColumnValues, LogicalType, RevisionReason,
    SnapshotBuilder, TableRevision,
};
use serde::{Deserialize, Serialize};

const OPERATION: &str = "plotium.afm.hertz-batch.v1";
const PARAMETER: &str = "fits";

#[derive(Clone, Default)]
pub struct AfmBatchDraft {
    pub sources: Vec<DatasetId>,
    pub selected: Option<DatasetId>,
    pub sheet: Option<DatasetId>,
    pub baseline: [String; 2],
    pub fit_bounds: [String; 2],
    pub fit_by_z: bool,
    pub reference: super::AfmHertzReference,
    pub reference_nn: String,
    pub radius: String,
    pub poisson: String,
    pub preview: Option<AfmBatchRow>,
    pub error: Option<String>,
}

impl AfmBatchDraft {
    pub fn settings(&self) -> Result<AfmBatchSettings, &'static str> {
        let number = |value: &str| value.trim().parse::<f64>().ok();
        let optional = |value: &str| {
            if value.trim().is_empty() {
                Some(None)
            } else {
                number(value).map(Some)
            }
        };
        let fit_bounds = [
            number(&self.fit_bounds[0]).ok_or("Enter both fit limits.")?,
            number(&self.fit_bounds[1]).ok_or("Enter both fit limits.")?,
        ];
        let settings = AfmBatchSettings {
            baseline_nm: [
                number(&self.baseline[0]).ok_or("Enter both baseline limits.")?,
                number(&self.baseline[1]).ok_or("Enter both baseline limits.")?,
            ],
            window: if self.fit_by_z {
                HertzWindow::RelativeZ(fit_bounds)
            } else {
                HertzWindow::ForcePercent(fit_bounds)
            },
            reference: match self.reference {
                super::AfmHertzReference::Zero => HertzReference::Zero,
                super::AfmHertzReference::Automatic => HertzReference::Automatic,
                super::AfmHertzReference::Manual => HertzReference::Manual(
                    number(&self.reference_nn).ok_or("Enter the reference force.")?,
                ),
            },
            radius_override_nm: optional(&self.radius).ok_or("Enter a valid probe radius.")?,
            poisson_override: optional(&self.poisson)
                .ok_or("Enter a valid sample Poisson ratio.")?,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn load_settings(&mut self, settings: AfmBatchSettings) {
        self.baseline = settings.baseline_nm.map(|value| value.to_string());
        self.fit_by_z = matches!(settings.window, HertzWindow::RelativeZ(_));
        self.fit_bounds = settings.fit_bounds().map(|value| value.to_string());
        (self.reference, self.reference_nn) = match settings.reference {
            HertzReference::Zero => (super::AfmHertzReference::Zero, String::new()),
            HertzReference::Automatic => (super::AfmHertzReference::Automatic, String::new()),
            HertzReference::Manual(value) => (super::AfmHertzReference::Manual, value.to_string()),
        };
        self.radius = settings
            .radius_override_nm
            .map_or_else(String::new, |value| value.to_string());
        self.poisson = settings
            .poisson_override
            .map_or_else(String::new, |value| value.to_string());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AfmBatchSettings {
    pub baseline_nm: [f64; 2],
    pub window: HertzWindow,
    pub reference: HertzReference,
    pub radius_override_nm: Option<f64>,
    pub poisson_override: Option<f64>,
}

impl AfmBatchSettings {
    fn fit_bounds(self) -> [f64; 2] {
        match self.window {
            HertzWindow::RelativeZ(bounds)
            | HertzWindow::ForcePercent(bounds)
            | HertzWindow::ForceNn(bounds) => bounds,
        }
    }

    pub fn validate(self) -> Result<(), &'static str> {
        let [low, high] = self.baseline_nm;
        if !low.is_finite() || !high.is_finite() || low >= high {
            return Err("Enter increasing baseline limits in nm.");
        }
        let [low, high] = self.fit_bounds();
        if !low.is_finite() || !high.is_finite() || low >= high {
            return Err("Enter increasing limits for the fit window.");
        }
        match self.window {
            HertzWindow::ForcePercent(_) if low < 0.0 || high > 100.0 => {
                return Err("Enter force limits between 0 and 100%.");
            }
            HertzWindow::RelativeZ(_) if high >= self.baseline_nm[0] => {
                return Err("Select a fit window below the baseline interval in relative Z.");
            }
            HertzWindow::ForceNn(_) => return Err("Use a force percentage or relative Z window."),
            _ => {}
        }
        if let HertzReference::Manual(value) = self.reference
            && !value.is_finite()
        {
            return Err("Enter a finite reference force.");
        }
        if self
            .radius_override_nm
            .is_some_and(|radius| !radius.is_finite() || radius <= 0.0)
        {
            return Err("Enter a finite, positive probe radius.");
        }
        if self
            .poisson_override
            .is_some_and(|ratio| !(ratio > -1.0 && ratio <= 0.5))
        {
            return Err("Enter a Poisson ratio greater than −1 and at most 0.5.");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AfmBatchRow {
    pub source: DatasetId,
    pub name: String,
    pub settings: AfmBatchSettings,
    pub poisson: Option<f64>,
    pub fit: Option<HertzResult>,
    pub reason: String,
}

impl AfmBatchRow {
    pub fn status(&self) -> &'static str {
        match (&self.fit, self.reason.is_empty()) {
            (None, _) => "Failed",
            (Some(_), false) => "Review",
            (Some(_), true) => "Candidate",
        }
    }

    pub fn young_modulus(&self) -> Option<f64> {
        let ratio = self.poisson?;
        rigid_tip_young_modulus(self.fit.as_ref()?.reduced_modulus_mpa, ratio)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AfmHertzBatch {
    pub rows: Vec<AfmBatchRow>,
}

impl PlotiumApp {
    pub fn afm_batch_source(&self, source: DatasetId) -> Option<&super::AfmDataset> {
        let afm = self.doc.dataset_by_id(source)?.as_afm()?;
        let set = afm.data.forces.as_ref()?;
        (set.grid_width == 1
            && set.grid_height == 1
            && std::path::Path::new(&afm.data.source)
                .extension()?
                .eq_ignore_ascii_case("spm"))
        .then_some(afm)
    }

    pub fn afm_batch_points(&self, source: DatasetId) -> Result<Vec<[f64; 2]>, String> {
        let afm = self
            .afm_batch_source(source)
            .ok_or("Open the source single-point SPM.")?;
        hertz_calibration(afm)?;
        Ok(hertz_points(afm)?)
    }

    pub fn preview_afm_batch(&self, source: DatasetId, settings: AfmBatchSettings) -> AfmBatchRow {
        let name = self.afm_batch_source(source).map_or_else(
            || source.to_string(),
            |dataset| dataset.acquisition_identity.source_label.clone(),
        );
        let mut row = AfmBatchRow {
            source,
            name,
            settings,
            poisson: None,
            fit: None,
            reason: String::new(),
        };
        let outcome = (|| {
            settings.validate()?;
            let afm = self
                .afm_batch_source(source)
                .ok_or("Open the source single-point SPM.")?;
            let spring = hertz_calibration(afm)?;
            let forces = afm.data.forces.as_ref().ok_or("No AFM force curve.")?;
            row.poisson = settings.poisson_override.or(forces.sample_poisson_ratio);
            let radius = settings
                .radius_override_nm
                .or(forces.tip_radius_nm)
                .ok_or("Enter a probe radius or use a file that supplies one.")?;
            let points = hertz_points(afm)?;
            let options = HertzOptions {
                spring_constant_n_per_m: spring,
                radius_nm: radius,
                baseline_z_nm: settings.baseline_nm,
                method: HertzMethod::Linearized,
                window: settings.window,
                reference: settings.reference,
            };
            let fit =
                fit_hertz_with_options(&points, options).map_err(|error| error.to_string())?;
            let mut reasons = Vec::new();
            if fit
                .sample_indices
                .windows(2)
                .any(|pair| pair[1] - pair[0] > 1)
            {
                reasons.push("Check the separated sample segments in the fit.");
            }
            if fit
                .extrapolated_zero_z_nm
                .is_some_and(|zero| zero >= settings.baseline_nm[0])
            {
                reasons.push("Check the baseline interval and fitted extrapolated zero.");
            }
            if row.poisson.is_none() {
                reasons.push("Enter the sample Poisson ratio to obtain Young’s modulus.");
            }
            if fit.max_indentation_over_radius >= 0.1 {
                reasons.push("Check whether indentation is shallow relative to the tip radius.");
            }
            if hertz_window_sensitive(&points, &fit) {
                reasons.push("Check the fit window. Slightly moving a limit changes the modulus by over 20% or prevents a fit.");
            }
            row.reason = reasons.join(" ");
            Ok::<_, String>(fit)
        })();
        match outcome {
            Ok(fit) => row.fit = Some(fit),
            Err(reason) => row.reason = reason,
        }
        row
    }

    pub fn is_afm_hertz_batch(&self, id: DatasetId) -> bool {
        self.doc
            .dataset_by_id(id)
            .and_then(Dataset::as_table)
            .is_some_and(TableDataset::is_afm_hertz_batch)
    }

    pub fn afm_hertz_batch(&self, id: DatasetId) -> Result<AfmHertzBatch, String> {
        let table = self
            .doc
            .dataset_by_id(id)
            .and_then(Dataset::as_table)
            .ok_or("Select an AFM batch result sheet.")?;
        let value = table
            .typed_state
            .envelope
            .revision
            .operation
            .parameters
            .get(PARAMETER)
            .filter(|_| table.typed_state.envelope.revision.operation.name == OPERATION)
            .ok_or("Select an AFM batch result sheet.")?;
        serde_json::from_value(value.clone())
            .map_err(|error| format!("Could not read the AFM batch results: {error}"))
    }

    pub fn run_afm_batch(
        &mut self,
        sources: &[DatasetId],
        settings: AfmBatchSettings,
    ) -> Result<DatasetId, String> {
        settings.validate()?;
        if sources.is_empty() {
            return Err("Select at least one single-point SPM.".into());
        }
        let mut seen = std::collections::HashSet::new();
        let batch = AfmHertzBatch {
            rows: sources
                .iter()
                .copied()
                .filter(|source| seen.insert(*source))
                .map(|source| self.preview_afm_batch(source, settings))
                .collect(),
        };
        let mut state = TypedTableState::materialized(batch.columns(), Vec::new(), OPERATION)
            .map_err(|error| error.to_string())?;
        state.envelope.revision.operation.parameters = batch.parameters()?;
        let mut table = TableDataset::from_typed(state);
        table.name = Some("Batch Hertz Fit".into());
        table.lineage = Some(DatasetLineage::new(
            DerivationKind::AfmHertzFitTable,
            batch.rows.iter().map(|row| row.source),
        ));
        let size = table.board_rect_pt();
        table.board_pos = super::next_board_frame_pos(self, [size.width, size.height]);
        let id = table.resource_id;
        self.try_execute_action(Action::CreateTableData {
            dataset: Box::new(Dataset::Table(Box::new(table))),
        })
        .map_err(|error| error.to_string())?;
        Ok(id)
    }

    pub fn refit_afm_batch_row(
        &mut self,
        id: DatasetId,
        source: DatasetId,
        settings: AfmBatchSettings,
    ) -> Result<(), String> {
        settings.validate()?;
        let mut batch = self.afm_hertz_batch(id)?;
        let row = batch
            .rows
            .iter_mut()
            .find(|row| row.source == source)
            .ok_or("Select a curve in the batch.")?;
        *row = self.preview_afm_batch(source, settings);
        let table = self
            .doc
            .dataset_by_id(id)
            .and_then(Dataset::as_table)
            .ok_or("Select an AFM batch result sheet.")?;
        let before = table.typed_state.clone();
        let mut after = before.clone();
        let current = &before.envelope.revision;
        let all_rows = table.typed_rows(batch.rows.len(), &[])?;
        let columns = batch
            .columns()
            .into_iter()
            .map(|(_, values)| values)
            .collect::<Vec<_>>();
        let codecs = CodecRegistry::with_arrow_ipc();
        let mut builder = SnapshotBuilder::new(
            current.table_id,
            current.snapshot.schema.clone(),
            after.store.as_ref(),
            &codecs,
        )
        .map_err(|error| error.to_string())?;
        builder
            .push_batch(&all_rows.row_ids, &columns)
            .map_err(|error| error.to_string())?;
        let mut revision = TableRevision::initial(
            builder.finish().map_err(|error| error.to_string())?,
            RevisionReason::Refresh,
            OPERATION,
            env!("CARGO_PKG_VERSION"),
        )
        .map_err(|error| error.to_string())?;
        revision.parents.push(current.id);
        revision.operation.parameters = batch.parameters()?;
        after
            .envelope
            .advance(revision)
            .map_err(|error| error.to_string())?;
        self.try_execute_action(Action::SetTypedTableState {
            dataset: id,
            before: Box::new(before),
            after: Box::new(after),
        })
        .map_err(|error| error.to_string())
    }
}

impl AfmHertzBatch {
    fn parameters(&self) -> Result<std::collections::BTreeMap<String, serde_json::Value>, String> {
        let value = serde_json::to_value(self).map_err(|error| error.to_string())?;
        Ok([(PARAMETER.into(), value)].into())
    }

    fn columns(&self) -> Vec<(ColumnSchema, ColumnChunk)> {
        let text = |name, value: fn(&AfmBatchRow) -> String| {
            (
                ColumnSchema::new(name, LogicalType::Utf8),
                ColumnChunk::all_valid(ColumnValues::Utf8(self.rows.iter().map(value).collect())),
            )
        };
        let number = |name: &str, unit: &str, value: fn(&AfmBatchRow) -> Option<f64>| {
            // The delimited exporter writes the schema name without unit metadata.
            let label = if unit.is_empty() {
                name.to_owned()
            } else {
                format!("{name} ({unit})")
            };
            let mut schema = ColumnSchema::new(label, LogicalType::Float64);
            schema.unit = super::table_native::unit_from_label(unit);
            (
                schema,
                ColumnChunk::optional_f64(self.rows.iter().map(value)),
            )
        };
        vec![
            text("Source", |row| row.name.clone()),
            text("Status", |row| row.status().into()),
            number(
                "Young’s modulus E (rigid tip)",
                "MPa",
                AfmBatchRow::young_modulus,
            ),
            number("Reduced modulus E*", "MPa", |row| {
                Some(row.fit.as_ref()?.reduced_modulus_mpa)
            }),
            number("Samples used", "", |row| {
                Some(row.fit.as_ref()?.sample_indices.len() as f64)
            }),
            text("Reason", |row| row.reason.clone()),
            number("Poisson ratio", "", |row| row.poisson),
            number("Tip radius", "nm", |row| {
                row.fit
                    .as_ref()
                    .map(|fit| fit.options.radius_nm)
                    .or(row.settings.radius_override_nm)
            }),
            number("Spring constant", "N/m", |row| {
                Some(row.fit.as_ref()?.options.spring_constant_n_per_m)
            }),
            number("Baseline min", "nm", |row| {
                Some(row.settings.baseline_nm[0])
            }),
            number("Baseline max", "nm", |row| {
                Some(row.settings.baseline_nm[1])
            }),
            number("Fit force min", "%", |row| match row.settings.window {
                HertzWindow::ForcePercent(bounds) => Some(bounds[0]),
                _ => None,
            }),
            number("Fit force max", "%", |row| match row.settings.window {
                HertzWindow::ForcePercent(bounds) => Some(bounds[1]),
                _ => None,
            }),
            number("Fit relative Z min", "nm", |row| {
                match row.settings.window {
                    HertzWindow::RelativeZ(bounds) => Some(bounds[0]),
                    _ => None,
                }
            }),
            number("Fit relative Z max", "nm", |row| {
                match row.settings.window {
                    HertzWindow::RelativeZ(bounds) => Some(bounds[1]),
                    _ => None,
                }
            }),
            text("Force reference mode", |row| match row.settings.reference {
                HertzReference::Zero => "Corrected zero".into(),
                HertzReference::Automatic => "Automatic".into(),
                HertzReference::Manual(force) => format!("Manual ({force} nN)"),
            }),
            number("Reference force", "nN", |row| {
                Some(row.fit.as_ref()?.reference_nn)
            }),
            number("Fit force threshold min", "nN", |row| {
                Some(row.fit.as_ref()?.force_bounds_nn?[0])
            }),
            number("Fit force threshold max", "nN", |row| {
                Some(row.fit.as_ref()?.force_bounds_nn?[1])
            }),
            number("Fitted extrapolated zero", "nm", |row| {
                row.fit.as_ref()?.extrapolated_zero_z_nm
            }),
            number("Residual RMS", "nN", |row| {
                Some(row.fit.as_ref()?.residual_rms_nn)
            }),
            number("Baseline RMS", "nN", |row| {
                Some(row.fit.as_ref()?.baseline_rms_nn)
            }),
        ]
    }
}

impl TableDataset {
    pub fn is_afm_hertz_batch(&self) -> bool {
        self.typed_state.envelope.revision.operation.name == OPERATION
    }
}

/// The review and image export share this figure, including gaps in selected samples.
pub fn afm_batch_figure(
    name: &str,
    points: &[[f64; 2]],
    fit: Option<&HertzResult>,
) -> Option<plotium_figure::Figure> {
    use plotium_figure::{Axis, Color, Figure, Series, SeriesKind};

    let bounds = |coordinate: usize| {
        let (low, high) = points
            .iter()
            .map(|point| point[coordinate])
            .filter(|x| x.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                (low.min(value), high.max(value))
            });
        if low == high {
            let pad = (low.abs() * 0.01).max(0.01);
            return Some([low - pad, high + pad]);
        }
        (low < high && (high - low).is_finite()).then_some([low, high])
    };
    let [x_min, x_max] = bounds(0)?;
    let [y_min, y_max] = bounds(1)?;
    let mut figure = Figure::new(
        name,
        Axis::new("Relative Z (nm)", x_min, x_max),
        Axis::new("Measured force (nN)", y_min, y_max),
    );
    figure.guide_visibility = plotium_figure::GuideVisibility::Hide;
    for run in points
        .split(|point| !point.iter().all(|value| value.is_finite()))
        .filter(|run| !run.is_empty())
    {
        figure
            .series
            .push(Series::line("Measured force", run.to_vec()).colored(Color::rgb(102, 110, 120)));
    }
    if let Some(fit) = fit {
        let zero = fit.extrapolated_zero_z_nm?;
        if fit.sample_indices.len() != fit.rows.len() {
            return None;
        }
        let mut offset = 0;
        for run in fit
            .sample_indices
            .chunk_by(|a, b| a.checked_add(1) == Some(*b))
        {
            let used = run
                .iter()
                .map(|&index| points.get(index).copied())
                .collect::<Option<Vec<_>>>()?;
            let mut selected = Series::line("Samples used", used).colored(Color::rgb(44, 129, 205));
            selected.width = 3.0;
            if run.len() == 1 {
                selected.kind = SeriesKind::Points;
            }
            figure.series.push(selected);
            let rows = fit.rows.get(offset..offset + run.len())?;
            offset += run.len();
            let prediction = rows
                .iter()
                .map(|row| {
                    [
                        row.z_nm,
                        row.predicted_force_nn
                            + fit.baseline_force_at_contact_nn
                            + fit.baseline_slope_nn_per_nm * (row.z_nm - zero),
                    ]
                })
                .collect();
            let mut predicted =
                Series::line("Hertz fit", prediction).colored(Color::rgb(19, 158, 113));
            predicted.width = 1.3;
            figure.series.push(predicted);
        }
    }
    Some(figure)
}
