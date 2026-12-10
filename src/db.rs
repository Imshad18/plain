// Plain database: tables of things, saved in a SQLite file.
#[allow(unused_imports)]
use crate::interp::{article, Interp, R};
#[allow(unused_imports)]
use crate::value::*;
#[allow(unused_imports)]
use indexmap::IndexMap;
#[cfg(feature = "desktop")]
use rusqlite::{params_from_iter, types::ValueRef, Connection};

#[cfg(feature = "desktop")]
fn table_name(it: &Interp, t: &str) -> R<String> {
    let clean: String = t.trim().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    if clean.is_empty() {
        return it.fail("A table needs a name, like \"orders\"");
    }
    Ok(format!("t_{}", clean.to_lowercase()))
}

#[cfg(feature = "desktop")]
impl Interp {
    pub fn db_open(&mut self, path: &str) -> R<Value> {
        let full = if path == ":memory:" { path.to_string() } else { self.path(path).to_string_lossy().to_string() };
        if !self.dbs.contains_key(&full) {
            let conn = if path == ":memory:" { Connection::open_in_memory() } else { Connection::open(&full) };
            match conn {
                Ok(c) => {
                    self.dbs.insert(full.clone(), c);
                }
                Err(e) => return self.fail(format!("I couldn't open the database \"{}\": {}", path, e)),
            }
        }
        let mut m = IndexMap::new();
        m.insert("__kind".to_string(), Value::text("database"));
        m.insert("path".to_string(), Value::text(full));
        Ok(Value::map(m))
    }

    fn conn_key(&self, db: &Value) -> R<String> {
        if !db.is_kind("database") {
            return self.fail(format!("I expected a database here, but got {}. Open one with: open database \"app.db\" as db", article(db.kind())));
        }
        Ok(db.get("path").to_string())
    }

    fn ensure_table(&mut self, key: &str, t: &str) -> R<()> {
        let sql = format!("CREATE TABLE IF NOT EXISTS \"{}\" (id INTEGER PRIMARY KEY AUTOINCREMENT, data TEXT NOT NULL)", t);
        let r = self.dbs[key].execute(&sql, []);
        r.map(|_| ()).or_else(|e| self.fail(format!("Database problem: {}", e)))
    }

    fn row_data(v: &Value) -> String {
        match v {
            Value::Map(m) => {
                let mut c = IndexMap::new();
                for (k, x) in m.borrow().iter() {
                    if k != "id" && !k.starts_with("__") {
                        c.insert(k.clone(), x.clone());
                    }
                }
                to_json(&Value::map(c))
            }
            other => {
                let mut c = IndexMap::new();
                c.insert("value".to_string(), other.clone());
                to_json(&Value::map(c))
            }
        }
    }

    pub fn db_save(&mut self, item: &Value, db: &Value, table: &str) -> R<()> {
        let key = self.conn_key(db)?;
        let t = table_name(self, table)?;
        self.ensure_table(&key, &t)?;
        let data = Self::row_data(item);
        let id = item.get("id").num();
        let conn = &self.dbs[&key];
        let res = match id {
            Some(id) => {
                let n = conn.execute(&format!("UPDATE \"{}\" SET data = ?1 WHERE id = ?2", t), rusqlite::params![data, id as i64]);
                match n {
                    Ok(0) => conn
                        .execute(&format!("INSERT INTO \"{}\" (id, data) VALUES (?1, ?2)", t), rusqlite::params![id as i64, data])
                        .map(|_| id as i64),
                    Ok(_) => Ok(id as i64),
                    Err(e) => Err(e),
                }
            }
            None => conn.execute(&format!("INSERT INTO \"{}\" (data) VALUES (?1)", t), rusqlite::params![data]).map(|_| conn.last_insert_rowid()),
        };
        match res {
            Ok(new_id) => {
                if let Value::Map(_) = item {
                    item.set("id", Value::Num(new_id as f64));
                }
                Ok(())
            }
            Err(e) => self.fail(format!("I couldn't save into \"{}\": {}", table, e)),
        }
    }

