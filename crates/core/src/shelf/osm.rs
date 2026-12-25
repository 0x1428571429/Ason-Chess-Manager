//! The `.osm` file: a zip holding one event, its steps and a manifest.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{FORMAT, Line, Shelf};
use crate::{Delta, Error, Seg, Step, Tournament};

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u32,
    app: String,
    /// SHA-256 of the event, shortened.
    hash: String,
    head: u64,
}

pub(super) struct Opened {
    pub event: Tournament,
    pub steps: Vec<Step>,
    pub head: u64,
}

/// Phone numbers, e-mail addresses and form answers are not sent along.
fn strip(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                match key.as_str() {
                    "contact" => *value = json!(""),
                    "answers" => *value = json!({}),
                    _ => strip(value),
                }
            }
        }
        Value::Array(list) => list.iter_mut().for_each(strip),
        _ => {}
    }
}

fn private(path: &[Seg]) -> bool {
    path.iter().any(|s| matches!(s, Seg::Key(k) if k == "contact" || k == "answers"))
}

impl Shelf {
    /// The event as a file, with its steps unless it is not this program's to
    /// carry on; contact details only when asked for.
    pub(super) fn export(&self, t: &Tournament, contacts: bool) -> Result<Vec<u8>, Error> {
        let id = crate::history::key(t);
        let mut event = serde_json::to_value(t).map_err(|_| Error::BadFile)?;
        if !contacts {
            strip(&mut event);
        }
        // Who may send from a phone, and what they sent, stays on this computer.
        let phone = |path: &[Seg]| matches!(path.first(), Some(Seg::Key(k)) if k == "phone");
        if let Some(map) = event.as_object_mut() {
            map.remove("phone");
        }
        let mine: std::collections::HashSet<u64> = self.history.steps.iter().filter(|s| s.items_of(id).next().is_some() && s.deltas.iter().any(|d| matches!(d, Delta::Changed { id: of, .. } if of == id))).map(|s| s.seq).collect();
        // Each step hangs on the nearest one before it that goes along.
        let near = |mut seq: u64| {
            while seq != 0 && !mine.contains(&seq) {
                seq = self.history.step(seq).map_or(0, |s| s.parent);
            }
            seq
        };
        let mut log = String::new();
        for step in self.history.steps.iter().filter(|s| mine.contains(&s.seq)) {
            let mut step = step.clone();
            step.parent = near(step.parent);
            step.items.retain(|(of, _)| of == id);
            step.deltas.retain(|d| d.id() == id);
            for delta in &mut step.deltas {
                if let Delta::Changed { changes, .. } = delta {
                    changes.retain(|c| !phone(c.path()));
                }
            }
            if !contacts {
                for delta in &mut step.deltas {
                    if let Delta::Changed { changes, .. } = delta {
                        changes.retain(|c| !private(c.path()));
                        for change in changes {
                            match change {
                                crate::Change::Set(_, a, b) => [a, b].into_iter().for_each(strip),
                                crate::Change::Splice(_, _, a, b) => a.iter_mut().chain(b).for_each(strip),
                            }
                        }
                    }
                }
            }
            log += &serde_json::to_string(&step).map_err(|_| Error::BadFile)?;
            log.push('\n');
        }
        let data = event.to_string();
        let manifest = Manifest { format: t.format.max(FORMAT), app: env!("CARGO_PKG_VERSION").into(), hash: super::fresh(&data), head: near(self.history.head()) };
        let manifest = serde_json::to_string(&manifest).map_err(|_| Error::BadFile)?;
        Ok(stored_zip(&[("manifest.json", manifest.as_bytes()), ("tournament.json", data.as_bytes()), ("log.jsonl", log.as_bytes())]))
    }

