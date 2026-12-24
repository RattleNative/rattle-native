use super::*;

fn draw(view: &mut View, width: u32, height: u32) {
    view.sync();
    view.draw((width, height), (width * 2, height * 2)).unwrap();
}

#[test]
fn pointer_targets_share_layout_coordinates_at_different_scales() {
    let data = "RSH3 1 Demo\nG n 0\nK 2 left\nK 3 right\nN R\nN B Left\nN B Right\nS 1:0:0 2:1:1 3:1:2\nA 0 1 add n 1\nA 0 2 add n 10";
    let mut view = View::new(Runtime::load(data).unwrap());
    for width in [400, 800] {
        draw(&mut view, width, 500);
        assert_eq!(view.hits.len(), 2);
        let b = view.hits[1].bounds;
        assert!(b.x > view.hits[0].bounds.x);
        view.mouse = (b.x + b.w / 2., b.y + b.h / 2.);
        let target = view.hit().unwrap().target.clone();
        assert_eq!(target, Target::Button("right".into()));
        view.focus(Some(target));
        view.activate();
    }
    assert_eq!(view.ui.value("n"), Some(20));
}

#[test]
fn wrapped_buttons_keep_their_targets_after_resize() {
    let data = "RSH6 1 Wrap
G n 0
Y row flex-wrap=wrap gap=8
Y button width=160
K 2 left
K 3 right
N R
N B Left
N B Right
S 1:0:0 2:1:1 3:1:2
A 0 1 add n 1
A 0 2 add n 10";
    let mut v = View::new(Runtime::load(data).unwrap());
    for width in [600, 320, 600] {
        draw(&mut v, width, 500);
        let a = v.hits[0].bounds;
        let b = v.hits[1].bounds;
        assert_eq!(a.y == b.y, width == 600);
        if width == 320 {
            assert_eq!(a.x, b.x);
            assert!(b.y >= a.y + a.h + 8.);
        }
        v.mouse = (b.x + 2., b.y + 2.);
        assert_eq!(v.hit().unwrap().target, Target::Button("right".into()));
    }
    assert!(Runtime::load(&data.replace("row flex-wrap", "button flex-wrap")).is_err());
}

#[test]
fn responsive_sidebar_preserves_bindings_but_releases_hidden_targets() {
    let data = r#"RSH6 1 Shell
Q draft ""
J tasks
Y @side display=none md:display=flex width=180
Y @compact md:display=none
Y @main flex=1
K 2 side
K 3 add
K 4 compact
K 5 main
K 6 field
K 7 tasks
N R
N C
N B Add
N B Clear
N C
N I draft
N U tasks -
W X {item.text}
S 1:0:0 2:1:1 3:2:2 4:1:3 5:1:4 6:5:5 7:5:6
A 0 2 push tasks draft
A 0 3 clear draft"#;
    let mut v = View::new(Runtime::load(data).unwrap());
    draw(&mut v, 767, 520);
    assert_eq!(v.hits.iter().map(|h| h.slot).collect::<Vec<_>>(), [3, 5]);
    v.navigate(true, 520.);
    v.edit(|e| e.replace("旅程"));
    v.activate();
    assert_eq!(v.ui.text("draft"), Some("旅程"));
    assert!(v.ui.tasks(6).unwrap().is_empty());
    draw(&mut v, 768, 520);
    assert_eq!(v.focused().unwrap().slot, 5);
    assert_eq!(v.hits[0].slot, 2);
    v.activate();
    assert_eq!(v.ui.tasks(6).unwrap().len(), 1);
    v.navigate(true, 520.);
    assert_eq!(v.focused().unwrap().slot, 2);
    v.pressed = v.focus.clone();
    draw(&mut v, 767, 520);
    assert!(v.focus.is_none() && v.pressed.is_none());
    v.navigate(false, 520.);
    assert_eq!(v.focused().unwrap().slot, 3);
    draw(&mut v, 768, 520);
    assert!(v.focus.is_none());
    v.navigate(false, 520.);
    assert_eq!(v.focused().unwrap().slot, 2);
}

#[test]
fn enter_requires_one_visible_submit_target() {
    let data = r#"RSH6 1 Submit
Q draft "one"
J tasks
Y @extra display=none sm:display=block
K 3 extra
N I draft
N B Add
N B Also add
N U tasks -
W X {item.text}
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 1 push tasks draft
A 0 2 push tasks draft"#;
    let mut v = View::new(Runtime::load(data).unwrap());
    draw(&mut v, 640, 520);
    v.navigate(false, 520.);
    v.activate();
    assert!(v.ui.tasks(3).unwrap().is_empty());
    draw(&mut v, 639, 520);
    v.activate();
    assert_eq!(v.ui.tasks(3).unwrap().len(), 1);
}