    pub fn db_all(&mut self, db: &Value, table: &str) -> R<Value> {
        let key = self.conn_key(db)?;
        let t = table_name(self, table)?;
        self.ensure_table(&key, &t)?;
        let conn = &self.dbs[&key];
        let mut stmt = match conn.prepare(&format!("SELECT id, data FROM \"{}\" ORDER BY id", t)) {
            Ok(s) => s,
            Err(e) => return self.fail(format!("Database problem: {}", e)),
        };
        let rows: Vec<(i64, String)> = match stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
            Ok(it) => it.filter_map(|x| x.ok()).collect(),
            Err(e) => return self.fail(format!("Database problem: {}", e)),
        };
        let mut out = Vec::new();
        for (id, data) in rows {
            let v = from_json(&data).unwrap_or(Value::map(IndexMap::new()));
            let mut m = IndexMap::new();
            m.insert("id".to_string(), Value::Num(id as f64));
            if let Value::Map(src) = &v {
                for (k, x) in src.borrow().iter() {
                    m.insert(k.clone(), x.clone());
                }
            }
            out.push(Value::map(m));
        }
        Ok(Value::list(out))
    }

    pub fn db_find(&mut self, db: &Value, table: &str, id: f64) -> R<Value> {
        let all = self.db_all(db, table)?;
        if let Value::List(l) = all {
            for r in l.borrow().iter() {
                if r.getf("id") == id {
                    return Ok(r.clone());
                }
            }
        }
        Ok(Value::Nothing)
    }

    pub fn db_delete(&mut self, item: &Value, db: &Value, table: &str) -> R<()> {
        let key = self.conn_key(db)?;
        let t = table_name(self, table)?;
        self.ensure_table(&key, &t)?;
        let id = match item {
            Value::Map(_) => item.get("id").num(),
            v => v.num(),
        };
        let Some(id) = id else {
            return self.fail("I can only delete something that has an id. Save it first, or give the id number.");
        };
        let r = self.dbs[&key].execute(&format!("DELETE FROM \"{}\" WHERE id = ?1", t), rusqlite::params![id as i64]);
        r.map(|_| ()).or_else(|e| self.fail(format!("Database problem: {}", e)))
    }

    pub fn db_clear(&mut self, db: &Value, table: &str) -> R<()> {
        let key = self.conn_key(db)?;
        let t = table_name(self, table)?;
        let r = self.dbs[&key].execute(&format!("DROP TABLE IF EXISTS \"{}\"", t), []);
        r.map(|_| ()).or_else(|e| self.fail(format!("Database problem: {}", e)))
    }

    /// Raw SQL for people who want it: sql(db, "SELECT ...", [params])
    pub fn db_sql(&mut self, db: &Value, sql: &str, params: Option<&Value>) -> R<Value> {
        let key = self.conn_key(db)?;
        let ps: Vec<rusqlite::types::Value> = match params {
            Some(Value::List(l)) => l
                .borrow()
                .iter()
                .map(|v| match v {
                    Value::Num(n) if n.fract() == 0.0 => rusqlite::types::Value::Integer(*n as i64),
                    Value::Num(n) => rusqlite::types::Value::Real(*n),
                    Value::Bool(b) => rusqlite::types::Value::Integer(*b as i64),
                    Value::Nothing => rusqlite::types::Value::Null,
                    other => rusqlite::types::Value::Text(other.to_string()),
                })
                .collect(),
            _ => vec![],
        };
        let conn = &self.dbs[&key];
        let mut stmt = match conn.prepare(sql) {
            Ok(s) => s,
            Err(e) => return self.fail(format!("SQL problem: {}", e)),
        };
        if stmt.column_count() == 0 {
            return match stmt.execute(params_from_iter(ps.iter())) {
                Ok(n) => Ok(Value::Num(n as f64)),
                Err(e) => self.fail(format!("SQL problem: {}", e)),
            };
        }
        let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
        let mut rows = match stmt.query(params_from_iter(ps.iter())) {
            Ok(r) => r,
            Err(e) => return self.fail(format!("SQL problem: {}", e)),
        };
        let mut out = Vec::new();
        loop {
            match rows.next() {
                Ok(Some(r)) => {
                    let mut m = IndexMap::new();
                    for (i, n) in names.iter().enumerate() {
                        let v = match r.get_ref(i) {
                            Ok(ValueRef::Null) => Value::Nothing,
                            Ok(ValueRef::Integer(x)) => Value::Num(x as f64),
                            Ok(ValueRef::Real(x)) => Value::Num(x),
                            Ok(ValueRef::Text(t)) => Value::text(String::from_utf8_lossy(t).to_string()),
                            Ok(ValueRef::Blob(_)) => Value::text("<blob>"),
                            Err(_) => Value::Nothing,
                        };
                        m.insert(n.clone(), v);
                    }
                    out.push(Value::map(m));
                }
                Ok(None) => break,
                Err(e) => return self.fail(format!("SQL problem: {}", e)),
            }
        }
        Ok(Value::list(out))
    }
}

#[cfg(not(feature = "desktop"))]
impl Interp {
    fn no_db<X>(&self) -> R<X> {
        self.fail("Databases work in the desktop version of Plain for now")
    }
    pub fn db_open(&mut self, _path: &str) -> R<Value> {
        self.no_db()
    }
    pub fn db_save(&mut self, _item: &Value, _db: &Value, _table: &str) -> R<()> {
        self.no_db()
    }
    pub fn db_all(&mut self, _db: &Value, _table: &str) -> R<Value> {
        self.no_db()
    }
    pub fn db_find(&mut self, _db: &Value, _table: &str, _id: f64) -> R<Value> {
        self.no_db()
    }
    pub fn db_delete(&mut self, _item: &Value, _db: &Value, _table: &str) -> R<()> {
        self.no_db()
    }
    pub fn db_clear(&mut self, _db: &Value, _table: &str) -> R<()> {
        self.no_db()
    }
    pub fn db_sql(&mut self, _db: &Value, _sql: &str, _params: Option<&Value>) -> R<Value> {
        self.no_db()
    }
}