    /// Puts an imported event's steps after the one that added it, so that they
    /// can be undone here as they could where the file was written.
    pub(super) fn graft(&mut self, opened: Opened, id: &str) {
        let Some(added) = self.history.steps.last().map(|s| s.seq) else { return };
        let mut numbers = std::collections::HashMap::new();
        let mut next = self.history.next_seq();
        let old_head = opened.head;
        for mut step in opened.steps {
            numbers.insert(step.seq, next);
            step.seq = next;
            step.parent = numbers.get(&step.parent).copied().unwrap_or(added);
            next += 1;
            for (of, _) in &mut step.items {
                *of = id.to_owned();
            }
            for delta in &mut step.deltas {
                if let Delta::Changed { id: of, .. } = delta {
                    *of = id.to_owned();
                }
            }
            self.note(&Line::Step(step.clone()));
            self.history.push(step);
        }
        self.history.head = numbers.get(&old_head).copied().unwrap_or(added);
        self.moved();
    }
}

/// Reads a file back. A plain event in JSON is taken too.
pub(super) fn open(bytes: &[u8]) -> Result<Opened, Error> {
    if !bytes.starts_with(b"PK") {
        let text = std::str::from_utf8(bytes).map_err(|_| Error::BadFile)?;
        return Ok(Opened { event: Tournament::from_json(text.trim_start_matches('\u{feff}'))?, steps: Vec::new(), head: 0 });
    }
    let entry = |name: &str| unzip(bytes, name).ok_or(Error::BadFile);
    let manifest: Manifest = serde_json::from_slice(&entry("manifest.json")?).map_err(|_| Error::BadFile)?;
    let data = String::from_utf8(entry("tournament.json")?).map_err(|_| Error::BadFile)?;
    if super::fresh(&data) != manifest.hash {
        return Err(Error::BadFile);
    }
    let mut event = Tournament::from_json(&data)?;
    let newer = manifest.format > FORMAT;
    if newer {
        event.format = manifest.format;
    }
    // Steps written by a later version may not mean here what they meant there.
    let log = if newer { String::new() } else { String::from_utf8(entry("log.jsonl")?).map_err(|_| Error::BadFile)? };
    let steps = log.lines().map(serde_json::from_str).collect::<Result<Vec<Step>, _>>().map_err(|_| Error::BadFile)?;
    Ok(Opened { event, steps, head: manifest.head })
}

fn crc(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 });
    }
    !data.iter().fold(!0u32, |c, &b| table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8))
}

pub(crate) fn stored_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut index) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let at = out.len() as u32;
        // Version, flags (names in UTF-8), deflate, no time, a fixed date.
        let mut head = vec![20, 0, 0, 8, 8, 0, 0, 0, 0x21, 0];
        head.extend(crc(data).to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        out.extend(*b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(&packed);
        index.extend(*b"PK\x01\x02");
        index.extend([20, 0]);
        index.extend(&head);
        index.extend([0; 10]);
        index.extend(at.to_le_bytes());
        index.extend(name.as_bytes());
    }
    let (at, size, count) = (out.len() as u32, index.len() as u32, files.len() as u16);
    out.extend(index);
    out.extend(*b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn unzip(bytes: &[u8], wanted: &str) -> Option<Vec<u8>> {
    let u16at = |i: usize| Some(u16::from_le_bytes(bytes.get(i..i + 2)?.try_into().ok()?) as usize);
    let u32at = |i: usize| Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?) as usize);
    let end = bytes.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let mut at = u32at(end + 16)?;
    for _ in 0..u16at(end + 10)? {
        let (method, packed, name, extra, comment, local) = (u16at(at + 10)?, u32at(at + 20)?, u16at(at + 28)?, u16at(at + 30)?, u16at(at + 32)?, u32at(at + 42)?);
        if bytes.get(at + 46..at + 46 + name)? == wanted.as_bytes() {
            let start = local + 30 + u16at(local + 26)? + u16at(local + 28)?;
            let data = bytes.get(start..start + packed)?;
            return match method {
                0 => Some(data.to_vec()),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, 256 << 20).ok(),
                _ => None,
            };
        }
        at += 46 + name + extra + comment;
    }
    None
}
