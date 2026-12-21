//! Compound dialogs keep the same control layout and editing paths as the page.
use super::{
    Target, View,
    display::{Bounds, Ink, Layer, Viewport},
    layout::{Scene, TextRun, item_key},
};
use pangocairo::pango;

pub(super) struct Dialog {
    slot: usize,
    trigger: Target,
    initial: bool,
    pub bounds: Bounds,
    pub scroll: f64,
}

impl View {
    pub fn dismiss_dialog(&mut self) {
        self.ui.dismiss_dialog();
        self.pressed = None;
        self.error = None;
    }

    pub fn sync_dialog(&mut self) -> bool {
        let slot = self.ui.dialog();
        if slot == self.dialog.as_ref().map(|d| d.slot) {
            return false;
        }
        self.pressed = None;
        if let Some(slot) = slot {
            let trigger = Target::Button(item_key(&self.ui.items().nth(slot).unwrap()));
            self.focus(None);
            self.keyboard_focus = true;
            self.dialog = Some(Dialog {
                slot,
                trigger,
                initial: true,
                bounds: Bounds::default(),
                scroll: 0.,
            });
        } else if let Some(dialog) = self.dialog.take() {
            self.focus(Some(dialog.trigger));
        }
        true
    }

    pub fn record_dialog(
        &mut self,
        out: &mut Layer<TextRun>,
        metrics: &pango::Context,
        scene: &Scene,
        vp: Viewport,
    ) {
        let (w, h) = (vp.size.0 as f64, vp.size.1 as f64);
        let size = scene.tree.layout(scene.order[0].0).unwrap().size;
        let width = size.width as f64;
        let height = (size.height as f64).min((h - 32.).max(1.));
        let clip = Bounds::new(
            ((w - width) * 0.5).round(),
            ((h - height) * 0.5).round(),
            width,
            height,
        );
        let d = self.dialog.as_mut().unwrap();
        d.bounds = clip;
        let overflow = size.height as f64 - height;
        d.scroll = d.scroll.clamp(0., overflow);
        // Reanchor an open menu after a resize or a live layout change.
        // Keyboard focus stays on its trigger until the popup is dismissed.
        let popup = self.ui.popup();
        if d.initial || popup.is_some() {
            d.initial = false;
            let focus = scene.order.iter().find_map(|&(id, _, dy)| {
                let (target, slot) = scene.tree.get_node_context(id)?.target.as_ref()?;
                if popup.is_some_and(|p| p.slot != *slot) {
                    return None;
                }
                let bottom = dy + scene.tree.layout(id).unwrap().size.height as f64;
                d.scroll = d
                    .scroll
                    .max(bottom + 6. - height)
                    .min(dy - 6.)
                    .clamp(0., overflow);
                Some(target.clone())
            });
            self.focus(focus);
        }
        let scroll = self.dialog.as_ref().unwrap().scroll.round();
        out.commands.clear();
        out.coverage = Some(vp.full());
        out.fill(Bounds::new(0., 0., w, h), 0., Ink::new(0x0f172a, 0.42));
        out.clipped(clip, |out| {
            for &(id, dx, dy) in &scene.order {
                let l = scene.tree.layout(id).unwrap();
                let p = scene.tree.get_node_context(id).unwrap();
                let bounds = Bounds::new(
                    clip.x + dx,
                    clip.y + dy - scroll,
                    l.size.width as f64,
                    l.size.height as f64,
                );
                let focused = p
                    .target
                    .as_ref()
                    .is_some_and(|(t, _)| Some(t) == self.focus.as_ref());
                self.record(out, metrics, &scene.tree, id, bounds);
                self.record_hit(p, l, bounds, focused);
            }
            if overflow > 0. {
                let thumb = (height * height / size.height as f64).max(16.);
                out.fill(
                    Bounds::new(
                        clip.x + width - 6.,
                        clip.y + (height - thumb) * scroll / overflow,
                        3.,
                        thumb,
                    ),
                    1.5,
                    Ink::new(0x64748b, 0.65),
                );
            }
        });
    }
}
