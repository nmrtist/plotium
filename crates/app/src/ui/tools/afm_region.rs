use crate::ui::commands::{self, CommandId};
use egui::{Color32, Context, Pos2, Rect, Stroke, TextureHandle, Ui};
use plotium_core::state::{AfmModulusRegion, Dataset, DatasetId, PlotiumApp};
use plotium_figure::ColormapId;
use plotium_io::AfmImageChannel;

fn active_source(app: &PlotiumApp) -> Result<DatasetId, &'static str> {
    app.active_dataset()
        .and_then(|index| app.doc.datasets.get(index))
        .map(Dataset::resource_id)
        .ok_or("Select an AFM dataset with Height and DMTModulus channels.")
}

pub(in crate::ui) fn gate(app: &PlotiumApp, command: CommandId) -> Result<(), &'static str> {
    if command == CommandId::AfmModulusRegion {
        app.afm_modulus_maps(active_source(app)?)?;
        return Ok(());
    }
    let task = app
        .session
        .ui
        .afm_modulus_region
        .as_ref()
        .ok_or("Open Modulus Region first.")?;
    match command {
        CommandId::ClearAfmModulusRegion if !task.vertices.is_empty() => Ok(()),
        CommandId::MeasureAfmModulusRegion => {
            app.afm_modulus_maps(task.source)?;
            if task.vertices.len() < 3 {
                return Err("Place at least three polygon vertices on the Height map.");
            }
            Ok(())
        }
        _ => Err("Place a polygon vertex on the Height map."),
    }
}

pub(in crate::ui) fn run(app: &mut PlotiumApp, command: CommandId) {
    match command {
        CommandId::AfmModulusRegion => {
            if let Ok(source) = active_source(app) {
                app.session.ui.afm_modulus_region = Some(AfmModulusRegion {
                    source,
                    vertices: Vec::new(),
                    result: None,
                    filter: false,
                    error: None,
                });
            }
        }
        CommandId::MeasureAfmModulusRegion => {
            if let Err(error) = app.calculate_afm_modulus_region() {
                app.session.status.clone_from(&error);
                if let Some(task) = &mut app.session.ui.afm_modulus_region {
                    task.result = None;
                    task.error = Some(error);
                }
            }
        }
        CommandId::ClearAfmModulusRegion => {
            if let Some(task) = &mut app.session.ui.afm_modulus_region {
                task.vertices.clear();
                task.result = None;
                task.error = None;
            }
        }
        _ => {}
    }
}

pub(in crate::ui) fn render(app: &mut PlotiumApp, ctx: &Context) {
    if app.session.ui.afm_modulus_region.is_none() {
        return;
    }
    let mut open = true;
    egui::Window::new("Modulus Region")
        .id(egui::Id::new("afm_modulus_region"))
        .open(&mut open)
        .default_width(660.0)
        .vscroll(true)
        .show(ctx, |ui| body(app, ui));
    if !open {
        app.session.ui.afm_modulus_region = None;
        ctx.data_mut(|data| data.remove::<MapTextures>(texture_cache_id()));
    }
}

