use jade_core::{create_task, end_of_day_today, get_settings, CreateTaskInput, Db};

use crate::due::parse_due_for_create_with_eod;
use crate::output::{read_stdin_text, Globals};
use crate::tasks::{emit_task, AddArgs};

pub fn run(db: &Db, args: AddArgs, globals: &Globals) -> anyhow::Result<()> {
    let settings = get_settings(db)?;
    let description = if args.stdin {
        Some(read_stdin_text()?)
    } else {
        args.description
    };
    let due_at = match args.due.as_deref() {
        Some(value) => parse_due_for_create_with_eod(value, settings.end_of_day)?,
        None => end_of_day_today(settings.end_of_day),
    };

    let task = create_task(
        db,
        CreateTaskInput {
            title: args.title,
            description,
            due_at,
            tag_names: args.tags,
            repeat_cron: args.repeat,
        },
    )?;
    let format = globals.effective_format(None);
    emit_task(&task, globals, format)
}
