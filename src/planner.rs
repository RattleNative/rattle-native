//! The planner owns its IDs. Projects and tags are shared by name, and task
//! completion and ordering are local UI state keyed by task ID.
use rattle_native::{Bridge, RowChange, bridge_record};

bridge_record! { struct Project { id: i64, name: String } }
bridge_record! { struct Tag { id: i64, label: String } }
bridge_record! { struct WorkItem { id: i64, title: String, project_id: i64, tag_id: i64 } }
bridge_record! { struct NewTask {
    project: String, tag: String, title: String,
    projects: Vec<Project>, tags: Vec<Tag>, tasks: Vec<WorkItem>
} }
bridge_record! { struct Plan {
    projects: Vec<Project>, tags: Vec<Tag>, tasks: Vec<WorkItem>
} }
bridge_record! { struct TaskTitle { title: String } }

fn next(ids: impl Iterator<Item = i64>) -> Result<i64, String> {
    ids.max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "No IDs left".into())
}

fn plan_task(mut input: NewTask) -> Result<Plan, String> {
    let project = input.project.trim();
    let tag = input.tag.trim();
    let title = input.title.trim();
    if project.is_empty() || tag.is_empty() || title.is_empty() {
        return Err("Enter a project, tag and task".into());
    }
    let project_id = match input.projects.iter().find(|p| p.name == project) {
        Some(p) => p.id,
        None => {
            let id = next(input.projects.iter().map(|p| p.id))?;
            input.projects.push(Project {
                id,
                name: project.into(),
            });
            id
        }
    };
    let tag_id = match input.tags.iter().find(|t| t.label == tag) {
        Some(t) => t.id,
        None => {
            let id = next(input.tags.iter().map(|t| t.id))?;
            input.tags.push(Tag {
                id,
                label: tag.into(),
            });
            id
        }
    };
    let id = next(input.tasks.iter().map(|t| t.id))?;
    input.tasks.push(WorkItem {
        id,
        title: title.into(),
        project_id,
        tag_id,
    });
    Ok(Plan {
        projects: input.projects,
        tags: input.tags,
        tasks: input.tasks,
    })
}

pub fn register(bridge: &mut Bridge) -> Result<(), &'static str> {
    bridge.register("planTask", plan_task)?;
    bridge.register_row_with("retitle", |mut task: WorkItem, draft: TaskTitle| {
        let title = draft.title.trim();
        if title.is_empty() {
            return Err("Enter a task title".into());
        }
        task.title = title.into();
        Ok(RowChange::Update(task))
    })?;
    Ok(())
}
