//! Map the checked Rattle Native tree to flex boxes. Layout, painting and pointer
//! dispatch all use these same boxes, including generated list controls.
use super::{Target, View, display::Viewport};
use crate::{Cell, ListAction, Node, Runtime};
use pango::{Alignment, Weight};
use pangocairo::{cairo, functions, pango};
use std::collections::{HashMap, HashSet};
use taffy::prelude::*;

// All backends measure against the same device scale, without needing a
// window-sized Cairo surface to lay out a frame.
pub(super) fn text_context(viewport: Viewport) -> Result<pango::Context, cairo::Error> {
    let c = cairo::Context::new(&cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1)?)?;
    let (sx, sy) = viewport.scale();
    c.scale(sx, sy);
    Ok(functions::create_context(&c))
}

pub(super) fn color(s: &str) -> u32 {
    u32::from_str_radix(&s[1..], 16).expect("validated color")
}

/// Measurement may change a cached layout's width after recording. Preserve
/// the recorded wrapping without re-shaping on the common unchanged path.
/// All other layout properties are fixed at creation.
#[derive(Clone, Debug)]
pub(super) struct TextRun {
    text: pango::Layout,
    width: i32,
}

impl TextRun {
    pub fn capture(text: &pango::Layout) -> Self {
        Self {
            text: text.clone(),
            width: text.width(),
        }
    }

    pub fn layout(&self) -> pango::Layout {
        if self.text.width() == self.width {
            return self.text.clone();
        }
        let copy = self.text.copy();
        copy.set_width(self.width);
        copy
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Font {
    pub family: String,
    pub size: f32,
    pub weight: Weight,
    pub align: Alignment,
    pub ink: u32,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "Sans".into(),
            size: 16.,
            weight: Weight::Normal,
            align: Alignment::Left,
            ink: 0xf8f9f4,
        }
    }
}

