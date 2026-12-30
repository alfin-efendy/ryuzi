//! Session tasks. Schemas from fixtures/selection/task-tools-offer-by-model.json.
use super::{Grant, Judgement, Report, ToolResult, ToolSpec, ToolUse};
use crate::application::session::ToolRecord;
use serde_json::{json, Value};
use std::sync::Arc;

pub(super) const CREATE: ToolSpec = ToolSpec {
    name: "TaskCreate",
    description: "Add a pending task to this session. Give it a title, details and optionally a phrase describing work in progress.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"subject":{"description":"A brief title for the task","type":"string"},"description":{"description":"What needs to be done","type":"string"},"activeForm":{"description":"Present continuous form shown in spinner when in_progress (e.g., \"Running tests\")","type":"string"},"metadata":{"description":"Arbitrary metadata to attach to the task","type":"object","propertyNames":{"type":"string"},"additionalProperties":{}}},"required":["subject","description"],"additionalProperties":false}"#,
};

pub(super) const GET: ToolSpec = ToolSpec {
    name: "TaskGet",
    description: "Look up a task in this session by its ID.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"taskId":{"description":"The ID of the task to retrieve","type":"string"}},"required":["taskId"],"additionalProperties":false}"#,
};

pub(super) const LIST: ToolSpec = ToolSpec {
    name: "TaskList",
    description: "Show this session's tasks in ID order.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}"#,
};

pub(super) const UPDATE: ToolSpec = ToolSpec {
    name: "TaskUpdate",
    description:
        "Change a task's details, status, owner or dependencies by ID. Use deleted to remove it.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"taskId":{"description":"The ID of the task to update","type":"string"},"subject":{"description":"New subject for the task","type":"string"},"description":{"description":"New description for the task","type":"string"},"activeForm":{"description":"Present continuous form shown in spinner when in_progress (e.g., \"Running tests\")","type":"string"},"status":{"description":"New status for the task","anyOf":[{"type":"string","enum":["pending","in_progress","completed"]},{"type":"string","const":"deleted"}]},"addBlocks":{"description":"Task IDs that this task blocks","type":"array","items":{"type":"string"}},"addBlockedBy":{"description":"Task IDs that block this task","type":"array","items":{"type":"string"}},"owner":{"description":"New owner for the task","type":"string"},"metadata":{"description":"Metadata keys to merge into the task. Set a key to null to delete it.","type":"object","propertyNames":{"type":"string"},"additionalProperties":{}}},"required":["taskId"],"additionalProperties":false}"#,
};

pub(super) fn is_task(name: &str) -> bool {
    matches!(name, "TaskCreate" | "TaskGet" | "TaskList" | "TaskUpdate")
}

/// The comparator's task-tool families for build 2.1.337; newer families are left out on purpose.
const FAMILIES: [&str; 15] = [
    "claude-3-opus",
    "claude-3-sonnet",
    "claude-3-haiku",
    "claude-3-5-sonnet",
    "claude-3-5-haiku",
    "claude-3-7-sonnet",
    "claude-opus-4-0",
    "claude-opus-4-1",
    "claude-opus-4-5",
    "claude-opus-4-6",
    "claude-opus-4-7",
    "claude-sonnet-4-0",
    "claude-sonnet-4-5",
    "claude-sonnet-4-6",
    "claude-haiku-4-5",
];

/// What the two environment switches say about the Task tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TaskTools {
    /// Not configured by a launch: a bare `Actions` keeps the four off.
    #[default]
    Off,
    On,
    Unset,
}

pub(super) fn switches(var: impl Fn(&str) -> Option<String>) -> TaskTools {
    // print-opus-todo-tools-tasks-off offers TodoWrite alone. Ryuzi offers neither.
    if var("RYUZI_ENABLE_TASKS").as_deref() == Some("false") {
        return TaskTools::Off;
    }
    match var("RYUZI_ENABLE_TODO_TOOLS").as_deref() {
        Some("true") => TaskTools::On,
        Some("false") => TaskTools::Off,
        _ => TaskTools::Unset,
    }
}