fn body(app: &mut PlotiumApp, ui: &mut Ui) {
    let Some(task) = &app.session.ui.afm_modulus_region else {
        return;
    };
    let source = task.source;
    let Ok(maps) = app.afm_modulus_maps(source) else {
        ui.label("The source map is unavailable. Select a dataset and reopen Modulus Region.");
        return;
    };
    if let Some(dataset) = app.doc.dataset_by_id(source) {
        ui.strong(&dataset.acquisition_identity().source_label);
    }
    ui.label(
        "Click vertices on Height, then choose Measure Region. The polygon closes automatically.",
    );
    let textures = map_textures(ui.ctx(), source, maps.height, maps.modulus);
    let mut point = None;
    ui.columns(2, |columns| {
        let (height, modulus) = (&textures.height, &textures.modulus);
        columns[0].strong("Height");
        point = map(&mut columns[0], height, maps.height, task, true);
        columns[1].strong("DMTModulus · log color scale");
        map(&mut columns[1], modulus, maps.modulus, task, false);
    });
    if let Some(point) = point
        && let Some(task) = &mut app.session.ui.afm_modulus_region
        && task.vertices.last().is_none_or(|last| *last != point)
    {
        task.vertices.push(point);
        task.result = None;
        task.error = None;
    }
    ui.horizontal_wrapped(|ui| {
        command(app, ui, CommandId::MeasureAfmModulusRegion);
        command(app, ui, CommandId::ClearAfmModulusRegion);
    });
    if let Some(task) = &mut app.session.ui.afm_modulus_region {
        ui.checkbox(&mut task.filter, "Exclude log-IQR outliers");
    }
    let Some(task) = &app.session.ui.afm_modulus_region else {
        return;
    };
    if let Some(error) = &task.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if let Some(result) = &task.result {
        let Ok(maps) = app.afm_modulus_maps(source) else {
            return;
        };
        ui.separator();
        ui.label(format!(
            "{} pixels in region · {} invalid · {} flagged by log-IQR",
            result.pixel_count,
            result.invalid.len(),
            result.outliers.len()
        ));
        if result.upper_code_count > 0 {
            ui.small(format!(
                "{} pixels at the upper integer code. The filter evaluates their calibrated values.",
                result.upper_code_count
            ));
        }
        let after = if task.filter {
            &result.after
        } else {
            &result.before
        };
        if result.before.is_none() {
            ui.label("No valid modulus pixels. Draw another region on Height.");
        } else {
            summary(
                ui,
                &maps.modulus.scale.unit,
                result.before.as_ref(),
                after.as_ref(),
            );
        }
        if !result.invalid.is_empty() || (task.filter && !result.outliers.is_empty()) {
            ui.horizontal(|ui| {
                if !result.invalid.is_empty() {
                    ui.colored_label(INVALID, "Invalid pixels");
                }
                if task.filter && !result.outliers.is_empty() {
                    ui.colored_label(EXCLUDED, "Excluded outliers");
                }
            });
        }
    }
}

fn summary(
    ui: &mut Ui,
    unit: &str,
    before: Option<&plotium_analysis::statistics::DescriptiveStatistics>,
    after: Option<&plotium_analysis::statistics::DescriptiveStatistics>,
) {
    let value = |value| format!("{value:.4e}");
    egui::Grid::new("modulus_region_statistics")
        .striped(true)
        .show(ui, |ui| {
            for heading in ["DMTModulus", "Pixels", "Median", "IQR", "Mean"] {
                ui.strong(heading);
            }
            ui.end_row();
            for (label, result) in [("Before filtering", before), ("After filtering", after)] {
                ui.label(label);
                if let Some(result) = result {
                    ui.label(result.count.to_string());
                    for number in [result.median, result.interquartile_range, result.mean] {
                        ui.label(format!("{} {unit}", value(number)));
                    }
                } else {
                    for _ in 0..4 {
                        ui.label("—");
                    }
                }
                ui.end_row();
            }
        });
}

fn command(app: &mut PlotiumApp, ui: &mut Ui, id: CommandId) {
    let description = commands::describe(app, id);
    if ui
        .add_enabled(description.enabled, egui::Button::new(description.label))
        .on_disabled_hover_text(description.disabled_reason.unwrap_or_default())
        .clicked()
    {
        commands::execute_without_clipboard(id, app, ui.ctx());
    }
}

const INVALID: Color32 = Color32::from_rgb(239, 101, 161);
const EXCLUDED: Color32 = Color32::from_rgb(247, 164, 56);

