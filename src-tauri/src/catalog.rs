use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const SEED_JSON: &str = include_str!("../models-catalog.json");
const STALE_SECS: i64 = 24 * 60 * 60;
pub const PREFERRED_VISION: &str = "qwen2.5vl:7b";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS model_catalog (
    id TEXT PRIMARY KEY,
    family TEXT,
    is_vision INTEGER NOT NULL DEFAULT 0,
    capabilities TEXT NOT NULL DEFAULT '[]',
    installed INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL DEFAULT 'seed',
    preferred INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS catalog_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

#[derive(Debug, Deserialize)]
struct SeedFile {
    #[serde(rename = "preferredVision")]
    preferred_vision: Option<String>,
    #[serde(default)]
    models: Vec<SeedModel>,
}

#[derive(Debug, Deserialize)]
struct SeedModel {
    id: String,
    #[serde(default)]
    vision: bool,
    #[serde(default)]
    preferred: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub id: String,
    pub family: Option<String>,
    pub vision: bool,
    pub installed: bool,
    pub preferred: bool,
}

pub struct ModelCatalog {
    conn: Mutex<Option<Connection>>,
}

impl Default for ModelCatalog {
    fn default() -> Self {
        Self {
            conn: Mutex::new(None),
        }
    }
}

impl ModelCatalog {
    pub fn open(&self, path: PathBuf) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let conn = Connection::open(&path).map_err(|err| err.to_string())?;
        conn.execute_batch(SCHEMA).map_err(|err| err.to_string())?;
        apply_seed(&conn)?;
        *self.conn.lock().map_err(|err| err.to_string())? = Some(conn);
        Ok(())
    }

    pub fn needs_refresh(&self, id: &str) -> bool {
        let Ok(guard) = self.conn.lock() else {
            return true;
        };
        let Some(conn) = guard.as_ref() else {
            return true;
        };
        let row = conn
            .query_row(
                "SELECT capabilities, updated_at FROM model_catalog WHERE id = ?1",
                params![id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .ok()
            .flatten();
        match row {
            None => true,
            Some((capabilities, updated_at)) => {
                capabilities == "[]" || now_secs() - updated_at > STALE_SECS
            }
        }
    }

    pub fn upsert_runtime(
        &self,
        id: &str,
        family: Option<&str>,
        is_vision: bool,
        capabilities: &[String],
    ) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|err| err.to_string())?;
        let conn = guard.as_ref().ok_or("catálogo ainda não foi aberto")?;
        let caps = serde_json::to_string(capabilities).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO model_catalog (id, family, is_vision, capabilities, installed, source, preferred, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, 'ollama', 0, ?5)
             ON CONFLICT(id) DO UPDATE SET
                family = excluded.family,
                is_vision = excluded.is_vision,
                capabilities = excluded.capabilities,
                installed = 1,
                source = 'ollama',
                updated_at = excluded.updated_at",
            params![id, family, is_vision as i64, caps, now_secs()],
        )
        .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn mark_installed(&self, installed: &[String]) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|err| err.to_string())?;
        let conn = guard.as_ref().ok_or("catálogo ainda não foi aberto")?;
        conn.execute("UPDATE model_catalog SET installed = 0", [])
            .map_err(|err| err.to_string())?;
        for id in installed {
            conn.execute(
                "UPDATE model_catalog SET installed = 1 WHERE id = ?1",
                params![id],
            )
            .map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    pub fn import_remote(&self, payload: &str) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|err| err.to_string())?;
        let conn = guard.as_ref().ok_or("catálogo ainda não foi aberto")?;
        apply_payload(conn, payload, "remote")?;
        set_meta(conn, "last_remote_sync", &now_secs().to_string())?;
        Ok(())
    }

    pub fn last_remote_sync(&self) -> Option<i64> {
        let Ok(guard) = self.conn.lock() else {
            return None;
        };
        let conn = guard.as_ref()?;
        conn.query_row(
            "SELECT value FROM catalog_meta WHERE key = 'last_remote_sync'",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|value| value.parse().ok())
    }

    pub fn preferred_vision(&self) -> String {
        let fallback = PREFERRED_VISION.to_string();
        let Ok(guard) = self.conn.lock() else {
            return fallback;
        };
        let Some(conn) = guard.as_ref() else {
            return fallback;
        };
        conn.query_row(
            "SELECT id FROM model_catalog WHERE preferred = 1 ORDER BY updated_at DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap_or(fallback)
    }

    pub fn set_preferred(&self, id: &str) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|err| err.to_string())?;
        let conn = guard.as_ref().ok_or("catálogo ainda não foi aberto")?;
        conn.execute(
            "UPDATE model_catalog SET preferred = CASE WHEN id = ?1 THEN 1 ELSE 0 END",
            params![id],
        )
        .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn entries(&self) -> Vec<CatalogEntry> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Some(conn) = guard.as_ref() else {
            return Vec::new();
        };
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, family, is_vision, installed, preferred FROM model_catalog
             ORDER BY preferred DESC, installed DESC, id ASC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |row| {
            Ok(CatalogEntry {
                id: row.get(0)?,
                family: row.get(1)?,
                vision: row.get::<_, i64>(2)? != 0,
                installed: row.get::<_, i64>(3)? != 0,
                preferred: row.get::<_, i64>(4)? != 0,
            })
        })
        .ok()
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn installed_vision(&self) -> Vec<String> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Some(conn) = guard.as_ref() else {
            return Vec::new();
        };
        let Ok(mut stmt) = conn.prepare(
            "SELECT id FROM model_catalog
             WHERE installed = 1 AND is_vision = 1
             ORDER BY preferred DESC, id ASC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |row| row.get(0))
            .ok()
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }
}

