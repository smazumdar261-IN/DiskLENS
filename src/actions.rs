use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Abstract interface for file system side-effects and external shell actions.
pub trait FileSystem: Send + Sync {
    fn open_in_file_manager(&self, path: &Path) -> Result<(), String>;
    fn open_file(&self, path: &Path) -> Result<(), String>;
    fn open_terminal(&self, path: &Path) -> Result<(), String>;
    fn move_to_trash(&self, path: &Path) -> Result<(), String>;
    fn permanent_delete(&self, path: &Path) -> Result<(), String>;
    fn secure_shred(&self, path: &Path, passes: u32) -> Result<(), String>;
    fn rename(&self, from: &Path, to: &Path) -> Result<(), String>;
}

/// Real operating system file system operations.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealFileSystem;

impl FileSystem for RealFileSystem {
    fn open_in_file_manager(&self, path: &Path) -> Result<(), String> {
        FileActions::open_in_file_manager(path)
    }

    fn open_file(&self, path: &Path) -> Result<(), String> {
        FileActions::open_file(path)
    }

    fn open_terminal(&self, path: &Path) -> Result<(), String> {
        FileActions::open_terminal(path)
    }

    fn move_to_trash(&self, path: &Path) -> Result<(), String> {
        FileActions::move_to_trash(path)
    }

    fn permanent_delete(&self, path: &Path) -> Result<(), String> {
        FileActions::permanent_delete(path)
    }

    fn secure_shred(&self, path: &Path, passes: u32) -> Result<(), String> {
        FileActions::secure_shred(path, passes)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), String> {
        FileActions::rename(from, to)
    }
}

/// In-memory mock file system for unit tests and headless environments.
#[derive(Debug, Default)]
pub struct MockFileSystem {
    pub opened_paths: Mutex<Vec<PathBuf>>,
    pub trashed_paths: Mutex<Vec<PathBuf>>,
    pub deleted_paths: Mutex<Vec<PathBuf>>,
    pub shredded_paths: Mutex<Vec<PathBuf>>,
    pub renamed_paths: Mutex<Vec<(PathBuf, PathBuf)>>,
    pub simulate_error: Mutex<Option<String>>,
}

impl MockFileSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_error(error: String) -> Self {
        Self {
            simulate_error: Mutex::new(Some(error)),
            ..Default::default()
        }
    }
}

impl FileSystem for MockFileSystem {
    fn open_in_file_manager(&self, path: &Path) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.opened_paths.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn open_file(&self, path: &Path) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.opened_paths.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn open_terminal(&self, path: &Path) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.opened_paths.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn move_to_trash(&self, path: &Path) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.trashed_paths.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn permanent_delete(&self, path: &Path) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.deleted_paths.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn secure_shred(&self, path: &Path, _passes: u32) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.shredded_paths.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), String> {
        if let Some(err) = self.simulate_error.lock().unwrap().as_ref() {
            return Err(err.clone());
        }
        self.renamed_paths
            .lock()
            .unwrap()
            .push((from.to_path_buf(), to.to_path_buf()));
        Ok(())
    }
}

pub struct FileActions;

