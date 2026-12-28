use crate::models::{FileCategory, FileNode};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum SmartSelectionStrategy {
    KeepNewest,
    KeepOldest,
    KeepShortestPath,
}

#[derive(Debug, Clone)]
pub struct DuplicateItem {
    pub id: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_date: String,
    pub modified_timestamp: u64,
    pub sha256: String,
    pub is_original: bool,
    pub selected_for_trash: bool,
    pub drive_mount: Option<String>,
    pub dev: u64,
    pub ino: u64,
    pub is_hardlink: bool,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub id: String,
    pub name: String,
    pub category: FileCategory,
    pub extension: String,
    pub size_bytes_per_file: u64,
    pub total_size_bytes: u64,
    pub items: Vec<DuplicateItem>,
}

impl DuplicateGroup {
    pub fn potential_savings(&self) -> u64 {
        let trash_count = self.items.iter().filter(|i| i.selected_for_trash).count();
        self.size_bytes_per_file * trash_count as u64
    }

    /// Returns the true physical space wasted by independent duplicate files,
    /// counting unique (dev, ino) instances so existing hardlinks are not double-counted.
    pub fn physical_wasted_bytes(&self) -> u64 {
        let mut unique_inodes = std::collections::HashSet::new();
        for item in &self.items {
            unique_inodes.insert((item.dev, item.ino));
        }
        if unique_inodes.len() > 1 {
            (unique_inodes.len() as u64 - 1) * self.size_bytes_per_file
        } else {
            0
        }
    }

    /// Whether this group contains any hardlinked copies
    pub fn has_hardlinks(&self) -> bool {
        self.items.iter().any(|i| i.is_hardlink)
    }

    /// Automatically select items according to a strategy
    pub fn apply_smart_selection(&mut self, strategy: SmartSelectionStrategy) {
        if self.items.len() < 2 {
            return;
        }

        let keeper_idx = match strategy {
            SmartSelectionStrategy::KeepNewest => self
                .items
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    a.modified_timestamp
                        .cmp(&b.modified_timestamp)
                        .then_with(|| b.path.as_os_str().len().cmp(&a.path.as_os_str().len()))
                })
                .map(|(idx, _)| idx)
                .unwrap_or(0),
            SmartSelectionStrategy::KeepOldest => self
                .items
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.modified_timestamp
                        .cmp(&b.modified_timestamp)
                        .then_with(|| a.path.as_os_str().len().cmp(&b.path.as_os_str().len()))
                })
                .map(|(idx, _)| idx)
                .unwrap_or(0),
            SmartSelectionStrategy::KeepShortestPath => self
                .items
                .iter()
                .enumerate()
                .min_by_key(|(_, item)| {
                    (item.path.components().count(), item.path.as_os_str().len())
                })
                .map(|(idx, _)| idx)
                .unwrap_or(0),
        };

        for (idx, item) in self.items.iter_mut().enumerate() {
            if idx == keeper_idx {
                item.is_original = true;
                item.selected_for_trash = false;
            } else {
                item.is_original = false;
                item.selected_for_trash = true;
            }
        }
    }
}

pub struct DuplicateDetector;

#[derive(Debug, Clone)]
struct CandidateMeta {
    path: PathBuf,
    dev: u64,
    ino: u64,
    mod_timestamp: u64,
    mod_str: String,
}

impl DuplicateDetector {
    /// Multi-tier duplicate finder:
    /// Tier 1: In-memory exact size grouping (instantaneous zero-I/O tree traversal)
    /// Tier 2: Parallel dual-chunk fast signature (Head 16KB + Tail 16KB)
    /// Tier 3: Cryptographic full SHA-256 with 64KB chunk streaming via Rayon pool
    /// Tier 4: Linux Inode/Hardlink differentiation
    pub fn find_duplicates(
        root: &FileNode,
        min_size_bytes: u64,
        progress_counter: Option<Arc<AtomicUsize>>,
    ) -> Vec<DuplicateGroup> {
        let candidates = Self::collect_candidates(root, min_size_bytes);
        Self::compute_duplicates_from_candidates(candidates, progress_counter)
    }