#[test]
fn grid_uses_logical_breakpoints_and_repositions_the_same_hit_targets() {
    let data = "RSH6 1 Grid
G n 0
Y column display=grid md:grid-cols=3 gap=8 sm:grid-cols=2 md:gap=12
Y @last md:col-span=2
K 2 first
K 3 second
K 4 third
K 5 last
N C
N B A
N B B
N B C
N B D
S 1:0:0 2:1:1 3:1:2 4:1:3 5:1:4
A 0 1 add n 1
A 0 2 add n 1
A 0 3 add n 1
A 0 4 add n 1";
    let mut v = View::new(Runtime::load(data).unwrap());
    for width in [639, 640, 767, 768, 900, 640, 639] {
        draw(&mut v, width, 620);
        let a = v.hits[0].bounds;
        let b = v.hits[1].bounds;
        let c = v.hits[2].bounds;
        let d = v.hits[3].bounds;
        assert_eq!(a.y == b.y, width >= 640);
        assert_eq!(a.y == c.y, width >= 768);
        if width >= 768 {
            assert!((d.w - a.w - b.w - 12.).abs() <= 1.);
            assert_eq!(d.x, a.x);
        }
        v.mouse = (d.x + d.w - 2., d.y + 2.);
        assert_eq!(v.hit().unwrap().target, Target::Button("last".into()));
    }
    for bad in [
        "grid-cols=0",
        "grid-cols=13",
        "lg:grid-cols=3",
        "sm:md:gap=2",
        "width=150 md:max-w=120",
        "sm:min-w=200 md:max-w=180",
    ] {
        assert!(
            Runtime::load(&data.replace("md:grid-cols=3", bad)).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn flex_rows_share_surplus_and_keep_locked_widths() {
    let data = "RSH6 1 Flex
G n 0
Y row gap=0
Y button padding=0
Y @a width=160 grow=1 min-w=48
Y @b width=100 flex=1 min-w=48
Y @c width=80 shrink=0
K 2 a
K 3 b
K 4 c
N R
N B A
N B B
N B C
S 1:0:0 2:1:1 3:1:2 4:1:3
A 0 1 add n 1
A 0 2 add n 1
A 0 3 add n 1";
    let mut v = View::new(Runtime::load(data).unwrap());
    for width in [640, 360, 640] {
        draw(&mut v, width, 420);
        let widths: Vec<_> = v.hits.iter().map(|h| h.bounds.w).collect();
        assert_eq!(widths[2], 80.);
        if width == 640 {
            assert_eq!(widths[0] - widths[1], 160.);
        } else {
            assert!(widths[0] < 160.);
            assert_eq!(widths[1], 48.);
        }
    }
    v.ui.reload(&data.replace("padding=0", "padding=16"))
        .unwrap();
    draw(&mut v, 640, 420);
    assert_eq!(v.hits[0].bounds.w - v.hits[1].bounds.w, 160. - 32.);
}

#[test]
fn changing_a_line_limit_invalidates_the_shaped_label() {
    let data = "RSH6 1 Preview
Y text line-clamp=2 width=128 height=auto
K 1 label
N T A long note about the mountains and rivers on the way to the station
S 1:0:0";
    let mut v = View::new(Runtime::load(data).unwrap());
    for count in [2, 1, 3] {
        v.ui.reload(&data.replace("clamp=2", &format!("clamp={count}")))
            .unwrap();
        let r = compare(&mut v, (480, 600), (720, 900));
        let id = r.scene.keys["node:label"];
        let text = r
            .scene
            .tree
            .get_node_context(id)
            .unwrap()
            .text
            .as_ref()
            .unwrap();
        assert_eq!(text.line_count(), count);
        assert!(text.is_ellipsized());
    }
    for bad in ["line-clamp=0", "line-clamp=7", "line-clamp=two"] {
        assert!(Runtime::load(&data.replace("line-clamp=2", bad)).is_err());
    }
}

#[test]
fn shared_controls_stay_in_place_when_a_screen_mounts_a_form() {
    let data = r#"RSH4 2 Navigation
Q name "Initial"
K 1 toggle
N B Next
N T Overview
N I name
S 1:0:0 2:0:1
S 1:0:0 3:0:2
E 0 0 1 . P3:0:2
E 1 0 0 . P2:0:1"#;
    let mut view = View::new(Runtime::load(data).unwrap());
    draw(&mut view, 560, 610);
    let button = view.hits[0].bounds;
    for state in [1, 0] {
        view.ui.click_named("toggle").unwrap();
        compare(&mut view, (560, 610), (1120, 1220));
        assert_eq!(view.ui.state(), state);
        assert_eq!(view.hits[0].bounds, button);
    }
}

#[test]
fn input_retains_focus_and_rebinds_to_its_new_slot() {
    let data = "RSH4 1 Mirror\nQ word \"\"\nK 1 first\nN I word\nS 1:0:0";
    let mut view = View::new(Runtime::load(data).unwrap());
    draw(&mut view, 560, 610);
    view.navigate(false, 610.);
    view.edit(|e| {
        e.replace("你好");
        e.select(3, false);
    });
    let next = data
        .replace("K 1 first", "K 2 first")
        .replace("N I word\nS 1:0:0", "N T Added\nN I word\nS 1:0:0 2:0:1");
    view.reload(dev::Update {
        bundle: Ok(next),
        elapsed: Default::default(),
    });
    draw(&mut view, 560, 610);
    assert_eq!(view.focused().unwrap().slot, 1);
    assert!(view.ime.is_some());
    view.edit(|e| e.replace("👩‍💻"));
    assert_eq!(view.ui.text("word"), Some("你👩‍💻好"));
    view.edit(|e| e.replace("\n"));
    assert_eq!(view.ui.text("word"), Some("你👩‍💻好"));
}

#[test]
fn scrolled_task_dispatch_uses_item_identity() {
    let data = "RSH5 1 Tasks\nQ draft \"\"\nJ tasks\nK 3 tasks\nN I draft\nN B Add\nN U tasks -\nW X {item.text}\nN L {tasks.done} complete\nS 1:0:0 2:0:1 3:0:2 4:0:3\nA 0 1 push tasks draft";
    let mut view = View::new(Runtime::load(data).unwrap());
    for i in 0..8 {
        view.ui.edit(0, &format!("item {i}")).unwrap();
        view.ui.submit(0).unwrap();
    }
    draw(&mut view, 460, 350);
    view.navigate(true, 350.);
    draw(&mut view, 460, 350);
    let b = view.focused().unwrap().bounds;
    assert!(view.scroll > 0. && b.y > 0. && b.y + b.h <= 350.);
    view.mouse = (b.x + 5., b.y + 5.);
    assert_eq!(
        view.hit().unwrap().target,
        Target::Task("tasks".into(), 8, ListAction::Toggle)
    );
    view.activate();
    assert!(view.ui.tasks(2).unwrap()[7].done);
}

// Compare every pixel to a cold tree and backing store. Restore the retained
// frame afterwards so stale pixels and bad cache entries can accumulate.
fn compare(view: &mut View, size: (u32, u32), pixels: (u32, u32)) -> &render::Renderer {
    view.sync();
    view.draw(size, pixels).unwrap();
    let retained = view.renderer.take().unwrap();
    let mut backend = view.backend.take().unwrap();
    let ime = view.ime;
    view.draw(size, pixels).unwrap();
    let mut fresh = view.backend.take().unwrap();
    assert_eq!(ime, view.ime);
    {
        let a = backend.surface.data().unwrap();
        let b = fresh.surface.data().unwrap();
        let diffs = a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0.iter())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| (i % pixels.0 as usize, i / pixels.0 as usize))
            .take(5)
            .collect::<Vec<_>>();
        assert!(
            diffs.is_empty(),
            "changed pixels {diffs:?}, damage {:?}, {:?}",
            retained.damage,
            retained.work
        );
    }
    view.backend = Some(backend);
    view.renderer.insert(retained)
}

const SCORE: &str = "RSH6 1 Score
G points 9
D total @1 + 1
Y button bg=#112233 hover=#335577
K 1 points
K 2 add
N D points
N B Add
N L Total {total}
N T Static label
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 1 add points 1";

#[test]
fn idle_hover_signal_and_restyle_have_bounded_work() {
    for pixels in [(480, 600), (600, 750), (960, 1200)] {
        let mut v = View::new(Runtime::load(SCORE).unwrap());
        let size = (480, 600);
        let r = compare(&mut v, size, pixels);
        let n = r.scene.order.len();
        assert_eq!(r.work.created, n);
        let r = compare(&mut v, size, pixels);
        assert!(r.damage.is_empty() && !r.work.layout && r.display.stats(&r.damage).0 == 0);
        let b = v.hits[0].bounds;
        v.mouse = (b.x + 8., b.y + 8.);
        let r = compare(&mut v, size, pixels);
        assert!(!r.work.layout && r.work.shaped == 0 && r.work.measured == 0);
        assert_eq!(r.damage.len(), 1);
        assert!(r.damage[0].h < pixels.1 / 4);
        v.ui.click_named("add").unwrap();
        let r = compare(&mut v, size, pixels);
        assert!(!r.work.reconciled);
        assert_eq!(r.work.created, 0);
        assert_eq!(r.work.shaped, 2);
        assert_eq!(r.work.measured, 2);
        assert!(r.display.stats(&r.damage).0 < n);
        v.ui.set_many(&[("points", 0)]).unwrap();
        compare(&mut v, size, pixels);
        v.ui.reload(&SCORE.replace("#335577", "#AA5588")).unwrap();
        let r = compare(&mut v, size, pixels);
        assert!(!r.work.layout && r.work.shaped == 0 && r.display.stats(&r.damage).0 > 0);
        v.build_error = Some("Failed build".into());
        compare(&mut v, size, pixels);
        v.build_error = None;
        compare(&mut v, size, pixels);
        v.ui.reload(&SCORE.replace("Y button", "Y number size=32\nY button"))
            .unwrap();
        let r = compare(&mut v, size, pixels);
        assert!(r.work.layout && r.work.shaped == 1);
    }
}

#[test]
fn verified_moves_reuse_the_node_and_its_text_across_parents() {
    let data = "RSH2 2 Move
K 4 label
K 5 swap
N R
N C
N T Card
N B Move
S 1:0:0 2:1:1 4:2:2 3:1:1 5:0:3
S 1:0:0 2:1:1 3:1:1 4:3:2 5:0:3
E 0 4 1 . . M3:1 M4:3 .
E 1 4 0 . . M4:2 M3:1 .";
    let mut v = View::new(Runtime::load(data).unwrap());
    let size = (560, 610);
    let r = compare(&mut v, size, size);
    let id = r.scene.keys["node:label"];
    let label = r.scene.tree.get_node_context(id).unwrap().text.clone();
    for _ in 0..4 {
        v.ui.click_named("swap").unwrap();
        let r = compare(&mut v, size, size);
        assert_eq!(r.scene.keys["node:label"], id);
        assert_eq!(r.scene.tree.get_node_context(id).unwrap().text, label);
        assert_eq!((r.work.created, r.work.removed, r.work.shaped), (0, 0, 0));
    }
}

#[test]
fn input_selection_composition_and_text_wrap_erase_previous_pixels() {
    let mut v = View::new(
        Runtime::load("RSH4 1 Input\nQ s \"\"\nN I s Type here\nN L Result {s}\nS 1:0:0 2:0:1")
            .unwrap(),
    );
    let size = (390, 500);
    let px = (585, 750);
    compare(&mut v, size, px);
    v.navigate(false, 500.);
    compare(&mut v, size, px);
    v.edit(|e| e.replace("你好 👩‍💻"));
    compare(&mut v, size, px);
    v.edit(|e| e.select(3, true));
    assert!(!compare(&mut v, size, px).work.layout);
    v.edit.preedit = "輸入".into();
    compare(&mut v, size, px);
    v.edit(|e| e.replace(&"xyz ".repeat(32)));
    compare(&mut v, size, px);
    v.edit(|e| e.select(0, false));
    compare(&mut v, size, px);
    v.ui.set_text("s", "").unwrap();
    compare(&mut v, size, px);
}

#[test]
fn skipped_commits_resize_and_scale_changes_preserve_consistent_frames() {
    let data = "RSH3 1 Shared\nG a 0\nG b 1\nN D a\nN L {b}\nS 1:0:0 2:0:1 3:0:0";
    let mut v = View::new(Runtime::load(data).unwrap());
    let size = (460, 600);
    compare(&mut v, size, size);
    let rev = v.ui.revision();
    v.ui.set_many(&[("a", 12345678)]).unwrap();
    assert_eq!(v.ui.changed_labels_since(rev).unwrap().count(), 2);
    assert!(!compare(&mut v, size, size).work.reconciled);
    v.ui.set_many(&[("a", 7)]).unwrap();
    assert!(v.ui.set_many(&[("unknown", 99)]).is_err());
    assert!(!compare(&mut v, size, size).work.reconciled);
    v.ui.set_many(&[("a", 9)]).unwrap();
    v.ui.set_many(&[("b", 42)]).unwrap();
    assert!(compare(&mut v, size, size).work.reconciled);
    let small = (380, 400);
    let r = compare(&mut v, small, small);
    assert_eq!((r.work.created, r.work.shaped), (0, 0));
    assert_eq!(r.damage[0].w, small.0);
    let r = compare(&mut v, small, (760, 800));
    assert_eq!(r.damage[0].w, 760);
    assert!(r.work.shaped > 0);
}

#[test]
fn list_moves_keep_keyed_rows_and_removal_releases_them() {
    let data = "RSH5 1 Tasks\nQ draft \"\"\nJ tasks\nK 3 list\nN I draft\nN B Add\nN U tasks -\nW R\nW X {item.text}\nW B up ↑\nW B remove ×\nW E\nS 1:0:0 2:0:1 3:0:2\nA 0 1 push tasks draft";
    let mut v = View::new(Runtime::load(data).unwrap());
    let size = (450, 390);
    for label in ["Alpha", "Beta", "Gamma"] {
        v.ui.edit(0, label).unwrap();
        v.ui.submit(0).unwrap();
    }
    let key = "node:list/row:2";
    let id = compare(&mut v, size, size).scene.keys[key];
    v.ui.list_action(2, 2, ListAction::Up).unwrap();
    let r = compare(&mut v, size, size);
    assert_eq!(r.scene.keys[key], id);
    assert_eq!((r.work.created, r.work.removed), (0, 0));
    v.ui.toggle_task(2, 2).unwrap();
    let r = compare(&mut v, size, size);
    assert_eq!(r.work.shaped, 0);
    assert!(!r.work.layout);
    v.scroll = 60.;
    assert!(!compare(&mut v, size, size).work.layout);
    v.ui.remove_task(2, 2).unwrap();
    let r = compare(&mut v, size, size);
    assert!(!r.scene.keys.contains_key(key));
    assert!(r.work.removed > 0);
    assert_eq!(r.scene.order.len(), r.scene.tree.total_node_count());
}

// A non-rasterizing consumer of the same list. Check order and clip scope
// independently of Cairo, including partial replays.
#[derive(Default)]
struct Probe {
    submissions: usize,
    commands: usize,
    labels: Vec<String>,
}

impl display::Backend<layout::TextRun> for Probe {
    type Error = std::convert::Infallible;
    fn draw<'a>(
        &mut self,
        _viewport: Viewport,
        damage: &[Pixels],
        commands: impl Iterator<Item = &'a display::Command<layout::TextRun>>,
    ) -> Result<(), Self::Error> {
        use display::Command;
        assert!(!damage.is_empty());
        self.submissions += 1;
        self.commands = 0;
        self.labels.clear();
        let mut depth = 0;
        for cmd in commands {
            assert_eq!(self.commands == 0, matches!(cmd, Command::Clear(_)));
            self.commands += 1;
            match cmd {
                Command::PushClip(_) => depth += 1,
                Command::PopClip => {
                    assert!(depth > 0);
                    depth -= 1;
                }
                Command::Text { run, .. } => {
                    let text = run.layout().text().to_string();
                    assert_eq!(
                        depth,
                        if text.starts_with("Rattle Native dev") {
                            0
                        } else {
                            1
                        }
                    );
                    self.labels.push(text);
                }
                _ => {}
            }
        }
        assert_eq!(depth, 0);
        Ok(())
    }
}

