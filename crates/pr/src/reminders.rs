//! Per-checkout reminders retain the creation head until the recorded deadline. GitHub owns PR status.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub enum ReminderChange<'a> {
    RememberFirst(&'a str),
    Remove,
}

pub fn reminder_change(head: Option<&str>) -> (change: ReminderChange<'_>)
    ensures match (head, change) {
        (Some(given), ReminderChange::RememberFirst(first)) => first@ == given@,
        (None, ReminderChange::Remove) => true,
        _ => false,
    },
{
    match head {
        Some(value) => ReminderChange::RememberFirst(value),
        None => ReminderChange::Remove,
    }
}

/// A reader or a terminal query can open an existing database without creating an empty one.
pub fn opens_database(present: bool, create: bool) -> (open: bool)
    ensures open == (present || create),
{ present || create }

pub fn visible_reminders(rows: usize) -> (count: usize)
    ensures count <= rows, count <= 3, count == if rows <= 3 { rows } else { 3usize },
{ if rows <= 3 { rows } else { 3 } }

pub enum Store { Reject, Existing, Create }

/// Both a redirected host directory and a symlink at the database path
/// disqualify the store, even when the caller is allowed to create it.
pub fn store(local: bool, symlink: bool, create: bool) -> (plan: Store)
    ensures plan == if !local || symlink { Store::Reject }
        else if create { Store::Create } else { Store::Existing },
{
    if !local || symlink { Store::Reject }
    else if create { Store::Create }
    else { Store::Existing }
}

pub fn needs_full_vacuum(mode: i64) -> (needed: bool)
    ensures needed == (mode != 1),
{ mode != 1 }

pub enum Root { Current, Explicit, Invalid }

pub fn list_root(count: usize, host_flag: bool) -> (root: Root)
    ensures root == if count == 1 { Root::Current }
        else if count == 3 && host_flag { Root::Explicit }
        else { Root::Invalid },
{
    if count == 1 { Root::Current }
    else if count == 3 && host_flag { Root::Explicit }
    else { Root::Invalid }
}

pub fn list_result<T,E>(read: core::result::Result<T,E>)
    -> (out: (u8, core::result::Result<T,E>))
    ensures out.1 == read, out.0 == (if read.is_ok() { 0u8 } else { 2u8 }),
{
    let code = if read.is_ok() { 0 } else { 2 };
    (code, read)
}
}

#[cfg(not(verus_keep_ghost))]
use crate::{CliOutput, verified_snapshot};
#[cfg(not(verus_keep_ghost))]
use rusqlite::{Connection, OpenFlags, functions::FunctionFlags, params};
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::{error::Error, ffi::OsString, path::Path, time::Duration};

#[cfg(not(verus_keep_ghost))]
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 949ccc8ef2ee68721a206ceca79334890cfc65f06ef5dc41c30b520160ca3c92 Open SQLite with the requested filesystem and journal settings.
fn database(root: &Path, create: bool) -> Result<Option<Connection>> {
    let dir = root.join(".chrono-harness");
    let path = dir.join("pr-reminders.sqlite3");
    if !opens_database(path.try_exists()?, create) {
        return Ok(None);
    }
    let base = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let local = dir.canonicalize()? == dir;
    let flags = match store(
        local,
        local && path.symlink_metadata().is_ok_and(|m| m.is_symlink()),
        create,
    ) {
        Store::Reject => return Err("reminder storage must belong to this checkout".into()),
        Store::Existing => base,
        Store::Create => base | OpenFlags::SQLITE_OPEN_CREATE,
    };
    let db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "secure_delete", true)?;
    let mode: i64 = db.pragma_query_value(None, "auto_vacuum", |row| row.get(0))?;
    if needs_full_vacuum(mode) {
        // Empty databases adopt the format before their first table. Existing
        // databases require a one-time rebuild to add SQLite's pointer map.
        db.execute_batch("PRAGMA auto_vacuum=FULL")?;
        let applied: i64 = db.pragma_query_value(None, "auto_vacuum", |row| row.get(0))?;
        if needs_full_vacuum(applied) {
            db.execute_batch("VACUUM")?;
        }
    }
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("reminder_deadline", 1, flags, |ctx| {
        Ok(verified_snapshot::reminder_deadline(ctx.get(0)?))
    })?;
    db.create_scalar_function("reminder_expired", 2, flags, |ctx| {
        Ok(verified_snapshot::reminder_expired(
            ctx.get(0)?,
            ctx.get(1)?,
        ))
    })?;
    db.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS reminder(
          repository TEXT NOT NULL, number INTEGER NOT NULL, head TEXT NOT NULL,
          expires INTEGER NOT NULL, PRIMARY KEY(repository, number)
        ) WITHOUT ROWID;
        DELETE FROM reminder WHERE reminder_expired(expires, unixepoch());",
    )?;
    Ok(Some(db))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary d95d94bdc660da25edc978daf144e4a67a1db3107991af9721be5b73078056a5 Format up to visible_reminders SQLite rows for stderr.
