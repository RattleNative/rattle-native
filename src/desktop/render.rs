//! Retained display-list construction and damage tracking. Coordinates are
//! rounded outwards once for both replay and window presentation.
use super::{
    View,
    display::{Bounds, DisplayList, Layer, Pixels, Viewport},
    layout::{Scene, TextRun, Work, color},
};
use pangocairo::pango;
use taffy::NodeId;

#[derive(PartialEq)]
struct Placed {
    id: NodeId,
    bounds: Bounds,
    rect: Option<Pixels>,
    hover: bool,
    focus: bool,
    selection: Option<(usize, usize, String)>,
}

#[derive(PartialEq)]
struct Backdrop {
    dialog: Option<usize>,
    canvas: u32,
    scroll: f64,
    max_scroll: f64,
    message: Option<String>,
}

// While a menu owns all input, the dialog beneath it keeps its recorded
// commands and hit regions. Rebuild on a data, layout, or trigger change.
#[derive(PartialEq)]
struct CoveredDialog {
    trigger: usize,
    revision: u64,
    draft_generation: u64,
    error: Option<String>,
}

pub(super) struct Renderer {
    pub display: DisplayList<TextRun>,
    metrics: pango::Context,
    pub scene: Scene,
    modal_scene: Option<Scene>,
    covered: Option<CoveredDialog>,
    pub work: Work,
    pub damage: Vec<Pixels>,
    previous: Vec<Placed>,
    #[cfg(feature = "sqlite")]
    cell: Option<Pixels>,
    backdrop: Option<Backdrop>,
    floating: Option<super::floating::LayerState>,
}

// Merge overlapping damage, bounding the work for highly fragmented changes.
fn add(damage: &mut Vec<Pixels>, mut rect: Pixels) {
    while let Some(i) = damage.iter().position(|r| r.intersects(rect)) {
        rect = rect.union(damage.swap_remove(i));
    }
    damage.push(rect);
}

impl Renderer {
    pub fn new(viewport: Viewport, metrics: pango::Context) -> Self {
        Self {
            display: DisplayList::new(viewport),
            metrics,
            scene: Scene::new(),
            modal_scene: None,
            covered: None,
            work: Work::default(),
            damage: Vec::new(),
            previous: Vec::new(),
            #[cfg(feature = "sqlite")]
            cell: None,
            backdrop: None,
            floating: None,
        }
    }

