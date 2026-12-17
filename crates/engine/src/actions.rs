//! Local actions store command arguments and selection slots, never screen coordinates.
use crate::{Document, NodeId, Result, Session, bad, find_command, params};
use figcraft_doc::{Node, NodeGuid, NodeKind};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    template: Option<Box<Node>>,
}
fn can_create(n: &Node) -> bool {
    !(!n.children.is_empty()
        || !matches!(
            n.kind,
            NodeKind::Text(_)
                | NodeKind::Rectangle
                | NodeKind::Ellipse { .. }
                | NodeKind::Frame
                | NodeKind::Vector { .. }
                | NodeKind::Line
                | NodeKind::Polygon { .. }
                | NodeKind::Star { .. }
        ))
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
    /// Refuse to silently rebind a later operation to an unrelated layer.
    pub fn remove_step(&mut self, index: usize) -> std::result::Result<(), String> {
        let step = self.steps.get(index).ok_or("步骤不存在")?;
        for id in step.output.iter().filter(|id| !step.input.contains(id)) {
            if let Some((later, _)) = self.steps.iter().enumerate().skip(index + 1).find(|(_, s)| {
                s.input.contains(id)
                    || s.template.as_ref().and_then(|n| n.parent) == Some(*id)
                    || s.args.get("parent").and_then(params::id_of) == Some(*id)
            }) {
                return Err(format!("第 {} 步还要用到这个图层，请先删除第 {} 步", later + 1, later + 1));
            }
        }
        self.steps.remove(index);
        Ok(())
    }

    pub(crate) fn capture(&mut self, id: &str, args: &Value, doc: &Document, input: Vec<NodeId>, output: Vec<NodeId>) {
        if self.paused || id == "file.refresh" {
            return;
        }
        if !allowed(id) || args.to_string().len() > 256 * 1024 {
            if find_command(id).is_some_and(|c| c.history) || matches!(id, "edit.undo" | "edit.redo") || id.starts_with("file.") {
                self.warning = Some(format!("未录入 {id}"))
            }
            return;
        }
        let names = input.iter().map(|n| doc.node(*n).map(|n| n.name.clone()).unwrap_or_default()).collect();
        self.steps.push(Step { command: id.into(), args: args.clone(), input, names, output, template: None });
    }
    pub(crate) fn created(&mut self, n: &Node) {
        if !can_create(n) {
            self.warning = Some("当前图层无法完整录制".into());
            return;
        }
        self.steps.push(Step {
            command: "node.create".into(),
            args: json!({"name":n.name,"type":n.kind.type_name()}),
            input: vec![],
            names: vec![],
            output: vec![n.id],
            template: Some(Box::new(n.clone())),
        });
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
        if s.ds()?.interaction.is_some() {
            return Err(bad("action", "请先完成当前编辑"));
        }
        let initial = s.selection();
        let root = match initial.as_slice() {
            [n] if matches!(s.doc()?.get(*n)?.kind, NodeKind::Frame) => *n,
            [n, ..] => s.doc()?.get(*n)?.parent.unwrap_or(s.page()?),
            _ => s.page()?,
        };
        // A user can explicitly bind all external targets by selecting them in recording order.
        let mut slots = Vec::new();
        let mut known = std::collections::HashSet::new();
        for step in &self.steps {
            for &n in &step.input {
                if known.insert(n) {
                    slots.push(n)
                }
            }
            known.extend(step.output.iter().copied());
        }
        if initial.len() == slots.len() {
            map.extend(slots.iter().copied().zip(initial.iter().copied()));
        }
        let mut first = true;
        s.grouped(label, |s| {
            for (i, step) in self.steps.iter().enumerate() {
                let result = (|| -> Result<()> {
                    let id = &step.command;
                    if !allowed(id) {
                        return Err(bad("action", "无法回放此操作"));
                    }
                    if let Some(node) = &step.template {
                        if !can_create(node) || step.output != [node.id] || id != "node.create" {
                            return Err(bad("action", "无法创建该图层"));
                        }
                        let parent = node.parent.and_then(|n| map.get(&n).copied()).unwrap_or(root);
                        let mut copy = (**node).clone();
                        copy.guid = NodeGuid::fresh();
                        s.begin_interaction("Create layer")?;
                        let result = s.preview(|doc, sel| {
                            copy.id = doc.alloc_id();
                            let target = doc.insert(copy, parent, None)?;
                            *sel = vec![target];
                            Ok(())
                        });
                        if let Err(e) = result {
                            s.cancel_interaction()?;
                            return Err(e);
                        }
                        s.commit_interaction()?;
                        let target = *s.selection().first().ok_or_else(|| bad("action", "新建图层失败"))?;
                        map.insert(node.id, target);
                        return Ok(());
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
                    if id == "text.set" && selected.iter().any(|n| s.doc().ok().and_then(|d| d.node(*n)).is_none_or(|n| n.kind.text().is_none())) {
                        return Err(bad("action", "请选中可编辑的文字图层。旧版漏录新建步骤的动作需要重录。"));
                    }
                    if !selected.is_empty() {
                        s.set_selection(selected.clone())
                    }
                    let mut p = step.args.clone();
                    if (id.ends_with(".create") || id.starts_with("shape."))
                        && let Some(old) = p.get("parent").and_then(params::id_of)
                    {
                        map.entry(old).or_insert(root);
                    }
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
                result.map_err(|e| {
                    let detail = match e {
                        crate::EngineError::BadParams { msg, .. } => msg,
                        other => other.to_string(),
                    };
                    bad("action", format!("第 {} 步，{detail}", i + 1))
                })?;
            }
            Ok(())
        })
    }
}
