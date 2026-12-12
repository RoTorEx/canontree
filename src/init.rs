use std::fs;
use std::path::Path;

pub fn scaffold_project(root: &Path) -> Result<Vec<String>, String> {
    if root.join("BUSINESS.md").exists() {
        return Err(format!(
            "{} already exists; refusing to overwrite existing product contracts",
            root.join("BUSINESS.md").display()
        ));
    }

    let mut created = Vec::new();
    let mut write = |rel: &str, content: &str| -> Result<(), String> {
        let p = root.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        fs::write(&p, content).map_err(|e| format!("write {}: {e}", p.display()))?;
        created.push(rel.to_string());
        Ok(())
    };

    write(
        "canontree.toml",
        r#"root_file = "BUSINESS.md"
business_dir = "business"
entry_state = "app.launch"
screens_dir = "screens"
git_repos = ["."]
"#,
    )?;

    write(
        "BUSINESS.md",
        r#"# Product Canon

Root router for product laws, the `app.launch` entry state, and scoped domain contracts under `business/<scope>/*.md`.
This starter describes a tiny to-do list. Replace it with your own product.

| Scope | Files | Owns |
| --- | --- | --- |
| `tasks` | [list](business/tasks/list.md) | The task list, adding a task, and finishing one |

## Law: `app.one-primary-action`
- **Title:** One primary action per screen
- **Rules:**
  - Every screen has exactly one primary button.

## State: `app.launch`
- **Title:** Open the app
- **Status:** `active`
- **Screens:** `system`
- **Laws:** `app.one-primary-action`
- **User sees:** The app opens on the task list.
- **Rules:**
  - The list opens even when it is empty.
- **Transitions:**
  - `system` -> `tasks.list` : show the task list
"#,
    )?;

    write(
        "business/tasks/list.md",
        r#"---
scope: tasks
owns_code:
  - src/tasks.rs
---

# Tasks

## Law: `tasks.title-required`
- **Title:** A task needs a title
- **Rules:**
  - A task cannot be saved without a title of 1 to 80 characters.

## State: `tasks.list`
- **Title:** Task list
- **Status:** `active`
- **Screens:** `tasks-list`
- **Laws:** `app.one-primary-action`
- **User sees:** Open tasks in the order they were added, and an Add button.
- **Rules:**
  - Finished tasks leave the list.
- **Transitions:**
  - `tap Add` -> `tasks.add` : open the new task form
  - `tap a task` -> `tasks.done` : mark the task as finished
  - `tap Reminders` `[later]` -> `tasks.reminders` : preview reminders

## State: `tasks.add`
- **Title:** New task
- **Status:** `active`
- **Screens:** `tasks-add`
- **Laws:** `tasks.title-required`, `app.one-primary-action`
- **User sees:** One title field and a Save button.
- **Rules:**
  - Save stays disabled while the title is empty.
- **Transitions:**
  - `tap Save` `[title filled in]` -> `tasks.list` : save the task and show it in the list
  - `tap Cancel` -> `tasks.list` : leave without saving

## State: `tasks.done`
- **Title:** Task finished
- **Status:** `active`
- **Screens:** `tasks-done`
- **Laws:** `app.one-primary-action`
- **User sees:** A short confirmation naming the finished task.
- **Rules:**
  - Finishing a task cannot be undone from this screen.
- **Transitions:**
  - `tap Back to list` -> `tasks.list` : return to the remaining tasks

## State: `tasks.reminders`
- **Title:** Reminders
- **Status:** `later`
- **Screens:** `system`
- **User sees:** A reminder time next to each task.
- **Rules:**
  - Planned for a later version; nothing is built yet.
"#,
    )?;

    // Create the owned stub file and mock screens so `canontree check` passes immediately.
    if !root.join("src/tasks.rs").exists() {
        write("src/tasks.rs", "// Task module owned by business/tasks\n")?;
    }

    write(
        "screens/tasks-list.svg",
        &demo_phone_svg("Tasks", "3 open", "Add"),
    )?;
    write(
        "screens/tasks-add.svg",
        &demo_phone_svg("New task", "Title", "Save"),
    )?;
    write(
        "screens/tasks-done.svg",
        &demo_phone_svg("Done", "Task finished", "Back to list"),
    )?;

    Ok(created)
}

fn demo_phone_svg(title: &str, headline: &str, button: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="640" viewBox="0 0 320 640">
  <rect width="320" height="640" rx="32" fill="#ffffff" stroke="#bbbbbb" stroke-width="2"/>
  <text x="28" y="60" fill="#555555" font-family="-apple-system, sans-serif" font-size="14">{title}</text>
  <text x="28" y="112" fill="#111111" font-family="-apple-system, sans-serif" font-size="30" font-weight="700">{headline}</text>
  <rect x="24" y="150" width="272" height="52" rx="10" fill="none" stroke="#bbbbbb"/>
  <rect x="24" y="214" width="272" height="52" rx="10" fill="none" stroke="#bbbbbb"/>
  <rect x="24" y="556" width="272" height="50" rx="10" fill="#111111"/>
  <text x="160" y="587" text-anchor="middle" fill="#ffffff" font-family="-apple-system, sans-serif" font-size="16" font-weight="600">{button}</text>
</svg>
"##
    )
}