fn map(
    ui: &mut Ui,
    texture: &TextureHandle,
    image: &AfmImageChannel,
    task: &AfmModulusRegion,
    editable: bool,
) -> Option<[f64; 2]> {
    let aspect = (image.scan_size_x / image.scan_size_y) as f32;
    let height = (ui.available_width() / aspect).min(290.0);
    let width = (height * aspect).min(ui.available_width());
    let sense = if editable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let painter = ui.painter().with_clip_rect(rect);
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let project = |[x, y]: [f64; 2]| {
        egui::pos2(
            rect.left() + x as f32 * rect.width(),
            rect.bottom() - y as f32 * rect.height(),
        )
    };
    if let Some(result) = &task.result {
        let cell_w = 1.0 / image.width as f64;
        let cell_h = 1.0 / image.height as f64;
        for (pixels, color) in [
            (result.invalid.as_slice(), INVALID),
            (
                if task.filter {
                    &result.outliers[..]
                } else {
                    &[]
                },
                EXCLUDED,
            ),
        ] {
            for &index in pixels {
                let x = (index % image.width) as f64 * cell_w;
                let y = (index / image.width) as f64 * cell_h;
                painter.rect_filled(
                    Rect::from_two_pos(project([x, y]), project([x + cell_w, y + cell_h])),
                    0.0,
                    color,
                );
            }
        }
    }
    let mut points: Vec<_> = task.vertices.iter().copied().map(project).collect();
    for &point in &points {
        painter.circle_filled(point, 3.0, Color32::WHITE);
    }
    if points.len() > 1 {
        if points.len() >= 3 {
            points.push(points[0]);
        }
        painter.add(egui::Shape::line(
            points.clone(),
            Stroke::new(3.0_f32, Color32::BLACK),
        ));
        painter.add(egui::Shape::line(
            points,
            Stroke::new(1.4_f32, Color32::WHITE),
        ));
    }
    if response.clicked() {
        let p = response.interact_pointer_pos()?;
        return Some([
            f64::from(((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0)),
            f64::from(((rect.bottom() - p.y) / rect.height()).clamp(0.0, 1.0)),
        ]);
    }
    None
}

#[derive(Clone)]
struct MapTextures {
    source: DatasetId,
    height: TextureHandle,
    modulus: TextureHandle,
}

fn texture_cache_id() -> egui::Id {
    egui::Id::new("afm_modulus_map_textures")
}

fn map_textures(
    ctx: &Context,
    source: DatasetId,
    height: &AfmImageChannel,
    modulus: &AfmImageChannel,
) -> MapTextures {
    let id = texture_cache_id();
    if let Some(textures) = ctx.data(|data| data.get_temp::<MapTextures>(id))
        && textures.source == source
    {
        return textures;
    }
    let textures = MapTextures {
        source,
        height: texture(ctx, height, false),
        modulus: texture(ctx, modulus, true),
    };
    ctx.data_mut(|data| data.insert_temp(id, textures.clone()));
    textures
}

fn texture(ctx: &Context, image: &AfmImageChannel, log: bool) -> TextureHandle {
    let value = |code| {
        let value = image.scale.apply(code);
        if log { value.ln() } else { value }
    };
    let (lo, hi) = image
        .raw
        .iter()
        .copied()
        .map(value)
        .filter(|value| value.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), value| {
            (lo.min(value), hi.max(value))
        });
    let limit = ctx.input(|input| input.max_texture_side).max(1);
    let [width, height] = [image.width.min(limit), image.height.min(limit)];
    let mut pixels = Vec::with_capacity(width * height);
    for row in (0..height).rev() {
        for column in 0..width {
            let index = (row * image.height / height) * image.width + column * image.width / width;
            let value = value(image.raw[index]);
            let color = if value.is_finite() {
                let fraction = if lo == hi {
                    0.5
                } else {
                    (value - lo) / (hi - lo)
                };
                let c = ColormapId::Viridis.sample(fraction as f32);
                Color32::from_rgb(c.r, c.g, c.b)
            } else {
                Color32::from_gray(40)
            };
            pixels.push(color);
        }
    }
    ctx.load_texture(
        &image.name,
        egui::ColorImage::new([width, height], pixels),
        egui::TextureOptions::NEAREST,
    )
}