#[test]
fn partial_and_complete_replay_share_one_retained_list() {
    let mut v = View::new(Runtime::load(SCORE).unwrap());
    let mut probe = Probe::default();
    draw(&mut v, 480, 600);
    draw(&mut v, 480, 600);
    let r = v.renderer.as_ref().unwrap();
    assert_eq!(r.work.recorded, 0);
    r.display.replay(&mut probe, &r.damage).unwrap();
    assert_eq!(probe.submissions, 0);

    let b = v.hits[0].bounds;
    v.mouse = (b.x + 5., b.y + 5.);
    draw(&mut v, 480, 600);
    let r = v.renderer.as_ref().unwrap();
    assert_eq!(r.work.recorded, 1);
    r.display.replay(&mut probe, &r.damage).unwrap();
    assert_eq!(probe.labels, ["Add"]);
    assert_eq!(probe.commands, r.display.stats(&r.damage).1);

    v.ui.click_named("add").unwrap();
    draw(&mut v, 480, 600);
    let r = v.renderer.as_ref().unwrap();
    assert_eq!(r.work.recorded, 2);
    r.display.replay(&mut probe, &r.damage).unwrap();
    assert_eq!(probe.labels, ["10", "Total 11"]);
    r.display
        .replay(&mut probe, &[r.display.viewport.full()])
        .unwrap();
    assert_eq!(
        probe.labels,
        ["Score", "10", "Add", "Total 11", "Static label"]
    );

    v.build_error = Some("Example diagnostic".into());
    draw(&mut v, 480, 600);
    let r = v.renderer.as_ref().unwrap();
    assert_eq!(r.work.recorded, 0);
    r.display.replay(&mut probe, &r.damage).unwrap();
    assert!(probe.labels.last().unwrap().ends_with("Example diagnostic"));
}

#[test]
fn captured_frame_survives_rewrap_and_dropping_the_view() {
    let text = "A retained paragraph that wraps to several lines when the window shrinks.";
    let mut v = View::new(Runtime::load(&SCORE.replace("Static label", text)).unwrap());
    let vp = Viewport {
        size: (480, 600),
        pixels: (600, 750),
    };
    v.draw(vp.size, vp.pixels).unwrap();
    let snapshot = v.renderer.as_ref().unwrap().display.clone();
    let original = v.backend.as_mut().unwrap().surface.data().unwrap().to_vec();
    v.draw((280, 600), (350, 750)).unwrap();
    assert_eq!(v.renderer.as_ref().unwrap().work.shaped, 0);
    drop(v);

    let mut other = CairoBackend::new(vp.pixels).unwrap();
    snapshot.replay(&mut other, &[vp.full()]).unwrap();
    assert!(original.as_slice() == &*other.surface.data().unwrap());
    let mut wrong_size = CairoBackend::new(vp.size).unwrap();
    assert!(snapshot.replay(&mut wrong_size, &[vp.full()]).is_err());
}

#[test]
fn damage_is_a_device_pixel_union_and_clip_is_local() {
    use display::{Bounds, Command, DisplayList, Ink, Layer};
    let vp = Viewport {
        size: (8, 4),
        pixels: (16, 8),
    };
    let mut cpu = CairoBackend::new(vp.pixels).unwrap();
    let mut list = DisplayList::new(vp);
    list.background.commands.push(Command::Clear(0x112233));
    list.replay(&mut cpu, &[vp.full()]).unwrap();
    let mut layer = Layer::empty();
    layer.coverage = Some(vp.full());
    layer.clipped(Bounds::new(0., 0., 8., 2.), |out| {
        out.fill(Bounds::new(0., 0., 8., 4.), 0., Ink::new(0xffffff, 0.5));
    });
    layer.fill(Bounds::new(0., 3., 8., 1.), 0., 0xaabbcc);
    list.nodes.push(layer);
    let rects = [
        Pixels {
            x: 2,
            y: 0,
            w: 8,
            h: 8,
        },
        Pixels {
            x: 6,
            y: 0,
            w: 8,
            h: 8,
        },
    ];
    list.replay(&mut cpu, &rects).unwrap();
    let bytes = cpu.surface.data().unwrap();
    let pixel = |x: usize, y: usize| u32::from_ne_bytes(bytes.as_chunks::<4>().0[16 * y + x]);
    assert_ne!(pixel(2, 0), 0xff112233);
    for x in 0..16 {
        let dirty = (2..14).contains(&x);
        assert_eq!(pixel(x, 0), if dirty { pixel(2, 0) } else { 0xff112233 });
        assert_eq!(pixel(x, 4), 0xff112233);
        assert_eq!(pixel(x, 7), if dirty { 0xffaabbcc } else { 0xff112233 });
    }
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "requires a hardware Vulkan adapter"]
fn gpu_preserves_damage_union_clip_and_alpha() {
    use display::{Bounds, Command, DisplayList, Ink, Layer};
    let vp = Viewport {
        size: (19, 4),
        pixels: (38, 8),
    };
    let mut gpu = vello_backend::VelloBackend::new(None).unwrap();
    let mut list = DisplayList::new(vp);
    list.background.commands.push(Command::Clear(0x112233));
    let damage = [
        Pixels {
            x: 2,
            y: 0,
            w: 8,
            h: 8,
        },
        Pixels {
            x: 6,
            y: 0,
            w: 8,
            h: 8,
        },
        Pixels {
            x: 21,
            y: 0,
            w: 7,
            h: 8,
        },
    ];
    assert!(list.replay(&mut gpu, &damage).is_err());
    list.replay(&mut gpu, &[vp.full()]).unwrap();
    let mut layer = Layer::empty();
    layer.coverage = Some(vp.full());
    layer.clipped(Bounds::new(0., 0., 19., 2.), |out| {
        out.fill(Bounds::new(0., 0., 19., 4.), 0., Ink::new(0xffffff, 0.5));
    });
    layer.fill(Bounds::new(0., 3., 19., 1.), 0., 0xaabbcc);
    list.nodes.push(layer);
    list.replay(&mut gpu, &damage).unwrap();
    let bytes = gpu.rgba().unwrap();
    assert_eq!(bytes.len(), 38 * 8 * 4);
    let pixel = |x: usize, y: usize| bytes.as_chunks::<4>().0[38 * y + x];
    let base = [17, 34, 51, 255];
    let blended = pixel(2, 0);
    assert!((135..=137).contains(&blended[0]));
    for x in 0..38 {
        let dirty = (2..14).contains(&x) || (21..28).contains(&x);
        assert_eq!(pixel(x, 0), if dirty { blended } else { base });
        assert_eq!(pixel(x, 4), base);
        assert_eq!(pixel(x, 7), if dirty { [170, 187, 204, 255] } else { base });
    }
    list.replay(&mut gpu, &[]).unwrap();
    assert!(bytes == gpu.rgba().unwrap());
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "requires a hardware Vulkan adapter"]
fn gpu_input_and_resize_match_full_replay() {
    let mut gpu = vello_backend::VelloBackend::new(None).unwrap();
    let mut view = View::new(
        Runtime::load("RSH4 1 Input\nQ s \"\"\nN I s Type here\nN L Result {s}\nS 1:0:0 2:0:1")
            .unwrap(),
    );
    let mut previous = None;
    let mut check = |v: &mut View, pixels| {
        v.sync();
        v.record_frame(Viewport {
            size: (390, 500),
            pixels,
        })
        .unwrap();
        let r = v.renderer.as_ref().unwrap();
        let full = [r.display.viewport.full()];
        if r.damage == full {
            previous = None;
        }
        r.display.replay(&mut gpu, &r.damage).unwrap();
        let patch = gpu.rgba().unwrap();
        r.display.replay(&mut gpu, &full).unwrap();
        let reference = gpu.rgba().unwrap();
        measure::verify_patch(previous.as_deref(), &patch, &reference, pixels.0, &r.damage)
            .unwrap();
        previous = Some(reference);
    };
    let px = (585, 750);
    check(&mut view, px);
    view.navigate(false, 500.);
    check(&mut view, px);
    view.edit(|e| e.replace("你好 rsh"));
    check(&mut view, px);
    view.edit(|e| e.select(3, true));
    check(&mut view, px);
    view.edit.preedit = "輸入".into();
    check(&mut view, px);
    view.build_error = Some("Failed build".into());
    check(&mut view, px);
    check(&mut view, (780, 1000));
    view.build_error = None;
    check(&mut view, (390, 500));
}

const SCROLL_LIST: &str = "RSH6 1 Queue
Q draft \"\"
Q query \"\"
J tasks
Y list gap=11
Y item padding=8
K 3 tasks
N I draft
N B Add
N U tasks query
W R
W X {item.text}
W B up ↑
W B remove ×
W E
N L {tasks.done} complete
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 1 push tasks draft";

fn scroll_view() -> View {
    let mut ui = Runtime::load(SCROLL_LIST).unwrap();
    for i in 1..=120 {
        ui.edit(0, &format!("Task {i}")).unwrap();
        ui.submit(0).unwrap();
    }
    View::new(ui)
}

#[test]
fn hidden_virtual_list_does_not_allocate_rows_or_leave_scroll_extent() {
    let data = SCROLL_LIST
        .replace("K 3 tasks", "Y column sm:display=none\nK 3 tasks")
        .replace("N U tasks query", "N C\nN U tasks query")
        .replace("3:0:2 4:0:3", "5:0:2 3:5:3 4:0:4");
    let mut v = View::new(Runtime::load(&data).unwrap());
    for i in 1..=120 {
        v.ui.edit(0, &format!("Task {i}")).unwrap();
        v.ui.submit(0).unwrap();
    }
    draw(&mut v, 639, 520);
    assert!(v.max_scroll > 0.);
    v.scroll = v.max_scroll;
    draw(&mut v, 640, 520);
    assert_eq!((v.scroll, v.max_scroll, v.hits.len()), (0., 0., 2));
    draw(&mut v, 639, 520);
    assert!(v.hits.len() > 2 && v.max_scroll > 0.);
}