impl FileActions {
    pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };

        match open::that(target) {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Failed to open file manager: {}", e)),
        }
    }

    pub fn open_file(path: &Path) -> Result<(), String> {
        match open::that(path) {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Failed to open file: {}", e)),
        }
    }

    pub fn open_terminal(path: &Path) -> Result<(), String> {
        let dir = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };

        // Try standard Linux terminal emulators
        let terminals = [
            "xdg-terminal-exec",
            "gnome-terminal",
            "konsole",
            "xfce4-terminal",
            "kitty",
            "alacritty",
            "xterm",
        ];
        for term in &terminals {
            if let Ok(mut child) = Command::new(term).current_dir(dir).spawn() {
                // Spawned successfully
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
        }

        // Fallback: try opening with generic opener
        match open::that(dir) {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Failed to spawn terminal: {}", e)),
        }
    }

    pub fn move_to_trash(path: &Path) -> Result<(), String> {
        match trash::delete(path) {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Failed to move to trash: {}", e)),
        }
    }

    pub fn permanent_delete(path: &Path) -> Result<(), String> {
        if path.is_dir() {
            match fs::remove_dir_all(path) {
                Ok(_) => Ok(()),
                Err(e) => Err(format!("Failed to remove directory: {}", e)),
            }
        } else {
            match fs::remove_file(path) {
                Ok(_) => Ok(()),
                Err(e) => Err(format!("Failed to remove file: {}", e)),
            }
        }
    }

    pub fn secure_shred(path: &Path, passes: u32) -> Result<(), String> {
        if path.is_dir() {
            Self::secure_shred_dir_contents(path, passes)?;
            fs::remove_dir(path).map_err(|e| format!("Failed to remove directory after shredding: {}", e))
        } else {
            Self::secure_shred_file(path, passes)
        }
    }

    fn secure_shred_file(path: &Path, passes: u32) -> Result<(), String> {
        use std::fs::OpenOptions;
        use std::io::{Seek, SeekFrom, Write};

        let metadata = fs::metadata(path).map_err(|e| format!("Failed to read metadata: {}", e))?;
        let len = metadata.len();

        if len > 0 {
            let mut file = OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(|e| format!("Failed to open file for shredding: {}", e))?;

            let chunk_size = 64 * 1024;
            let zero_buf = vec![0x00u8; chunk_size];
            let one_buf = vec![0xFFu8; chunk_size];
            let mut rand_buf = vec![0u8; chunk_size];

            let mut rng_state = 0x853c49e6748fea9b_u64;
            let mut fill_rand = |buf: &mut [u8]| {
                for chunk in buf.chunks_exact_mut(8) {
                    rng_state ^= rng_state << 13;
                    rng_state ^= rng_state >> 7;
                    rng_state ^= rng_state << 17;
                    chunk.copy_from_slice(&rng_state.to_le_bytes());
                }
            };

            let effective_passes = passes.max(1);
            for pass in 0..effective_passes {
                file.seek(SeekFrom::Start(0))
                    .map_err(|e| format!("Seek failed: {}", e))?;
                let mut remaining = len;

                let pattern = pass % 3;
                while remaining > 0 {
                    let to_write = (remaining as usize).min(chunk_size);
                    let buf = match pattern {
                        0 => &zero_buf[..to_write],
                        1 => &one_buf[..to_write],
                        _ => {
                            fill_rand(&mut rand_buf[..to_write]);
                            &rand_buf[..to_write]
                        }
                    };
                    file.write_all(buf)
                        .map_err(|e| format!("Shred write failed: {}", e))?;
                    remaining -= to_write as u64;
                }
                file.sync_all()
                    .map_err(|e| format!("Sync failed: {}", e))?;
            }

            file.set_len(0).map_err(|e| format!("Truncate failed: {}", e))?;
        }

        fs::remove_file(path).map_err(|e| format!("Failed to remove file after shredding: {}", e))
    }

    fn secure_shred_dir_contents(dir: &Path, passes: u32) -> Result<(), String> {
        for entry in fs::read_dir(dir).map_err(|e| format!("Failed to read dir: {}", e))? {
            let entry = entry.map_err(|e| format!("Dir entry error: {}", e))?;
            let p = entry.path();
            if p.is_dir() {
                Self::secure_shred_dir_contents(&p, passes)?;
                fs::remove_dir(&p).map_err(|e| format!("Failed to remove subdir: {}", e))?;
            } else {
                Self::secure_shred_file(&p, passes)?;
            }
        }
        Ok(())
    }

    pub fn rename(from: &Path, to: &Path) -> Result<(), String> {
        fs::rename(from, to).map_err(|e| format!("Failed to rename: {}", e))
    }

    pub fn preview_text(path: &Path, max_bytes: usize) -> Result<String, String> {
        use std::io::Read;
        let mut file = fs::File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
        let mut buffer = vec![0u8; max_bytes];
        let bytes_read = file
            .read(&mut buffer)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        buffer.truncate(bytes_read);
        String::from_utf8(buffer.clone())
            .or_else(|_| Ok(String::from_utf8_lossy(&buffer).to_string()))
    }
}
