//! What one change did to an event, as the values it replaced and put in: enough
//! to take it back or do it again without keeping the whole event.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Seg {
    Index(usize),
    Key(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Change {
    /// A value replaced; an absent one stands for `null`.
    #[serde(rename = "s")]
    Set(Vec<Seg>, Value, Value),
    /// A run of a list replaced, where the length changed.
    #[serde(rename = "l")]
    Splice(Vec<Seg>, usize, Vec<Value>, Vec<Value>),
}

impl Change {
    pub fn path(&self) -> &[Seg] {
        match self {
            Change::Set(path, ..) | Change::Splice(path, ..) => path,
        }
    }

    /// Whether the two touch the same thing, or one holds what the other changed.
    pub fn overlaps(&self, other: &Change) -> bool {
        let shared = self.path().iter().zip(other.path()).all(|(a, b)| a == b);
        let (short, long) = if self.path().len() <= other.path().len() { (self, other) } else { (other, self) };
        match short {
            // A list that grew at its end leaves what was in it alone.
            Change::Splice(path, at, old, _) if long.path().len() > path.len() => {
                shared && matches!(long.path()[path.len()], Seg::Index(i) if i >= *at && i < *at + old.len())
            }
            Change::Splice(_, at, ..) => match long {
                Change::Splice(_, other_at, ..) => shared && at == other_at,
                Change::Set(..) => shared,
            },
            Change::Set(..) => shared,
        }
    }
}

pub fn diff(old: &Value, new: &Value) -> Vec<Change> {
    let mut out = Vec::new();
    walk(old, new, &mut Vec::new(), &mut out);
    out
}

fn walk(old: &Value, new: &Value, path: &mut Vec<Seg>, out: &mut Vec<Change>) {
    if old == new {
        return;
    }
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for key in keys {
                path.push(Seg::Key(key.clone()));
                walk(a.get(key).unwrap_or(&Value::Null), b.get(key).unwrap_or(&Value::Null), path, out);
                path.pop();
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                path.push(Seg::Index(i));
                walk(a, b, path, out);
                path.pop();
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            let head = a.iter().zip(b).take_while(|(a, b)| a == b).count();
            let most = a.len().min(b.len()) - head;
            let tail = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
            out.push(Change::Splice(path.clone(), head, a[head..a.len() - tail].to_vec(), b[head..b.len() - tail].to_vec()));
        }
        _ => out.push(Change::Set(path.clone(), old.clone(), new.clone())),
    }
}

/// Does the changes (`forward`) or takes them back. What a change does not
/// name stays as it is, such as a check made since.
pub fn apply(value: &mut Value, changes: &[Change], forward: bool) {
    let mut one = |change: &Change| match change {
        Change::Set(path, old, new) => {
            let to = if forward { new } else { old };
            let Some((last, parents)) = path.split_last() else {
                *value = to.clone();
                return;
            };
            let Some(at) = find(value, parents) else { return };
            match (at, last) {
                (Value::Object(map), Seg::Key(key)) => {
                    if to.is_null() {
                        map.remove(key);
                    } else {
                        map.insert(key.clone(), to.clone());
                    }
                }
                (Value::Array(list), Seg::Index(i)) => {
                    if let Some(slot) = list.get_mut(*i) {
                        *slot = to.clone();
                    }
                }
                _ => {}
            }
        }
        Change::Splice(path, at, old, new) => {
            let (from, to) = if forward { (old, new) } else { (new, old) };
            let Some(found) = find(value, path) else { return };
            // A list left out of the file while empty comes back.
            if found.is_null() {
                *found = Value::Array(Vec::new());
            }
            if let Value::Array(list) = found {
                let start = (*at).min(list.len());
                let end = (start + from.len()).min(list.len());
                list.splice(start..end, to.iter().cloned());
            }
        }
    };
    if forward {
        changes.iter().for_each(&mut one);
    } else {
        changes.iter().rev().for_each(&mut one);
    }
}

fn find<'a>(mut value: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    for seg in path {
        value = match seg {
            Seg::Key(key) => value.as_object_mut()?.entry(key.clone()).or_insert(Value::Null),
            Seg::Index(i) => value.as_array_mut()?.get_mut(*i)?,
        };
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_patch_goes_both_ways() {
        let old = json!({"a": [1, 2, 3], "b": {"c": null}, "gone": 1});
        let new = json!({"a": [1, 9, 2, 3], "b": {"c": 4}, "new": [true]});
        let changes = diff(&old, &new);
        let mut value = old.clone();
        apply(&mut value, &changes, true);
        assert_eq!(value, json!({"a": [1, 9, 2, 3], "b": {"c": 4}, "new": [true]}));
        apply(&mut value, &changes, false);
        assert_eq!(value, json!({"a": [1, 2, 3], "b": {}, "gone": 1}));
    }
}