#[test]
fn virtual_rows_match_full_layout_at_edges_and_after_resize() {
    let mut view = scroll_view();
    let mut reference = scroll_view();
    for (size, pixels) in [((470, 400), (470, 400)), ((410, 360), (615, 540))] {
        let vp = Viewport { size, pixels };
        let mut eager = render::Renderer::new(vp, layout::text_context(vp).unwrap());
        eager.scene.disable_virtualization();
        reference.renderer = Some(eager);
        reference.backend = Some(CairoBackend::new(pixels).unwrap());
        for scroll in [0., 327., 3411.5, 1e6, 58.] {
            for v in [&mut view, &mut reference] {
                v.scroll = scroll;
                v.draw(size, pixels).unwrap();
            }
            assert_eq!(view.max_scroll, reference.max_scroll);
            assert!(view.renderer.as_ref().unwrap().scene.order.len() < 130);
            assert!(reference.renderer.as_ref().unwrap().scene.order.len() > 500);
            let a = view.backend.as_mut().unwrap().surface.data().unwrap();
            let b = reference.backend.as_mut().unwrap().surface.data().unwrap();
            let diff = a.iter().zip(b.iter()).position(|(x, y)| x != y);
            assert_eq!(diff, None, "scroll {scroll}");
        }
    }
}

#[test]
fn virtual_rows_follow_focus_dispatch_and_filter() {
    let mut v = scroll_view();
    draw(&mut v, 460, 350);
    v.navigate(true, 350.);
    draw(&mut v, 460, 350);
    assert_eq!(
        v.focus,
        Some(Target::Task("tasks".into(), 120, ListAction::Remove))
    );
    for _ in 0..5 {
        v.navigate(true, 350.);
        draw(&mut v, 460, 350);
    }
    assert_eq!(
        v.focus,
        Some(Target::Task("tasks".into(), 119, ListAction::Toggle))
    );
    let b = v.focused().unwrap().bounds;
    v.mouse = (b.x + 5., b.y + 5.);
    assert_eq!(v.hit().unwrap().target, *v.focus.as_ref().unwrap());
    v.activate();
    assert!(v.ui.list_view(2).unwrap().row(118).unwrap().task.done);
    v.scroll = 0.;
    draw(&mut v, 460, 350);
    v.navigate(true, 350.);
    draw(&mut v, 460, 350);
    assert_eq!(
        v.focus,
        Some(Target::Task("tasks".into(), 118, ListAction::Remove))
    );
    assert!(v.focused().unwrap().bounds.y > 0.);
    v.ui.set_text("query", "Task 119").unwrap();
    draw(&mut v, 460, 350);
    assert!(v.focus.is_none());
    assert!(v.scroll < 100.);
    assert_eq!(v.ui.list_view(2).unwrap().len(), 1);
    v.ui.set_text("query", "").unwrap();
    draw(&mut v, 460, 350);
    assert!(v.max_scroll > 5000.);
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "requires a hardware Vulkan adapter"]
fn gpu_text_cache_matches_uncached_scroll_resize_and_restyle() {
    let mut gpu = vello_backend::VelloBackend::new(None).unwrap();
    let mut view = scroll_view();
    for (width, scale, scroll) in [
        (470, 1, 0.),
        (470, 1, 42.),
        (470, 1, 3000.),
        (280, 1, 3000.),
        (280, 2, 3000.),
    ] {
        if width == 280 && scale == 1 {
            view.ui
                .reload(&SCROLL_LIST.replace("item padding=8", "item padding=8 size=24"))
                .unwrap();
        }
        view.scroll = scroll;
        let vp = Viewport {
            size: (width, 390),
            pixels: (width * scale, 390 * scale),
        };
        view.record_frame(vp).unwrap();
        let r = view.renderer.as_ref().unwrap();
        let full = [vp.full()];
        gpu.set_cache_text(true);
        r.display.replay(&mut gpu, &full).unwrap();
        let cached = gpu.rgba().unwrap();
        let before = gpu.outline_stats();
        r.display.replay(&mut gpu, &full).unwrap();
        let after = gpu.outline_stats();
        assert!(after.0 > before.0);
        assert_eq!(after.1, before.1);
        gpu.set_cache_text(false);
        r.display.replay(&mut gpu, &full).unwrap();
        let plain = gpu.rgba().unwrap();
        measure::verify_patch(None, &cached, &plain, vp.pixels.0, &full).unwrap();
    }
}

#[test]
fn row_command_hit_and_focus_follow_the_record_after_a_move() {
    crate::bridge_record! { struct Data { id: i64, name: String } }
    crate::bridge_record! { struct Input { first: i64 } }
    crate::bridge_record! { struct Output { rows: Vec<Data> } }
    let bundle = r#"RSH10 1 Focus
V rows Data id:number,name:string
G first 8
Q status ""
K 2 rows
N B Load
N U rows -
W R
W L {item.name}
W B up Up
W A rename - status Rename
W A erase - status Delete
W E
S 1:0:0 2:0:1
T 0 0 load first:first rows:rows status"#;
    let mut ui = Runtime::load(bundle).unwrap();
    let mut bridge = crate::Bridge::default();
    bridge
        .register("load", |q: Input| {
            Ok(Output {
                rows: (q.first..=q.first + 1)
                    .map(|id| Data {
                        id,
                        name: "Same".into(),
                    })
                    .collect(),
            })
        })
        .unwrap();
    bridge
        .register_row("rename", |mut row: Data| {
            row.name = format!("Edited {}", row.id);
            Ok(crate::RowChange::Update(row))
        })
        .unwrap();
    bridge
        .register_row("erase", |_: Data| Ok(crate::RowChange::Remove))
        .unwrap();
    ui.install_bridge(bridge).unwrap();
    ui.click(0).unwrap();
    ui.wait_host().unwrap();
    let mut view = View::new(ui);
    draw(&mut view, 560, 610);
    let target = Target::Command("rows".into(), 9, "rename".into());
    let bounds = view
        .hits
        .iter()
        .find(|h| h.target == target)
        .unwrap()
        .bounds;
    view.mouse = (bounds.x + bounds.w / 2., bounds.y + bounds.h / 2.);
    assert_eq!(view.hit().unwrap().target, target);
    view.focus(Some(target.clone()));
    view.activate();
    view.ui.list_action(1, 9, ListAction::Up).unwrap();
    view.ui.wait_host().unwrap();
    compare(&mut view, (560, 610), (1120, 1220));
    assert_eq!(view.focused().unwrap().target, target);
    assert!(view.focused().unwrap().bounds.y < bounds.y);
    assert_eq!(view.ui.tasks(1).unwrap()[0].text, "Edited 9");
    assert_eq!(view.ui.tasks(1).unwrap()[1].text, "Same");
    view.navigate(false, 610.);
    assert_eq!(
        view.focused().unwrap().target,
        Target::Command("rows".into(), 9, "erase".into())
    );
    view.activate();
    view.ui.wait_host().unwrap();
    compare(&mut view, (560, 610), (1120, 1220));
    assert!(view.focused().is_none());
    assert_eq!(view.ui.tasks(1).unwrap()[0].id, 8);
}

fn chart_view() -> View {
    crate::bridge_record! { struct Point { id: i64, title: String, y: i64 } }
    crate::bridge_record! { struct Selection { mode: i64 } }
    crate::bridge_record! { struct Series { rows: Vec<Point> } }
    let mut bridge = crate::Bridge::default();
    bridge
        .register("points", |input: Selection| {
            let data: &[i64] = match input.mode {
                0 => &[],
                1 => &[0],
                2 => &[i64::MIN, 0, i64::MAX],
                _ => &[10, -7, 20, -3],
            };
            Ok(Series {
                rows: data
                    .iter()
                    .enumerate()
                    .map(|(i, &y)| Point {
                        id: i as i64 + 1,
                        title: format!("測試 {i} a very long category"),
                        y,
                    })
                    .collect(),
            })
        })
        .unwrap();
    let mut ui = Runtime::load(
        r#"RSH15 1 Plot
G mode 0
Q status ""
V rows Point id:number,title:string,y:number
N B Update
N P mode 3
N Z bar rows title y
N Z line rows id y
S 1:0:0 2:0:1 3:0:2 4:0:3
T 0 0 points mode:mode rows:rows status"#,
    )
    .unwrap();
    ui.install_bridge(bridge).unwrap();
    View::new(ui)
}

fn load_points(view: &mut View, mode: i64) {
    view.ui.set_many(&[("mode", mode)]).unwrap();
    view.ui.click(0).unwrap();
    view.ui.wait_host().unwrap();
    assert_eq!(view.ui.text("status"), Some("Ready"));
}

#[test]
fn charts_repaint_without_reflow_for_signed_single_and_empty_series() {
    let mut v = chart_view();
    for (size, pixels) in [((500, 660), (750, 990)), ((190, 660), (380, 1320))] {
        compare(&mut v, size, pixels);
        for (mode, count) in [(3, 4), (2, 3), (1, 1), (0, 0)] {
            load_points(&mut v, mode);
            let r = compare(&mut v, size, pixels);
            assert!(!r.work.layout);
            assert!(!r.damage.is_empty());
            let path = r
                .display
                .nodes
                .iter()
                .flat_map(|layer| &layer.commands)
                .find_map(|cmd| match cmd {
                    display::Command::Polyline { points, .. } => Some(points),
                    _ => None,
                });
            if count > 1 {
                let points = path.unwrap();
                assert_eq!(points.len(), count);
                assert!(points.iter().all(|(x, y)| x.is_finite() && y.is_finite()));
                if mode == 2 {
                    assert!(points[0].1 > points[1].1 && points[1].1 > points[2].1);
                }
            } else {
                assert!(path.is_none());
            }
        }
    }
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "requires a hardware Vulkan adapter"]
fn gpu_charts_match_full_replay_after_replacing_series() {
    let mut v = chart_view();
    let mut gpu = vello_backend::VelloBackend::new(None).unwrap();
    let viewport = Viewport {
        size: (500, 660),
        pixels: (750, 990),
    };
    let mut previous = None;
    for mode in [3, 2, 1, 0] {
        load_points(&mut v, mode);
        v.sync();
        v.record_frame(viewport).unwrap();
        let r = v.renderer.as_ref().unwrap();
        r.display.replay(&mut gpu, &r.damage).unwrap();
        let patch = gpu.rgba().unwrap();
        r.display.replay(&mut gpu, &[viewport.full()]).unwrap();
        let reference = gpu.rgba().unwrap();
        measure::verify_patch(
            previous.as_deref(),
            &patch,
            &reference,
            viewport.pixels.0,
            &r.damage,
        )
        .unwrap();
        previous = Some(reference);
    }
}