    /// Collect candidate files by size grouping (fast in-memory tree traversal)
    pub fn collect_candidates(root: &FileNode, min_size_bytes: u64) -> Vec<(u64, Vec<PathBuf>)> {
        let mut candidates_by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        Self::collect_files(root, min_size_bytes, &mut candidates_by_size);

        candidates_by_size
            .into_iter()
            .filter(|(_size, paths)| paths.len() >= 2)
            .collect()
    }

    /// Compute cryptographic SHA-256 hashes in parallel on candidate collision groups
    /// using a robust multi-stage approach:
    /// 1. Fast 32KB Head+Tail signature first (drastically reduces I/O on large media/archives)
    /// 2. Full SHA-256 chunk streaming only on true fast-signature collisions
    /// 3. Device & Inode tracking for hardlink awareness
    pub fn compute_duplicates_from_candidates(
        collision_groups: Vec<(u64, Vec<PathBuf>)>,
        progress_counter: Option<Arc<AtomicUsize>>,
    ) -> Vec<DuplicateGroup> {
        if collision_groups.is_empty() {
            return Vec::new();
        }

        let worker_threads = std::thread::available_parallelism()
            .map(|n| n.get().saturating_sub(1))
            .unwrap_or(2)
            .max(1)
            .min(4);

        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(worker_threads)
            .thread_name(|idx| format!("disklens-dup-{}", idx))
            .build()
            .ok();

        let run_hashing = || {
            collision_groups
                .into_par_iter()
                .flat_map(|(size, paths)| {
                    // Phase 1: Read metadata and compute rapid Dual-Chunk signature (16KB Head + 16KB Tail)
                    let mut sig_map: HashMap<String, (bool, Vec<CandidateMeta>)> = HashMap::new();
                    for p in paths {
                        if let Some(counter) = &progress_counter {
                            counter.fetch_add(1, Ordering::Relaxed);
                        }

                        let (dev, ino, mod_timestamp, mod_str) =
                            if let Ok(meta) = std::fs::metadata(&p) {
                                #[cfg(unix)]
                                let (d, i) = (meta.dev(), meta.ino());
                                #[cfg(not(unix))]
                                let (d, i) = (0, 0);

                                let (ts, s) = if let Ok(mtime) = meta.modified() {
                                    let dur = mtime
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default();
                                    let dt: chrono::DateTime<chrono::Local> = mtime.into();
                                    (dur.as_secs(), dt.format("%b %d, %Y").to_string())
                                } else {
                                    (0, "-".to_string())
                                };
                                (d, i, ts, s)
                            } else {
                                (0, 0, 0, "-".to_string())
                            };

                        if let Some((sig_hash, is_complete)) =
                            Self::compute_file_fast_signature(&p, size)
                        {
                            let entry =
                                sig_map.entry(sig_hash).or_insert((is_complete, Vec::new()));
                            entry.1.push(CandidateMeta {
                                path: p,
                                dev,
                                ino,
                                mod_timestamp,
                                mod_str,
                            });
                        }
                    }

                    // Phase 2: Full SHA-256 only for candidate files with matching fast signatures
                    let mut full_hash_map: HashMap<String, Vec<CandidateMeta>> = HashMap::new();
                    for (sig_hash, (is_complete, sig_candidates)) in sig_map {
                        if sig_candidates.len() >= 2 {
                            if is_complete || size <= 32 * 1024 {
                                full_hash_map
                                    .entry(sig_hash)
                                    .or_default()
                                    .extend(sig_candidates);
                            } else {
                                for cand in sig_candidates {
                                    if let Some(full_hash) = Self::compute_file_sha256(&cand.path) {
                                        full_hash_map.entry(full_hash).or_default().push(cand);
                                    }
                                }
                            }
                        }
                    }

                    let mut groups = Vec::new();
                    for (sha256, dup_candidates) in full_hash_map {
                        if dup_candidates.len() >= 2 {
                            let sample_path = &dup_candidates[0].path;
                            let file_name = sample_path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let ext = sample_path
                                .extension()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let category = FileCategory::from_extension(&ext);
                            let total_size = size * dup_candidates.len() as u64;

                            // Detect hardlinks: items sharing (dev, ino)
                            let mut inode_counts: HashMap<(u64, u64), usize> = HashMap::new();
                            for c in &dup_candidates {
                                if c.dev != 0 || c.ino != 0 {
                                    *inode_counts.entry((c.dev, c.ino)).or_default() += 1;
                                }
                            }

                            let items: Vec<DuplicateItem> = dup_candidates
                                .into_iter()
                                .enumerate()
                                .map(|(idx, cand)| {
                                    let is_hardlink = (cand.dev != 0 || cand.ino != 0)
                                        && inode_counts
                                            .get(&(cand.dev, cand.ino))
                                            .copied()
                                            .unwrap_or(0)
                                            > 1;

                                    DuplicateItem {
                                        id: format!(
                                            "dup-{}-{}",
                                            sha256.chars().take(8).collect::<String>(),
                                            idx
                                        ),
                                        path: cand.path,
                                        size_bytes: size,
                                        modified_date: cand.mod_str,
                                        modified_timestamp: cand.mod_timestamp,
                                        sha256: sha256.clone(),
                                        is_original: idx == 0,
                                        selected_for_trash: false,
                                        drive_mount: None,
                                        dev: cand.dev,
                                        ino: cand.ino,
                                        is_hardlink,
                                    }
                                })
                                .collect();

                            groups.push(DuplicateGroup {
                                id: format!(
                                    "group-{}",
                                    sha256.chars().take(12).collect::<String>()
                                ),
                                name: file_name,
                                category,
                                extension: ext,
                                size_bytes_per_file: size,
                                total_size_bytes: total_size,
                                items,
                            });
                        }
                    }
                    groups
                })
                .collect::<Vec<DuplicateGroup>>()
        };

        let mut duplicate_groups = if let Some(pool) = pool {
            pool.install(run_hashing)
        } else {
            run_hashing()
        };

        duplicate_groups.sort_by(|a, b| b.total_size_bytes.cmp(&a.total_size_bytes));
        duplicate_groups
    }

