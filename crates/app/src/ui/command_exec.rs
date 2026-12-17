//! Execution half of the shared command layer. Keeping dispatch separate from
//! descriptions makes the live catalog easy to inspect and keeps source files
//! within the repository size limit.

use plotium_core::state::{
    CanvasDocument, CommandPaletteState, LineShapeKind, ObjectFrame, PanelLayout, PlotiumApp,
    ProjectTransition, Tool, ToolGroup,
};

use super::clipboard_table::ClipboardTablePaste;
use super::commands::{self, CommandId};

pub fn execute(
    id: CommandId,
    app: &mut PlotiumApp,
    clipboard: &mut ClipboardTablePaste,
    ctx: &egui::Context,
) {
    execute_inner(id, app, Some(clipboard), ctx);
}

pub fn execute_without_clipboard(id: CommandId, app: &mut PlotiumApp, ctx: &egui::Context) {
    execute_inner(id, app, None, ctx);
}

fn execute_inner(
    id: CommandId,
    app: &mut PlotiumApp,
    clipboard: Option<&mut ClipboardTablePaste>,
    ctx: &egui::Context,
) {
    super::phase_context::reconcile(app, ctx);
    if matches!(id, CommandId::AfmFit(_)) {
        super::tools::sync_hertz_target(app);
    }
    if matches!(id, CommandId::Undo | CommandId::Redo) {
        // Commit any debounced wheel zoom before the enabled gate, so the
        // pending zoom becomes the next undoable step and history is ordered
        // the same from every dispatch surface (keyboard, menus, the macOS
        // menu bar, the palette and the Ribbon).
        let now = ctx.input(|input| input.time);
        app.finish_pending_wheel_zoom(now, true);
        app.finish_pending_wheel_property(now, true);
    }
    if !commands::describe(app, id).enabled {
        return;
    }
    super::result_follow::pause_for_command(app, id);
    app.cancel_import_open_intent();
    match id {
        CommandId::FollowResults
        | CommandId::PauseResultFollow
        | CommandId::StopResultFollow
        | CommandId::ViewLatestResults => super::result_follow::execute(app, ctx, id),
        CommandId::DismissPausedResults | CommandId::DisablePausedResultReminders => {
            super::paused_results_notice::execute(app, ctx, id)
        }
        CommandId::NewProject => {
            app.request_project_transition(ProjectTransition::New);
        }
        CommandId::OpenProject => super::file_dialogs::open_project(app),
        CommandId::CloseProject => {
            app.request_project_transition(ProjectTransition::Close);
        }
        CommandId::OpenFile => super::file_dialogs::open_file(app),
        CommandId::OpenFolder => super::file_dialogs::open_folder(app),
        CommandId::CancelNmrVolumePhase => super::nmr_volume::cancel_phase(app, ctx),
        CommandId::Peak3DExport
        | CommandId::Peak3DDelete
        | CommandId::Peak3DLocate
        | CommandId::Peak3DPrevious
        | CommandId::Peak3DNext => super::peaks3d::command(app, ctx, id),
        CommandId::ImportProtein => super::tools::protein::import(app, ctx),
        CommandId::ProteinAssignments => super::tools::protein::open(app),
        CommandId::ApplyNmrVolumePhase => super::nmr_volume::apply_phase(app, ctx),
        CommandId::PreviousNmrPlane | CommandId::NextNmrPlane => {
            super::nmr_volume::step(app, id == CommandId::NextNmrPlane);
        }
        CommandId::ImportNmrSampling => super::file_dialogs::nmr_sampling::open(app),
        CommandId::AgentConnections => {
            app.open_settings();
            if let Some(dialog) = app.session.ui.settings_dialog.as_mut() {
                dialog.category = plotium_core::state::SettingsCategory::AgentConnections;
            }
        }
        CommandId::RunBatchWorkflow => super::batch_workflow::AutomationUi::request_open(ctx),
        CommandId::RunScientificScript => {
            super::batch_workflow::AutomationUi::request_run_script(ctx)
        }
        CommandId::OpenRecent(index) => {
            if let Some(path) = app.session.recent_files.get(index).cloned() {
                super::file_dialogs::open_recent_path(app, &path);
            }
        }
        CommandId::ClearRecentFiles => app.clear_recent_files(),
        CommandId::HelpManual => {
            ctx.open_url(egui::OpenUrl::new_tab(commands::MANUAL_URL));
        }
        CommandId::ImportTable => super::file_dialogs::import_delimited_table(app),
        CommandId::ImportResults => super::import_feedback::open_results(app, ctx, None),
        CommandId::EditDatasetMetadata(dataset) => super::dataset_editor::open(app, ctx, dataset),
        CommandId::LocateDatasetPlot(dataset) => {
            if let Some(dataset) = dataset.or_else(|| {
                app.active_dataset()
                    .and_then(|i| app.doc.datasets.get(i))
                    .map(|d| d.resource_id())
            }) {
                app.session.primary_sidebar_visible = true;
                app.session.view = plotium_core::state::PrimaryView::Data;
                super::data_navigation::locate_dataset(app, ctx, dataset);
            }
        }
        CommandId::GoToDatasetPlot(target) => super::data_navigation::navigate(app, ctx, target),
        CommandId::RevealDatasetPlot(target) => super::data_navigation::reveal(app, ctx, target),
        CommandId::ViewImportBatch(batch) => super::import_feedback::view_batch(app, ctx, batch),
        CommandId::RetryImportBatch(batch) => {
            if let Some(retry) = app.retry_failed_import(batch) {
                super::import_feedback::open_results(app, ctx, Some(retry));
            }
        }
        CommandId::RecomputeScientificTask(activity) => {
            super::scientific_task_feedback::recompute(app, activity);
        }
        CommandId::ImportImage => super::file_dialogs::import_images(app),
        CommandId::ImportImageFirstFrame => {
            super::file_dialogs::image_import::import_images_first_frame(app)
        }
        CommandId::ImportImageWithoutMetadata => {
            super::file_dialogs::image_import::import_images_without_metadata(app)
        }
        CommandId::ImportTiffPages => super::file_dialogs::image_import::import_tiff_pages(app),
        CommandId::PasteImage => super::file_dialogs::image_import::paste_clipboard_image(app),
        CommandId::CancelDataImport => app.cancel_data_imports(),
        CommandId::CancelImageImport => super::file_dialogs::image_import::cancel_all(app),
        CommandId::ReplaceImage => super::file_dialogs::image_import::replace_selected_image(app),
        CommandId::PasteTable => {
            if let Some(clipboard) = clipboard {
                clipboard.request(app, ctx);
            }
        }
        CommandId::SaveProject => app.request_save_project(),
        CommandId::NewTable => {
            let before = app.doc.datasets.len();
            app.new_table_dataset();
            if app.doc.datasets.len() > before
                && let Some(table) = app.doc.datasets.last()
            {
                super::data_sheet::request_first_cell(ctx, table.resource_id());
            }
        }
        CommandId::ExportData => {
            if let Some(dataset) = app.active_dataset() {
                app.open_data_export(dataset);
            }
        }
        CommandId::NewCanvas(index) => {
            if let Some(template) = plotium_core::templates::CanvasTemplate::all().get(index) {
                app.new_canvas_from_template(template);
            }
        }
        CommandId::Export(format) => app.request_export(format),
        CommandId::CopyFigure => super::clipboard_figure::copy_figure_to_clipboard(app, ctx),
        #[cfg(target_os = "macos")]
        CommandId::CloseWindow => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        CommandId::Quit => {
            #[cfg(target_os = "macos")]
            super::native_lifecycle::show_window(ctx);
            if app.session.ui.project_transition.is_none() {
                app.request_project_transition(ProjectTransition::Quit);
            }
        }
        CommandId::Undo => app.undo(),
        CommandId::Redo => app.redo(),
        CommandId::SelectAll => select_all_in_scope(app),
        CommandId::DeselectAll => deselect_all_in_scope(app),
        CommandId::Group => app.group_selected(),
        CommandId::Ungroup => app.ungroup_selected(),
        CommandId::CreatePanel
        | CommandId::ComposePanel
        | CommandId::DissolvePanel
        | CommandId::DeletePanel
        | CommandId::DuplicatePanel
        | CommandId::MergePanels
        | CommandId::StackPanelsSharedX
        | CommandId::SplitPanel
        | CommandId::SetPanelLayout(_)
        | CommandId::MoveContentToPanel(_) => execute_panel_command(id, app),
        CommandId::TogglePrimarySidebar => {
            app.session.primary_sidebar_visible = !app.session.primary_sidebar_visible;
        }
        CommandId::ToggleSecondarySidebar => {
            app.session.secondary_sidebar_visible = !app.session.secondary_sidebar_visible;
        }
        CommandId::ToggleBoardSpotlight => super::canvas::toggle_spotlight(app, ctx),
        CommandId::ShowBoardMatches => super::canvas::show_matches(app, ctx),
        CommandId::ZoomToFit | CommandId::ZoomToSelection => {
            use plotium_core::state::{BoardFitTarget, board_fit_bounds, selected_board_fit};
            let target = if id == CommandId::ZoomToFit {
                Ok(BoardFitTarget::AllFrames)
            } else {
                selected_board_fit(app)
            };
            if let Ok(target) = target
                && let Some((_, count)) = board_fit_bounds(app, &target)
            {
                app.session.view = plotium_core::state::PrimaryView::Canvas;
                if app.session.active_canvas.is_none() && !app.doc.canvases.is_empty() {
                    app.activate_canvas(0);
                }
                super::canvas::request_board_fit_target(app, ctx, target);
                app.session.status = if id == CommandId::ZoomToFit {
                    format!(
                        "Fit all {count} board frame{} to view.",
                        if count == 1 { "" } else { "s" }
                    )
                } else {
                    format!(
                        "Fit {count} selected board item{} to view.",
                        if count == 1 { "" } else { "s" }
                    )
                };
            }
        }
        CommandId::ResetPeakHeight => {
            super::canvas::reset_peak_height(app, ctx);
        }
        CommandId::FitPlotY => {
            if super::canvas::fit_plot_viewport(app, ctx, super::canvas::PlotFitAxes::Y) {
                app.session.status = "Fit intensity to the visible window.".into();
            }
        }
        CommandId::FitPlotXY => {
            if super::canvas::fit_plot_viewport(app, ctx, super::canvas::PlotFitAxes::Both) {
                app.session.status = "Fit plot to the full data range.".into();
            }
        }
        CommandId::UiScaleUp => crate::scale::nudge_ui_zoom(app, ctx, 1),
        CommandId::UiScaleDown => crate::scale::nudge_ui_zoom(app, ctx, -1),
        CommandId::UiScaleReset => crate::scale::reset_ui_zoom(app, ctx),
        CommandId::DetachedPreview(canvas) => {
            crate::detached_preview::request_open(app, ctx, canvas)
        }
        CommandId::Present => super::present::toggle_present_mode(app),
        CommandId::ToggleGrid => {
            if let Some(canvas) = app.session.active_canvas {
                app.set_show_grid(canvas, !app.doc.canvases[canvas].layout.show_grid);
            }
        }
        CommandId::ToggleSnap => app.set_snap_enabled(!app.settings.general.snap_enabled),
        CommandId::Preferences => app.open_settings(),
        CommandId::CommandPalette => {
            app.session.ui.command_palette = match app.session.ui.command_palette.take() {
                Some(_) => None,
                None => Some(CommandPaletteState::default()),
            };
        }
        CommandId::CheckUpdates => {
            app.session.updates.check_now();
            app.open_settings();
        }
        CommandId::OperationHistory => super::activity::open_history(app, ctx),
        CommandId::About => app.session.ui.about_open = true,
        CommandId::SaveProcessingTemplate | CommandId::ApplyProcessingTemplate => {
            if let Some(dataset) = app.active_dataset() {
                if id == CommandId::SaveProcessingTemplate {
                    super::processing_templates::open_save_template_dialog(app, dataset);
                } else {
                    super::processing_templates::open_template_browser(app, dataset);
                }
            }
        }
        CommandId::XasSummaryFigure => {
            if let Some(index) = app.active_dataset()
                && let Err(error) = app.create_xas_summary_canvas(index)
            {
                app.session.status = error;
            }
        }
        CommandId::MergeXasScans => {
            app.merge_selected_xas();
        }
        CommandId::Craft => super::tools::open_craft_task_for_active(app),
        CommandId::RunCraft => super::tools::run_craft(app),
        CommandId::CraftComponentTable => super::tools::create_craft_component_table(app),
        CommandId::SpectrumArithmetic => super::arithmetic::open_spectrum_arithmetic_dialog(app),
        CommandId::AlignSpectra => super::align::open_align_spectra_dialog(app),
        CommandId::AlignTraces => super::trace_alignment::open_active_trace_alignment_dialog(app),
        CommandId::StackData => app.stack_selected_data(),
        CommandId::DeleteDataset => delete_selected_datasets(app),
        CommandId::ExtractMassSpectrum => {
            app.set_tool(Tool::SelectRegion);
            reveal_group(app, ToolGroup::MassSpectrometry);
        }
        CommandId::SelectRange => app.toggle_tool(Tool::SelectRegion),
        CommandId::ClearRange => app.clear_analysis_selection(),
        CommandId::Regions => toggle_regions(app),
        CommandId::Dosy => {
            if let Some(di) = app.active_dataset() {
                super::tools::dosy::open_task(app, di);
            }
        }
        CommandId::BuildDosy => {
            if let Some(di) = app.active_dataset() {
                app.request_dosy_map(di);
            }
        }
        CommandId::BuildIlt => {
            if let Some(di) = app.active_dataset() {
                app.request_ilt_map(di);
            }
        }
        CommandId::CancelDosy => {
            if let Some(di) = app.active_dataset()
                && let Some((kind, _)) = app
                    .session
                    .compute
                    .dosy_progress(app.doc.datasets[di].resource_id())
            {
                app.cancel_compute(di, kind);
            }
        }
        CommandId::SeriesTable => open_active_region_table(app),
        CommandId::DetectPeaks => detect_peaks(app),
        CommandId::PeakList => reveal_tool_group(app, Tool::Peaks, ToolGroup::Peaks),
        CommandId::LineFit => reveal_tool_group(app, Tool::LineFit, ToolGroup::LineFit),
        CommandId::RunPeakFit => run_peak_fit(app, ctx),
        CommandId::CurveFit => open_curve_fit(app),
        CommandId::FitAfmForce(branch) => super::tools::open_afm_force_fit_task(app, branch),
        CommandId::AfmModulusRegion
        | CommandId::MeasureAfmModulusRegion
        | CommandId::ClearAfmModulusRegion => super::tools::afm_region::run(app, id),
        CommandId::AfmFit(command) => super::tools::run_afm_fit_command(app, command),
        CommandId::RunCurveFit => run_curve_fit(app),
        CommandId::Statistics => open_statistics(app),
        CommandId::ChartType => open_chart_type(app),
        CommandId::FigureTypography => app.session.ui.figure_typography_open = true,
        CommandId::Integrate => app.toggle_tool(Tool::Integrate),
        CommandId::Multiplets => analyze_multiplets(app),
        CommandId::TidyBoard => app.tidy_board(),
        CommandId::CanvasSettings => {
            app.session.ui.canvas_settings = app.session.active_canvas;
        }
        CommandId::SetCanvasSizePreset(preset_id) => {
            if let (Some(ci), Some(preset)) = (
                app.session.active_canvas,
                plotium_core::state::preset_by_id(preset_id),
            ) {
                super::canvas_size::apply_preset(app, ctx, ci, preset);
            }
        }
        CommandId::ArrangeGrid(rows, columns) => {
            app.arrange_active_canvas_grid(rows, columns);
        }
        CommandId::ArrangeGridCustom => super::ribbon::toggle_arrange_grid_popover(app, ctx),
        CommandId::SimplifyInnerAxes => app.simplify_inner_axes(),
        CommandId::SetSpacingMode(mode) => app.set_spacing_mode(mode),
        CommandId::SetGutterPreset(preset) => app.set_gutter_preset(preset),
        CommandId::Align(mode) => app.align_selected(mode),
        CommandId::Distribute(mode) => app.distribute_selected(mode),
        CommandId::ZOrder(mode) => app.z_order_selected(mode),
        CommandId::SaveCanvasStyle => super::canvas_styles::open_save_dialog(app),
        CommandId::ManageCanvasStyles => super::canvas_styles::open_browser(app),
        CommandId::ApplyTheme(id) => {
            if let Some(theme) = plotium_core::theme::Theme::by_id(id) {
                app.apply_theme(&theme);
            }
        }
        // Channels 2 and 4 navigate; they never edit. `reveal_property` opens
        // the home the presentation names and asks the panel to scroll and
        // highlight — the same route a palette hit takes.
        CommandId::PropertyGroup(section) => {
            let now = ctx.input(|input| input.time);
            if let Some(property) = super::properties::discovery::entry_property(
                section,
                super::properties::PRESENTATIONS,
            ) {
                super::command_palette::reveal_property(app, property, now);
                ctx.request_repaint();
            }
        }
        // Channel 3 edits, and does so through the property planner.
        CommandId::StepProperty(step) => super::properties::discovery::step_selection(app, step),
        CommandId::XpsWorkbench(tab) => super::tools::open_xps_workbench(app, tab),
        CommandId::CycleCursor => cycle_cursor(app),
        CommandId::Tool(Tool::Symmetry) => {
            reveal_tool_group(app, Tool::Symmetry, ToolGroup::Nmr2dExperiment);
        }
        CommandId::Tool(Tool::ManualPhase) if super::nmr_volume::active_volume(app) => {
            super::nmr_volume::open_phase(app);
        }
        CommandId::Tool(tool) => app.toggle_tool(tool),
    }
    super::phase_context::reconcile(app, ctx);
}

