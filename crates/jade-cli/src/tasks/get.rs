use jade_core::{get_task, list_tasks, Db};

use crate::ids::resolve_id;
use crate::output::Globals;
use crate::tasks::{emit_task, GetArgs};

pub fn run(db: &Db, args: GetArgs, globals: &Globals) -> anyhow::Result<()> {
    let tasks = list_tasks(db)?;
    let id = resolve_id(
        &args.id,
        tasks.iter().map(|task| (task.id, task.title.as_str())),
        "task",
    )?;
    let task = get_task(db, id)?;
    let format = globals.effective_format(None);
    emit_task(&task, globals, format)
}
