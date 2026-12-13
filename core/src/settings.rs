//! Ajustes sueltos: números y textos.

use anyhow::Result;
use rusqlite::{Connection, params};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
    CREATE TABLE IF NOT EXISTS texts (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

pub fn number(db: &Connection, key: &str) -> Option<i64> {
    db.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).ok()
}

pub fn set(db: &Connection, key: &str, value: i64) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, value])?;
    Ok(())
}

pub fn text(db: &Connection, key: &str) -> Option<String> {
    db.query_row("SELECT value FROM texts WHERE key=?1", [key], |r| r.get(0)).ok()
}

pub fn set_text(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO texts (key, value) VALUES (?1, ?2)", params![key, value])?;
    Ok(())
}
