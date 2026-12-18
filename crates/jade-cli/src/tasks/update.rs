use jade_core::{
    get_task, update_task, Db, RepeatCronUpdate, StatusUpdateResult, TaskStatus, UpdateTaskInput,
};

use crate::due::parse_due_for_update;
use crate::output::print_task;
use crate::tasks::UpdateArgs;

pub fn run(db: &Db, args: UpdateArgs, json: bool) -> anyhow::Result<()> {
    let status = args
        .status
        .as_deref()
        .map(TaskStatus::parse)
        .transpose()
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let due = args.due.as_deref().map(parse_due_for_update).transpose()?;

    let repeat_cron = match args.repeat.as_deref() {
        None => None,
        Some(value) if value.eq_ignore_ascii_case("none") => Some(RepeatCronUpdate::Clear),
        Some(value) => Some(RepeatCronUpdate::Set(value.to_owned())),
    };

    let tag_names = if args.clear_tags {
        Some(Vec::new())
    } else if args.tags.is_empty() {
        None
    } else {
        Some(args.tags)
    };

    // Deduplicate ids while preserving command-line order.
    let mut ids = Vec::new();
    for id in args.id {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    // Fail before mutating anything if any target id is missing/deleted.
    for id in &ids {
        get_task(db, *id)?;
    }

    let mut results = Vec::with_capacity(ids.len());
    for id in ids {
        let result = update_task(
            db,
            UpdateTaskInput {
                id,
                title: args.title.clone(),
                description: args.description.clone(),
                status,
                due,
                tag_names: tag_names.clone(),
                repeat_cron: repeat_cron.clone(),
            },
        )?;
        results.push(result);
    }

    if results.len() == 1 {
        print_update_result(&results[0], json)?;
    } else if json {
        let tasks: Vec<_> = results.iter().map(|result| &result.task).collect();
        println!("{}", serde_json::to_string_pretty(&tasks)?);
    } else {
        for (index, result) in results.iter().enumerate() {
            if index > 0 {
                println!();
            }
            print_update_result(result, false)?;
        }
    }
    Ok(())
}

fn print_update_result(result: &StatusUpdateResult, json: bool) -> anyhow::Result<()> {
    if let Some(spawned) = &result.spawned {
        if !json {
            println!("Spawned next occurrence:");
            print_task(spawned, false)?;
            println!();
            println!("Completed:");
        }
    }
    print_task(&result.task, json)
}
