//! Preserve header identity and associations, without reconstructing a table.
use super::{array, get, integer, invalid, keys, name, reference};
use crate::encoding::resolve;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::{BTreeMap, BTreeSet};

fn id_tree_error() -> String {
    said!("unsupported IDTree metadata in tagged structure root")
}
const MAX_CONTENT_ITEMS: usize = 128;

fn identifier(value: &Object) -> Result<&[u8], String> {
    let bytes = value.as_str().map_err(|_| invalid())?;
    if bytes.is_empty() || bytes.len() > 127 {
        return Err(invalid());
    }
    Ok(bytes)
}

#[derive(Default)]
pub(super) struct Tables {
    index: BTreeMap<Vec<u8>, ObjectId>,
    headers: BTreeMap<Vec<u8>, ObjectId>, // identifier -> owning table
    spanning_rows: BTreeMap<ObjectId, u32>, // rows still occupied by an earlier cell, per table
    links: Vec<(ObjectId, Vec<u8>)>,
}

/// A row whose columns cannot be located may still be edited within each
/// run's original horizontal extent. A known allocation is in native page coordinates.
#[derive(Clone, Copy)]
pub(in crate::textedit) enum CellSpace {
    OriginalColumn(Option<[f64; 4]>),
    Rect([f64; 4]),
    DeclaredColumn {
        bounds: [f64; 4],
        opposite: [f64; 2],
    },
}

impl CellSpace {
    pub(in crate::textedit) fn bounds_for(self, ink: [f64; 4]) -> [f64; 4] {
        match self {
            Self::Rect(bounds) => bounds,
            Self::OriginalColumn(table) => {
                let [_, bottom, _, top] = table.unwrap_or(ink);
                [ink[0], bottom, ink[2], top]
            }
            Self::DeclaredColumn {
                bounds: [left, bottom, right, top],
                opposite,
            } => {
                // Column widths are in logical order. A half-turn reverses their
                // positions on the page. Only grant space consistent with the source ink.
                let contains = |[l, r]: [f64; 2]| l <= ink[0] && ink[2] <= r;
                let [l, r] = match (contains([left, right]), contains(opposite)) {
                    (true, false) => [left, right],
                    (false, true) => opposite,
                    (true, true) => [left.max(opposite[0]), right.min(opposite[1])],
                    (false, false) => [ink[0], ink[2]],
                };
                [l, bottom, r, top]
            }
        }
    }
}

fn cell_attribute(doc: &Document, cell: &Dictionary, owner: &[u8], key: &[u8]) -> Option<f64> {
    let value = resolve(doc, cell.get(b"A").ok()?);
    let attrs = match value {
        Object::Array(items) if items.len() <= 4 => items.as_slice(),
        Object::Array(_) => return None,
        value => std::slice::from_ref(value),
    };
    attrs.iter().find_map(|value| {
        let a = resolve(doc, value).as_dict().ok()?;
        if a.get(b"O").and_then(Object::as_name).ok()? != owner {
            return None;
        }
        super::super::number(a.get(key).ok()?).ok()
    })
}

impl Tables {
    /// Only place columns when the declared widths fill the single row of an
    /// explicitly bounded table. Sectioned, spanning and partial rows need more
    /// evidence to place them. Their runs retain their original width and outer table bounds.
    pub(super) fn row_spaces(
        &mut self,
        doc: &Document,
        row: ObjectId,
        parent: ObjectId,
        cells: &[Object],
        bounds: Option<[f64; 4]>,
        spaces: &mut BTreeMap<ObjectId, CellSpace>,
    ) -> Result<(), String> {
        let parent_node = super::node(doc, parent)?;
        let table = if parent_node.get(b"S").and_then(Object::as_name).ok() == Some(b"Table") {
            parent
        } else {
            super::reference(get(parent_node, b"P")?)?
        };
        let remaining = self.spanning_rows.entry(table).or_default();
        let occupied = *remaining > 0;
        *remaining = remaining.saturating_sub(1);
        let mut widths = Vec::with_capacity(cells.len());
        for item in cells {
            let id = super::reference(item)?;
            let cell = super::node(doc, id)?;
            let width = cell_attribute(doc, cell, b"Layout", b"Width");
            if let Some(span) = cell_attribute(doc, cell, b"Table", b"RowSpan") {
                *remaining = (*remaining).max((span as u32).saturating_sub(1));
            }
            if occupied
                || cells.len() > 1
                || width.is_some()
                || cell_attribute(doc, cell, b"Layout", b"Height").is_some()
            {
                spaces.insert(id, CellSpace::OriginalColumn(bounds));
            }
            widths.push((id, width));
        }
        let Some([left, bottom, right, top]) = bounds else {
            return Ok(());
        };
        if table != parent || occupied {
            return Ok(());
        }
        // Integer MCIDs describe painted table content, not rows.
        let mut rows = super::kids(doc, parent_node)?
            .iter()
            .filter_map(|item| item.as_reference().ok());
        if rows.next() != Some(row) || rows.next().is_some() {
            return Ok(());
        }
        let total: Option<f64> = widths.iter().map(|(_, width)| *width).sum();
        if !total.is_some_and(|sum| (sum - (right - left)).abs() < 1e-6) {
            return Ok(());
        }
        let mut x = left;
        for (id, width) in widths {
            let end = x + width.expect("every width contributed to the total");
            let height = cell_attribute(doc, super::node(doc, id)?, b"Layout", b"Height");
            if height.is_none_or(|h| (h - (top - bottom)).abs() < 1e-6) {
                spaces.insert(
                    id,
                    CellSpace::DeclaredColumn {
                        bounds: [x, bottom, end, top],
                        opposite: [left + (right - end), right - (x - left)],
                    },
                );
            }
            x = end;
        }
        Ok(())
    }