pub(crate) fn summary(root: &Path, repository: &str, current: Option<u64>) -> Result<String> {
    let Some(db) = database(root, false)? else {
        return Ok(String::new());
    };
    // The fourth row signals truncation without counting or loading the full list.
    let mut query = db.prepare(
        "SELECT number FROM reminder WHERE repository=?1 AND number IS NOT ?2
         AND NOT reminder_expired(expires, unixepoch()) ORDER BY number LIMIT 4",
    )?;
    let numbers = query
        .query_map(params![repository, current], |row| row.get::<_, u64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if numbers.is_empty() {
        return Ok(String::new());
    }
    let mut hint = String::from(if crate::chinese() {
        "本地 PR 提醒："
    } else {
        "Local PR reminders:"
    });
    let count = visible_reminders(numbers.len());
    for number in &numbers[..count] {
        hint.push_str(&format!(" #{number}"));
    }
    if count < numbers.len() {
        hint.push_str(" ...");
    }
    hint.push('\n');
    Ok(hint)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary c9bc26866f5277c673f18a2e7201ab2a2428b119d0fd814ac2476183db8819ac Apply reminder_change to the repository SQLite table.
pub(crate) fn update(root: &Path, repository: &str, number: u64, head: Option<&str>) -> Result<()> {
    let change = reminder_change(head);
    let Some(db) = database(root, matches!(change, ReminderChange::RememberFirst(_)))? else {
        return Ok(());
    };
    match change {
        ReminderChange::RememberFirst(head) => db.execute(
            "INSERT INTO reminder VALUES (?1,?2,?3,reminder_deadline(unixepoch()))
                    ON CONFLICT(repository,number) DO NOTHING",
            params![repository, number, head],
        )?,
        ReminderChange::Remove => db.execute(
            "DELETE FROM reminder WHERE repository=?1 AND number=?2",
            params![repository, number],
        )?,
    };
    Ok(())
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 52584b07b9572da7cf193614658179f7a446b315a86b57abaf4fabdbd5becb1b Decode host arguments and read reminders from SQLite.
fn read(raw: &[OsString]) -> Result<Vec<Value>> {
    let root = match list_root(
        raw.len(),
        raw.get(1).is_some_and(|flag| flag == "--host-root"),
    ) {
        Root::Current => Path::new("."),
        Root::Explicit => Path::new(&raw[2]),
        Root::Invalid => return Err("usage: chrono-pr pr-reminders [--host-root ROOT]".into()),
    }
    .canonicalize()?;
    let Some(db) = database(&root, false)? else {
        return Ok(vec![]);
    };
    let mut select = db.prepare(
        "SELECT repository,number,head,expires FROM reminder
                                 WHERE NOT reminder_expired(expires, unixepoch()) ORDER BY repository,number",
    )?;
    let rows = select.query_map([], |r| {
        let repository: String = r.get(0)?;
        let number: u64 = r.get(1)?;
        Ok(json!({"repository":repository,"pr":number,
                  "url":format!("https://github.com/{repository}/pull/{number}"),
                  "head_at_creation":r.get::<_,String>(2)?,"expires_at_unix":r.get::<_,i64>(3)?}))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary fa95714209f80e10a67f3c0a1a113a884ef1aef43f512f65b6ce8138b548ef08 Serialize the SQLite query result for the CLI.
pub(crate) fn list(raw: &[OsString]) -> CliOutput {
    let (exit_code, result) = list_result(read(raw));
    let body = match result {
        Ok(prs) => json!({"schema":"chrono-pr-reminders/v1","pull_requests":prs}),
        Err(err) => json!({"schema":"chrono-pr-reminders/v1","error":err.to_string()}),
    };
    CliOutput {
        exit_code,
        stdout: format!("{body}\n"),
        stderr: String::new(),
    }
}