#[test]
fn standalone_checkbox_preserves_focus_and_paints_only_the_check() {
    let data = "RSH16 1 Test\nG flag 0\nY checkbox padding=6 accent=#008888\nK 1 flag\nN X flag Review\nS 1:0:0";
    let mut view = View::new(Runtime::load(data).unwrap());
    let size = (420, 280);
    let pixels = (630, 420);
    compare(&mut view, size, pixels);
    view.navigate(false, 280.);
    compare(&mut view, size, pixels);
    let bounds = view.hits[0].bounds;
    for expected in [1, 0] {
        view.activate();
        let frame = compare(&mut view, size, pixels);
        assert!(!frame.work.layout);
        assert_eq!(frame.work.recorded, 1);
        assert_eq!(view.ui.value("flag"), Some(expected));
        assert_eq!(view.focused().unwrap().bounds, bounds);
    }
}

const POPUPS: &str = r#"RSH17 1 Popups
G n 3
K 1 reset
K 2 menu
K 3 help
K 4 tip
N O dialog Reset|Reset counter?|This clears the counter.|Cancel|Reset
N O select n|Zero|One|Two|Three|Four|Five|Six|Seven|Eight|Nine
N O popover Help|About|A useful piece of information.
N O tooltip Count|Increment the counter
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 0 set n 0
A 0 3 add n 1"#;

fn popup_key(view: &mut View, key: Key, shift: bool) {
    view.popup_key(view.ui.popup().unwrap(), key, shift, false, 520.);
}

#[test]
fn modal_focus_wraps_and_restores_without_background_activation() {
    let mut v = View::new(Runtime::load(POPUPS).unwrap());
    let size = (450, 520);
    let pixels = (675, 780);
    compare(&mut v, size, pixels);
    v.navigate(false, 520.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.popup().unwrap().focus, 0);
    popup_key(&mut v, Key::Tab, true);
    let frame = compare(&mut v, size, pixels);
    assert_eq!(frame.damage.len(), 1);
    assert!(frame.damage[0].h < pixels.1);
    assert_eq!(frame.work.recorded, 0);
    assert_eq!(v.ui.popup().unwrap().focus, 1);
    popup_key(&mut v, Key::Tab, false);
    assert_eq!(v.ui.popup().unwrap().focus, 0);
    popup_key(&mut v, Key::Escape, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.focus, Some(Target::Button("reset".into())));
    v.activate();
    compare(&mut v, size, pixels);
    let confirm = v.floating.hits[1].1;
    let point = (confirm.x + 5., confirm.y + 5.);
    v.popup_down(point);
    v.popup_up((1., 1.));
    assert!(v.ui.popup().is_some());
    v.popup_down((1., 1.));
    assert!(v.ui.popup().is_none());
    assert!(v.pressed.is_none());
    assert_eq!(v.ui.value("n"), Some(3));
    v.activate();
    compare(&mut v, size, pixels);
    v.popup_down(point);
    v.popup_up(point);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("n"), Some(0));
    assert_eq!(v.focused().unwrap().slot, 0);
}

#[test]
fn select_clips_long_lists_and_popover_tab_moves_to_tooltip() {
    let mut v = View::new(Runtime::load(POPUPS).unwrap());
    let size = (440, 520);
    compare(&mut v, size, size);
    v.navigate(false, 520.);
    v.navigate(false, 520.);
    v.activate();
    for key in [Key::Home, Key::Down, Key::End] {
        popup_key(&mut v, key, false);
        compare(&mut v, (184, 175), (368, 350));
        let b = v.floating.panel.unwrap();
        assert!(b.x >= 0. && b.y >= 0. && b.x + b.w <= 184. && b.y + b.h <= 175.);
        let current = v.ui.popup().unwrap().focus;
        assert!(v.floating.hits.iter().any(|(i, _)| *i == current));
        assert_eq!(v.ui.value("n"), Some(3));
    }
    popup_key(&mut v, Key::Return, false);
    compare(&mut v, size, size);
    assert_eq!(v.ui.value("n"), Some(9));
    assert_eq!(v.ui.overlay(1).unwrap().label(), "Nine");
    v.navigate(false, 520.);
    v.activate();
    compare(&mut v, size, size);
    assert!(v.floating.panel.is_some());
    popup_key(&mut v, Key::Tab, false);
    compare(&mut v, size, size);
    assert!(v.ui.popup().is_none());
    assert_eq!(v.focused().unwrap().slot, 3);
    assert!(matches!(
        v.layer_state(500.).unwrap().content,
        crate::Overlay::Tooltip { .. }
    ));
    assert!(v.floating.hits.is_empty());
    v.activate();
    compare(&mut v, size, size);
    assert!(v.layer_state(500.).is_none());
    assert_eq!(v.ui.value("n"), Some(10));
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "requires a hardware Vulkan adapter"]
fn gpu_overlay_dismissal_clears_the_transient_layer() {
    let mut v = View::new(Runtime::load(POPUPS).unwrap());
    let mut gpu = vello_backend::VelloBackend::new(None).unwrap();
    let vp = Viewport {
        size: (440, 520),
        pixels: (660, 780),
    };
    let mut previous = None;
    let mut frame = |view: &mut View| {
        view.record_frame(vp).unwrap();
        let r = view.renderer.as_ref().unwrap();
        r.display.replay(&mut gpu, &r.damage).unwrap();
        let patch = gpu.rgba().unwrap();
        r.display.replay(&mut gpu, &[vp.full()]).unwrap();
        let full = gpu.rgba().unwrap();
        measure::verify_patch(previous.as_deref(), &patch, &full, vp.pixels.0, &r.damage).unwrap();
        previous = Some(full);
        patch
    };
    v.keyboard_focus = true;
    v.focus(Some(Target::Button("reset".into())));
    let base = frame(&mut v);
    v.activate();
    let open = frame(&mut v);
    assert!(open.iter().zip(&base).any(|(a, b)| a.abs_diff(*b) > 32));
    popup_key(&mut v, Key::Tab, false);
    frame(&mut v);
    popup_key(&mut v, Key::Escape, false);
    let closed = frame(&mut v);
    let max = measure::verify_patch(None, &closed, &base, vp.pixels.0, &[vp.full()]).unwrap();
    eprintln!("overlay dismissal max channel difference {max}/255");

    let mut search = View::new(Runtime::load(SEARCHABLE).unwrap());
    let base = frame(&mut search);
    search.open_command();
    frame(&mut search);
    for text in ["add", " two", "!", "台"] {
        search.edit_query(|e| e.replace(text));
        frame(&mut search);
    }
    popup_key(&mut search, Key::Escape, false);
    let closed = frame(&mut search);
    measure::verify_patch(None, &closed, &base, vp.pixels.0, &[vp.full()]).unwrap();

    let mut menu = View::new(Runtime::load(MENUS).unwrap());
    menu.keyboard_focus = true;
    menu.focus(Some(Target::Button("actions".into())));
    let base = frame(&mut menu);
    menu.activate();
    frame(&mut menu);
    popup_key(&mut menu, Key::End, false);
    frame(&mut menu);
    popup_key(&mut menu, Key::Escape, false);
    let closed = frame(&mut menu);
    measure::verify_patch(None, &closed, &base, vp.pixels.0, &[vp.full()]).unwrap();

    let mut layers = View::new(Runtime::load(LAYERED).unwrap());
    layers.ui.click(0).unwrap();
    let base = frame(&mut layers);
    layers.activate();
    frame(&mut layers);
    popup_key(&mut layers, Key::End, false);
    frame(&mut layers);
    popup_key(&mut layers, Key::Escape, false);
    let closed = frame(&mut layers);
    measure::verify_patch(None, &closed, &base, vp.pixels.0, &[vp.full()]).unwrap();

    let mut form = View::new(Runtime::load(COMPOUND).unwrap());
    form.keyboard_focus = true;
    form.focus(Some(Target::Button("edit".into())));
    let base = frame(&mut form);
    form.activate();
    frame(&mut form);
    form.edit.preedit = "字".into();
    frame(&mut form);
    form.edit.preedit.clear();
    form.navigate(false, 520.);
    frame(&mut form);
    form.dismiss_dialog();
    let closed = frame(&mut form);
    measure::verify_patch(None, &closed, &base, vp.pixels.0, &[vp.full()]).unwrap();
}

#[test]
fn menu_focus_and_tooltip_repaint_only_the_floating_bounds() {
    let mut v = View::new(Runtime::load(POPUPS).unwrap());
    let size = (520, 610);
    let pixels = (780, 915);
    compare(&mut v, size, pixels);
    v.navigate(false, 610.);
    v.navigate(false, 610.);
    v.activate();
    compare(&mut v, size, pixels);
    for key in [Key::End, Key::Up, Key::Home, Key::Down] {
        popup_key(&mut v, key, false);
        let frame = compare(&mut v, size, pixels);
        assert_eq!(frame.damage.len(), 1);
        assert!(frame.damage[0].w < pixels.0 && frame.damage[0].h < pixels.1);
        assert_eq!(frame.work.recorded, 0);
    }
    popup_key(&mut v, Key::Escape, false);
    compare(&mut v, size, pixels);
    v.keyboard_focus = false;
    let tip = v.hits[3].bounds;
    v.mouse = (tip.x + 4., tip.y + 4.);
    compare(&mut v, size, pixels);
    assert!(v.floating.panel.is_some());
    v.mouse = (-1., -1.);
    let frame = compare(&mut v, size, pixels);
    assert!(frame.damage.iter().all(|rect| rect.h < pixels.1));
    assert!(v.floating.panel.is_none());
}

const COMPOUND: &str = r#"RSH18 1 Preferences
Q name ""
G n 0
K 1 edit
K 4 field
N M Settings
N C
N T Workspace name
N I name
N B Clear
N K Close
N W Apply
N L {name}
N B Outside
S 1:0:0 2:1:1 3:2:2 4:2:3 5:2:4 6:2:5 7:2:6 8:0:7 9:0:8
A 0 4 clear name
A 0 6 add n 1
A 0 8 add n 10"#;