    pub(super) fn read(doc: &Document, root: &Dictionary) -> Result<Self, String> {
        let mut result = Self::default();
        if let Ok(tree) = root.get(b"IDTree") {
            let mut visited = BTreeSet::new();
            read_names(doc, tree, 0, &mut visited, &mut result.index, &mut 0)
                .map_err(|_| id_tree_error())?;
        }
        Ok(result)
    }

    pub(super) fn cell(
        &mut self,
        doc: &Document,
        cell: &Dictionary,
        id: ObjectId,
        table: ObjectId,
    ) -> Result<(), String> {
        let header = name(get(cell, b"S")?)? == b"TH";
        if let Ok(value) = cell.get(b"ID") {
            let key = identifier(value)?;
            if !header
                || self.index.get(key) != Some(&id)
                || self.headers.insert(key.to_vec(), table).is_some()
            {
                return Err(said!("tagged header and IDTree disagree on ownership"));
            }
        }
        let Ok(attributes) = cell.get(b"A") else {
            return Ok(());
        };
        let attributes = resolve(doc, attributes);
        let attributes = match attributes {
            Object::Array(items) => items.as_slice(),
            value => std::slice::from_ref(value),
        };
        if attributes.is_empty() || attributes.len() > 4 {
            return Err(invalid());
        }
        let mut seen = BTreeSet::new();
        for value in attributes {
            let value = resolve(doc, value).as_dict().map_err(|_| invalid())?;
            // ISO 32000-1 Table 343: a cell's authored size and its placement
            // in the row, which LibreOffice 26.2 writes beside the Table
            // object. They are the cell's allocation and not the ink of its
            // text, so an edit inside the cell leaves them true.
            if value.get(b"O").and_then(Object::as_name).ok() == Some(b"Layout") {
                keys(value, &[b"O", b"Placement", b"Width", b"Height"], || {
                    said!("table cell layout attributes")
                })?;
                if !seen.insert(b"Layout".as_slice())
                    || value.get(b"Placement").is_ok_and(|placement| {
                        !matches!(placement.as_name(), Ok(b"Inline" | b"Block"))
                    })
                    || [b"Width".as_slice(), b"Height"].iter().any(|key| {
                        value.get(key).is_ok_and(|size| {
                            size.as_name().ok() != Some(b"Auto")
                                && !super::super::number(size)
                                    .is_ok_and(|size| size.is_finite() && size >= 0.0)
                        })
                    })
                {
                    return Err(invalid());
                }
                continue;
            }
            keys(
                value,
                &[b"O", b"RowSpan", b"ColSpan", b"Headers", b"Scope"],
                || said!("table cell attributes"),
            )?;
            if name(get(value, b"O")?)? != b"Table" {
                return Err(invalid());
            }
            for key in [b"RowSpan".as_slice(), b"ColSpan"] {
                if let Ok(span) = value.get(key) {
                    if !(1..=128).contains(&integer(span)?) || !seen.insert(key) {
                        return Err(invalid());
                    }
                }
            }
            if let Ok(scope) = value.get(b"Scope") {
                if !header
                    || !matches!(name(scope)?, b"Row" | b"Column" | b"Both")
                    || !seen.insert(b"Scope")
                {
                    return Err(invalid());
                }
            }
            if let Ok(headers) = value.get(b"Headers") {
                let headers = array(resolve(doc, headers))?;
                // Header-to-header graphs need a separate cycle/meaning check.
                if !seen.insert(b"Headers") || headers.len() > 16 || (header && !headers.is_empty())
                {
                    return Err(invalid());
                }
                let mut unique = BTreeSet::new();
                for value in headers {
                    let key = identifier(value)?;
                    if !unique.insert(key) {
                        return Err(invalid());
                    }
                    self.links.push((table, key.to_vec()));
                }
            }
        }
        Ok(())
    }

    pub(super) fn finish(&self) -> Result<(), String> {
        // Checking only referenced headers misses stale or detached IDTree
        // entries. Every indexed identifier must belong to a visited TH.
        if self.headers.len() != self.index.len() {
            return Err(said!("tagged header and IDTree disagree on ownership"));
        }
        for (table, key) in &self.links {
            if self.headers.get(key) != Some(table) {
                return Err(said!("tagged cell references an unknown or foreign header"));
            }
        }
        Ok(())
    }
}

