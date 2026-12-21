//! Build read-only queries from validated schemas and declared foreign keys.
//! Only physical identifiers and fixed operators are interpolated into SQL.
use super::{Database, INVALID, Table, data_version};
use crate::{
    Checked, ListRow, Task,
    bridge::{Field, Fields, Kind},
    list::{Page, PageRow},
    query::Query,
    valid_text,
};
use rusqlite::{
    OptionalExtension, params, params_from_iter,
    types::{Value, ValueRef},
};
use std::sync::Arc;

pub(crate) struct Selection<'a> {
    db: &'a Database,
    base: &'a Table,
    columns: Vec<(String, String, Kind)>,
    from: String,
    filter: String,
    index: Option<String>,
    term: String,
}

impl Table {
    fn column(&self, alias: &str, field: &str) -> Checked<(String, Kind)> {
        if field == "id" {
            return Ok((format!("{alias}.id"), Kind::Number));
        }
        let (i, (key, kind)) = self
            .columns
            .iter()
            .enumerate()
            .find(|(_, (key, _))| key == field)
            .ok_or(INVALID)?;
        Ok((format!("{alias}.f{i}_{key}"), *kind))
    }
}

impl Database {
    pub(crate) fn check_version(&self) -> Checked<()> {
        if data_version(&self.db).map_err(|_| INVALID)? != self.version
            && !self
                .rebuild
                .as_ref()
                .is_some_and(super::fts::Rebuild::own_commit)
        {
            return Err(super::CHANGED);
        }
        Ok(())
    }

    pub(crate) fn selection(
        &self,
        members: &[usize],
        source: usize,
        plan: &Query,
        text: &str,
    ) -> Checked<Selection<'_>> {
        self.check_version()?;
        let table = |index| {
            members
                .iter()
                .position(|&m| m == index)
                .and_then(|i| self.tables.get(i))
                .ok_or(INVALID)
        };
        let base = table(source)?;
        let mut from = format!("{} AS r", base.name);
        let mut columns = Vec::new();
        for (key, kind) in &base.columns {
            columns.push((key.clone(), base.column("r", key)?.0, *kind));
        }
        for (i, (key, foreign, parent, field)) in plan.projections().enumerate() {
            let target = table(parent)?;
            let alias = format!("p{i}");
            let (column, kind) = target.column(&alias, field)?;
            from.push_str(&format!(
                " JOIN {} AS {alias} ON {alias}.id={}",
                target.name,
                base.column("r", foreign)?.0
            ));
            columns.push((key.into(), column, kind));
        }
        let term = text.trim().to_lowercase();
        let filter = if term.is_empty() {
            "?1=''".into()
        } else {
            let mut fields = base.text_fields().into_iter().collect::<Vec<_>>();
            fields.extend(
                columns[base.columns.len()..]
                    .iter()
                    .filter(|(_, _, ty)| *ty == Kind::Text)
                    .map(|(_, col, _)| col.clone()),
            );
            let fields = if fields.is_empty() {
                "''".into()
            } else {
                fields.join(" || ' ' || ")
            };
            // Lowercasing cannot change a sequence of ASCII digits.
            if term.bytes().all(|b| b.is_ascii_digit()) {
                format!("instr({fields}, ?1)>0")
            } else {
                format!("rsh_contains({fields}, ?1)")
            }
        };
        // Projected strings can match outside the indexed base row. Keep
        // those searches and one/two-character filters on the literal path.
        let index =
            (base.indexed && term.chars().nth(2).is_some() && columns.len() == base.columns.len())
                .then(|| base.search_index());
        Ok(Selection {
            index,
            db: self,
            base,
            columns,
            from,
            filter,
            term,
        })
    }
}