fn execute_panel_command(id: CommandId, app: &mut PlotiumApp) {
    use plotium_core::actions::Action;

    let Some(ci) = app.session.active_canvas else {
        return;
    };
    let paths = app.session.ui.hierarchical_selection.paths().to_vec();
    let lead = paths.first().copied();
    let selected_panel = lead.and_then(|path| path.panel);
    let selected_contents: Vec<_> = paths.iter().filter_map(|path| path.content).collect();
    let result: Result<(Option<plotium_core::state::PanelId>, Action), String> = match id {
        CommandId::CreatePanel => {
            let page = &app.doc.canvases[ci];
            let frame = next_panel_frame(page);
            app.create_panel_action(ci, "Panel".to_owned(), frame)
                .map(|(panel, action)| (Some(panel), action))
                .map_err(|error| error.to_string())
        }
        CommandId::ComposePanel => app
            .compose_panel_action(ci, "Panel".to_owned(), &selected_contents, 6.0)
            .map(|(panel, action)| (Some(panel), action))
            .map_err(|error| error.to_string()),
        CommandId::DissolvePanel => selected_panel
            .ok_or_else(|| "Select a panel before dissolving it.".to_owned())
            .and_then(|panel| {
                app.dissolve_panel_action(ci, panel)
                    .map(|action| (None, action))
                    .map_err(|error| error.to_string())
            }),
        CommandId::DeletePanel => selected_panel
            .ok_or_else(|| "Select a panel before deleting it.".to_owned())
            .and_then(|panel| {
                app.delete_panel_action(ci, panel)
                    .map(|action| (None, action))
                    .map_err(|error| error.to_string())
            }),
        CommandId::DuplicatePanel => selected_panel
            .ok_or_else(|| "Select a panel before duplicating it.".to_owned())
            .and_then(|panel| {
                app.duplicate_panel_action(ci, panel, [8.0, 8.0])
                    .map(|(new_panel, action)| (Some(new_panel), action))
                    .map_err(|error| error.to_string())
            }),
        CommandId::MergePanels => {
            let panels: Vec<_> = paths
                .iter()
                .filter_map(|path| (path.content.is_none()).then_some(path.panel).flatten())
                .collect();
            let primary = panels
                .first()
                .copied()
                .ok_or_else(|| "Select at least two panels to merge.".to_owned());
            primary.and_then(|primary| {
                app.merge_panels_action(ci, primary, &panels[1..])
                    .map(|action| (Some(primary), action))
                    .map_err(|error| error.to_string())
            })
        }
        CommandId::StackPanelsSharedX => {
            let panels: Vec<_> = paths
                .iter()
                .filter_map(|path| (path.content.is_none()).then_some(path.panel).flatten())
                .collect();
            let primary = panels
                .first()
                .copied()
                .ok_or_else(|| "Select at least two panels to stack.".to_owned());
            primary.and_then(|primary| {
                app.stack_panels_shared_x_action(ci, primary, &panels[1..])
                    .map(|action| (Some(primary), action))
                    .map_err(|error| error.to_string())
            })
        }
        CommandId::SplitPanel => selected_panel
            .ok_or_else(|| "Select content inside a panel before splitting it.".to_owned())
            .and_then(|panel| {
                app.split_panel_action(ci, panel, &selected_contents, "Panel".to_owned())
                    .map(|(new_panel, action)| (Some(new_panel), action))
                    .map_err(|error| error.to_string())
            }),
        CommandId::SetPanelLayout(PanelLayout::SharedXStack) => selected_panel
            .ok_or_else(|| "Select a panel before changing its layout.".to_owned())
            .and_then(|panel| {
                app.set_shared_x_stack_action(ci, panel, true, None)
                    .map(|action| (Some(panel), action))
                    .map_err(|error| error.to_string())
            }),
        CommandId::SetPanelLayout(layout) => selected_panel
            .ok_or_else(|| "Select a panel before changing its layout.".to_owned())
            .and_then(|panel| {
                let current = app.doc.canvases[ci]
                    .panel(panel)
                    .ok_or_else(|| "The selected panel no longer exists.".to_owned())?;
                app.set_panel_layout_action(
                    ci,
                    panel,
                    layout,
                    current.layout_gap,
                    current.layout_padding,
                    current.layout_alignment,
                )
                .map(|action| (Some(panel), action))
                .map_err(|error| error.to_string())
            }),
        CommandId::MoveContentToPanel(target) => app
            .move_contents_to_panel_action(ci, &selected_contents, target, 0)
            .map(|action| (target, action))
            .map_err(|error| error.to_string()),
        _ => return,
    };
    match result {
        Ok((panel, action)) => {
            app.execute_action(action);
            if let Some(panel) = panel {
                app.select_panel(ci, panel);
            } else if matches!(id, CommandId::DeletePanel | CommandId::DissolvePanel) {
                app.session.ui.hierarchical_selection.clear();
            }
        }
        Err(error) => app.session.status = error,
    }
}