// ISO 32000-1 Tables 36, 322 and 323: byte-string keys, ordered name-tree
// leaves and exact Limits at every non-root node. Recursion is bounded before
// descending, independently of the node and identifier counts.
fn read_names(
    doc: &Document,
    value: &Object,
    depth: usize,
    visited: &mut BTreeSet<ObjectId>,
    index: &mut BTreeMap<Vec<u8>, ObjectId>,
    nodes: &mut usize,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    if depth > 8 || *nodes >= 128 {
        return Err(invalid());
    }
    *nodes += 1;
    if let Object::Reference(id) = value {
        if !visited.insert(*id) {
            return Err(invalid());
        }
    } else if depth != 0 {
        return Err(invalid());
    }
    let node = resolve(doc, value).as_dict().map_err(|_| invalid())?;
    keys(
        node,
        if depth == 0 {
            &[b"Names", b"Kids"]
        } else {
            &[b"Names", b"Kids", b"Limits"]
        },
        || said!("IDTree node"),
    )?;
    if node.has(b"Names") == node.has(b"Kids") {
        return Err(invalid());
    }
    let mut first = Vec::new();
    let mut last = Vec::new();
    if let Ok(names) = node.get(b"Names") {
        let names = array(resolve(doc, names))?;
        if names.is_empty()
            || names.len() % 2 != 0
            || names.len() / 2 + index.len() > MAX_CONTENT_ITEMS
        {
            return Err(invalid());
        }
        for pair in names.chunks_exact(2) {
            let key = identifier(&pair[0])?;
            if key <= last.as_slice() || index.insert(key.to_vec(), reference(&pair[1])?).is_some()
            {
                return Err(invalid());
            }
            if first.is_empty() {
                first = key.to_vec();
            }
            last = key.to_vec();
        }
    } else {
        let kids = array(resolve(doc, get(node, b"Kids")?))?;
        if kids.is_empty() || kids.len() > 128 {
            return Err(invalid());
        }
        for kid in kids {
            let (low, high) = read_names(doc, kid, depth + 1, visited, index, nodes)?;
            if low <= last {
                return Err(invalid());
            }
            if first.is_empty() {
                first = low;
            }
            last = high;
        }
    }
    if depth != 0 {
        let limits = array(resolve(doc, get(node, b"Limits")?))?;
        if limits.len() != 2 || identifier(&limits[0])? != first || identifier(&limits[1])? != last
        {
            return Err(invalid());
        }
    }
    Ok((first, last))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    #[test]
    fn textedit_idtree_bounds_nodes_and_entries_independently() {
        for count in [128, 129] {
            let doc = Document::new();
            let names: Vec<_> = (0..count)
                .flat_map(|n| {
                    [
                        Object::string_literal(format!("SYNTHETIC_{n:03}")),
                        Object::Reference((n + 1, 0)),
                    ]
                })
                .collect();
            let root = dictionary! { "IDTree" => dictionary! { "Names" => names } };
            assert_eq!(Tables::read(&doc, &root).is_ok(), count == 128);
        }
        for extra in [false, true] {
            let mut doc = Document::new();
            let mut kids = Vec::new();
            for n in 0..64 {
                let key = Object::string_literal(format!("SYNTHETIC_{n:03}"));
                let limits = vec![key.clone(), key.clone()];
                let mut child = doc.add_object(dictionary! { "Names" => vec![key, Object::Reference((1000+n,0))], "Limits" => limits.clone() });
                // 64 leaves + 63 intermediates + the root = 128 nodes.
                if n != 0 || extra {
                    child = doc.add_object(dictionary! { "Kids" => vec![Object::Reference(child)], "Limits" => limits });
                }
                kids.push(Object::Reference(child));
            }
            let tree = doc.add_object(dictionary! { "Kids" => kids });
            let root = dictionary! { "IDTree" => tree };
            assert_eq!(Tables::read(&doc, &root).is_ok(), !extra);
            let root = dictionary! { "IDTree" => doc.objects[&tree].clone() };
            assert_eq!(
                Tables::read(&doc, &root).is_ok(),
                !extra,
                "inline root counts too"
            );
        }
    }

    #[test]
    fn textedit_idtree_requires_ordered_keys_and_disjoint_children() {
        for split in [false, true] {
            for reverse in [false, true] {
                let mut doc = Document::new();
                let mut keys = ["SYNTHETIC_A", "SYNTHETIC_B"];
                if reverse {
                    keys.reverse();
                }
                let tree = if split {
                    let kids: Vec<_> = keys.into_iter().enumerate().map(|(n, key)| {
                        let key = Object::string_literal(key);
                        doc.add_object(dictionary! { "Names" => vec![key.clone(), Object::Reference((100+n as u32, 0))], "Limits" => vec![key.clone(), key] }).into()
                    }).collect();
                    dictionary! { "Kids" => kids }
                } else {
                    dictionary! { "Names" => vec![Object::string_literal(keys[0]), Object::Reference((100,0)), Object::string_literal(keys[1]), Object::Reference((101,0))] }
                };
                let root = dictionary! { "IDTree" => tree };
                assert_eq!(Tables::read(&doc, &root).is_ok(), !reverse);
            }
        }
    }
}
