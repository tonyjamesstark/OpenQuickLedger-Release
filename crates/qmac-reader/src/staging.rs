//! The raw layer: every table, column and row of the store as it is, plus Core Data's entity names. Nothing here
//! knows what a column means, so nothing in the file is lost before mapping.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::ReadError;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum V {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(#[serde(serialize_with = "hex")] Vec<u8>),
}

fn hex<S: serde::Serializer>(b: &[u8], s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

impl V {
    pub fn int(&self) -> Option<i64> {
        match self {
            V::Int(i) => Some(*i),
            V::Real(f) if f.fract() == 0.0 => Some(*f as i64),
            V::Text(t) => t.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn real(&self) -> Option<f64> {
        match self {
            V::Int(i) => Some(*i as f64),
            V::Real(f) => Some(*f),
            V::Text(t) => t.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            V::Text(t) => Some(t),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, V::Null)
    }
}

#[derive(Debug, Serialize)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<V>>,
    /// Z_PK -> row.
    #[serde(skip)]
    pub pks: HashMap<i64, usize>,
}

impl Table {
    pub fn col(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Serialize)]
pub struct Entity {
    pub name: String,
    pub sup: i64,
}

#[derive(Debug, Serialize)]
pub struct Staging {
    /// Z_ENT -> entity, from Z_PRIMARYKEY.
    pub entities: BTreeMap<i64, Entity>,
    pub tables: BTreeMap<String, Table>,
}

const NULL: V = V::Null;

/// One row of a table, read by column name; a column the file doesn't have reads as NULL.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub table: &'a Table,
    pub i: usize,
}

impl<'a> Row<'a> {
    pub fn get(&self, col: &str) -> &'a V {
        self.table.col(col).map(|c| &self.table.rows[self.i][c]).unwrap_or(&NULL)
    }
    pub fn pk(&self) -> i64 {
        self.get("Z_PK").int().unwrap_or(-1)
    }
    pub fn text(&self, col: &str) -> String {
        match self.get(col) {
            V::Text(t) => t.trim().to_string(),
            V::Int(i) => i.to_string(),
            _ => String::new(),
        }
    }
}

impl Staging {
    /// Loads every table of the store at `path`, which must be the reader's own copy: opening it may fold a copied
    /// `-wal` file into it, which is how changes Quicken hasn't checkpointed yet are seen.
    pub(crate) fn open_copy(path: &Path) -> Result<Staging, ReadError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(path, flags).map_err(|e| ReadError::Unreadable(e.to_string()))?;
        let names: Vec<String> = match db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        {
            Ok(n) => n,
            // An encrypted file, or not SQLite at all, fails here.
            Err(_) => return Err(ReadError::NotQuicken),
        };
        if !names.iter().any(|n| n.eq_ignore_ascii_case("ZACCOUNT")) {
            return Err(ReadError::NotQuicken);
        }
        let mut tables = BTreeMap::new();
        for name in names.iter().filter(|n| !n.starts_with("sqlite_")) {
            let err = |e: rusqlite::Error| ReadError::Unreadable(format!("{name}: {e}"));
            let mut q = db.prepare(&format!("SELECT * FROM \"{}\"", name.replace('"', "\"\""))).map_err(err)?;
            let columns: Vec<String> = q.column_names().map(|c| c.to_string()).collect();
            let n = columns.len();
            let rows = q
                .query_map([], |r| {
                    (0..n)
                        .map(|i| {
                            Ok(match r.get_ref(i)? {
                                ValueRef::Null => V::Null,
                                ValueRef::Integer(x) => V::Int(x),
                                ValueRef::Real(x) => V::Real(x),
                                ValueRef::Text(t) => V::Text(String::from_utf8_lossy(t).into_owned()),
                                ValueRef::Blob(b) => V::Blob(b.to_vec()),
                            })
                        })
                        .collect::<Result<Vec<V>, _>>()
                })
                .map_err(err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(err)?;
            let pks = columns
                .iter()
                .position(|c| c.eq_ignore_ascii_case("Z_PK"))
                .map(|c| rows.iter().enumerate().filter_map(|(i, r)| r[c].int().map(|pk| (pk, i))).collect())
                .unwrap_or_default();
            tables.insert(name.to_ascii_uppercase(), Table { columns, rows, pks });
        }
        let mut entities = BTreeMap::new();
        if let Some(t) = tables.get("Z_PRIMARYKEY") {
            for i in 0..t.rows.len() {
                let r = Row { table: t, i };
                if let Some(ent) = r.get("Z_ENT").int() {
                    entities.insert(ent, Entity { name: r.text("Z_NAME"), sup: r.get("Z_SUPER").int().unwrap_or(0) });
                }
            }
        }
        Ok(Staging { entities, tables })
    }

    pub fn rows(&self, table: &str) -> impl Iterator<Item = Row<'_>> {
        self.tables.get(table).into_iter().flat_map(|t| (0..t.rows.len()).map(move |i| Row { table: t, i }))
    }

    /// The row with this Z_PK.
    pub fn by_pk(&self, table: &str, pk: i64) -> Option<Row<'_>> {
        let t = self.tables.get(table)?;
        t.pks.get(&pk).map(|&i| Row { table: t, i })
    }

    /// Whether entity `ent` is `name` or one of its subentities.
    pub fn is_a(&self, ent: i64, name: &str) -> bool {
        let mut e = ent;
        for _ in 0..64 {
            let Some(x) = self.entities.get(&e) else { return false };
            if x.name == name {
                return true;
            }
            e = x.sup;
        }
        false
    }

    pub fn entity_of(&self, r: &Row) -> i64 {
        r.get("Z_ENT").int().unwrap_or(0)
    }
}
