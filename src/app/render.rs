use sdl2::render::Texture;

use super::Plotter;

/// The night overlay's opacity, over the chart and the photo button alike.
/// Night mode is not built yet: nothing is dimmed.
pub(super) const NIGHT_OPACITY: u8 = 0;
use crate::screen::Screen;
use crate::Mode;

impl Plotter<'_> {
    /// Mid-drag: the chart texture redrawn at the view from tiles already
    /// loaded, nothing else. The full frame follows the release.
    pub(super) fn redraw_chart_texture(&mut self, texture: &mut Texture) -> Result<(), String> {
        let (pixels, texture_rect) = self.session.renderer.render_draft();
        texture
            .update(
                Some(texture_rect),
                &pixels,
                (texture_rect.width() * 4) as usize,
            )
            .map_err(|error| error.to_string())
    }

    fn anchor_circle(center: (f64, f64), radius_m: f64) -> Vec<(f64, f64)> {
        (0..=72)
            .map(|step| crate::gps::destination_point(center, radius_m, f64::from(step) * 5.0))
            .collect()
    }

    pub(super) fn display(
        &mut self,
        screen: &mut Screen<'_>,
        texture: &mut Texture,
    ) -> anyhow::Result<()> {
        // State may have moved since the loop synced (boat and track updates).
        self.session.sync_view();
        let (pixels, texture_rect) = self.session.renderer.render_frame();
        texture
            .update(
                Some(texture_rect),
                &pixels,
                (texture_rect.width() * 4) as usize,
            )
            .map_err(|error| anyhow::anyhow!(error))?;
        screen
            .show_map(texture, self.session.renderer.placement())
            .map_err(anyhow::Error::msg)?;

        // Overlays: each module says what it wants drawn, in chart
        // coordinates; the plan projects, culls and styles it; the screen paints.
        let mut shapes = Vec::new();
        if self.session.mode == Mode::Measurement {
            shapes.extend(self.session.mesure.shapes(self.session.bearing_variation()));
        }

        if self.session.state.display_route {
            let navigation = self
                .session
                .state
                .goto
                .then(|| (self.session.state.nav_id, self.session.boat.position()));
            shapes.extend(self.session.route.shapes(self.session.mode, navigation));
        }

        shapes.extend(self.session.boat.shape());
        if self.session.ais_enabled && self.session.state.display_ais {
            let collision_positions: Vec<_> = self
                .session
                .collision_risks
                .iter()
                .map(|risk| risk.position)
                .collect();
            shapes.extend(crate::plugins::ais::shapes_without(
                &self.session.ais_targets,
                &collision_positions,
            ));
        }
        // Collision markers show even with AIS hidden, and blink.
        if self.session.collision_enabled && self.alarm_blink_on {
            shapes.extend(self.session.collision_risks.iter().map(|risk| {
                let target = self
                    .session
                    .ais_targets
                    .iter()
                    .find(|target| target.position == Some(risk.position));
                let uncertain =
                    risk.kind == crate::plugins::collision::RiskKind::ProximityUncertain;
                crate::overlay::Shape::Collision {
                    at: risk.position,
                    course: target.and_then(|target| target.course_over_ground),
                    label: format!(
                        "{} {}",
                        if uncertain {
                            "PROXIMITÉ AIS"
                        } else {
                            "COLLISION"
                        },
                        risk.target
                    ),
                    uncertain,
                }
            }));
        }
        if self.session.navigation_track_visible() {
            shapes.extend(self.session.track.shape(Some(self.session.boat.position())));
        }
        if self.session.state.display_waypoint {
            shapes.extend(self.session.waypoints.shapes());
        }
        if let Some(anchor) = self.session.state.anchor_position {
            shapes.push(crate::overlay::Shape::Mark(anchor));
            if !self.session.anchor_trace.is_empty() {
                shapes.push(crate::overlay::Shape::Trace(
                    self.session.anchor_trace.clone(),
                ));
            }
            shapes.push(crate::overlay::Shape::AnchorCircle(Self::anchor_circle(
                anchor,
                self.session.state.anchor_chain_length_m,
            )));
        }
        if let Some(b) = self.session.highlight {
            shapes.push(crate::overlay::Shape::Outline(vec![
                (b.west, b.north),
                (b.east, b.north),
                (b.east, b.south),
                (b.west, b.south),
            ]));
        }
        let draws = crate::overlay::plan(&self.session.renderer.view(), &shapes);
        screen.paint(&draws).map_err(anyhow::Error::msg)?;

        screen
            .night_layer(NIGHT_OPACITY)
            .map_err(anyhow::Error::msg)?;
        let chart = self.session.chart_status();
        let route_message = self.navigation_message();
        self.display_buttombar(screen, &chart);
        let collision_alarm =
            if self.session.collision_enabled && !self.session.state.ais_alarm_enabled {
                Some(("AIS Alarm disable".to_string(), false))
            } else if self.session.collision_enabled {
                self.session.collision_risks.first().map(|first| {
                    let risk = self
                        .session
                        .collision_risks
                        .iter()
                        .find(|risk| {
                            risk.kind == crate::plugins::collision::RiskKind::ProximityUncertain
                        })
                        .unwrap_or(first);
                    let uncertain =
                        risk.kind == crate::plugins::collision::RiskKind::ProximityUncertain;
                    let message = if uncertain {
                        format!(
                            "PROXIMITE AIS INCERTAINE : {} — distance {:.2} NM",
                            risk.target, risk.cpa_nm
                        )
                    } else {
                        format!(
                            "ALERTE COLLISION : {} — CPA {:.2} NM / TCPA {:.0} min",
                            risk.target, risk.cpa_nm, risk.tcpa_minutes
                        )
                    };
                    (message, uncertain)
                })
            } else {
                None
            };
        let anchor_alarm = self.session.anchor_alarm_active().then(|| {
            self.session.anchor_distance_m().map_or_else(
                || "ALERTE MOUILLAGE : POSITION BATEAU INDISPONIBLE".to_string(),
                |distance| {
                    format!(
                        "ALERTE MOUILLAGE : DERIVE — distance {:.1} m / rayon {:.0} m",
                        distance, self.session.state.anchor_chain_length_m
                    )
                },
            )
        });
        if collision_alarm.is_some() || anchor_alarm.is_some() {
            let uncertain = collision_alarm
                .as_ref()
                .is_some_and(|(_, uncertain)| *uncertain);
            let message = match (anchor_alarm, collision_alarm) {
                (Some(anchor), Some((collision, _))) => format!("{anchor} | {collision}"),
                (Some(anchor), None) => anchor,
                (None, Some((collision, _))) => collision,
                (None, None) => unreachable!(),
            };
            screen
                .show_collision_alarm(&message, uncertain)
                .map_err(anyhow::Error::msg)?;
        }
        if self.session.state.anchor_panel {
            self.anchoring_panel
                .show(
                    &mut screen.canvas,
                    screen.screen_width,
                    screen.screen_height,
                    &self.session.boat,
                    self.session.anchor_distance_m(),
                    self.session.state.anchor_chain_length_m,
                    self.session.anchor_move_mode,
                    self.session.anchor_alarm_active(),
                    self.session.state.anchor_super_zoom,
                    self.session.state.anchor_position.is_some(),
                )
                .map_err(anyhow::Error::msg)?;
        } else if self.session.state.pypilot_panel {
            if let (Some(panel), Some(client)) = (&self.pypilot_panel, &self.pypilot_client) {
                panel
                    .show(
                        &mut screen.canvas,
                        screen.screen_width,
                        screen.screen_height,
                        &client.snapshot(),
                    )
                    .map_err(anyhow::Error::msg)?;
            }
        } else if self.session.state.navigation_panel {
            if let Some(navigation_panel) = &mut self.navigation_panel {
                navigation_panel
                    .show(
                        &mut screen.canvas,
                        screen.screen_width,
                        screen.screen_height,
                        &self.session.boat,
                        self.session.cog_mode,
                        &route_message,
                    )
                    .map_err(anyhow::Error::msg)?;
            }
        }
        if let Some(button) = self.session.photo_button() {
            let (centre, zoom) = self.session.view_centre_and_zoom();
            let thumbnail = button.preview.as_ref().and_then(|preview| {
                self.thumbnails.get(
                    &preview.path,
                    &preview.levels,
                    centre,
                    zoom,
                    super::bottom_controls::SIZE,
                )
            });
            self.bottom_controls
                .show(&mut screen.canvas, &self.session, thumbnail.as_ref())
                .map_err(anyhow::Error::msg)?;
            screen
                .night_rect(self.bottom_controls.photo_area(), NIGHT_OPACITY)
                .map_err(anyhow::Error::msg)?;
        } else {
            self.bottom_controls
                .show(&mut screen.canvas, &self.session, None)
                .map_err(anyhow::Error::msg)?;
        }

        screen
            .night_rect(self.bottom_controls.centre_area(), NIGHT_OPACITY)
            .map_err(anyhow::Error::msg)?;
        // Capture after the controls so remote viewers can use them. Menus
        // and dialogs are still drawn later and stay out of the stream.
        if let Some(streamer) = &self.streamer {
            self.capture_errors.report(
                streamer.capture(&screen.canvas),
                "WARN",
                "Capture du flux impossible, image sautée",
            );
        }
        if let Some(target) = self.session.selected_ais_target() {
            let boat = &self.session.boat;
            let own = boat.fixed_at.map(|_| boat.position());
            let rows = crate::plugins::ais::details(
                target,
                own,
                self.session.bearing_variation(),
                std::time::Instant::now(),
            );
            let style = crate::plugins::ais::shapes(std::slice::from_ref(target))
                .first()
                .and_then(|shape| match shape {
                    crate::overlay::Shape::Ais { style, .. } => Some(*style),
                    _ => None,
                })
                .unwrap_or_default();
            let colour = screen.ais_colour(style.category);
            self.ais_info
                .show(&mut screen.canvas, &rows, colour)
                .map_err(anyhow::Error::msg)?;
            screen
                .night_rect(self.ais_info.area(rows.len()), NIGHT_OPACITY)
                .map_err(anyhow::Error::msg)?;
        }
        self.topbar.show(&mut screen.canvas);
        if let Some(action) = self.session.confirmation.pending() {
            self.confirm_dialog
                .show(&mut screen.canvas, action)
                .map_err(anyhow::Error::msg)?;
        }
        if self.export_dialog.is_open() {
            self.export_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        if self.import_dialog.is_open() {
            self.import_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        if self.chart_manager.is_open() {
            self.chart_manager.show(
                &mut screen.canvas,
                &self.session.catalogue,
                self.session.state.lock.is_some(),
            );
        }
        if self.usb_import_dialog.is_open() {
            self.usb_import_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        if self.wifi_dialog.is_open() {
            self.wifi_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        #[cfg(target_os = "linux")]
        if self.keyboard_dialog.is_open() {
            self.keyboard_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        if self.about_dialog.is_open() {
            self.about_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        if self.help_dialog.is_open() {
            self.help_dialog
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        #[cfg(target_os = "linux")]
        if self.update.is_open() {
            self.update
                .show(&mut screen.canvas)
                .map_err(anyhow::Error::msg)?;
        }
        screen.canvas.present();

        Ok(())
    }

    pub(super) fn mouse(&mut self, screen: &mut Screen<'_>) {
        let cursor = match self.mouse {
            super::Mouse::Arrow => &screen.cursor_arrow,
            super::Mouse::Cross => &screen.cursor_cross,
            super::Mouse::Hand => &screen.cursor_hand,
            super::Mouse::Move => &screen.cursor_size,
        };
        if let Some(cursor) = cursor {
            cursor.set();
        }
    }

    fn navigation_message(&self) -> String {
        let navigation = if self.session.state.goto {
            self.session
                .route
                .calc_route_mn_from_boat(self.session.state.nav_id, self.session.boat.position())
        } else {
            None
        };
        match navigation {
            Some((dist_wp, bearing_wp, dist_total)) => format!(
                "From Boat to Next Waypoint :  {:.1} Mn   {} / DTD : {:.1} Mn",
                dist_wp,
                crate::plugins::magnetic::bearing_text(
                    bearing_wp,
                    self.session.bearing_variation(),
                ),
                dist_total
            ),
            None => self.session.route.show_route_len(),
        }
    }

    pub(super) fn display_buttombar(&mut self, screen: &mut Screen<'_>, chart: &str) {
        let mut message_right = match self.session.mode {
            Mode::EditRoute => "Mode Edit Route",
            Mode::EditWaypoint => "Mode Edit Waypoint",
            Mode::Measurement => "Mode Measurement",
        }
        .to_string();

        message_right += if self.session.state.follow {
            " / Follow"
        } else {
            ""
        };
        if self.session.state.magnetic {
            message_right += " / ";
            message_right += &crate::plugins::magnetic::bar_text(self.session.variation());
        }
        self.buttombar
            .show(&mut screen.canvas, chart, "", &message_right);
    }
}

#[cfg(test)]
mod tests {
    use super::Plotter;
    use crate::gps::distance_meters;
    use crate::mbtiles_renderer::ChartView;

    #[test]
    fn anchor_circle_has_the_configured_radius_at_high_latitude() {
        let center = (18.0, 60.0);
        let radius = 100.0;
        let points = Plotter::anchor_circle(center, radius);

        for point in points {
            assert!(
                (distance_meters(center, point) - radius).abs() < 0.001,
                "circle point {point:?} is {:.6} m from the anchor",
                distance_meters(center, point)
            );
        }
    }

    #[test]
    fn anchor_circle_projects_as_a_constant_screen_radius() {
        let center = (18.0, 60.0);
        let view = ChartView::centred_on(center, 12.0, 0.0, 1200, 800);
        let centre = view.to_pixel(center);
        let radii: Vec<_> = Plotter::anchor_circle(center, 100.0)
            .iter()
            .map(|&point| {
                let pixel = view.to_pixel(point);
                let dx = f64::from(pixel.x - centre.x);
                let dy = f64::from(pixel.y - centre.y);
                (dx * dx + dy * dy).sqrt()
            })
            .collect();
        let minimum = radii.iter().copied().fold(f64::INFINITY, f64::min);
        let maximum = radii.iter().copied().fold(0.0, f64::max);
        assert!(
            maximum - minimum <= 2.0,
            "projected circle varies from {minimum:.1} to {maximum:.1} pixels"
        );
    }
}
