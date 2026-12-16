//! Keep the proposed grant local until the user explicitly continues.
use crate::agent_connections::AgentConnections;
use egui::{Button, RichText, Ui, vec2};
use plotium_core::{
    settings::{AgentAccess, Settings},
    state::PlotiumApp,
};

pub(crate) struct Onboarding {
    choice: Option<AgentAccess>,
    clients: bool,
}

impl Default for Onboarding {
    fn default() -> Self {
        Self {
            choice: Some(AgentAccess::ReadAndModify),
            clients: false,
        }
    }
}

impl Onboarding {
    fn confirm(&mut self, settings: &mut Settings) {
        settings.agent_setup_pending = false;
        settings.agent.enabled = self.choice.is_some();
        if let Some(access) = self.choice {
            settings.agent.access = access;
        }
        self.clients = settings.agent.enabled;
    }

    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        app: &mut PlotiumApp,
        connections: &mut AgentConnections,
    ) -> bool {
        let mut done = false;
        let size = ctx.content_rect().size();
        super::modal(ctx, "agent_setup", super::ModalKind::Dialog).show(ctx, |ui| {
            egui::Frame::NONE.inner_margin(22).show(ui, |ui| {
                ui.set_width((size.x - 96.0).clamp(200.0, if self.clients { 500.0 } else { 388.0 }));
                egui::ScrollArea::vertical().id_salt(self.clients)
                    .max_height((size.y - 152.0).max(80.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(egui_phosphor::regular::ROBOT).size(46.0).color(ui.visuals().hyperlink_color));
                        ui.add_space(12.0);
                        if self.clients {
                            ui.heading("Connect AI Clients");
                            ui.label("Add a client now or set it up later in Preferences. Access is already enabled.");
                            ui.add_space(12.0);
                            connections.show_clients(ui, app);
                        } else {
                            self.permissions(ui);
                        }
                    });
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    if self.clients {
                        if ui.button("Back").on_hover_text("Turn off access and choose again").clicked() {
                            app.settings.agent.enabled = false;
                            app.settings.agent_setup_pending = true;
                            connections.save(app);
                            self.clients = false;
                            ctx.request_repaint();
                            return;
                        }
                    } else {
                        ui.hyperlink_to("Learn More", "https://plotium.nmrtist.space/ai/connect/");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let text = if self.clients { "Done" } else { "Continue" };
                        let button = Button::new(RichText::new(text).strong().color(ui.visuals().selection.stroke.color))
                            .fill(ui.visuals().selection.bg_fill).corner_radius(16).min_size(vec2(104.0,32.0));
                        if ui.add(button).clicked() {
                            if self.clients {
                                done = true;
                            } else {
                                self.confirm(&mut app.settings);
                                connections.save(app);
                                done = !self.clients;
                                ctx.request_repaint();
                            }
                        }
                    });
                });
            });
        });
        done
    }

    fn permissions(&mut self, ui: &mut Ui) {
        ui.heading("AI Agent Access");
        ui.label("Choose how local AI clients can access your projects while Plotium is open.");
        ui.add_space(12.0);
        ui.visuals_mut().indent_has_left_vline = false;
        for (choice, title, detail) in [
            (
                Some(AgentAccess::ReadAndModify),
                "Read and Modify",
                "Inspect data, create figures, and make supported edits.",
            ),
            (
                Some(AgentAccess::ReadOnly),
                "Read Only",
                "Inspect data and preview figures without changing your project.",
            ),
            (None, "Don't Allow", "Keep AI connections turned off."),
        ] {
            ui.add_space(10.0);
            ui.radio_value(&mut self.choice, choice, RichText::new(title).strong());
            ui.indent(title, |ui| {
                ui.weak(detail);
            });
        }
        ui.add_space(22.0);
        ui.weak("This applies to all projects. Change it anytime in Preferences > AI connections (MCP).");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preselection_requires_confirmation() {
        let mut settings = Settings {
            agent_setup_pending: true,
            ..Settings::default()
        };
        let mut setup = Onboarding::default();
        assert_eq!(setup.choice, Some(AgentAccess::ReadAndModify));
        assert!(!settings.agent.enabled);
        setup.confirm(&mut settings);
        assert!(setup.clients && settings.agent.enabled);
        assert_eq!(settings.agent.access, AgentAccess::ReadAndModify);
        assert!(!settings.agent_setup_pending);
    }

    #[test]
    fn only_allowed_clients_reach_setup() {
        for choice in [Some(AgentAccess::ReadOnly), None] {
            let mut settings = Settings {
                agent_setup_pending: true,
                ..Settings::default()
            };
            let mut setup = Onboarding {
                choice,
                ..Default::default()
            };
            setup.confirm(&mut settings);
            assert_eq!(setup.clients, choice.is_some());
            assert_eq!(
                settings.agent.enabled.then_some(settings.agent.access),
                choice
            );
            assert!(!settings.agent_setup_pending);
        }
    }
}
