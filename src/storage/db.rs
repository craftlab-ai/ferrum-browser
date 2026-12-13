use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

use crate::browser::omnibox::display_host;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkEntry {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedDialEntry {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmniboxSuggestion {
    pub url: String,
    pub title: String,
    pub is_bookmark: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSessionTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedConversation {
    pub id: i64,
    pub title: String,
    pub agy_conversation_id: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedChatMessage {
    pub role: String,
    pub text: String,
    pub meta: String,
}

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn open_default() -> rusqlite::Result<Self> {
        let dir = dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("FerrumBrowser");
        let _ = std::fs::create_dir_all(&dir);
        let path: PathBuf = dir.join("ferrum.db");
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                visit_count INTEGER NOT NULL DEFAULT 1,
                last_visited INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_last_visited ON history(last_visited DESC);

            CREATE TABLE IF NOT EXISTS bookmarks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS speed_dial (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                position INTEGER NOT NULL,
                title TEXT NOT NULL,
                url TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS session_tabs (
                position INTEGER PRIMARY KEY,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                pinned INTEGER NOT NULL DEFAULT 0,
                is_active INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS shield_allowlist (
                host TEXT PRIMARY KEY
            );

            CREATE TABLE IF NOT EXISTS shield_custom_rules (
                domain TEXT PRIMARY KEY
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS dev_conversations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                agy_conversation_id TEXT NOT NULL DEFAULT '',
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS dev_messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                conversation_id INTEGER NOT NULL,
                role TEXT NOT NULL,
                text TEXT NOT NULL,
                meta TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_dev_messages_conv ON dev_messages(conversation_id, id);
            ",
        )?;

        let store = Self { conn };
        store.seed_default_speed_dial_once()?;
        Ok(store)
    }

    fn seed_default_speed_dial_once(&self) -> rusqlite::Result<()> {
        if self.get_setting("speed_dial_seeded")?.is_some() {
            return Ok(());
        }
        let defaults = [
            (
                "CraftLab AI",
                "https://craftlab-ai.github.io/",
                "Skills, harnesses e projetos abertos",
            ),
            (
                "GitHub",
                "https://github.com/craftlab-ai",
                "Organização e repositórios",
            ),
            (
                "YouTube",
                "https://www.youtube.com",
                "Vídeos, aulas e pesquisas",
            ),
            (
                "Rust Docs",
                "https://doc.rust-lang.org/std/",
                "Biblioteca padrão e referência",
            ),
            (
                "Wikipedia",
                "https://pt.wikipedia.org",
                "Consulta rápida e documentação",
            ),
            (
                "DuckDuckGo",
                "https://duckduckgo.com",
                "Busca direta sem rastreamento",
            ),
        ];
        for (pos, (title, url, desc)) in defaults.iter().enumerate() {
            self.conn.execute(
                "INSERT INTO speed_dial (position, title, url, description) VALUES (?1, ?2, ?3, ?4)",
                params![pos as i64, title, url, desc],
            )?;
        }
        self.set_setting("speed_dial_seeded", "1")?;
        Ok(())
    }

    pub fn record_visit(&self, url: &str, title: &str) {
        if url.is_empty()
            || url.starts_with("ferrum://")
            || url.starts_with("about:")
            || url.starts_with("data:")
        {
            return;
        }
        let clean_title = if title.trim().is_empty() {
            display_host(url)
        } else {
            title.trim().to_string()
        };
        let now = unix_now();
        let _ = self.conn.execute(
            "INSERT INTO history (url, title, visit_count, last_visited)
             VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(url) DO UPDATE SET
                 title = CASE WHEN length(excluded.title) > 0 THEN excluded.title ELSE history.title END,
                 visit_count = history.visit_count + 1,
                 last_visited = excluded.last_visited",
            params![url, clean_title, now],
        );
    }

    pub fn update_history_title(&self, url: &str, title: &str) {
        if url.is_empty() || title.trim().is_empty() || url.starts_with("ferrum://") {
            return;
        }
        let _ = self.conn.execute(
            "UPDATE history SET title = ?2 WHERE url = ?1",
            params![url, title.trim()],
        );
    }

    pub fn clear_history(&self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn history_count(&self) -> usize {
        self.conn
            .query_row("SELECT COUNT(*) FROM history", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        if url.is_empty() || url.starts_with("ferrum://") {
            return false;
        }
        self.conn
            .query_row("SELECT 1 FROM bookmarks WHERE url = ?1", params![url], |_| {
                Ok(true)
            })
            .optional()
            .unwrap_or(None)
            .unwrap_or(false)
    }

    pub fn toggle_bookmark(&self, url: &str, title: &str) -> bool {
        if url.is_empty() || url.starts_with("ferrum://") {
            return false;
        }
        if self.is_bookmarked(url) {
            let _ = self
                .conn
                .execute("DELETE FROM bookmarks WHERE url = ?1", params![url]);
            false
        } else {
            let clean_title = if title.trim().is_empty() {
                display_host(url)
            } else {
                title.trim().to_string()
            };
            let _ = self.conn.execute(
                "INSERT OR REPLACE INTO bookmarks (url, title, created_at) VALUES (?1, ?2, ?3)",
                params![url, clean_title, unix_now()],
            );
            true
        }
    }

    pub fn list_bookmarks(&self, limit: usize) -> Vec<BookmarkEntry> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT url, title FROM bookmarks ORDER BY created_at DESC LIMIT ?1")
        else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![limit as i64], |r| {
            Ok(BookmarkEntry {
                url: r.get(0)?,
                title: r.get(1)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    /// Returns up to `limit` Omnibox autocomplete suggestions prioritizing bookmarks,
    /// then history entries ranked by visit frequency and recency.
    pub fn autocomplete(&self, query: &str, limit: usize) -> Vec<OmniboxSuggestion> {
        let q = query.trim();
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }
        let pattern = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
        let mut results = Vec::with_capacity(limit);
        let mut seen = HashSet::new();

        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT url, title FROM bookmarks
             WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\'
             ORDER BY created_at DESC
             LIMIT ?2",
        ) && let Ok(rows) = stmt.query_map(params![&pattern, limit as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            for (url, title) in rows.flatten() {
                if seen.insert(url.clone()) {
                    results.push(OmniboxSuggestion {
                        url,
                        title,
                        is_bookmark: true,
                    });
                    if results.len() >= limit {
                        return results;
                    }
                }
            }
        }

        let remaining = limit.saturating_sub(results.len());
        if remaining > 0
            && let Ok(mut stmt) = self.conn.prepare(
                "SELECT url, title FROM history
                 WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\'
                 ORDER BY visit_count DESC, last_visited DESC
                 LIMIT ?2",
            )
            && let Ok(rows) = stmt.query_map(params![&pattern, (remaining * 2) as i64], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
        {
            for (url, title) in rows.flatten() {
                if seen.insert(url.clone()) {
                    results.push(OmniboxSuggestion {
                        url,
                        title,
                        is_bookmark: false,
                    });
                    if results.len() >= limit {
                        break;
                    }
                }
            }
        }

        results
    }

    pub fn list_speed_dial(&self) -> Vec<SpeedDialEntry> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT id, title, url, description FROM speed_dial ORDER BY position ASC, id ASC")
        else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok(SpeedDialEntry {
                id: r.get(0)?,
                title: r.get(1)?,
                url: r.get(2)?,
                description: r.get(3)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn add_speed_dial(&self, title: &str, url: &str, desc: &str) {
        let clean_title = if title.trim().is_empty() {
            display_host(url)
        } else {
            title.trim().to_string()
        };
        let next_pos: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM speed_dial",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let _ = self.conn.execute(
            "INSERT INTO speed_dial (position, title, url, description) VALUES (?1, ?2, ?3, ?4)",
            params![next_pos, clean_title, url.trim(), desc.trim()],
        );
    }

    pub fn delete_speed_dial(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM speed_dial WHERE id = ?1", params![id]);
    }

    pub fn save_session(&mut self, tabs: &[SavedSessionTab]) {
        let Ok(tx) = self.conn.transaction() else {
            return;
        };
        let _ = tx.execute("DELETE FROM session_tabs", []);
        for (idx, tab) in tabs.iter().enumerate() {
            let _ = tx.execute(
                "INSERT INTO session_tabs (position, url, title, pinned, is_active) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    idx as i64,
                    tab.url,
                    tab.title,
                    i64::from(tab.pinned),
                    i64::from(tab.is_active)
                ],
            );
        }
        let _ = tx.commit();
    }

    pub fn load_session(&self) -> Vec<SavedSessionTab> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT url, title, pinned, is_active FROM session_tabs ORDER BY position ASC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok(SavedSessionTab {
                url: r.get(0)?,
                title: r.get(1)?,
                pinned: r.get::<_, i64>(2)? != 0,
                is_active: r.get::<_, i64>(3)? != 0,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn list_allowlist(&self) -> Vec<String> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT host FROM shield_allowlist ORDER BY host ASC")
        else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn toggle_allowlist(&self, host: &str) -> bool {
        let norm = host.trim().to_ascii_lowercase();
        if norm.is_empty() {
            return false;
        }
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM shield_allowlist WHERE host = ?1",
                params![&norm],
                |_| Ok(true),
            )
            .optional()
            .unwrap_or(None)
            .unwrap_or(false);
        if exists {
            let _ = self
                .conn
                .execute("DELETE FROM shield_allowlist WHERE host = ?1", params![&norm]);
            false
        } else {
            let _ = self.conn.execute(
                "INSERT OR IGNORE INTO shield_allowlist (host) VALUES (?1)",
                params![&norm],
            );
            true
        }
    }

    pub fn list_custom_shield_rules(&self) -> Vec<String> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT domain FROM shield_custom_rules ORDER BY domain ASC")
        else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn add_custom_shield_rule(&self, domain: &str) {
        let norm = domain.trim().to_ascii_lowercase();
        if !norm.is_empty() && norm.contains('.') {
            let _ = self.conn.execute(
                "INSERT OR IGNORE INTO shield_custom_rules (domain) VALUES (?1)",
                params![norm],
            );
        }
    }

    pub fn remove_custom_shield_rule(&self, domain: &str) {
        let norm = domain.trim().to_ascii_lowercase();
        let _ = self.conn.execute(
            "DELETE FROM shield_custom_rules WHERE domain = ?1",
            params![norm],
        );
    }

    pub fn get_setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn list_dev_conversations(&self, limit: usize) -> Vec<SavedConversation> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, title, agy_conversation_id, updated_at
             FROM dev_conversations
             ORDER BY updated_at DESC, id DESC
             LIMIT ?1",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![limit as i64], |r| {
            Ok(SavedConversation {
                id: r.get(0)?,
                title: r.get(1)?,
                agy_conversation_id: r.get(2)?,
                updated_at: r.get(3)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn create_dev_conversation(&self, title: &str) -> Option<i64> {
        let now = unix_now();
        let clean = if title.trim().is_empty() {
            "Nova Conversa"
        } else {
            title.trim()
        };
        if self
            .conn
            .execute(
                "INSERT INTO dev_conversations (title, agy_conversation_id, updated_at) VALUES (?1, '', ?2)",
                params![clean, now],
            )
            .is_ok()
        {
            Some(self.conn.last_insert_rowid())
        } else {
            None
        }
    }

    pub fn update_dev_conversation(&self, id: i64, title: Option<&str>, agy_id: Option<&str>) {
        let now = unix_now();
        if let Some(t) = title {
            let _ = self.conn.execute(
                "UPDATE dev_conversations SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![t.trim(), now, id],
            );
        }
        if let Some(aid) = agy_id {
            let _ = self.conn.execute(
                "UPDATE dev_conversations SET agy_conversation_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![aid.trim(), now, id],
            );
        }
    }

    pub fn delete_dev_conversation(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM dev_messages WHERE conversation_id = ?1", params![id]);
        let _ = self
            .conn
            .execute("DELETE FROM dev_conversations WHERE id = ?1", params![id]);
    }

    pub fn list_dev_messages(&self, conv_id: i64) -> Vec<SavedChatMessage> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT role, text, meta FROM dev_messages WHERE conversation_id = ?1 ORDER BY id ASC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![conv_id], |r| {
            Ok(SavedChatMessage {
                role: r.get(0)?,
                text: r.get(1)?,
                meta: r.get(2)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn append_dev_message(&self, conv_id: i64, role: &str, text: &str, meta: &str) {
        let now = unix_now();
        let _ = self.conn.execute(
            "INSERT INTO dev_messages (conversation_id, role, text, meta, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![conv_id, role, text, meta, now],
        );
        let _ = self.conn.execute(
            "UPDATE dev_conversations SET updated_at = ?1 WHERE id = ?2",
            params![now, conv_id],
        );
    }
}

pub fn format_relative_age(unix_ts: i64) -> String {
    let diff = unix_now().saturating_sub(unix_ts).max(0);
    if diff < 60 {
        "agora".to_string()
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86_400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86_400)
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_speed_dial_and_supports_crud() {
        let db = Storage::open_in_memory().expect("in-memory sqlite");
        let initial = db.list_speed_dial();
        assert_eq!(initial.len(), 6);
        assert_eq!(initial[0].title, "CraftLab AI");

        db.add_speed_dial("Docs", "https://crates.io", "Rust crates");
        let after_add = db.list_speed_dial();
        assert_eq!(after_add.len(), 7);

        db.delete_speed_dial(after_add[6].id);
        assert_eq!(db.list_speed_dial().len(), 6);
    }

    #[test]
    fn records_history_bookmarks_and_ranks_autocomplete() {
        let db = Storage::open_in_memory().expect("in-memory sqlite");
        db.record_visit("https://rust-lang.org/", "Rust Language");
        db.record_visit("https://rust-lang.org/", "Rust Language");
        db.record_visit("https://docs.rs/rust", "Docs.rs");
        assert!(db.toggle_bookmark("https://crates.io/rust", "Crates Rust"));

        let suggestions = db.autocomplete("rust", 5);
        assert_eq!(suggestions.len(), 3);
        // Bookmark comes first
        assert!(suggestions[0].is_bookmark);
        assert_eq!(suggestions[0].url, "https://crates.io/rust");
        // Most-visited history entry comes second
        assert_eq!(suggestions[1].url, "https://rust-lang.org/");
    }

    #[test]
    fn persists_and_restores_session_tabs() {
        let mut db = Storage::open_in_memory().expect("in-memory sqlite");
        let saved = vec![
            SavedSessionTab {
                url: "https://craftlab-ai.github.io/".into(),
                title: "CraftLab AI".into(),
                pinned: true,
                is_active: false,
            },
            SavedSessionTab {
                url: "https://github.com/craftlab-ai".into(),
                title: "GitHub".into(),
                pinned: false,
                is_active: true,
            },
        ];
        db.save_session(&saved);
        let loaded = db.load_session();
        assert_eq!(loaded, saved);
    }

    #[test]
    fn persists_dev_conversations_and_messages() {
        let db = Storage::open_in_memory().expect("in-memory sqlite");
        let cid = db.create_dev_conversation("Criar Navegador Em Rust").unwrap();
        db.update_dev_conversation(cid, None, Some("agy-uuid-99"));
        db.append_dev_message(cid, "user", "Analise o projeto", "");
        db.append_dev_message(cid, "assistant", "Tudo pronto!", "4.1s · Antigravity");

        let convs = db.list_dev_conversations(10);
        assert_eq!(convs.len(), 1);
        assert_eq!(convs[0].title, "Criar Navegador Em Rust");
        assert_eq!(convs[0].agy_conversation_id, "agy-uuid-99");

        let msgs = db.list_dev_messages(cid);
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1].meta, "4.1s · Antigravity");

        db.delete_dev_conversation(cid);
        assert!(db.list_dev_conversations(10).is_empty());
    }
}
