//! Local actions store command arguments and selection slots, never screen coordinates.
use crate::{Document, NodeId, Result, Session, bad, find_command, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Tape {
    pub steps: Vec<Step>,
    #[serde(skip)]
    pub paused: bool,
    #[serde(skip)]
    pub warning: Option<String>,
    #[serde(skip)]
    pub(crate) pending: Option<(String, Value)>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Step {
    pub command: String,
    pub args: Value,
    input: Vec<NodeId>,
    names: Vec<String>,
    output: Vec<NodeId>,
}
fn allowed(id: &str) -> bool {
    !matches!(
        id.split('.').next(),
        Some(
            "file"
                | "doc"
                | "library"
                | "plugin"
                | "image"
                | "comment"
                | "version"
                | "branch"
                | "app"
                | "command"
                | "agent"
                | "pref"
                | "widget"
                | "live"
                | "page"
        )
    ) && !matches!(id, "edit.repeat" | "edit.pasteDesignLayers" | "edit.undo" | "edit.redo")
        && (find_command(id).is_some_and(|c| c.history) || id == "edit.copy")
}
impl Tape {
    pub(crate) fn capture(&mut self, id: &str, args: &Value, doc: &Document, input: Vec<NodeId>, output: Vec<NodeId>) {
        if self.paused {
            return;
        }
        if !allowed(id) || args.to_string().len() > 256 * 1024 {
            if find_command(id).is_some_and(|c| c.history) || matches!(id, "edit.undo" | "edit.redo") || id.starts_with("file.") {
                self.warning = Some(format!("未录入 {id}"))
            }
            return;
        }
        let names = input.iter().map(|n| doc.node(*n).map(|n| n.name.clone()).unwrap_or_default()).collect();
        self.steps.push(Step { command: id.into(), args: args.clone(), input, names, output });
    }
    pub(crate) fn gesture(&mut self, before: &Document, after: &Document, ids: &[NodeId], label: &str) {
        if self.paused {
            return;
        }
        if let Some((cmd, args)) = self.pending.take() {
            self.capture(&cmd, &args, before, ids.to_vec(), ids.to_vec());
            return;
        }
        let start = self.steps.len();
        for &id in ids {
            let (Some(a), Some(b)) = (before.node(id), after.node(id)) else { continue };
            if a == b {
                continue;
            }
            if let (Some(old), Some(new)) = (a.kind.text(), b.kind.text())
                && old.characters != new.characters
            {
                self.capture("text.set", &json!({"id":id,"characters":new.characters}), before, ids.to_vec(), ids.to_vec());
                continue;
            }
            let mut p = json!({"id":id});
            if a.width != b.width {
                p["width"] = json!(b.width)
            }
            if a.height != b.height {
                p["height"] = json!(b.height)
            }
            if a.opacity != b.opacity {
                p["opacity"] = json!(b.opacity)
            }
            let x = a.transform.as_coeffs();
            let y = b.transform.as_coeffs();
            if x[..4] != y[..4] {
                p["rotation"] = json!(y[1].atan2(y[0]).to_degrees())
            }
            if p.as_object().unwrap().len() > 1 {
                self.capture("node.set", &p, before, ids.to_vec(), ids.to_vec())
            }
            if x[4..] != y[4..] && a.parent == b.parent {
                self.capture("transform.move", &json!({"ids":[id],"dx":y[4]-x[4],"dy":y[5]-x[5]}), before, ids.to_vec(), ids.to_vec());
            }
        }
        if self.steps.len() == start {
            self.warning = Some(format!("未录入 {label}"))
        }
    }
    pub fn play(&self, s: &mut Session, label: &str) -> Result<()> {
        if s.recording.is_some() || self.steps.is_empty() {
            return Err(bad("action", "请先停止录制并选择有步骤的动作"));
        }
        let mut map = HashMap::new();
        let initial = s.selection();
        let mut first = true;
        s.grouped(label, |s| {
            for (i, step) in self.steps.iter().enumerate() {
                let result = (|| -> Result<()> {
                    let id = &step.command;
                    if !allowed(id) {
                        return Err(bad("action", "无法回放此操作"));
                    }
                    let mut selected = vec![];
                    if first && map.is_empty() && !step.input.is_empty() {
                        if initial.len() != step.input.len() {
                            return Err(bad("action", format!("请选中 {} 个图层", step.input.len())));
                        }
                        map.extend(step.input.iter().copied().zip(initial.iter().copied()));
                        first = false;
                    }
                    for (old, name) in step.input.iter().zip(&step.names) {
                        let doc = s.doc()?;
                        if !map.contains_key(old) {
                            let root = initial.first().and_then(|n| doc.node(*n)?.parent).unwrap_or(s.page()?);
                            let mut matches = doc.subtree(root).into_iter().filter(|&n| doc.node(n).is_some_and(|v| v.name == *name));
                            let target = matches
                                .next()
                                .filter(|_| matches.next().is_none())
                                .ok_or_else(|| bad("action", format!("找不到唯一的图层「{name}」")))?;
                            map.insert(*old, target);
                        }
                        let target = map[old];
                        if doc.node(target).is_none() {
                            return Err(bad("action", "目标图层不存在"));
                        }
                        selected.push(target);
                    }
                    if !selected.is_empty() {
                        s.set_selection(selected.clone())
                    }
                    let mut p = step.args.clone();
                    let remap = |v: &mut Value| -> Result<()> {
                        let n = params::id_of(v).and_then(|k| map.get(&k)).ok_or_else(|| bad("action", "无法确定目标图层"))?;
                        *v = json!(n);
                        Ok(())
                    };
                    for k in ["id", "parent", "targetId", "sourceId", "nodeId", "frameId", "beforeId", "afterId", "keyObject"] {
                        if let Some(v) = p.get_mut(k).filter(|v| !v.is_null()) {
                            remap(v)?
                        }
                    }
                    if let Some(ids) = p.get_mut("ids").and_then(Value::as_array_mut) {
                        for v in ids {
                            remap(v)?
                        }
                    }
                    if matches!(id.as_str(), "fill.set" | "stroke.set") && p.get("visible").is_some() {
                        let index = p["index"].as_u64().unwrap_or(0) as usize;
                        for n in selected {
                            let node = s.doc()?.node(n).ok_or_else(|| bad("action", "图层不存在"))?;
                            if index >= if id == "fill.set" { node.fills.len() } else { node.strokes.len() } {
                                return Err(bad("action", format!("缺少第 {} 项填充或描边", index + 1)));
                            }
                        }
                    }
                    s.execute(id, &p)?;
                    if step.output != step.input {
                        let now = s.selection();
                        if now.len() != step.output.len() {
                            return Err(bad("action", "操作后的图层数量与录制时不同"));
                        }
                        map.extend(step.output.iter().copied().zip(now));
                    }
                    Ok(())
                })();
                result.map_err(|e| bad("action", format!("第 {} 步 {}，{e}", i + 1, step.command)))?;
            }
            Ok(())
        })
    }
}