/// Why the selected datasets cannot be deleted: the first one still in use.
pub(super) fn dataset_delete_blocker(app: &PlotiumApp) -> Option<String> {
    app.session.ui.data_selection.iter().find_map(|&di| {
        let dataset = app.doc.datasets.get(di)?;
        app.check_dataset_deletable(dataset.resource_id()).err()
    })
}

/// Each dataset is its own undo step, highest index first so the remaining
/// indices stay valid.
fn delete_selected_datasets(app: &mut PlotiumApp) {
    if let Some(reason) = dataset_delete_blocker(app) {
        app.session.status = reason;
        return;
    }
    let mut selected = app.session.ui.data_selection.clone();
    selected.sort_unstable_by(|a, b| b.cmp(a));
    selected.dedup();
    for di in selected {
        app.delete_dataset(di);
    }
}

fn next_panel_frame(page: &CanvasDocument) -> ObjectFrame {
    let [page_width, page_height] = page.size_pt();
    let margin = 12.0;
    let width = (page_width * 0.42)
        .clamp(48.0, 220.0)
        .min(page_width - margin * 2.0);
    let height = (page_height * 0.42)
        .clamp(48.0, 160.0)
        .min(page_height - margin * 2.0);
    let overlaps = |candidate: ObjectFrame| {
        page.panels.iter().any(|panel| {
            candidate.x < panel.frame.x + panel.frame.width
                && candidate.x + candidate.width > panel.frame.x
                && candidate.y < panel.frame.y + panel.frame.height
                && candidate.y + candidate.height > panel.frame.y
        })
    };
    for row in 0..8 {
        for col in 0..8 {
            let x = margin + col as f32 * (width + margin);
            let y = margin + row as f32 * (height + margin);
            if x + width <= page_width - margin
                && y + height <= page_height - margin
                && !overlaps(ObjectFrame::new(x, y, width, height))
            {
                return ObjectFrame::new(x, y, width, height);
            }
        }
    }
    // A fully occupied page still gets a deterministic, visible cascade. The
    // fallback is bounded to the page and can be moved immediately.
    let offset = (page.panels.len() % 8) as f32 * 8.0;
    ObjectFrame::new(
        (margin + offset).min((page_width - margin - width).max(margin)),
        (margin + offset).min((page_height - margin - height).max(margin)),
        width,
        height,
    )
}