#[test]
fn responsive_visibility_releases_hidden_menu_and_dialog_content() {
    let menu = POPUPS.replace("K 1 reset", "Y @menu sm:display=none\nK 1 reset");
    let mut v = View::new(Runtime::load(&menu).unwrap());
    draw(&mut v, 639, 610);
    v.navigate(false, 610.);
    v.navigate(false, 610.);
    v.activate();
    draw(&mut v, 639, 610);
    assert!(v.ui.popup().is_some());
    draw(&mut v, 640, 610);
    assert!(v.ui.popup().is_none() && v.focus.is_none());

    let dialog = COMPOUND.replace("K 1 edit", "Y column sm:display=none\nK 1 edit");
    let mut v = View::new(Runtime::load(&dialog).unwrap());
    draw(&mut v, 639, 500);
    v.navigate(false, 500.);
    v.activate();
    draw(&mut v, 639, 500);
    assert!(v.ui.dialog().is_some() && v.ime.is_some());
    draw(&mut v, 640, 500);
    assert!(v.ui.dialog().is_none() && v.ime.is_none());
    assert_eq!(v.focused().unwrap().slot, 0);
}

#[test]
fn compound_dialog_edits_in_place_and_restores_focus_at_fractional_scale() {
    let mut v = View::new(Runtime::load(COMPOUND).unwrap());
    let size = (520, 500);
    let pixels = (780, 750);
    compare(&mut v, size, pixels);
    assert_eq!(v.hits.len(), 2);
    v.navigate(false, 500.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.hits.len(), 4);
    assert_eq!(v.focused().unwrap().slot, 3);
    assert!(v.ime.is_some());
    v.edit.preedit = "ㄊ".into();
    compare(&mut v, size, pixels);
    v.edit.preedit.clear();
    v.edit(|e| e.replace("台北"));
    let r = compare(&mut v, size, pixels);
    assert!(r.damage.iter().all(|rect| rect.h < pixels.1));
    assert_eq!(v.ui.text("name"), Some("台北"));
    v.navigate(false, 500.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.dialog(), Some(0));
    assert_eq!(v.ui.text("name"), Some(""));
    v.navigate(true, 500.);
    v.navigate(true, 500.);
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 6);
    v.navigate(false, 500.);
    assert_eq!(v.focused().unwrap().slot, 3);
    v.navigate(true, 500.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 0);
    assert_eq!(v.ui.value("n"), Some(1));
    assert!(v.ime.is_none());
    v.ui.set_text("name", "hidden field").unwrap();
    compare(&mut v, size, pixels);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.edit.text, "hidden field");
    v.edit.select(2, false);
    v.dismiss_dialog();
    compare(&mut v, size, pixels);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.edit.cursor, 2);
}

#[test]
fn short_dialog_scroll_and_clipped_hits_are_isolated_from_page() {
    let mut v = View::new(Runtime::load(COMPOUND).unwrap());
    let size = (320, 160);
    compare(&mut v, size, size);
    v.navigate(false, 160.);
    let page = v.scroll;
    v.activate();
    compare(&mut v, size, size);
    v.navigate(true, 160.);
    compare(&mut v, size, size);
    let d = v.dialog.as_ref().unwrap();
    assert!(d.scroll > 0.);
    assert_eq!(v.scroll, page);
    let b = v.focused().unwrap().bounds;
    v.mouse = (b.x + 5., b.y + 5.);
    assert_eq!(v.hit().unwrap().slot, 6);
    let input = v.hits[0].bounds;
    v.mouse = (input.x + 5., input.y + 5.);
    assert!(v.hit().is_none());
    v.navigate(false, 160.);
    compare(&mut v, size, size);
    let input = v.focused().unwrap().bounds;
    let clip = v.dialog.as_ref().unwrap().bounds;
    assert!(input.y >= clip.y && input.y + input.h <= clip.y + clip.h);
    v.dismiss_dialog();
    compare(&mut v, size, size);
    assert_eq!(v.scroll, page);
    assert_eq!(v.focused().unwrap().slot, 0);
}

const MENUS: &str = r#"RSH19 1 Planner
G minutes 25
Y @reset color=#BE123C
K 2 actions
K 5 reset
N O choices minutes|Choose|15|Short|25|Medium|45|Long
N Y Actions
N A Add one
N A Add two
N F Clear
S 1:0:0 2:0:1 3:2:2 4:2:3 5:2:4
A 0 2 add minutes 1
A 0 3 add minutes 2
A 0 4 set minutes 0"#;

#[test]
fn compound_menus_keep_hidden_items_out_of_tab_order_and_dispatch_one_edge() {
    let mut v = View::new(Runtime::load(MENUS).unwrap());
    let size = (410, 430);
    let pixels = (615, 645);
    compare(&mut v, size, pixels);
    assert_eq!(v.hits.len(), 2);
    v.navigate(false, 430.);
    v.activate();
    popup_key(&mut v, Key::End, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("minutes"), Some(25));
    popup_key(&mut v, Key::Return, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("minutes"), Some(45));
    v.navigate(false, 430.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.floating.hits.len(), 3);
    popup_key(&mut v, Key::End, false);
    let r = compare(&mut v, size, pixels);
    assert_eq!(r.work.recorded, 0);
    assert_eq!(v.ui.popup().unwrap().focus, 2);
    popup_key(&mut v, Key::Escape, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 1);
    assert_eq!(v.ui.value("minutes"), Some(45));
    v.activate();
    compare(&mut v, size, pixels);
    let b = v.floating.hits[1].1;
    let point = (b.x + 8., b.y + 8.);
    v.popup_down(point);
    v.popup_up(point);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("minutes"), Some(47));
    assert_eq!(v.ui.overlay(0).unwrap().label(), "Choose");
    v.activate();
    popup_key(&mut v, Key::Tab, true);
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 0);
    assert!(v.ui.popup().is_none());
}

const LAYERED: &str = r#"RSH20 1 Layers
G minutes 25
K 1 plan
N M Schedule
N C
N T Minutes
N O choices minutes|Choose|15|Short|25|Medium|45|Long
N Y Sessions
N A Add
N F Reset
N K Done
N B Background
S 1:0:0 2:1:1 3:2:2 4:2:3 5:2:4 6:5:5 7:5:6 8:2:7 9:0:8
A 0 5 add minutes 1
A 0 6 set minutes 0
A 0 8 set minutes 99"#;

#[test]
fn menu_navigation_reuses_dialog_and_limits_tab_and_pointer_routing() {
    let mut v = View::new(Runtime::load(LAYERED).unwrap());
    let size = (480, 520);
    let pixels = (720, 780);
    compare(&mut v, size, pixels);
    v.navigate(false, 520.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 3);
    v.activate();
    compare(&mut v, size, pixels);
    popup_key(&mut v, Key::End, false);
    let r = compare(&mut v, size, pixels);
    assert_eq!(r.work.recorded, 0);
    assert!(r.damage.len() == 1 && r.damage[0].h < 300);
    assert_eq!(v.ui.value("minutes"), Some(25));
    popup_key(&mut v, Key::Escape, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 3);
    v.activate();
    popup_key(&mut v, Key::Tab, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 4);
    v.activate();
    compare(&mut v, size, pixels);
    let b = v.floating.hits[0].1;
    let p = (b.x + 8., b.y + 8.);
    v.popup_down(p);
    v.popup_up(p);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("minutes"), Some(26));
    assert_eq!(v.focused().unwrap().slot, 4);
    v.activate();
    compare(&mut v, size, pixels);
    v.popup_down((2., 2.));
    compare(&mut v, size, pixels);
    assert!(v.ui.popup().is_none());
    assert!(v.pressed.is_none());
    assert_eq!(v.ui.dialog(), Some(0));
    assert_eq!(v.hits.len(), 3);
    v.activate();
    popup_key(&mut v, Key::Tab, true);
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 3);
    v.navigate(true, 520.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.focused().unwrap().slot, 0);
}

#[test]
fn open_menu_reanchors_after_resize_and_refreshes_on_live_data_changes() {
    let mut v = View::new(Runtime::load(LAYERED).unwrap());
    v.ui.click(0).unwrap();
    v.ui.click(4).unwrap();
    compare(&mut v, (500, 600), (500, 600));
    let size = (280, 166);
    compare(&mut v, size, size);
    let anchor = v.layer_state(500.).unwrap().anchor;
    assert_eq!(v.focused().unwrap().slot, 4);
    let clip = v.dialog.as_ref().unwrap().bounds;
    assert!(anchor.y >= clip.y && anchor.y + anchor.h <= clip.y + clip.h);
    v.ui.set_many(&[("minutes", 45)]).unwrap();
    assert!(compare(&mut v, size, size).work.recorded > 0);
    popup_key(&mut v, Key::End, false);
    assert_eq!(compare(&mut v, size, size).work.recorded, 0);
    assert_eq!(v.ui.value("minutes"), Some(45));
    popup_key(&mut v, Key::Return, false);
    compare(&mut v, size, size);
    assert_eq!(v.ui.value("minutes"), Some(0));
    assert_eq!(v.ui.dialog(), Some(0));
}

const SEARCHABLE: &str = r#"RSH21 1 Find
Q note "Desk"
G n 2
N I note
N O combo n|Choose|Find|No results|1|Design system|2|Mobile design|7|台北工作室
N Q Actions|Search actions|Nothing found
N A Add one
N A Add two
N A Reset
S 1:0:0 2:0:1 3:0:2 4:3:3 5:3:4 6:3:5
A 0 3 add n 1
A 0 4 add n 2
A 0 5 set n 0"#;

#[test]
fn filtered_hits_and_ime_share_the_same_search_editor() {
    let mut v = View::new(Runtime::load(SEARCHABLE).unwrap());
    let size = (450, 500);
    let pixels = (675, 750);
    compare(&mut v, size, pixels);
    v.navigate(false, 500.);
    v.navigate(false, 500.);
    v.activate();
    compare(&mut v, size, pixels);
    assert!(v.ime.is_some());
    v.edit_query(|e| e.preedit = "台".into());
    compare(&mut v, size, pixels);
    popup_key(&mut v, Key::Return, false);
    assert_eq!(v.ui.popup().unwrap().count, 3);
    assert_eq!(v.ui.popup_query(), Some(""));
    v.edit_query(|e| e.replace("台北"));
    compare(&mut v, size, pixels);
    assert_eq!(v.floating.hits.len(), 1);
    let b = v.floating.hits[0].1;
    let point = (b.x + 6., b.y + 6.);
    v.popup_down(point);
    v.popup_up(point);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("n"), Some(7));
    assert_eq!(v.focused().unwrap().slot, 1);
    assert!(v.ime.is_none());
}