fn apply_seed(conn: &Connection) -> Result<(), String> {
    apply_payload(conn, SEED_JSON, "seed")
}

fn apply_payload(conn: &Connection, payload: &str, source: &str) -> Result<(), String> {
    let seed: SeedFile = serde_json::from_str(payload).map_err(|err| err.to_string())?;
    if let Some(preferred) = seed.preferred_vision.as_ref() {
        conn.execute(
            "UPDATE model_catalog SET preferred = CASE WHEN id = ?1 THEN 1 ELSE 0 END",
            params![preferred],
        )
        .map_err(|err| err.to_string())?;
    }
    for model in seed.models {
        conn.execute(
            "INSERT INTO model_catalog (id, family, is_vision, capabilities, installed, source, preferred, updated_at)
             VALUES (?1, NULL, ?2, '[]', 0, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                is_vision = MAX(model_catalog.is_vision, excluded.is_vision),
                preferred = MAX(model_catalog.preferred, excluded.preferred),
                source = CASE WHEN model_catalog.source = 'ollama' THEN model_catalog.source ELSE excluded.source END",
            params![
                model.id,
                model.vision as i64,
                source,
                model.preferred as i64,
                now_secs()
            ],
        )
        .map_err(|err| err.to_string())?;
    }
    if let Some(preferred) = seed.preferred_vision {
        conn.execute(
            "INSERT INTO model_catalog (id, family, is_vision, capabilities, installed, source, preferred, updated_at)
             VALUES (?1, NULL, 1, '[]', 0, ?2, 1, ?3)
             ON CONFLICT(id) DO UPDATE SET preferred = 1, is_vision = MAX(model_catalog.is_vision, 1)",
            params![preferred, source, now_secs()],
        )
        .map_err(|err| err.to_string())?;
        conn.execute(
            "UPDATE model_catalog SET preferred = CASE WHEN id = ?1 THEN 1 ELSE 0 END",
            params![preferred],
        )
        .map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO catalog_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|err| err.to_string())?;
    Ok(())
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn catalog_path(dir: &Path) -> PathBuf {
    dir.join("models.db")
}