fn select_all_in_scope(app: &mut PlotiumApp) {
    use plotium_core::state::{Selection, SelectionScope, board_frame_id, board_frames};
    match app.session.ui.selection_scope {
        SelectionScope::Board => {
            app.session.ui.frame_selection = board_frames(app)
                .into_iter()
                .filter_map(|frame| board_frame_id(app, frame))
                .collect();
            plotium_core::state::sync_frame_selection_to_data(app);
        }
        SelectionScope::CanvasList => {
            app.session.ui.frame_selection = app
                .doc
                .canvases
                .iter()
                .map(|canvas| plotium_core::state::BoardFrameId::Page(canvas.resource_id))
                .collect();
            plotium_core::state::sync_frame_selection_to_data(app);
        }
        SelectionScope::DataList => {
            app.session.ui.frame_selection.clear();
            let indices = (0..app.doc.datasets.len()).collect::<Vec<_>>();
            app.focus_datasets(&indices, app.active_dataset());
        }
        SelectionScope::CanvasObjects => app.select_all_objects(),
        SelectionScope::Layers => {
            if let Some(ci) = app.session.active_canvas {
                let ids = app.doc.canvases[ci]
                    .objects
                    .iter()
                    .map(|object| object.id)
                    .collect::<Vec<_>>();
                app.set_selection(if ids.is_empty() {
                    Selection::None
                } else {
                    Selection::Objects(ids)
                });
            }
        }
    }
    app.session.status = "Selected all items in the current context.".to_owned();
}