    pub fn record(&mut self, view: &mut View, vp: Viewport) {
        // A dialog has one required content container. If the responsive
        // layout removes it, return to the page before building the modal.
        let hidden_dialog = view.ui.dialog().is_some_and(|slot| {
            let trigger = view.ui.items().nth(slot).unwrap();
            view.ui
                .children(trigger.key)
                .any(|i| i.style.hidden_at(vp.size.0))
        });
        if hidden_dialog {
            view.dismiss_dialog();
        }
        if view.sync_dialog() {
            self.modal_scene = None;
        }
        let dialog = view.ui.dialog();
        let display = &mut self.display;
        if display.viewport != vp {
            view.pressed = None;
            debug_assert_eq!(display.viewport.scale(), vp.scale());
            display.viewport = vp;
            self.backdrop = None;
            self.previous.clear();
        }
        let (w, h) = (vp.size.0 as f64, vp.size.1 as f64);
        if view.ui.popup().is_none() && view.floating.search.field.is_some() {
            view.close_popup();
        }
        self.work = Work::default();
        self.damage.clear();
        let scene = &mut self.scene;
        scene.update(view, &self.metrics, vp, &mut self.work);
        let root = scene.order[0].0;
        let panel = scene.tree.layout(root).unwrap().size;
        let x = ((w - panel.width as f64) * 0.5).max(0.).round();
        view.max_scroll = (panel.height as f64 + 48. - h).max(0.);
        view.scroll = view.scroll.clamp(0., view.max_scroll);
        // Keep shared controls anchored when navigating into or out of a form.
        let y = if view.ui.has_inputs() {
            24.
        } else {
            ((h - panel.height as f64) * 0.5).max(24.).round()
        } - view.scroll;
        #[cfg(feature = "sqlite")]
        let write_notice = view.writes.as_ref().and_then(|queue| queue.notice.clone());
        #[cfg(not(feature = "sqlite"))]
        let write_notice = None;
        let backdrop = Backdrop {
            dialog,
            canvas: view
                .ui
                .style("canvas")
                .get("bg")
                .map(color)
                .unwrap_or(0xe9ede5),
            scroll: view.scroll,
            max_scroll: view.max_scroll,
            message: if write_notice.is_some() {
                write_notice
            } else if view.save_failed {
                Some("Unsaved changes\nCould not save the list. Press Ctrl+S to retry.".to_owned())
            } else {
                view.build_error
                    .as_ref()
                    .map(|m| format!("Rattle Native dev  •  Fix and save to retry\n{m}"))
            },
        };
        let backdrop_changed = self.backdrop.as_ref() != Some(&backdrop);
        display.nodes.resize_with(
            scene.order.len() + usize::from(dialog.is_some()),
            Layer::empty,
        );

        // Slots and hit regions are current even if a control is outside the
        // viewport or its pixels are unchanged. Never infer hits from damage.
        let covered = dialog.and_then(|_| view.ui.popup()).map(|p| CoveredDialog {
            trigger: p.slot,
            revision: view.ui.revision(),
            draft_generation: view.ui.draft_generation(),
            error: view.error.clone(),
        });
        let reuse_dialog = !backdrop_changed && covered.is_some() && self.covered == covered;
        self.covered = covered;
        if !reuse_dialog {
            view.hits.clear();
        }
        for (index, &(id, dx, dy)) in scene.order.iter().enumerate() {
            let l = scene.tree.layout(id).unwrap();
            let p = scene.tree.get_node_context(id).unwrap();
            let bounds = Bounds {
                x: x + dx,
                y: y + dy,
                w: l.size.width as f64,
                h: l.size.height as f64,
            };
            let focused = p
                .target
                .as_ref()
                .is_some_and(|(t, _)| Some(t) == view.focus.as_ref());
            let input = focused && p.placeholder.is_some();
            let pad = if id == root {
                21.
            } else if p.check.is_some() {
                23.
            } else {
                2.
            };
            let entry = Placed {
                id,
                bounds,
                rect: vp.rect(bounds, pad),
                hover: p.hover.is_some() && view.hovered(p, bounds),
                focus: view.ui.popup().is_none() && focused && (view.keyboard_focus || input),
                selection: input.then(|| {
                    (
                        view.edit.cursor,
                        view.edit.anchor,
                        view.edit.preedit.clone(),
                    )
                }),
            };
            let old = self.previous.get(index);
            let changed = old != Some(&entry) || scene.changed.contains(&id);
            if index == 0 && (backdrop_changed || changed) {
                display.background.commands.clear();
                View::background(&mut display.background, backdrop.canvas, bounds, p.radius);
            }
            if changed {
                let layer = &mut display.nodes[index];
                layer.coverage = entry.rect;
                layer.commands.clear();
                if entry.rect.is_some() {
                    view.record(layer, &self.metrics, &scene.tree, id, bounds);
                    self.work.recorded += 1;
                }
                for r in [old.and_then(|o| o.rect), entry.rect].into_iter().flatten() {
                    add(&mut self.damage, r);
                }
            }
            if dialog.is_none() {
                view.record_hit(p, l, bounds, focused);
            }
            if index == self.previous.len() {
                self.previous.push(entry);
            } else {
                self.previous[index] = entry;
            }
        }
        for entry in self.previous.drain(scene.order.len()..) {
            if let Some(rect) = entry.rect {
                add(&mut self.damage, rect);
            }
        }
        if let Some(slot) = dialog
            && !reuse_dialog
        {
            let scene = self
                .modal_scene
                .get_or_insert_with(|| Scene::for_dialog(slot));
            scene.update(view, &self.metrics, vp, &mut self.work);
            let layer = display.nodes.last_mut().unwrap();
            let old = view.dialog.as_ref().unwrap().bounds;
            view.record_dialog(layer, &self.metrics, scene, vp);
            self.work.recorded += scene.order.len();
            for bounds in [old, view.dialog.as_ref().unwrap().bounds] {
                if let Some(rect) = vp.rect(bounds, 12.) {
                    add(&mut self.damage, rect);
                }
            }
        }
        if let Some(popup) = view.ui.popup()
            && !view.hits.iter().any(|hit| hit.slot == popup.slot)
        {
            view.close_popup();
        }
        view.finish_hits();
        #[cfg(feature = "sqlite")]
        {
            if let Some(old) = self.cell.take() {
                add(&mut self.damage, old);
            }
            if view.cell.is_some() {
                let mut layer = Layer::empty();
                if let Some(bounds) = view.paint_cell(&mut layer, &self.metrics) {
                    layer.coverage = vp.rect(bounds, 3.);
                    self.cell = layer.coverage;
                    if let Some(rect) = self.cell {
                        add(&mut self.damage, rect);
                    }
                    display.nodes.push(layer);
                } else {
                    view.cell = None;
                }
            }
        }
        if let Some(query) = view.ui.popup_query()
            && query != view.floating.search.edit.text
        {
            view.floating.search.edit = super::Edit::new(query);
        }
        let floating = view.layer_state(h);
        if backdrop_changed || floating != self.floating {
            let modal = |layer: &Option<super::floating::LayerState>| {
                layer
                    .as_ref()
                    .and_then(|s| s.popup)
                    .is_some_and(|p| p.modal)
            };
            let old = display.overlay.coverage;
            display.overlay.commands.clear();
            view.floating
                .record(&mut display.overlay, &self.metrics, w, h, floating.as_ref());
            // Include the panel shadow. Only opening or closing the modal
            // scrim changes pixels outside the old and new floating bounds.
            display.overlay.coverage = view.floating.panel.and_then(|b| vp.rect(b, 13.));
            if backdrop_changed || modal(&floating) != modal(&self.floating) {
                self.damage.clear();
                self.damage.push(vp.full());
            } else {
                for rect in [old, display.overlay.coverage].into_iter().flatten() {
                    add(&mut self.damage, rect);
                }
            }
            view.overlay(
                &mut display.overlay,
                &self.metrics,
                w,
                h,
                backdrop.message.as_deref(),
            );
        }
        if let Some(field) = &view.floating.search.field {
            view.ime = Some(field.ime);
        }
        self.floating = floating;
        self.backdrop = Some(backdrop);
        if self.damage.len() > 32 {
            self.damage = vec![vp.full()];
        }
    }

    pub fn trace(&self) {
        let area: u64 = self
            .damage
            .iter()
            .map(|r| u64::from(r.w) * u64::from(r.h))
            .sum();
        let (w, h) = self.display.viewport.pixels;
        let (painted, commands) = self.display.stats(&self.damage);
        eprintln!(
            "rattle-native render: nodes={} reconciled={} created={} removed={} layout={} shaped={} measured={} recorded={} painted={} commands={} rects={} damage={:.1}%",
            self.scene.order.len(),
            self.work.reconciled,
            self.work.created,
            self.work.removed,
            self.work.layout,
            self.work.shaped,
            self.work.measured,
            self.work.recorded,
            painted,
            commands,
            self.damage.len(),
            100. * area as f64 / (w as f64 * h as f64)
        );
    }
}
