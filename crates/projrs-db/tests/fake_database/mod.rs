// Upstream: PROJ/test/unit/test_factory.cpp

//! A database with upstream's fake rows.

#![allow(dead_code, clippy::unwrap_used)]

use std::path::PathBuf;

use projrs_db::sqlite::SqliteRows;
use rusqlite::Connection;

use crate::proj_db::database;

/// A database with the layout of the real one and only upstream's fake rows.
pub struct FakeDatabase {
    directory: tempfile::TempDir,
    pub connection: Connection,
}

impl FakeDatabase {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let structure = SqliteRows::open(database(), &[])
            .unwrap()
            .structure()
            .unwrap();
        let connection = Connection::open(directory.path().join("fake.db")).unwrap();
        for sql in structure {
            connection.execute_batch(&sql).unwrap();
        }
        connection
            .execute_batch(include_str!("../data/fake_epsg.sql"))
            .unwrap();
        Self {
            directory,
            connection,
        }
    }

    pub fn path(&self) -> PathBuf {
        self.directory.path().join("fake.db")
    }
}