fn deselect_all_in_scope(app: &mut PlotiumApp) {
    use plotium_core::state::{Selection, SelectionScope};
    match app.session.ui.selection_scope {
        SelectionScope::Board | SelectionScope::CanvasList => {
            app.session.ui.frame_selection.clear();
        }
        SelectionScope::DataList => {
            app.session.ui.frame_selection.clear();
            app.focus_datasets(&[], None);
        }
        SelectionScope::CanvasObjects | SelectionScope::Layers => {
            app.set_selection(Selection::None)
        }
    }
    app.session.status = "Cleared the current selection.".to_owned();
}

fn cycle_cursor(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    let symmetry = app.doc.datasets[dataset]
        .as_nmr2d()
        .is_some_and(|nmr| nmr.supports_symmetry_review());
    let tools: &[Tool] = if symmetry {
        &[Tool::InspectCursor, Tool::DeltaCursor, Tool::Symmetry]
    } else {
        &[Tool::InspectCursor, Tool::DeltaCursor]
    };
    let current = tools.iter().position(|&tool| tool == app.session.tool);
    let next = tools[current.map_or(0, |index| (index + 1) % tools.len())];
    app.set_tool(next);
    reveal_group(
        app,
        if app.doc.datasets[dataset].as_nmr2d().is_some() {
            ToolGroup::Nmr2dExperiment
        } else {
            ToolGroup::Nmr1dAnalysis
        },
    );
    let position = tools
        .iter()
        .position(|&tool| tool == next)
        .expect("next cursor comes from the applicable cursor list");
    let following = tools[(position + 1) % tools.len()];
    app.session.status = format!(
        "Cursor {}/{}: {}. Press C for {}; Esc exits.",
        position + 1,
        tools.len(),
        next.label(),
        following.label(),
    );
}