impl Selection<'_> {
    // A single quoted FTS phrase preserves punctuation and makes operators
    // such as OR, NOT, and * literal. The phrase is always a bound parameter.
    fn phrase(&self) -> String {
        format!("\"{}\"", self.term.replace('"', "\"\""))
    }

    fn predicate(&self) -> (String, String) {
        if let Some(index) = &self.index {
            (
                format!("r.id IN (SELECT rowid FROM {index} WHERE {index} MATCH ?1)"),
                self.phrase(),
            )
        } else {
            (self.filter.clone(), self.term.clone())
        }
    }

    pub(crate) fn count(
        &self,
        done: Option<bool>,
        cache: &mut crate::aggregate::Selections,
    ) -> Checked<usize> {
        let status = match done {
            Some(true) => " AND r.done=1",
            Some(false) => " AND r.done=0",
            None => "",
        };
        let key = if let Some(index) = &self.index
            && done.is_none()
        {
            (
                format!("SELECT count(*) FROM {index} WHERE {index} MATCH ?1"),
                self.phrase(),
            )
        } else {
            let (filter, term) = self.predicate();
            (
                format!("SELECT count(*) FROM {} WHERE {filter}{status}", self.from),
                term,
            )
        };
        if let Some(&n) = cache.counts.get(&key) {
            return Ok(n);
        }
        let count = self
            .db
            .db
            .query_row(&key.0, [&key.1], |r| r.get::<_, i64>(0))
            .map_err(|_| INVALID)? as usize;
        cache.counts.insert(key, count);
        Ok(count)
    }

    fn key(&self, table: &crate::Table) -> Checked<(&str, bool)> {
        match &table.sort {
            None => Ok(("r.position", false)),
            Some((name, desc)) if name == "id" => Ok(("r.id", *desc)),
            Some((name, desc)) => self
                .columns
                .iter()
                .find(|(key, _, _)| key == name)
                .map(|(_, col, _)| (col.as_str(), *desc))
                .ok_or(INVALID),
        }
    }

    // Seek from a neighboring resident row when possible. The anchor is
    // exclusive, including when equal sort keys span several pages.
    fn window(
        &self,
        table: &crate::Table,
        first: usize,
        size: usize,
        total: usize,
        previous: Option<&Page>,
    ) -> Checked<(String, Vec<Value>, bool)> {
        let (key, desc) = self.key(table)?;
        let end = first + size;
        let mut reverse = total - end < first;
        let mut offset = first.min(total - end);
        let mut predicate = String::new();
        // For common terms a short ordered walk avoids materializing the entire
        // FTS hit list just to read a few rows near an edge or a cursor.
        const MAX_CURSOR_HITS: usize = 4096;
        let (filter, term) = if total > MAX_CURSOR_HITS
            && (offset == 0
                || previous.is_some_and(|page| page.first.abs_diff(first) <= table.visible))
        {
            (self.filter.clone(), self.term.clone())
        } else {
            self.predicate()
        };
        let mut args = vec![Value::Text(term), Value::Integer(size as i64)];
        if key == "r.position" && self.term.is_empty() {
            // Store validation guarantees dense zero-based positions.
            predicate.push_str(" AND r.position>=?3");
            args.push(Value::Integer(first as i64));
            reverse = false;
            offset = 0;
        } else if offset > 0
            && let Some(page) = previous
        {
            let before = first.checked_sub(1).and_then(|i| page.get(i));
            let after = page.get(end);
            if let Some(anchor) = before.or(after) {
                reverse = before.is_none();
                offset = 0;
                let op = if reverse { "<" } else { ">" };
                args.push(Value::Integer(anchor.position));
                if let Some((name, _)) = &table.sort {
                    args.push(
                        match anchor
                            .record
                            .get(name)
                            .or_else(|| anchor.projected.get(name))
                        {
                            Some(Field::Number(n)) => Value::Integer(*n),
                            Some(Field::Text(s)) => Value::Text(s.clone()),
                            _ => return Err(INVALID),
                        },
                    );
                    if desc {
                        // Descending keys still break ties in ascending source order.
                        let cmp = if reverse { ">" } else { "<" };
                        predicate =
                            format!(" AND {key}{cmp}=?4 AND ({key}{cmp}?4 OR r.position{op}?3)");
                    } else {
                        predicate = format!(" AND ({key},r.position){op}(?4,?3)");
                    }
                } else {
                    predicate = format!(" AND r.position{op}?3");
                }
            }
        }
        let dir = |descending| if descending { "DESC" } else { "ASC" };
        let mut order = format!("r.position {}", dir(reverse));
        if key != "r.position" {
            order = format!("{key} {},{order}", dir(desc != reverse));
        }
        let mut sql = format!(
            "FROM {} WHERE {}{predicate} ORDER BY {order} LIMIT ?2",
            self.from, filter
        );
        if offset > 0 {
            sql.push_str(" OFFSET ?3");
            args.push(Value::Integer(offset as i64));
        }
        Ok((sql, args, reverse))
    }

    // Count preceding matches using precisely the same tie break as ORDER BY.
    pub(crate) fn rank(&self, table: &crate::Table, id: i64) -> Checked<Option<usize>> {
        if id <= 0 {
            return Ok(None);
        }
        let (key, desc) = self.key(table)?;
        let from = &self.from;
        let (filter, term) = self.predicate();
        let target = self
            .db
            .db
            .query_row(
                &format!("SELECT r.position,{key} FROM {from} WHERE {filter} AND r.id=?2"),
                params![term, id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Value>(1)?)),
            )
            .optional()
            .map_err(|_| INVALID)?;
        let Some((pos, value)) = target else {
            return Ok(None);
        };
        if key == "r.position" && self.term.is_empty() {
            return Ok(Some(pos as usize));
        }
        let op = if desc { ">" } else { "<" };
        let sql = format!(
            "SELECT count(*) FROM {from} WHERE {filter}
             AND ({key}{op}?2 OR ({key}=?2 AND r.position<?3))"
        );
        self.db
            .db
            .query_row(&sql, params![term, value, pos], |r| r.get::<_, i64>(0))
            .map(|n| Some(n as usize))
            .map_err(|_| INVALID)
    }

    pub(crate) fn id_at(&self, table: &crate::Table, index: usize, current: &Page) -> Checked<u64> {
        let (window, args, _) = self.window(table, index, 1, current.total, Some(current))?;
        let id = self
            .db
            .db
            .query_row(
                &format!("SELECT r.id {window}"),
                params_from_iter(args),
                |r| r.get::<_, i64>(0),
            )
            .map_err(|_| INVALID)?;
        self.db.check_version()?;
        if id <= 0 || id > self.base.last_id {
            return Err(INVALID);
        }
        Ok(id as u64)
    }

    pub(crate) fn page(
        &self,
        table: &crate::Table,
        total: usize,
        reveal: Option<i64>,
        previous: Option<&Page>,
    ) -> Checked<Page> {
        let mut first = table.first.min(total.saturating_sub(table.visible));
        if let Some(id) = reveal
            && let Some(i) = self.rank(table, id)?
        {
            first = first.clamp((i + 1).saturating_sub(table.visible), i);
        }
        let size = table.visible.min(total - first);
        let (window, args, reverse) = self.window(table, first, size, total, previous)?;
        let mut fields = String::from("r.id,r.done,r.position");
        for (_, col, _) in &self.columns {
            fields.push(',');
            fields.push_str(col);
        }
        let sql = format!("SELECT {fields} {window}");
        let mut stmt = self.db.db.prepare(&sql).map_err(|_| INVALID)?;
        let mut cursor = stmt.query(params_from_iter(args)).map_err(|_| INVALID)?;
        let mut rows = Vec::with_capacity(table.visible);
        while let Some(r) = cursor.next().map_err(|_| INVALID)? {
            let id = r.get::<_, i64>(0).map_err(|_| INVALID)?;
            if id <= 0 || id > self.base.last_id {
                return Err(INVALID);
            }
            let done = match r.get::<_, i64>(1).map_err(|_| INVALID)? {
                0 => false,
                1 => true,
                _ => return Err(INVALID),
            };
            let mut record = Fields::from([("id".into(), Field::Number(id))]);
            let mut projected = Fields::new();
            let mut strings = Vec::new();
            for (i, (key, _, kind)) in self.columns.iter().enumerate() {
                let base = i < self.base.columns.len();
                let field = match (kind, r.get_ref(i + 3).map_err(|_| INVALID)?) {
                    (Kind::Number, ValueRef::Integer(n)) => Field::Number(n),
                    (Kind::Text, ValueRef::Text(bytes)) => {
                        let text = std::str::from_utf8(bytes).map_err(|_| INVALID)?;
                        if !valid_text(text) {
                            return Err(INVALID);
                        }
                        if base {
                            strings.push(text.to_owned());
                        }
                        Field::Text(text.into())
                    }
                    _ => return Err(INVALID),
                };
                if base {
                    record.insert(key.clone(), field);
                } else {
                    projected.insert(key.clone(), field);
                }
            }
            let task = Task {
                id: id as u64,
                text: strings.join(" "),
                done,
            };
            rows.push(PageRow {
                position: r.get(2).map_err(|_| INVALID)?,
                record,
                projected,
                row: Arc::new(ListRow {
                    task,
                    cells: Vec::new(),
                }),
            });
        }
        if rows.len() != size {
            return Err(INVALID);
        }
        self.db.check_version()?;
        if reverse {
            rows.reverse();
        }
        Ok(Page {
            fts: self.index.is_some(),
            first,
            total,
            rows,
        })
    }
}