    fn collect_files(node: &FileNode, min_size: u64, map: &mut HashMap<u64, Vec<PathBuf>>) {
        if !node.is_dir {
            if node.size >= min_size {
                map.entry(node.size).or_default().push(node.path.clone());
            }
        } else {
            for child in &node.children {
                Self::collect_files(child, min_size, map);
            }
        }
    }

    /// Computes a fast signature (Head 16KB + Tail 16KB) for collision filtering.
    /// Returns (signature_hash, is_complete_hash). If file length <= 32KB,
    /// this reads the entire file in one pass and is already the complete SHA-256.
    pub fn compute_file_fast_signature(path: &Path, file_size: u64) -> Option<(String, bool)> {
        use std::io::Seek;
        let mut file = File::open(path).ok()?;
        let mut hasher = Sha256::new();
        const CHUNK: usize = 16 * 1024; // 16 KB

        if file_size == 0 {
            return None;
        }

        if file_size <= (CHUNK * 2) as u64 {
            let mut buf = Vec::with_capacity(file_size as usize);
            file.read_to_end(&mut buf).ok()?;
            hasher.update(&buf);
            Some((format!("{:x}", hasher.finalize()), true))
        } else {
            // Read Head (16 KB)
            let mut head = [0u8; CHUNK];
            file.read_exact(&mut head).ok()?;
            hasher.update(&head);

            // Read Tail (16 KB)
            file.seek(std::io::SeekFrom::End(-(CHUNK as i64))).ok()?;
            let mut tail = [0u8; CHUNK];
            file.read_exact(&mut tail).ok()?;
            hasher.update(&tail);

            Some((format!("{:x}", hasher.finalize()), false))
        }
    }

    /// Computes full SHA-256 with 64KB chunk streaming
    pub fn compute_file_sha256(path: &Path) -> Option<String> {
        let mut file = File::open(path).ok()?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024]; // 64 KB chunk buffer

        loop {
            match file.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => hasher.update(&buffer[..n]),
                Err(_) => return None,
            }
        }

        let result = hasher.finalize();
        Some(format!("{:x}", result))
    }
}