#[test]
fn command_shortcut_restores_input_selection_and_empty_results_are_inert() {
    let mut v = View::new(Runtime::load(SEARCHABLE).unwrap());
    let size = (410, 460);
    compare(&mut v, size, size);
    v.navigate(false, 460.);
    v.edit.select(2, false);
    v.open_command();
    compare(&mut v, size, size);
    v.edit_query(|e| e.replace("not here"));
    compare(&mut v, size, size);
    assert!(v.floating.hits.is_empty());
    for key in [Key::Down, Key::Up, Key::Tab, Key::Return, Key::Space] {
        popup_key(&mut v, key, false);
        assert_eq!(v.ui.popup().unwrap().count, 0);
    }
    v.edit_query(|e| {
        e.select(0, true);
        e.replace("two");
    });
    compare(&mut v, size, size);
    assert_eq!(v.floating.hits.len(), 1);
    popup_key(&mut v, Key::Return, false);
    compare(&mut v, size, size);
    assert_eq!(v.ui.value("n"), Some(4));
    assert_eq!(v.focused().unwrap().slot, 0);
    assert_eq!(v.edit.cursor, 2);
    assert_eq!(v.edit.text, "Desk");
    v.open_command();
    compare(&mut v, size, size);
    assert_eq!(v.ui.popup_query(), Some(""));
    let badge = v.floating.search.escape.unwrap();
    let point = (badge.x + 4., badge.y + 4.);
    v.popup_down(point);
    v.popup_up(point);
    compare(&mut v, size, size);
    assert!(v.ui.popup().is_none());
    assert_eq!(v.focused().unwrap().slot, 0);
}

#[test]
fn command_shortcut_uses_only_the_active_dialog_and_returns_to_its_editor() {
    let data = r#"RSH21 1 Scope
Q note "Desk"
G n 0
N Q Page|Find|Empty
N A Add
N M Edit
N C
N I note
N Q Form|Find|Empty
N A Add two
S 1:0:0 2:1:1 3:0:2 4:3:3 5:4:4 6:4:5 7:6:6
A 0 1 add n 1
A 0 6 add n 2"#;
    let mut v = View::new(Runtime::load(data).unwrap());
    let size = (460, 450);
    v.ui.click(2).unwrap();
    compare(&mut v, size, size);
    v.open_command();
    compare(&mut v, size, size);
    assert_eq!(v.ui.popup().unwrap().slot, 5);
    v.edit_query(|e| e.replace("two"));
    compare(&mut v, size, size);
    popup_key(&mut v, Key::Return, false);
    compare(&mut v, size, size);
    assert_eq!(v.ui.value("n"), Some(2));
    assert_eq!(v.ui.dialog(), Some(2));
    assert_eq!(v.focused().unwrap().slot, 4);
    assert!(v.ime.is_some());
}

#[test]
fn collection_picker_only_paints_the_visible_window_and_tracks_ids_across_pages() {
    crate::bridge_record! { struct Data { id: i64, title: String } }
    crate::bridge_record! { struct Input { count: i64 } }
    crate::bridge_record! { struct Output { rows: Vec<Data> } }
    let bundle = r#"RSH22 1 Library
V rows Data id:number,title:string
G selected 9999
G order 1
G count 10000
Q status ""
N O pick rows - - id @order|title|Choose|Search|Empty|bind selected
N O pick rows - - id @order|title|Edit|Search|Empty|requestRow rename - status
N B Load
S 1:0:0 2:0:1 3:0:2
T 0 2 load count:count rows:rows status"#;
    let mut ui = Runtime::load_with_list_limit(bundle, None, 10_000).unwrap();
    let mut bridge = crate::Bridge::default();
    bridge
        .register("load", |input: Input| {
            Ok(Output {
                rows: (1..=input.count)
                    .map(|id| Data {
                        id,
                        title: format!("Task {id:05}"),
                    })
                    .collect(),
            })
        })
        .unwrap();
    bridge
        .register_row("rename", |mut row: Data| {
            row.title = format!("Edited {}", row.id);
            Ok(crate::RowChange::Update(row))
        })
        .unwrap();
    ui.install_bridge(bridge).unwrap();
    ui.click(2).unwrap();
    ui.wait_host().unwrap();
    let mut v = View::new(ui);
    let size = (450, 520);
    let pixels = (675, 780);
    compare(&mut v, size, pixels);
    v.navigate(false, 520.);
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.popup().unwrap().focus, 9998);
    assert_eq!(v.floating.hits.len(), 7);
    assert_eq!(v.query_paint(520.).unwrap().labels.len(), 7);
    assert_eq!(v.query_paint(180.).unwrap().labels.len(), 2);
    popup_key(&mut v, Key::PageUp, false);
    assert_eq!(v.ui.popup().unwrap().focus, 9991);
    compare(&mut v, size, pixels);
    popup_key(&mut v, Key::PageDown, false);
    v.edit_query(|e| e.replace("tsk"));
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.popup().unwrap().count, 10_000);
    assert_eq!(v.query_paint(520.).unwrap().rows.len(), 7);
    let b = v.floating.hits[2].1;
    let point = (b.x + 6., b.y + 6.);
    v.popup_down(point);
    v.ui.set_many(&[("order", -1)]).unwrap();
    compare(&mut v, size, pixels);
    v.popup_up(point);
    assert_eq!(v.ui.popup().unwrap().focus, 9999);
    assert_eq!(v.ui.value("selected"), Some(9999));
    popup_key(&mut v, Key::Return, false);
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("selected"), Some(1));
    v.open_command();
    compare(&mut v, size, pixels);
    assert!(v.ui.popup().unwrap().modal);
    v.edit_query(|e| e.replace("tsk00001"));
    compare(&mut v, size, pixels);
    assert_eq!(v.floating.hits.len(), 1);
    popup_key(&mut v, Key::Return, false);
    v.ui.wait_host().unwrap();
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.overlay(0).unwrap().label(), "Edited 1");
    assert_eq!(v.focused().unwrap().slot, 0);
}

#[test]
fn table_keeps_a_bounded_window_and_selects_by_id_after_paging_and_sorting() {
    crate::bridge_record! { struct Data { id: i64, title: String } }
    crate::bridge_record! { struct Input { count: i64 } }
    crate::bridge_record! { struct Output { rows: Vec<Data> } }
    let bundle = r#"RSH23 1 Table
V rows Data id:number,title:string
G selected 0
G count 10000
Q status ""
Q filter ""
K 1 grid
N J rows filter|selected 6|title 4 Title|id 1 ID
N B Load
N L {selected}
S 1:0:0 2:0:1 3:0:2
T 0 1 load count:count rows:rows status"#;
    let mut ui = Runtime::load_with_list_limit(bundle, None, 10_000).unwrap();
    let mut bridge = crate::Bridge::default();
    bridge
        .register("load", |input: Input| {
            Ok(Output {
                rows: (1..=input.count)
                    .map(|id| Data {
                        id,
                        title: format!("Native desktop library {id:05}"),
                    })
                    .collect(),
            })
        })
        .unwrap();
    ui.install_bridge(bridge).unwrap();
    let mut v = View::new(ui);
    let size = (480, 540);
    let pixels = (720, 810);
    compare(&mut v, size, pixels);
    assert_eq!(v.hits.len(), 3);
    v.ui.click(1).unwrap();
    v.ui.wait_host().unwrap();
    assert!(compare(&mut v, size, pixels).work.shaped < 20);
    assert_eq!(v.hits.len(), 9);
    let header = v.hits[0].bounds;
    v.navigate(false, 540.);
    assert!(v.table_key(Key::Right, 540.));
    assert_eq!(v.focus, Some(Target::Header("grid".into(), "id".into())));
    v.activate();
    v.activate();
    compare(&mut v, size, pixels);
    assert!(v.table_key(Key::Down, 540.));
    assert_eq!(v.ui.value("selected"), Some(10_000));
    compare(&mut v, size, pixels);
    for (key, id) in [
        (Key::End, 1),
        (Key::PageUp, 7),
        (Key::Home, 10_000),
        (Key::PageDown, 9994),
        (Key::Down, 9993),
    ] {
        assert!(v.table_key(key, 540.));
        assert!(compare(&mut v, size, pixels).work.shaped < 20);
        assert_eq!(v.hits[0].bounds, header);
        assert_eq!(
            v.focused().unwrap().target,
            Target::TableRow("grid".into(), id)
        );
        assert_eq!(v.ui.value("selected"), Some(id as i64));
    }
    v.navigate(false, 540.);
    assert_eq!(v.focused().unwrap().slot, 1);
    v.navigate(true, 540.);
    assert_eq!(
        v.focused().unwrap().target,
        Target::TableRow("grid".into(), 9993)
    );
    v.navigate(true, 540.);
    assert_eq!(
        v.focused().unwrap().target,
        Target::Header("grid".into(), "id".into())
    );
    let row = v.hits[2].bounds;
    v.mouse = (row.x + row.w - 10., row.y + 8.);
    let target = v.hit().unwrap().target.clone();
    assert_eq!(target, Target::TableRow("grid".into(), 9998));
    v.focus(Some(target));
    v.activate();
    compare(&mut v, size, pixels);
    assert_eq!(v.ui.value("selected"), Some(9998));
    v.ui.scroll_table(0, 5000).unwrap();
    compare(&mut v, size, pixels);
    assert!(v.focus.is_none());
    v.ui.set_text("filter", "no matches").unwrap();
    compare(&mut v, size, pixels);
    assert_eq!(v.hits.len(), 3);
    v.ui.set_text("filter", "").unwrap();
    compare(&mut v, (320, 540), (480, 810));
    assert_eq!(v.ui.value("selected"), Some(9998));
    assert_eq!(v.hits.len(), 9);
}