fn detect_peaks(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    let column = app.session.ui.peak_column;
    if let Some(peaks) = app.doc.datasets[dataset].peaks().cloned() {
        app.run_detection(dataset, peaks.detector.threshold, column);
    }
}

fn run_peak_fit(app: &mut PlotiumApp, ctx: &egui::Context) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    if let Some(range) = app.analysis_range_for(dataset) {
        let shape = ctx
            .data(|data| data.get_temp(super::tools::line_fit_shape_id(dataset)))
            .unwrap_or(LineShapeKind::Lorentzian);
        if let Err(error) = app.start_line_fit(dataset, range.min, range.max, shape) {
            app.session.status = error;
        }
    }
}

fn open_curve_fit(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    super::tools::open_curve_fit_task(app, dataset);
}

fn run_curve_fit(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    super::tools::open_curve_fit_task(app, dataset);
    super::tools::run_curve_fit(app, dataset);
}

fn open_statistics(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    super::tools::open_statistics_task(app, dataset);
}

/// Routes to the chart gallery: selects the table's plot so the Object
/// inspector shows the gallery, and opens the inspector's sidebar.
fn open_chart_type(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    let Some((ci, object)) = commands::chart_plot_target(app, dataset) else {
        return;
    };
    app.reveal_object(ci, object);
    app.session.secondary_sidebar_visible = true;
}