pub(super) fn enabled_for(switch: TaskTools, model: &str) -> bool {
    match switch {
        TaskTools::On => true,
        TaskTools::Off => false,
        TaskTools::Unset => enabled_default(model),
    }
}

fn enabled_default(model: &str) -> bool {
    if model.is_empty() {
        return true;
    }
    let lower = model.to_ascii_lowercase();
    if lower.contains("application-inference-profile") {
        return true;
    }
    // Deliberate difference (ADR 0059, the owner's ruling of 2026-12-16): the comparator's list
    // names only its own vendor's families and gives every other name nothing
    // (task-tools-offer-by-model.json, the gpt-4o cases). Ryuzi serves other vendors' Models too,
    // and those get the four by default; a Claude name follows the comparator's list.
    if !lower.contains("claude") {
        return true;
    }
    let name = match lower.rfind('[') {
        Some(at) if lower.ends_with(']') => &lower[..at],
        _ => lower.as_str(),
    };
    FAMILIES.iter().any(|family| {
        name == *family
            || name
                .strip_prefix(family)
                .is_some_and(|rest| rest.starts_with('-'))
    })
}

pub(super) fn valid(call: &ToolUse) -> bool {
    let input = &call.input;
    let create = match call.name.as_str() {
        "TaskList" => return input.is_empty(),
        "TaskGet" => return input.len() == 1 && call.text("taskId").is_some(),
        "TaskCreate" if input.contains_key("subject") && input.contains_key("description") => true,
        "TaskUpdate" if input.contains_key("taskId") => false,
        _ => return false,
    };
    input.iter().all(|(key, value)| match key.as_str() {
        "subject" | "description" | "activeForm" => value.is_string(),
        "metadata" => value.is_object(),
        "taskId" | "owner" if !create => value.is_string(),
        "addBlocks" | "addBlockedBy" if !create => value
            .as_array()
            .is_some_and(|ids| ids.iter().all(Value::is_string)),
        "status" if !create => matches!(
            value.as_str(),
            Some("pending" | "in_progress" | "completed" | "deleted")
        ),
        _ => false,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct List {
    last_id: usize,
    items: Arc<Vec<Value>>,
}

impl Judgement {
    /// Current task files in creation order, including the active form and status.
    pub fn tasks(&self) -> &[Value] {
        &self.task_list.items
    }

    pub(super) fn run_task(
        &self,
        call: &ToolUse,
        grant: Grant,
        record: &mut Option<ToolRecord<'_>>,
    ) -> (ToolResult, Report) {
        let text = match call.name.as_str() {
            "TaskCreate" => {
                let id = (self.task_list.last_id + 1).to_string();
                let subject = call.text("subject").unwrap();
                let description = call.text("description").unwrap();
                let mut task = json!({"id":id, "subject":subject, "description":description});
                let result = json!({"task":task});
                for key in ["activeForm", "metadata"] {
                    if let Some(value) = call.input.get(key) {
                        task[key] = value.clone();
                    }
                }
                task["status"] = json!("pending");
                task["blocks"] = json!([]);
                task["blockedBy"] = json!([]);
                *record = Some(ToolRecord::Task { task, result });
                format!("Task #{id} created successfully: {subject}")
            }
            // TaskList and TaskGet results are unmeasured in task-list-120x40.json. Use plain JSON.
            "TaskList" => serde_json::to_string(self.tasks()).unwrap(),
            "TaskGet" | "TaskUpdate" => {
                let id = call.text("taskId").unwrap();
                let Some(task) = self.tasks().iter().find(|task| task["id"] == id) else {
                    // Unmeasured: no recording shows Task #{id} not found; task-list-120x40.json
                    // always names an existing task.
                    return (
                        ToolResult::not_run(&call.id, format!("Task #{id} not found")),
                        Report::Refused,
                    );
                };
                if call.name == "TaskGet" {
                    task.to_string()
                } else {
                    let (task, result, fields) = update(task, call);
                    *record = Some(ToolRecord::Task { task, result });
                    format!("Updated task #{id} {fields}").trim_end().to_owned()
                }
            }
            _ => unreachable!(),
        };
        (
            ToolResult::ran(&call.id, text, None),
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        )
    }
}

impl List {
    /// A reopened Session's list: tasks already in ascending ID order.
    pub(super) fn from_saved(items: Vec<Value>) -> Self {
        let last_id = items
            .iter()
            .filter_map(|task| task["id"].as_str()?.parse().ok())
            .max()
            .unwrap_or(0);
        Self {
            last_id,
            items: Arc::new(items),
        }
    }

    /// Publish only changes whose result was recorded.
    pub(super) fn apply(&mut self, task: Value) {
        let items = Arc::make_mut(&mut self.items);
        if let Some(index) = items.iter().position(|item| item["id"] == task["id"]) {
            if task["status"] == "deleted" {
                items.remove(index);
            } else {
                items[index] = task;
            }
        } else {
            self.last_id += 1;
            items.push(task);
        }
    }
}

fn update(previous: &Value, call: &ToolUse) -> (Value, Value, String) {
    let mut task = previous.clone();
    let mut fields = Vec::new();
    for (key, value) in &call.input {
        let field = match key.as_str() {
            "taskId" => continue,
            "addBlocks" => "blocks",
            "addBlockedBy" => "blockedBy",
            other => other,
        };
        match field {
            "blocks" | "blockedBy" => {
                let ids = task[field].as_array_mut().unwrap();
                for id in value.as_array().unwrap() {
                    if !ids.contains(id) {
                        ids.push(id.clone());
                    }
                }
            }
            "metadata" => {
                if task[field].is_null() {
                    task[field] = json!({});
                }
                let metadata = task[field].as_object_mut().unwrap();
                for (name, entry) in value.as_object().unwrap() {
                    if entry.is_null() {
                        metadata.remove(name);
                    } else {
                        metadata.insert(name.clone(), entry.clone());
                    }
                }
            }
            _ => task[field] = value.clone(),
        }
        fields.push(field);
    }
    let mut result = json!({"success":true, "taskId":task["id"], "updatedFields":fields});
    if previous["status"] != task["status"] {
        result["statusChange"] = json!({"from":previous["status"],"to":task["status"]});
    }
    (task, result, fields.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_tools_default_follows_the_comparator_families() {
        for family in FAMILIES {
            assert!(enabled_for(TaskTools::Unset, family), "{family}");
            assert!(
                enabled_for(TaskTools::Unset, &format!("{family}-20250101")),
                "{family} dated"
            );
            assert!(
                enabled_for(TaskTools::Unset, &format!("{family}[1m]")),
                "{family} [1m]"
            );
        }
        assert!(enabled_for(TaskTools::Unset, "claude-3-5-sonnet-20241022"));
        assert!(enabled_for(TaskTools::Unset, "claude-sonnet-4-6[1m]"));
        assert!(enabled_for(TaskTools::Unset, ""));
        assert!(enabled_for(
            TaskTools::Unset,
            "us.anthropic.application-inference-profile.abc"
        ));
        for model in [
            "claude-opus-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-2",
            "claude-opus-4-70",
            "claude-sonnet-4-60",
            "claude-opus-5-5-medium",
        ] {
            assert!(!enabled_for(TaskTools::Unset, model), "{model}");
        }
        // Other vendors' Models: on by default (ADR 0059), off with either switch.
        for model in [
            "gpt-4o",
            "gpt-6.2-sol",
            "gemini-4-hydrogen-medium",
            "big-pickle",
        ] {
            assert!(enabled_for(TaskTools::Unset, model), "{model}");
            assert!(!enabled_for(TaskTools::Off, model), "{model}");
        }
        assert!(enabled_for(TaskTools::On, "claude-opus-5-5"));
        assert!(!enabled_for(TaskTools::Off, "claude-sonnet-4-6"));
    }
}