#[cfg(feature = "sqlite")]
#[test]
fn paged_filter_draft_tracks_ime_focus_and_retained_rendering() {
    let data = r#"RSH24 1 Search
V books Book id:number,title:string
Q term ""
G selected 0
P books test
B matches count books term - - all
K 1 first
K 2 second
N I term
N I term
N G books term|selected 2|title 1 Title
N L {matches}
S 1:0:0 2:0:1 3:0:2 4:0:3"#;
    let dir = std::env::temp_dir().join(format!("rsh-draft-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut view = View::new(Runtime::load_in(data, &dir).unwrap());
    let size = (510, 550);
    let pixels = (765, 825);
    compare(&mut view, size, pixels);
    view.navigate(false, 550.);
    view.edit(|e| e.replace("台北"));
    view.edit.preedit = "書".into();
    let renderer = compare(&mut view, size, pixels);
    assert!(!renderer.work.reconciled);
    for key in ["node:first", "node:second"] {
        let id = renderer.scene.keys[key];
        let p = renderer.scene.tree.get_node_context(id).unwrap();
        assert!(p.pending);
        assert_eq!(p.text.as_ref().unwrap().text().as_str(), "台北");
    }
    assert!(view.ime.is_some());
    assert_eq!(view.ui.text("term"), Some(""));
    view.navigate(false, 550.);
    assert_eq!(view.edit.text, "台北");
    view.edit(|e| e.replace("書"));
    compare(&mut view, size, pixels);
    view.navigate(true, 550.);
    assert_eq!(view.edit.text, "台北書");
    view.edit(|e| {
        e.anchor = 0;
        e.replace("");
    });
    compare(&mut view, size, pixels);
    assert!(!view.ui.filters_pending());
    view.edit(|e| e.replace("Rust"));
    compare(&mut view, size, pixels);
    let timeout = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while view.ui.filters_pending() {
        assert!(std::time::Instant::now() < timeout);
        view.ui.poll_filters().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let renderer = compare(&mut view, size, pixels);
    let id = renderer.scene.keys["node:first"];
    assert!(!renderer.scene.tree.get_node_context(id).unwrap().pending);
    assert_eq!(view.ui.text("term"), Some("Rust"));
    drop(view);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(feature = "sqlite")]
#[test]
fn paged_cell_drafts_save_by_id_and_keep_invalid_numbers_for_correction() {
    let data = r#"RSH24 1 Edit
V books Book id:number,title:string,pages:number
G selected 0
P books test
K 1 grid
N G books -|selected 2|id 1 ID|title! 3 Title|pages! 1 Pages
S 1:0:0"#;
    let dir = std::env::temp_dir().join(format!("rsh-cell-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    drop(Runtime::load_in(data, &dir).unwrap());
    let db = rusqlite::Connection::open(dir.join("test/books.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO records VALUES(17,0,0,50,'Book'); UPDATE metadata SET last_id=17;",
    )
    .unwrap();
    let mut view = View::new(Runtime::load_in(data, &dir).unwrap());
    let size = (530, 420);
    let pixels = (795, 630);
    compare(&mut view, size, pixels);
    view.focus(Some(Target::TableRow("grid".into(), 17)));
    assert!(!view.start_cell(Some(view.hits[0].bounds.x + 5.)));
    assert!(view.start_cell(None));
    let edit = &mut view.cell.as_mut().unwrap().edit;
    edit.preedit = "書".into();
    compare(&mut view, size, pixels);
    assert!(view.ime.is_some());
    view.cell.as_mut().unwrap().edit.replace("書架");
    view.advance_cell(false);
    assert_eq!(view.ui.value("selected"), Some(17));
    let edit = &mut view.cell.as_mut().unwrap().edit;
    assert_eq!(edit.text, "50");
    edit.replace("invalid");
    view.save_cell();
    assert!(view.error.is_some());
    assert_eq!(view.cell.as_ref().unwrap().edit.text, "invalid");
    assert!(view.error.as_deref().unwrap().contains("Row #17 · pages"));
    compare(&mut view, size, pixels);
    let edit = &mut view.cell.as_mut().unwrap().edit;
    edit.anchor = 0;
    edit.replace("125");
    view.save_cell();
    assert!(view.cell.is_none());
    assert!(view.error.is_none());
    compare(&mut view, size, pixels);
    assert!(view.ime.is_none());
    assert_eq!(
        db.query_row(
            "SELECT f1_title,f0_pages FROM records WHERE id=17",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        )
        .unwrap(),
        ("書架".into(), 125)
    );
    drop(view);
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "uses bundles from tests/conformance/window.sh"]
fn conformance_window_replay() {
    let root = std::path::PathBuf::from(std::env::var_os("RATTLE_CONFORMANCE_DIR").unwrap());
    let size = (600, 420);
    for (name, slots, states) in [
        (
            "counter",
            &[3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 4][..],
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 7, 0][..],
        ),
        ("styled", &[2, 2, 3, 4], &[1, 2, 1, 0]),
        ("alternate", &[4, 2, 2, 2, 2, 4, 0], &[0, 1, 2, 3, 3, 2, 1]),
        ("board", &[5, 8, 5, 8], &[1, 0, 1, 0]),
    ] {
        let bundle = std::fs::read_to_string(root.join(format!("{name}.rshb"))).unwrap();
        let mut view = View::new(Runtime::load(&bundle).unwrap());
        compare(&mut view, size, size);
        for (&slot, &state) in slots.iter().zip(states) {
            let bounds = view
                .hits
                .iter()
                .find(|hit| hit.slot == slot)
                .unwrap()
                .bounds;
            view.mouse = (bounds.x + bounds.w / 2., bounds.y + bounds.h / 2.);
            let hit = view.hit().unwrap();
            assert_eq!(hit.slot, slot);
            view.focus(Some(hit.target.clone()));
            view.activate();
            assert!(view.error.is_none());
            assert_eq!(view.ui.state(), state);
            compare(&mut view, size, size);
        }
    }

    // Check the same tab order and keyed focus across a resize and reparent.
    for name in ["styled", "board"] {
        let bundle = std::fs::read_to_string(root.join(format!("{name}.rshb"))).unwrap();
        let mut view = View::new(Runtime::load(&bundle).unwrap());
        compare(&mut view, size, size);
        view.navigate(false, 420.);
        if name == "styled" {
            assert_eq!(view.focused().unwrap().slot, 2);
            view.navigate(true, 420.);
            assert_eq!(view.focused().unwrap().slot, 4);
            view.navigate(false, 420.);
            assert_eq!(view.focused().unwrap().slot, 2);
        } else {
            assert_eq!(view.focused().unwrap().slot, 5);
        }
        compare(&mut view, size, size);
        view.activate();
        assert_eq!(view.ui.state(), 1);
        for viewport in [(400, 420), (800, 520), size] {
            compare(&mut view, viewport, viewport);
            let expected = if name == "styled" { 2 } else { 8 };
            assert_eq!(view.focused().unwrap().slot, expected);
        }
        view.activate();
        assert_eq!(view.ui.state(), if name == "styled" { 2 } else { 0 });
        compare(&mut view, size, size);
    }

    for name in ["mirror", "form"] {
        let bundle = std::fs::read_to_string(root.join(format!("{name}.rshb"))).unwrap();
        let mut view = View::new(Runtime::load(&bundle).unwrap());
        compare(&mut view, size, size);
        view.navigate(false, 420.);
        let signal = if name == "mirror" { "word" } else { "book" };
        view.edit.preedit = "ni".into();
        compare(&mut view, size, size);
        assert_eq!(view.ui.text(signal), Some(""));
        view.edit.preedit.clear();
        view.edit(|edit| edit.replace("你"));
        compare(&mut view, size, size);
        assert_eq!(view.ui.text(signal), Some("你"));
        view.navigate(false, 420.);
        if name == "form" {
            view.activate();
            compare(&mut view, size, size);
            assert_eq!(view.ui.value("finished"), Some(1));
            view.navigate(false, 420.);
            compare(&mut view, size, size);
            assert!(view.scroll > 0.);
        }
        view.edit(|edit| edit.replace("好"));
        compare(&mut view, size, size);
        view.navigate(false, 420.);
        view.activate();
        compare(&mut view, size, size);
        assert_eq!(view.ui.text(signal), Some(""));
    }

    // Use the same list bundles and compare retained Rust pixels with a fresh
    // layout after each mutation, including a move across a filtered-out row.
    for (name, signal, slot) in [("tasks", "draft", 7), ("queue", "title", 3)] {
        let bundle = std::fs::read_to_string(root.join(format!("{name}.rshb"))).unwrap();
        let mut view = View::new(Runtime::load(&bundle).unwrap());
        compare(&mut view, size, size);
        for text in ["Map", "日記", "MAP notes"] {
            view.ui.set_text(signal, text).unwrap();
            compare(&mut view, size, size);
            view.ui.click(2).unwrap();
            compare(&mut view, size, size);
        }
        if name == "tasks" {
            view.ui.set_text("query", "ma").unwrap();
            compare(&mut view, size, size);
            view.ui.toggle_task(slot, 3).unwrap();
            compare(&mut view, size, size);
        }
        view.ui.list_action(slot, 1, ListAction::Down).unwrap();
        compare(&mut view, size, size);
        if name == "tasks" {
            view.ui.click(5).unwrap();
            compare(&mut view, size, size);
            assert_eq!(view.ui.tasks(slot).unwrap()[1].id, 2);
        }
        view.ui.remove_task(slot, 1).unwrap();
        compare(&mut view, size, size);
        assert_eq!(view.ui.tasks(slot).unwrap().len(), 2);
    }

    // The large RSH5 fixture also exercises the default Rust renderer.
    let bundle = std::fs::read_to_string(root.join("tasks.rshb")).unwrap();
    let mut ui = Runtime::load_with_list_limit(&bundle, None, 10_000).unwrap();
    for id in 1..=10_000 {
        let label = match id {
            1 | 5000 | 10_000 => "Map 地圖".to_owned(),
            _ => format!("Task {id}"),
        };
        ui.set_text("draft", &label).unwrap();
        ui.click(2).unwrap();
    }
    let mut view = View::new(ui);
    compare(&mut view, size, size);
    let end = view.max_scroll;
    assert!(end > 10_000.);
    for scroll in [end / 2., end] {
        view.scroll = scroll;
        assert!(compare(&mut view, size, size).scene.order.len() < 200);
    }
    assert!(
        view.hits
            .iter()
            .any(|hit| { hit.target == Target::Task("tasks".into(), 10_000, ListAction::Remove) })
    );
    view.ui.remove_task(7, 10_000).unwrap();
    view.ui.set_text("query", "map").unwrap();
    compare(&mut view, size, size);
    assert_eq!(view.ui.list_view(7).unwrap().len(), 2);
    assert_eq!(view.scroll, view.max_scroll);
    assert!(view.scroll < f64::from(size.1));
    view.ui.list_action(7, 5000, ListAction::Up).unwrap();
    view.ui.set_text("query", "").unwrap();
    compare(&mut view, size, size);
    assert_eq!(view.ui.list_view(7).unwrap().position(5000), Some(0));
}
