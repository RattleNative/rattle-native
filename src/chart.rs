//! Validated chart bindings share the same immutable snapshot as the list view.
use crate::{
    Checked, Graph,
    bridge::{Field, Kind},
    reactive::Value,
    tasks::Tasks,
};
use std::{borrow::Cow, fmt, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub value: i64,
    pub max: i64,
}

impl Progress {
    pub fn fraction(self) -> f64 {
        if self.max <= 0 {
            return 0.;
        }
        self.value.clamp(0, self.max) as f64 / self.max as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Bar,
    Line,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plot {
    pub source: usize,
    kind: ChartKind,
    label: String,
    measure: String,
}

impl Plot {
    pub fn parse(graph: &Graph, spec: &str) -> Checked<Self> {
        let mut fields = spec.split(' ');
        let kind = match fields.next() {
            Some("bar") => ChartKind::Bar,
            Some("line") => ChartKind::Line,
            _ => return Err("unknown plot type"),
        };
        let (Some(name), Some(label), Some(measure), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err("invalid chart binding");
        };
        let source = graph.list_index(name)?;
        let rows = graph.snapshot(name).unwrap().list()?;
        let schema = rows.schema.as_ref().ok_or("chart requires typed rows")?;
        let groups = graph.grouped(source);
        if !schema.columns.contains_key(label) || (groups && label == "id") {
            return Err("unknown chart label");
        }
        if schema.columns.get(measure) != Some(&Kind::Number)
            || (groups && matches!(measure, "id" | "key"))
        {
            return Err("expected a numeric chart measure");
        }
        Ok(Self {
            source,
            kind,
            label: label.into(),
            measure: measure.into(),
        })
    }

    pub fn bind(&self, values: &[Value]) -> Chart {
        Chart {
            plot: self.clone(),
            rows: values[self.source].list().unwrap().clone(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Chart {
    plot: Plot,
    rows: Arc<Tasks>,
}

impl Chart {
    pub fn kind(&self) -> ChartKind {
        self.plot.kind
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = i64> + '_ {
        (0..self.rows.len()).map(|i| {
            let Field::Number(n) = self.rows.record(i).unwrap()[&self.plot.measure] else {
                unreachable!("validated measure")
            };
            n
        })
    }

    pub fn label(&self, index: usize) -> Option<Cow<'_, str>> {
        if index >= self.rows.len() {
            return None;
        }
        match &self.rows.record(index)?[&self.plot.label] {
            Field::Number(n) => Some(Cow::Owned(n.to_string())),
            Field::Text(s) => Some(Cow::Borrowed(s)),
            _ => unreachable!("validated label"),
        }
    }
}

impl fmt::Debug for Chart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} ", self.kind())?;
        f.debug_list()
            .entries(
                self.values()
                    .enumerate()
                    .map(|(i, y)| (self.label(i).unwrap(), y)),
            )
            .finish()
    }
}