impl Font {
    pub fn layout(&self, metrics: &pango::Context, text: &str) -> pango::Layout {
        let mut desc = pango::FontDescription::new();
        desc.set_family(&self.family);
        desc.set_absolute_size((self.size * pango::SCALE as f32) as f64);
        desc.set_weight(self.weight);
        let layout = pango::Layout::new(metrics);
        layout.set_font_description(Some(&desc));
        layout.set_alignment(self.align);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_text(text);
        layout
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Paint {
    pub bg: Option<u32>,
    pub border: Option<u32>,
    pub radius: f32,
    pub hover: Option<u32>,
    pub font: Font,
    pub text: Option<pango::Layout>,
    pub auxiliary: Option<pango::Layout>,
    pub target: Option<(Target, usize)>,
    pub placeholder: Option<String>,
    pub pending: bool,
    pub check: Option<bool>,
    pub accent: Option<u32>,
    pub rule: Option<u32>,
    pub stripe: Option<u32>,
    pub meter: Option<(usize, usize)>,
    pub progress: Option<crate::Progress>,
    pub chart: Option<crate::Chart>,
    pub nowrap: bool,
    pub line_clamp: Option<i32>,
}

#[derive(Default)]
struct Block {
    key: Option<String>,
    style: Style,
    paint: Paint,
    label: Option<String>,
    children: Vec<Block>,
}

impl Block {
    fn group(row: bool, gap: f32) -> Self {
        Self {
            style: Style {
                flex_direction: if row {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                gap: length(gap),
                min_size: Size {
                    width: length(0),
                    height: auto(),
                },
                flex_shrink: 0.,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn label(text: impl Into<String>) -> Self {
        let mut b = Self::group(false, 0.);
        b.label = Some(text.into());
        b
    }

    fn share(&mut self) {
        self.style.flex_grow = 1.;
        self.style.flex_basis = length(0.);
    }

    fn card(&mut self, bg: u32, padding: f32, radius: f32) {
        self.paint.bg = Some(bg);
        self.paint.radius = radius;
        self.style.padding = length(padding);
    }

    fn apply(&mut self, style: &crate::Style) {
        let s = &mut self.style;
        let p = &mut self.paint;
        let columns = style.columns();
        if columns > 0 {
            s.display = Display::Grid;
            s.grid_template_columns = evenly_sized_tracks(columns);
            s.align_items = AlignItems::START;
        }
        for (key, v) in &style.values {
            let n = || v.parse::<f32>().expect("validated length");
            match key.as_str() {
                "bg" => p.bg = Some(color(v)),
                "accent" => p.accent = Some(color(v)),
                "hover" => p.hover = Some(color(v)),
                "color" => p.font.ink = color(v),
                "border" => p.border = Some(color(v)),
                "radius" => p.radius = n(),
                "font" => p.font.family = v.replace('_', " "),
                "size" => p.font.size = n(),
                "weight" => {
                    p.font.weight = match v.as_str() {
                        "medium" => Weight::Medium,
                        "semibold" => Weight::Semibold,
                        "bold" => Weight::Bold,
                        _ => Weight::Normal,
                    }
                }
                "line-clamp" => p.line_clamp = Some(n() as i32),
                "text-align" => {
                    p.font.align = match v.as_str() {
                        "center" => Alignment::Center,
                        "end" => Alignment::Right,
                        _ => Alignment::Left,
                    }
                }
                "padding" => s.padding = length(n()),
                "gap" => s.gap = length(n()),
                "width" => {
                    s.size.width = length(n());
                    s.flex_grow = 0.;
                    s.flex_basis = auto();
                }
                "height" if v == "auto" => s.size.height = auto(),
                "height" => s.size.height = length(n()),
                "min-w" => s.min_size.width = length(n()),
                "max-w" => s.max_size.width = length(n()),
                "min-h" => s.min_size.height = length(n()),
                "max-h" => s.max_size.height = length(n()),
                "align" => {
                    s.align_items = match v.as_str() {
                        "center" => AlignItems::CENTER,
                        "end" => AlignItems::END,
                        _ => AlignItems::START,
                    }
                }
                // Resolve sibling-dependent flex rules after all widths are known.
                "flex" | "grow" | "shrink" | "grid-cols" | "col-span" | "display" => {}
                "flex-wrap" => {
                    s.flex_wrap = if v == "wrap" {
                        FlexWrap::Wrap
                    } else {
                        FlexWrap::NoWrap
                    }
                }
                "justify" => {
                    s.justify_content = match v.as_str() {
                        "center" => JustifyContent::CENTER,
                        "end" => JustifyContent::END,
                        "between" => JustifyContent::SPACE_BETWEEN,
                        _ => JustifyContent::START,
                    }
                }
                _ => unreachable!("validated style"),
            }
        }
    }
}

// All rows use the same flex weights, padding and zero basis. The table's
// own viewport keeps the header in place and bounds shaping to visible cells.
fn table_blocks(ui: &Runtime, item: &crate::Item<'_>, b: &mut Block, key: &str) {
    let slot = item.slot;
    let (table, rows) = ui.table(slot).unwrap();
    let selected = ui.value(&table.signal).unwrap();
    b.style.gap = length(0);
    b.paint.font.ink = 0x1e293b;
    b.paint.font.size = 14.;
    b.apply(item.style);
    let accent = b.paint.accent.unwrap_or(0x0f766e);
    let hover = b.paint.hover.take().unwrap_or(0xf1f5f9);
    let border = b.paint.border.take().unwrap_or(0xe2e8f0);
    let height = (b.paint.font.size * 1.5).ceil() + 19.;
    let cell = |text: String, col: &crate::Column| {
        let mut c = Block::label(text);
        c.share();
        c.style.flex_grow = col.weight as f32;
        c.style.padding.left = length(12);
        c.style.padding.right = length(12);
        c.paint.nowrap = true;
        c.paint.font = b.paint.font.clone();
        c.paint.font.align = if col.numeric {
            Alignment::Right
        } else {
            Alignment::Left
        };
        c
    };
    let mut header = Block::group(true, 0.);
    header.style.size.height = length(height);
    header.paint.bg = Some(0xf1f5f9);
    header.paint.rule = Some(border);
    for col in &table.columns {
        let dir = table.sort.as_ref().filter(|(key, _)| *key == col.key);
        let arrow = match dir {
            Some((_, true)) => "↓",
            Some(_) => "↑",
            None => "↕",
        };
        let mut c = cell(format!("{}  {arrow}", col.header), col);
        c.paint.font.weight = Weight::Semibold;
        c.paint.font.ink = if dir.is_some() { accent } else { 0x475569 };
        c.paint.target = Some((Target::Header(key.into(), col.key.clone()), slot));
        c.paint.hover = Some(0xe2e8f0);
        header.children.push(c);
    }
    b.children.push(header);
    if rows.is_empty() {
        let mut empty = Block::label("No results");
        empty.style.size.height = length(height * 2.);
        empty.paint.font = b.paint.font.clone();
        empty.paint.font.align = Alignment::Center;
        b.children.push(empty);
        return;
    }
    for i in table.window(rows) {
        let id = rows.row_id(i);
        let active = id == selected as u64;
        let mut r = Block::group(true, 0.);
        r.key = Some(format!("node:{key}/row:{id}"));
        r.style.size.height = length(height);
        r.paint.target = Some((Target::TableRow(key.into(), id), slot));
        r.paint.rule = Some(border);
        r.paint.hover = Some(hover);
        if active {
            r.paint.bg = Some(ui.style("option").get("bg").map(color).unwrap_or(0xccfbf1));
            r.paint.stripe = Some(accent);
        }
        for col in &table.columns {
            let mut c = cell(col.text(rows, i).unwrap(), col);
            if active {
                c.paint.font.ink = ui
                    .style("option")
                    .get("color")
                    .map(color)
                    .unwrap_or(0x115e59);
                c.paint.font.weight = Weight::Semibold;
            }
            r.children.push(c);
        }
        b.children.push(r);
    }
    if rows.len() > table.visible {
        let mut footer = Block::label(format!(
            "{}–{} of {}",
            table.first + 1,
            table.window(rows).end,
            rows.len()
        ));
        footer.paint.font = b.paint.font.clone();
        footer.paint.font.size = 12.;
        footer.paint.font.align = Alignment::Right;
        footer.style.padding.right = length(12);
        footer.style.size.height = length(30);
        b.children.push(footer);
    }
}

struct Row<'a> {
    key: &'a str,
    slot: usize,
    id: u64,
    done: bool,
    first: bool,
    last: bool,
}

impl Row<'_> {
    fn cells(&self, cells: &[Cell], horizontal: bool, font: &Font) -> Block {
        let mut group = Block::group(horizontal, if horizontal { 8. } else { 4. });
        if horizontal {
            group.style.align_items = AlignItems::CENTER;
        }
        for (i, cell) in cells.iter().enumerate() {
            let mut b = match cell {
                Cell::Row(inner) | Cell::Column(inner) => {
                    self.cells(inner, matches!(cell, Cell::Row(_)), font)
                }
                Cell::Text(text)
                | Cell::Checkbox(text)
                | Cell::Button(_, text)
                | Cell::Command(_, text) => {
                    let mut b = Block::label(text);
                    b.paint.font = font.clone();
                    b.paint.nowrap = true;
                    let action = match cell {
                        Cell::Button(..) | Cell::Command(..) => {
                            b.style.padding = length(5);
                            b.paint.font.ink = 0xb8c9bd;
                            b.paint.font.align = Alignment::Center;
                            b.style.min_size.width = length(30);
                            match cell {
                                Cell::Button(op, _) => {
                                    Some(Target::Task(self.key.into(), self.id, *op))
                                }
                                Cell::Command(name, _) => {
                                    Some(Target::Command(self.key.into(), self.id, name.clone()))
                                }
                                _ => unreachable!(),
                            }
                        }
                        Cell::Checkbox(_) => {
                            b.paint.check = Some(self.done);
                            b.style.padding.left = length(32);
                            b.style.min_size.height = length(30);
                            if self.done {
                                b.paint.font.ink = 0xa0b2a7;
                            }
                            Some(Target::Task(self.key.into(), self.id, ListAction::Toggle))
                        }
                        _ => {
                            if !horizontal && i > 0 {
                                b.paint.font.size = 14.;
                                b.paint.font.ink = 0xa0b2a7;
                            }
                            None
                        }
                    };
                    if let Some(action) = action {
                        if (matches!(action, Target::Task(_, _, ListAction::Up)) && self.first)
                            || (matches!(action, Target::Task(_, _, ListAction::Down)) && self.last)
                        {
                            b.paint.font.ink = 0x64736c;
                        } else {
                            b.paint.target = Some((action, self.slot));
                            b.paint.hover = Some(0x3d5049);
                            b.paint.radius = 6.;
                        }
                    }
                    b
                }
            };
            if horizontal && !matches!(cell, Cell::Button(..) | Cell::Command(..)) {
                b.share();
            }
            group.children.push(b);
        }
        group
    }
}

pub(super) fn item_key(item: &crate::Item<'_>) -> String {
    item.name
        .map(str::to_owned)
        .unwrap_or_else(|| format!("#{}", item.key))
}

fn number_size(digits: &str) -> f32 {
    (430. / digits.len() as f32).clamp(20., 72.)
}

// List templates use single-line cells. Measure the first card with the
// actual theme and Pango metrics, then give the other cards that height.
// The first and last rows, plus the neighbors of keyboard focus, preserve
// Tab order even if focus was scrolled entirely out of the viewport.
const VIRTUAL_THRESHOLD: usize = 64;
const OVERSCAN: usize = 3;

#[derive(PartialEq)]
struct Window {
    height: u32,
    range: std::ops::Range<usize>,
    focus: Option<usize>,
}

impl Window {
    fn indices(&self, count: usize) -> Vec<usize> {
        let mut indices = vec![0, count - 1];
        indices.extend(self.range.start..self.range.end.min(count));
        if let Some(i) = self.focus {
            indices.extend(i.saturating_sub(1)..(i + 2).min(count));
        }
        indices.sort_unstable();
        indices.dedup();
        indices
    }
}

#[derive(PartialEq)]
struct Windows {
    threshold: usize,
    ranges: HashMap<String, Window>,
}

fn list_gap(style: &crate::Style) -> u32 {
    style.get("gap").map_or(8, |s| s.parse().unwrap())
}

fn branch(
    ui: &Runtime,
    parent: usize,
    row: bool,
    columns: u16,
    width: u32,
    font: &Font,
    windows: &Windows,
) -> Vec<Block> {
    let row = row && columns == 0;
    let mut primary = true;
    let children = || ui.children(parent).filter(|i| !i.style.hidden_at(width));
    let form = row && children().any(|i| matches!(i.node, Node::Input { .. }));
    let flex = row
        && children().any(|item| {
            ["flex", "grow", "shrink"]
                .iter()
                .any(|name| item.style.get(name).is_some())
        });
    let mut blocks: Vec<_> = children()
        .map(|item| {
            let resolved = item.style.resolved(width);
            let style = resolved.as_ref().unwrap_or(item.style);
            let slot = item.slot;
            let key = item_key(&item);
            let mut b = Block::group(matches!(item.node, Node::Row), 12.);
            b.key = Some(format!("node:{key}"));
            b.paint.font = font.clone();
            if columns > 0 {
                b.style.grid_column = span(style.span(columns));
            } else if row {
                b.share();
            }
            match item.node {
                Node::Column | Node::Row => {
                    if matches!(item.node, Node::Column) {
                        b.card(if row { 0x283632 } else { 0x36453e }, 12., 8.);
                    }
                    b.apply(style);
                    b.children = branch(
                        ui,
                        item.key,
                        matches!(item.node, Node::Row),
                        style.columns(),
                        width,
                        &b.paint.font,
                        windows,
                    );
                    return b;
                }
                Node::Text(text) => {
                    b.label = Some(text.clone());
                    b.paint.font.ink = 0xc3cec6;
                }
                Node::Number(n) => {
                    let digits = n.to_string();
                    b.paint.font.size = number_size(&digits);
                    b.paint.font.weight = Weight::Bold;
                    b.paint.font.ink = 0xb7ec7e;
                    b.label = Some(digits);
                }
                Node::Checkbox { checked, label, .. } => {
                    b.label = Some(label.clone());
                    b.paint.check = Some(*checked);
                    b.paint.target = Some((Target::Button(key), slot));
                    b.paint.accent = Some(0x0f766e);
                    b.paint.radius = 5.;
                    b.style.min_size.height = length(30);
                    b.apply(style);
                    let inset = item
                        .style
                        .get("padding")
                        .map_or(0, |v| v.parse::<u32>().unwrap());
                    b.style.padding.left = length(inset + 32);
                    return b;
                }
                Node::Progress(progress) => {
                    b.card(0x414a47, 0., 5.);
                    b.style.size.height = length(10);
                    b.paint.font.ink = 0xb7ec7e;
                    b.paint.progress = Some(*progress);
                }
                Node::Chart(chart) => {
                    b.style.size.height = length(160);
                    b.paint.font.ink = 0xb7ec7e;
                    b.paint.font.size = 12.;
                    b.paint.chart = Some(chart.clone());
                }
                Node::Value(n) => {
                    let max = ui.state_count() - 1;
                    b.label = Some(n.to_string());
                    b.paint.meter = Some((*n, max));
                    b.paint.font.size = 84.;
                    b.paint.font.weight = Weight::Bold;
                }
                Node::MenuItem { .. } => unreachable!("menu items render in the popup"),
                Node::Button(_)
                | Node::Dialog(_)
                | Node::Close(_)
                | Node::Commit(_)
                | Node::Overlay(_) => {
                    if form {
                        b.style.size.width = length(110);
                        b.style.flex_grow = 0.;
                        b.style.flex_basis = auto();
                        if ui.is_clear(slot) {
                            primary = false;
                        }
                    }
                    let (bg, hover, fg) = if primary {
                        (0xb7ec7e, 0xcef6a4, 0x1d2825)
                    } else {
                        (0x35413d, 0x46544f, 0xf8f9f4)
                    };
                    primary = false;
                    b.card(bg, if form { 12. } else { 16. }, 8.);
                    b.paint.hover = Some(item.style.get("bg").map(color).unwrap_or(hover));
                    b.paint.font.ink = fg;
                    b.paint.font.align = Alignment::Center;
                    b.paint.font.weight = Weight::Semibold;
                    b.paint.target = Some((Target::Button(key), slot));
                    b.label = Some(match item.node {
                        Node::Button(label)
                        | Node::Dialog(label)
                        | Node::Close(label)
                        | Node::Commit(label) => label.clone(),
                        Node::Overlay(
                            o @ (crate::Overlay::Select { .. }
                            | crate::Overlay::Menu { search: None, .. }),
                        ) => {
                            format!("{}    ▾", o.label())
                        }
                        Node::Overlay(o @ crate::Overlay::Picker(_)) if !o.is_command() => {
                            format!("{}    ▾", o.label())
                        }
                        Node::Overlay(o) => o.label().to_owned(),
                        _ => unreachable!(),
                    });
                }
                Node::Input {
                    signal,
                    placeholder,
                    value,
                } => {
                    b.card(0xf4f7f1, 12., 8.);
                    b.paint.font.ink = 0x1d2825;
                    b.paint.placeholder = Some(placeholder.clone());
                    b.paint.target = Some((Target::Input(key, signal.clone()), slot));
                    let text = ui.input_text(signal).unwrap_or(value);
                    b.paint.pending = text != value;
                    b.label = Some(text.to_owned());
                }
                Node::Table(_) => {
                    table_blocks(ui, &item, &mut b, &key);
                    return b;
                }
                Node::List { .. } | Node::Checklist { .. } => {
                    b.style.gap = length(8);
                    b.apply(style);
                    let rows = ui.list_view(slot).unwrap();
                    if rows.is_empty() {
                        let query = match item.node {
                            Node::List {
                                filter: Some(f), ..
                            }
                            | Node::Checklist { filter: f, .. } => ui.text(f).unwrap_or(""),
                            _ => "",
                        };
                        let mut empty = Block::label(if query.trim().is_empty() {
                            "Your list is empty"
                        } else {
                            "No matches"
                        });
                        empty.card(0x283632, 20., 8.);
                        b.children.push(empty);
                    }
                    let window = windows.ranges.get(&key);
                    let indices = if rows.len() <= windows.threshold {
                        (0..rows.len()).collect()
                    } else if let Some(window) = window {
                        window.indices(rows.len())
                    } else {
                        vec![0] // Measure a new list before selecting the viewport.
                    };
                    let mut next = 0;
                    for i in indices {
                        if i > next {
                            let gap = list_gap(item.style);
                            let pitch = window.unwrap().height + gap;
                            let mut spacer = Block::group(false, 0.);
                            spacer.key = Some(format!("node:{key}/skip:{next}"));
                            // The list already inserts a gap on either side.
                            spacer.style.size.height = length((i - next) as u32 * pitch - gap);
                            b.children.push(spacer);
                        }
                        next = i + 1;
                        let r = rows.row(i).unwrap();
                        let row = Row {
                            key: &key,
                            slot,
                            id: r.task.id,
                            done: r.task.done,
                            first: i == 0 || rows.is_sorted(),
                            last: i + 1 == rows.len() || rows.is_sorted(),
                        };
                        let mut card = Block::group(false, 4.);
                        card.key = Some(format!("node:{key}/row:{}", r.task.id));
                        card.paint.font = b.paint.font.clone();
                        card.card(0x283632, 12., 8.);
                        card.apply(ui.style("item"));
                        if i != 0 && rows.len() > windows.threshold {
                            card.style.size.height = length(window.unwrap().height);
                        }
                        card.children = row.cells(&r.cells, false, &card.paint.font).children;
                        b.children.push(card);
                    }
                    return b;
                }
            }
            b.apply(style);
            b
        })
        .collect();
    if flex {
        for (block, item) in blocks.iter_mut().zip(children()) {
            let resolved = item.style.resolved(width);
            let rule = resolved.as_ref().unwrap_or(item.style);
            let width = rule.get("width").and_then(|s| s.parse::<f32>().ok());
            let basis = if rule.get("flex").is_some() {
                0.
            } else {
                width.unwrap_or(0.)
            };
            let s = &mut block.style;
            s.flex_basis = length(basis);
            s.flex_grow = if basis == 0. || rule.get("grow").is_some() {
                1.
            } else {
                0.
            };
            s.flex_shrink = if rule.get("shrink").is_some() { 0. } else { 1. };
            if rule.get("min-w").is_none() {
                let cap = rule
                    .get("max-w")
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(48.);
                s.min_size.width =
                    length(48_f32.min(cap).min(if basis > 0. { basis } else { 48. }));
            }
        }
    }
    blocks
}

fn describe(ui: &Runtime, width: f32, windows: &Windows) -> Block {
    let mut panel = Block::group(false, 12.);
    panel.card(0x1d2825, 32., 16.);
    panel.style.size.width = length((width - 48.).max(1.));
    // A hidden subtree must not widen the outer panel either.
    let mut hidden = HashSet::new();
    let mut cap = 396;
    for item in ui.items() {
        if hidden.contains(&item.parent) || item.style.hidden_at(width as u32) {
            hidden.insert(item.key);
            continue;
        }
        if ui.dialog_owner(item.slot).is_some() {
            continue;
        }
        let resolved = item.style.resolved(width as u32);
        if matches!(item.node, Node::Table(_)) {
            cap = 800;
            break;
        } else if resolved.as_ref().unwrap_or(item.style).columns() > 0 {
            cap = 760;
        } else if matches!(item.node, Node::Row) {
            cap = cap.max(600);
        }
    }
    panel.style.max_size.width = length(cap);
    panel.apply(ui.style("panel"));
    let mut title = Block::group(true, 12.);
    title.style.align_items = AlignItems::CENTER;
    title.style.padding.bottom = length(20);
    title.style.margin.bottom = length(12);
    title.paint.font = panel.paint.font.clone();
    title.paint.font.size = 20.;
    title.paint.font.weight = Weight::Semibold;
    title.apply(ui.style("title"));
    title.paint.rule = Some(title.paint.border.take().unwrap_or(0x3e4a46));
    let mut marker = Block::group(false, 0.);
    marker.style.size = length(12);
    marker.card(0xb7ec7e, 0., 6.);
    marker.apply(ui.style("marker"));
    let mut heading = Block::label(ui.title());
    heading.paint.font = title.paint.font.clone();
    heading.style.flex_shrink = 1.;
    title.children = vec![marker, heading];
    panel.children.push(title);
    panel.children.extend(branch(
        ui,
        0,
        false,
        0,
        width as u32,
        &panel.paint.font,
        windows,
    ));
    panel
}

pub(super) struct Scene {
    pub tree: TaffyTree<Paint>,
    pub keys: HashMap<String, NodeId>,
    pub order: Vec<(NodeId, f64, f64)>,
    pub changed: HashSet<NodeId>,
    dialog: Option<usize>,
    windows: Windows,
    draft_generation: u64,
    last: Option<(u64, u32, Option<String>)>,
}

#[derive(Default, Debug)]
pub(super) struct Work {
    pub reconciled: bool,
    pub created: usize,
    pub removed: usize,
    pub shaped: usize,
    pub measured: usize,
    pub layout: bool,
    pub recorded: usize,
}

// Stable runtime keys survive moves in the validated snapshot. Synthetic
// descendants use a path under their keyed row, never the row's current index.
struct Reconcile<'a> {
    scene: &'a mut Scene,
    old: HashMap<String, NodeId>,
    links: Vec<(NodeId, Vec<NodeId>)>,
    metrics: &'a pango::Context,
    work: &'a mut Work,
}

impl Reconcile<'_> {
    fn mount(&mut self, mut block: Block, key: String) -> NodeId {
        let children = block
            .children
            .into_iter()
            .enumerate()
            .map(|(i, mut b)| {
                let child_key = b.key.take().unwrap_or_else(|| format!("{key}/{i}"));
                self.mount(b, child_key)
            })
            .collect::<Vec<_>>();
        let tree = &mut self.scene.tree;
        let p = &mut block.paint;
        let previous = self.old.remove(&key);
        let old = previous.and_then(|id| tree.get_node_context(id));
        if let Some(label) = block.label {
            let same_font = old.filter(|o| {
                o.font.family == p.font.family
                    && o.font.size == p.font.size
                    && o.font.weight == p.font.weight
                    && o.font.align == p.font.align
            });
            let cached = same_font
                .filter(|o| {
                    o.nowrap == p.nowrap
                        && o.line_clamp == p.line_clamp
                        && o.placeholder.is_some() == p.placeholder.is_some()
                })
                .and_then(|o| o.text.as_ref())
                .filter(|t| t.text().as_str() == label);
            p.text = Some(if let Some(text) = cached {
                text.clone()
            } else {
                self.work.shaped += 1;
                let text = p.font.layout(self.metrics, &label);
                if let Some(lines) = p.line_clamp {
                    text.set_height(-lines);
                    text.set_ellipsize(pango::EllipsizeMode::End);
                } else if p.nowrap {
                    text.set_ellipsize(pango::EllipsizeMode::End);
                }
                text
            });
            if let Some((_, max)) = p.meter {
                p.auxiliary = same_font
                    .filter(|o| o.meter.is_some_and(|(_, m)| m == max))
                    .and_then(|o| o.auxiliary.clone())
                    .or_else(|| {
                        self.work.shaped += 1;
                        Some(
                            Font {
                                size: 20.,
                                ..p.font.clone()
                            }
                            .layout(self.metrics, &format!("/ {max}")),
                        )
                    });
            } else if let Some(hint) = &p.placeholder {
                p.auxiliary = same_font
                    .filter(|o| o.placeholder == p.placeholder)
                    .and_then(|o| o.auxiliary.clone())
                    .or_else(|| {
                        self.work.shaped += 1;
                        Some(p.font.layout(self.metrics, hint))
                    });
            }
        }
        let id = if let Some(id) = previous {
            let old = old.unwrap();
            let remeasure = old.text != p.text || old.meter.is_some() != p.meter.is_some();
            let restyle = tree.style(id).unwrap() != &block.style;
            if old != p || restyle {
                self.scene.changed.insert(id);
                *tree.get_node_context_mut(id).unwrap() = block.paint;
                if restyle {
                    tree.set_style(id, block.style).unwrap();
                } else if remeasure {
                    tree.mark_dirty(id).unwrap();
                }
            }
            id
        } else {
            self.work.created += 1;
            tree.new_leaf_with_context(block.style, block.paint)
                .unwrap()
        };
        self.scene.keys.insert(key, id);
        if tree.children(id).unwrap() != children {
            self.links.push((id, children));
        }
        id
    }
}

impl Scene {
    pub fn new() -> Self {
        Self {
            tree: TaffyTree::new(),
            keys: HashMap::new(),
            order: Vec::new(),
            changed: HashSet::new(),
            windows: Windows {
                threshold: VIRTUAL_THRESHOLD,
                ranges: HashMap::new(),
            },
            dialog: None,
            draft_generation: 0,
            last: None,
        }
    }
    pub fn for_dialog(slot: usize) -> Self {
        Self {
            dialog: Some(slot),
            ..Self::new()
        }
    }

    #[cfg(test)]
    pub fn disable_virtualization(&mut self) {
        self.windows.threshold = usize::MAX;
    }

    pub fn update(&mut self, view: &View, metrics: &pango::Context, vp: Viewport, work: &mut Work) {
        let error = view
            .error
            .as_deref()
            .filter(|_| self.dialog == view.ui.dialog());
        self.refresh(&view.ui, metrics, vp.size.0, error, work);
        if self.dialog.is_some() {
            return;
        }
        // On first mount the sample establishes row height. The spacer pass
        // establishes total height, so scrolling to the end and later lists
        // can use their final offsets. Ordinary scrolling needs at most one pass.
        for _ in 0..2 {
            let windows = self.visible_windows(view, vp.size.1 as f64);
            if windows == self.windows {
                break;
            }
            self.windows = windows;
            self.reconcile(&view.ui, metrics, vp.size.0, error, work);
            self.layout(work);
        }
    }

    fn visible_windows(&self, view: &View, height: f64) -> Windows {
        let panel = self.tree.layout(self.keys["panel"]).unwrap().size;
        let scroll = view
            .scroll
            .clamp(0., (panel.height as f64 + 48. - height).max(0.));
        let mut windows = Windows {
            threshold: self.windows.threshold,
            ranges: HashMap::new(),
        };
        for item in view.ui.items() {
            if !matches!(item.node, Node::List { .. } | Node::Checklist { .. }) {
                continue;
            }
            let rows = view.ui.list_view(item.slot).unwrap();
            if rows.len() <= windows.threshold {
                continue;
            }
            let key = item_key(&item);
            let Some(&list) = self.keys.get(&format!("node:{key}")) else {
                continue;
            };
            let first = self.tree.child_at_index(list, 0).unwrap();
            let (_, _, top) = self.order.iter().find(|(id, _, _)| *id == first).unwrap();
            let row_height = (self.tree.layout(first).unwrap().size.height as u32).max(1);
            let pitch = (row_height + list_gap(item.style)) as f64;
            let start = scroll - top - 24.;
            let from = ((start / pitch).floor() as usize).saturating_sub(OVERSCAN);
            let to = ((start + height) / pitch).ceil() as usize + OVERSCAN;
            let focus = match &view.focus {
                Some(Target::Task(k, id, _) | Target::Command(k, id, _)) if k == &key => {
                    rows.position(*id)
                }
                _ => None,
            };
            windows.ranges.insert(
                key,
                Window {
                    height: row_height,
                    range: from.min(rows.len())..to.min(rows.len()),
                    focus,
                },
            );
        }
        windows
    }

    fn refresh(
        &mut self,
        ui: &Runtime,
        metrics: &pango::Context,
        width: u32,
        error: Option<&str>,
        work: &mut Work,
    ) {
        self.changed.clear();
        let last = Some((ui.revision(), width, error.map(str::to_owned)));
        let draft_changed = self.draft_generation != ui.draft_generation();
        self.draft_generation = ui.draft_generation();
        if self.last == last {
            if draft_changed {
                // A keystroke changes the input only, without rebuilding table rows.
                for item in ui.items() {
                    let Node::Input { signal, value, .. } = item.node else {
                        continue;
                    };
                    let Some(&id) = self.keys.get(&format!("node:{}", item_key(&item))) else {
                        continue;
                    };
                    let p = self.tree.get_node_context_mut(id).unwrap();
                    let text = ui.input_text(signal).unwrap_or(value);
                    if p.text.as_ref().unwrap().text().as_str() != text {
                        p.text = Some(p.font.layout(metrics, text));
                        p.pending = text != value;
                        work.shaped += 1;
                        self.changed.insert(id);
                        self.tree.mark_dirty(id).unwrap();
                    }
                }
                self.layout(work);
            }
            return;
        }
        // Most signal writes only change text. Skip the temporary Block tree,
        // list templates and link reconciliation entirely for that case.
        if let Some((revision, old_width, ref old_error)) = self.last
            && !draft_changed
            && old_width == width
            && old_error.as_deref() == error
            && let Some(items) = ui.changed_labels_since(revision)
        {
            for item in items {
                // Bindings can change in another layer or a closed dialog.
                let Some(&id) = self.keys.get(&format!("node:{}", item_key(&item))) else {
                    continue;
                };
                let p = self.tree.get_node_context_mut(id).unwrap();
                let text = match item.node {
                    Node::Text(text) | Node::Input { value: text, .. } => {
                        std::borrow::Cow::Borrowed(text.as_str())
                    }
                    Node::Number(n) => {
                        let digits = n.to_string();
                        if item.style.get("size").is_none() {
                            p.font.size = number_size(&digits);
                        }
                        std::borrow::Cow::Owned(digits)
                    }
                    _ => unreachable!("only label bindings may be refreshed"),
                };
                if p.text.as_ref().unwrap().text().as_str() != text {
                    p.text = Some(p.font.layout(metrics, &text));
                    work.shaped += 1;
                    self.changed.insert(id);
                    self.tree.mark_dirty(id).unwrap();
                }
            }
        } else {
            self.reconcile(ui, metrics, width, error, work);
        }
        self.layout(work);
        self.last = last;
    }

    fn layout(&mut self, work: &mut Work) {
        let root = self.keys["panel"];
        if self.tree.dirty(root).unwrap() {
            work.layout = true;
            work.measured += compute(&mut self.tree, root);
            self.order.clear();
            self.place(root, 0., 0.);
        }
    }

    fn reconcile(
        &mut self,
        ui: &Runtime,
        metrics: &pango::Context,
        width: u32,
        error: Option<&str>,
        work: &mut Work,
    ) {
        work.reconciled = true;
        let mut panel = if let Some(slot) = self.dialog {
            let parent = ui.items().nth(slot).unwrap().key;
            let mut panel = branch(ui, parent, false, 0, width, &Font::default(), &self.windows)
                .pop()
                .unwrap();
            let available = (width as f32 - 40.).max(1.);
            let content = ui.children(parent).next().unwrap();
            let requested = content
                .style
                .get("width")
                .and_then(|w| w.parse::<f32>().ok())
                .unwrap_or(420.);
            panel.style.size.width = length(requested.min(available));
            panel
        } else {
            describe(ui, width as f32, &self.windows)
        };
        if let Some(error) = error {
            let mut label = Block::label(error);
            label.key = Some("error".into());
            label.paint.font.ink = 0xe45757;
            panel.children.push(label);
        }
        let old = std::mem::take(&mut self.keys);
        let mut pass = Reconcile {
            scene: self,
            old,
            metrics,
            work,
            links: vec![],
        };
        pass.mount(panel, "panel".into());
        let Reconcile { old, links, .. } = pass;
        // Detach first. A valid update can reverse a parent/child relationship.
        for (parent, _) in &links {
            self.tree.set_children(*parent, &[]).unwrap();
        }
        work.removed += old.len();
        for id in old.into_values() {
            self.tree.remove(id).unwrap();
        }
        for (parent, children) in links {
            self.tree.set_children(parent, &children).unwrap();
        }
    }

    fn place(&mut self, id: NodeId, x: f64, y: f64) {
        let loc = self.tree.layout(id).unwrap().location;
        let (x, y) = (x + loc.x as f64, y + loc.y as f64);
        self.order.push((id, x, y));
        for child in self.tree.children(id).unwrap() {
            self.place(child, x, y);
        }
    }
}

fn compute(tree: &mut TaffyTree<Paint>, root: NodeId) -> usize {
    let mut measured = HashSet::new();
    tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |inputs, id, paint, style| {
        taffy::compute_leaf_layout(
            inputs,
            style,
            |_, _| 0.,
            |known, available| {
                let Some(p) = paint else {
                    return Size::ZERO;
                };
                let Some(text) = &p.text else {
                    return Size::ZERO;
                };
                measured.insert(id);
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(w) => Some(w),
                    AvailableSpace::MinContent => Some(1.),
                    _ => None,
                });
                let input = p.placeholder.is_some();
                text.set_width(if input {
                    -1
                } else {
                    width.map_or(-1, |w| (w.max(1.) as i32) * pango::SCALE)
                });
                let (w, h) = text.pixel_size();
                Size {
                    width: known.width.unwrap_or(if input { 0. } else { w as f32 }),
                    height: known
                        .height
                        .unwrap_or(h as f32 + if p.meter.is_some() { 24. } else { 0. }),
                }
            },
        )
    })
    .unwrap();
    measured.len()
}
