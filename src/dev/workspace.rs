use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_SCAN_FILES: usize = 180;
const MAX_SCAN_DEPTH: usize = 5;
const MAX_READ_BYTES: u64 = 256 * 1024;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    "dist",
    "build",
    ".next",
    ".turbo",
    ".cache",
];

#[derive(Debug, Clone)]
pub struct WorkspaceEntry {
    pub rel_path: String,
    pub is_dir: bool,
    pub depth: usize,
}

/// Default workspace path (prefers user's projects/desktop or current directory).
pub fn default_workspace_dir() -> String {
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.to_string_lossy().into_owned();
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .to_string_lossy()
        .into_owned()
}

/// Scans a local project folder safely up to `MAX_SCAN_FILES`, skipping heavy build/vendor folders.
pub fn scan_workspace_files(root: &str) -> Vec<WorkspaceEntry> {
    let root_path = Path::new(root.trim());
    if !root_path.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    scan_dir_recursive(root_path, root_path, 0, &mut out);
    out
}

fn scan_dir_recursive(root: &Path, dir: &Path, depth: usize, out: &mut Vec<WorkspaceEntry>) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_SCAN_FILES {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    let mut dirs_list = Vec::new();
    let mut files_list = Vec::new();

    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            if IGNORED_DIRS.iter().any(|&ig| ig.eq_ignore_ascii_case(&name)) {
                continue;
            }
            dirs_list.push((name, path));
        } else if ft.is_file() {
            files_list.push((name, path));
        }
    }

    dirs_list.sort_by_key(|a| a.0.to_ascii_lowercase());
    files_list.sort_by_key(|a| a.0.to_ascii_lowercase());

    for (_name, path) in dirs_list {
        if out.len() >= MAX_SCAN_FILES {
            return;
        }
        if let Ok(rel) = path.strip_prefix(root) {
            out.push(WorkspaceEntry {
                rel_path: rel.to_string_lossy().replace('\\', "/"),
                is_dir: true,
                depth,
            });
            scan_dir_recursive(root, &path, depth + 1, out);
        }
    }

    for (_name, path) in files_list {
        if out.len() >= MAX_SCAN_FILES {
            return;
        }
        if let Ok(rel) = path.strip_prefix(root) {
            out.push(WorkspaceEntry {
                rel_path: rel.to_string_lossy().replace('\\', "/"),
                is_dir: false,
                depth,
            });
        }
    }
}

/// Resolves a relative path strictly inside `root`, blocking `..` or absolute path escapes.
pub fn resolve_inside_workspace(root: &str, rel_path: &str) -> Result<PathBuf, String> {
    let root_trimmed = root.trim();
    if root_trimmed.is_empty() {
        return Err("Pasta do projeto não configurada.".to_string());
    }
    let root_path = PathBuf::from(root_trimmed);
    if !root_path.is_dir() {
        return Err(format!("Pasta do projeto não encontrada: {root_trimmed}"));
    }

    let cleaned = rel_path.trim().replace('\\', "/");
    if cleaned.is_empty() {
        return Err("Caminho de arquivo vazio.".to_string());
    }

    let rel = Path::new(&cleaned);
    let mut normalized = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => normalized.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "Caminho bloqueado por segurança (fora do workspace): {rel_path}"
                ));
            }
        }
    }

    if normalized.as_os_str().is_empty() {
        return Err("Caminho relativo inválido.".to_string());
    }

    Ok(root_path.join(normalized))
}

pub fn read_workspace_file(root: &str, rel_path: &str) -> Result<String, String> {
    let target = resolve_inside_workspace(root, rel_path)?;
    let meta = fs::metadata(&target).map_err(|e| format!("Falha ao acessar {rel_path}: {e}"))?;
    if meta.len() > MAX_READ_BYTES {
        return Err(format!(
            "Arquivo muito grande ({} KB; limite 256 KB).",
            meta.len() / 1024
        ));
    }
    fs::read_to_string(&target).map_err(|e| format!("Falha ao ler texto UTF-8 em {rel_path}: {e}"))
}

pub fn write_workspace_file(root: &str, rel_path: &str, content: &str) -> Result<String, String> {
    let target = resolve_inside_workspace(root, rel_path)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar diretórios: {e}"))?;
    }
    fs::write(&target, content).map_err(|e| format!("Falha ao salvar {rel_path}: {e}"))?;
    Ok(rel_path.replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_absolute_paths() {
        let tmp = std::env::temp_dir().to_string_lossy().into_owned();
        assert!(resolve_inside_workspace(&tmp, "../secret.txt").is_err());
        assert!(resolve_inside_workspace(&tmp, "a/../../secret.txt").is_err());
        assert!(resolve_inside_workspace(&tmp, "C:/Windows/win.ini").is_err());
        assert!(resolve_inside_workspace(&tmp, "/etc/passwd").is_err());
    }

    #[test]
    fn writes_and_reads_inside_workspace() {
        let dir = std::env::temp_dir().join(format!(
            "ferrum_dev_ws_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let root = dir.to_string_lossy().into_owned();

        write_workspace_file(&root, "src/hello.rs", "fn main() {}\n").unwrap();
        let text = read_workspace_file(&root, "src/hello.rs").unwrap();
        assert_eq!(text, "fn main() {}\n");

        let scanned = scan_workspace_files(&root);
        assert!(scanned.iter().any(|e| e.rel_path == "src/hello.rs" && !e.is_dir));

        let _ = fs::remove_dir_all(&dir);
    }
}