fn analyze_multiplets(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    let Some(range) = app.analysis_range_for(dataset) else {
        return;
    };
    match app.analyze_multiplets(dataset, range.min, range.max) {
        Ok(values) => app.apply_multiplet_analysis(dataset, values),
        Err(error) => app.session.status = error,
    }
}

fn reveal_tool_group(app: &mut PlotiumApp, tool: Tool, group: ToolGroup) {
    app.toggle_tool(tool);
    reveal_group(app, group);
}

fn toggle_regions(app: &mut PlotiumApp) {
    if app.session.tool == Tool::Regions {
        app.toggle_tool(Tool::Regions);
        return;
    }
    let Some(dataset) = app
        .active_dataset()
        .filter(|&di| app.doc.datasets[di].supports_region_analysis())
    else {
        return;
    };
    app.toggle_tool(Tool::Regions);
    super::tools::open_region_task(app, dataset);
}

fn open_active_region_table(app: &mut PlotiumApp) {
    let Some(dataset) = app.active_dataset() else {
        return;
    };
    super::tools::open_region_table(app, dataset);
}

fn reveal_group(app: &mut PlotiumApp, group: ToolGroup) {
    if group == ToolGroup::Processing {
        super::tools::expand_processing_surface(app);
        return;
    }
    app.session.secondary_sidebar_visible = true;
    app.session.ui.requested_tool_group = Some(group);
}

#[cfg(test)]
#[path = "command_exec_tests.rs"]
mod tests;
