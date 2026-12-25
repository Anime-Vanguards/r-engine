//! Single-file read-only memory-mapped boot pack (`.r-interface-boot`) for a mounted project tree.
//!
//! Packs a project's directory listings (`ScanNode` trees), compiled Luau bytecode, pre-encoded
//! compact binary JSON (`BJSON`) payloads, small mounted files (project manifests, `.meta.json`,
//! `.model.json`, asset manifest, text/TOML/YAML/CSV files) and compiled engine Luau chunks into
//! one contiguous file. Opening the pack performs a single `CreateFileW` + `MapViewOfFile` (or
//! single read fallback) instead of walking thousands of directories and opening tens of thousands
//! of loose source and JSON files — avoiding per-file antivirus scan stalls on NTFS while keeping
//! runtime execution identical.
//!
//! Safety and freshness invariants:
//! - Header carries the format version, live Luau compiler ABI digest, engine compiler digest and
//!   SHA-256 of the entire table of contents (TOC). Any compiler, patch or format change rejects
//!   the pack cleanly.
//! - Every payload slice carries an independent 64-bit checksum (`module_store::payload_check`),
//!   verified before handing out a slice so torn or corrupted pages are never trusted.
//! - Root directory identity (`files::dir_id`: volume + 128-bit NTFS file id / Unix dev+ino) of
//!   the project root and each packed layout/external root, plus anchor file stamps and content
//!   digests (`.game-commit`, `r-interface.json`, data-roots manifest, studio places/name map, asset
//!   manifest), are verified on open. Any mismatch rejects the pack and falls back to loose files.
//! - Kill switch: `R_INTERFACE_BOOT_PACK=0` disables loading any boot pack.

use std::{path::{Path, PathBuf}, sync::Arc, time::Instant};

use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    files::{self, FileStamp}, lua::modules::{self, store::{self, PackBacking}},
    project::{self, ScanNode, plan::Mapping},
};

#[doc(hidden)]
pub use r_engine_project::boot_pack::in_project;
pub(crate) use in_project::BootPack;
use in_project::{
    Anchor, CookedFile, DirIdAnchor, HEADER_LEN, MAGIC, PackedBjson, PackedDir, PackedEngineChunk, PackedLuau,
    PackedRaw, Reader, VERSION, Writer, active_lock, active_pack, anchor_paths, collect_anchor, ends_with_ci,
    flatten_scan_node, is_raw_mounted_ext, norm_path, norm_path_buf, verify_anchor,
};
pub use in_project::{ActiveGuard, CookOptions, CookStats, OpenStats, disabled, is_active, lookup_raw_bytes};
#[doc(hidden)]
pub use in_project::{PackedBjsonResult, TRAILER, lookup_dir, lookup_luau, lookup_raw};

#[doc(hidden)]
pub fn lookup_bjson(path: &str) -> Option<PackedBjsonResult> {
    let pack = active_pack()?;
    let (_, rel) = pack.split_rel(path)?;
    let entry = pack.bjson.get(&rel)?;
    if entry.runs_source {
        return Some(PackedBjsonResult::RunsSource);
    }
    let bytes = pack.payload_slice(entry.offset, entry.len, entry.check)?;
    if !store::validate_bjson(&bytes) {
        return None;
    }
    Some(PackedBjsonResult::Payload(bytes))
}

/// Cooks a single-file `.r-interface-boot` pack for `options.project_root` and its layout + data roots.
pub fn cook(options: &CookOptions) -> Result<CookStats, String> {
    let started = Instant::now();
    let project_root = &options.project_root;
    if !project_root.is_dir() {
        return Err(format!("boot pack project root does not exist: {}", project_root.display()));
    }
    let project_norm = norm_path_buf(project_root);
    let store = options.repo.as_deref().and_then(store::for_repo);

    // 1. Capture root directory ids and anchor files
    let mut dir_ids: Vec<DirIdAnchor> = Vec::new();
    if let Some((volume, file)) = files::dir_id(project_root) {
        dir_ids.push(DirIdAnchor { rel_path: String::new(), volume, file });
    }
    let mut anchors: Vec<Anchor> = anchor_paths().iter().map(|rel| collect_anchor(project_root, rel)).collect();
    // Include any *.project.json files directly in project_root
    if let Ok(read) = std::fs::read_dir(project_root) {
        let mut extra: Vec<String> = read
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| crate::rojo::is_project_file(n) && !n.eq_ignore_ascii_case("default.project.json"))
            .collect();
        extra.sort();
        for name in extra {
            anchors.push(collect_anchor(project_root, &name));
        }
    }

    // 2. Scan every layout root and every data root
    let mut dirs: Vec<PackedDir> = Vec::new();
    let mut dir_index: FxHashMap<String, u32> = FxHashMap::default();
    let mut files_to_cook: Vec<(String, String)> = Vec::new();
    let mut seen_files: FxHashSet<String> = FxHashSet::default();
    let mut layout_roots: Vec<(String, Vec<(String, u32)>)> = Vec::new();
    let mut seen_layout: FxHashSet<String> = FxHashSet::default();

    for root in &options.roots {
        let root_norm = norm_path(root);
        let Some(rel_root) = root_norm.strip_prefix(&project_norm).map(|s| s.trim_start_matches('/').to_string()) else {
            continue;
        };
        if !seen_layout.insert(rel_root.clone()) {
            continue;
        }
        let root_path = PathBuf::from(&root_norm);
        if let Some((volume, file)) = files::dir_id(&root_path) {
            dir_ids.push(DirIdAnchor { rel_path: rel_root.clone(), volume, file });
        }
        let mut subdirs: Vec<String> = Vec::new();
        if let Ok(read) = std::fs::read_dir(&root_path) {
            for entry in read.flatten() {
                let Ok(name) = entry.file_name().into_string() else { continue };
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = entry.file_type().ok().is_some_and(|ft| !ft.is_symlink() && ft.is_dir())
                    || std::fs::metadata(root_path.join(&name)).is_ok_and(|m| m.is_dir());
                if is_dir {
                    subdirs.push(name);
                }
            }
        }
        subdirs.sort_unstable();
        let scanned: Vec<(String, ScanNode)> = subdirs
            .into_par_iter()
            .map(|name| {
                let full = format!("{root_norm}/{name}");
                let node = project::scan_dir_tree(full);
                (name, node)
            })
            .collect();
        let mut layout_children = Vec::with_capacity(scanned.len());
        for (name, node) in scanned {
            let idx = flatten_scan_node(&node, &project_norm, &mut dirs, &mut dir_index, &mut files_to_cook, &mut seen_files);
            layout_children.push((name, idx));
        }
        layout_roots.push((rel_root, layout_children));
    }

    // Discover and scan data roots (e.g. external/<Name>/src/<path>)
    let data = project::discover_data_roots(&project_norm);
    if let Some(ext) = &data.external_dir {
        let ext_norm = norm_path(ext);
        if let Some(rel_ext) = ext_norm.strip_prefix(&project_norm).map(|s| s.trim_start_matches('/').to_string())
            && let Some((volume, file)) = files::dir_id(Path::new(&ext_norm))
        {
            dir_ids.push(DirIdAnchor { rel_path: rel_ext, volume, file });
        }
    }
    let mut data_roots_entries: Vec<(String, Vec<String>)> = Vec::new();
    let mut data_subtrees: Vec<String> = Vec::new();
    for (source, subpaths) in &data.entries {
        let src_norm = norm_path(source);
        if let Some(rel_src) = src_norm.strip_prefix(&project_norm).map(|s| s.trim_start_matches('/').to_string()) {
            data_roots_entries.push((rel_src, subpaths.clone()));
            for sub in subpaths {
                data_subtrees.push(format!("{src_norm}/{sub}"));
            }
        }
    }
    let scanned_data: Vec<ScanNode> = data_subtrees.into_par_iter().map(project::scan_dir_tree).collect();
    for node in scanned_data {
        flatten_scan_node(&node, &project_norm, &mut dirs, &mut dir_index, &mut files_to_cook, &mut seen_files);
    }

    let data_roots_external = data
        .external_dir
        .as_deref()
        .map(norm_path)
        .and_then(|s| s.strip_prefix(&project_norm).map(|r| r.trim_start_matches('/').to_string()));
    let data_roots_noted: Vec<String> = data
        .noted_paths
        .iter()
        .filter_map(|p| norm_path(p).strip_prefix(&project_norm).map(|r| r.trim_start_matches('/').to_string()))
        .collect();

    // 3. Collect raw root-level anchor/config files
    let mut root_raw: Vec<(String, Vec<u8>)> = Vec::new();
    let mut root_raw_seen: FxHashSet<String> = FxHashSet::default();
    for anchor in &anchors {
        if anchor.present
            && root_raw_seen.insert(anchor.rel_path.clone())
            && let Ok(bytes) = std::fs::read(project_root.join(&anchor.rel_path))
        {
            root_raw.push((anchor.rel_path.clone(), bytes));
        }
    }

    // Editing a JSONC file in place leaves its directory identity unchanged.
    for (rel, _) in &files_to_cook {
        if ends_with_ci(rel, ".jsonc") && !root_raw_seen.contains(rel) {
            anchors.push(collect_anchor(project_root, rel));
        }
    }

    // 4. Parallel compile/encode all scanned files
    let manifest_rel = project::model_assets::MANIFEST;
    let cooked: Vec<CookedFile> = files_to_cook
        .into_par_iter()
        .map(|(rel, full)| {
            let file_path = Path::new(&full);
            let is_luau = ends_with_ci(&rel, ".luau") || ends_with_ci(&rel, ".lua");
            if is_luau {
                let need_raw = rel.eq_ignore_ascii_case(manifest_rel);
                // Try module-store stamp hit first if we don't also need raw bytes
                if !need_raw
                    && let Some(disk) = store.as_deref()
                    && let Some(stamp) = files::file_stamp(file_path).filter(FileStamp::strict)
                    && let Some(digest) = disk.source_digest(&full, &stamp)
                    && let Some(bc) = disk.get(&store::EntryKey { kind: store::KIND_STD_BYTECODE, hash: digest, source_len: stamp.len })
                {
                    return CookedFile::Luau {
                        rel,
                        source_len: stamp.len,
                        sha: digest,
                        bytecode: bc.as_slice().to_vec(),
                        from_store: true,
                        also_raw: None,
                    };
                }
                let Ok(bytes) = std::fs::read(file_path) else { return CookedFile::Skip };
                let key = store::key_for(store::KIND_STD_BYTECODE, &bytes);
                if let Some(bc) = store.as_deref().and_then(|disk| disk.get(&key)) {
                    return CookedFile::Luau {
                        rel,
                        source_len: bytes.len() as u64,
                        sha: key.hash,
                        bytecode: bc.as_slice().to_vec(),
                        from_store: true,
                        also_raw: need_raw.then_some(bytes),
                    };
                }
                match modules::compiler().compile(&bytes) {
                    Ok(compiled) => CookedFile::Luau {
                        rel,
                        source_len: bytes.len() as u64,
                        sha: key.hash,
                        bytecode: compiled,
                        from_store: false,
                        also_raw: need_raw.then_some(bytes),
                    },
                    Err(_) => CookedFile::Raw { rel, raw: bytes },
                }
            } else if (ends_with_ci(&rel, ".json") || ends_with_ci(&rel, ".jsonc")) && !is_raw_mounted_ext(&rel) {
                if let Some(disk) = store.as_deref()
                    && let Some(stamp) = files::file_stamp(file_path).filter(FileStamp::strict)
                    && let Some(digest) = disk.source_digest(&full, &stamp)
                    && let Some(bj) = disk
                        .get(&store::EntryKey { kind: store::KIND_BINARY_JSON, hash: digest, source_len: stamp.len })
                        .filter(|b| store::validate_bjson(b))
                {
                    return CookedFile::Bjson { rel, bjson: bj.as_slice().to_vec(), from_store: true };
                }
                let Ok(bytes) = std::fs::read(file_path) else { return CookedFile::Skip };
                let key = store::key_for(store::KIND_BINARY_JSON, &bytes);
                if let Some(bj) = store.as_deref().and_then(|disk| disk.get(&key)).filter(|b| store::validate_bjson(b)) {
                    return CookedFile::Bjson { rel, bjson: bj.as_slice().to_vec(), from_store: true };
                }
                match project::data_files::json_module(&bytes) {
                    Ok(Some(parsed)) => CookedFile::Bjson { rel, bjson: store::encode_bjson(&parsed), from_store: false },
                    Ok(None) => CookedFile::BjsonRunsSource { rel, raw: bytes },
                    Err(_) => CookedFile::Raw { rel, raw: bytes },
                }
            } else if is_raw_mounted_ext(&rel) {
                match std::fs::read(file_path) {
                    Ok(bytes) => CookedFile::Raw { rel, raw: bytes },
                    Err(_) => CookedFile::Skip,
                }
            } else {
                CookedFile::Skip
            }
        })
        .collect();

    // 5. Compile engine's 6 built-in Luau chunks
    let engine_sources = modules::engine_luau_sources();
    let compiled_engine: Vec<([u8; 32], u64, Vec<u8>)> = engine_sources
        .into_par_iter()
        .map(|src| {
            let bc = modules::engine_compiler().compile(src.as_bytes()).map_err(|e| format!("engine chunk compile: {e}"))?;
            Ok((store::sha256(src.as_bytes()), src.len() as u64, bc))
        })
        .collect::<Result<Vec<_>, String>>()?;

    // 6. Assemble binary payload + TOC
    let mut out = Vec::with_capacity(64 * 1024 * 1024);
    out.resize(HEADER_LEN, 0);

    let push_payload = |buf: &mut Vec<u8>, data: &[u8]| -> (u64, u32, u64) {
        let pad = (4 - (buf.len() & 3)) & 3;
        buf.resize(buf.len() + pad, 0);
        let offset = buf.len() as u64;
        buf.extend_from_slice(data);
        (offset, data.len() as u32, store::payload_check(data))
    };

    let mut luau_entries: Vec<(String, PackedLuau)> = Vec::new();
    let mut bjson_entries: Vec<(String, PackedBjson)> = Vec::new();
    let mut raw_entries: Vec<(String, PackedRaw)> = Vec::new();
    let mut raw_seen: FxHashSet<String> = FxHashSet::default();
    let mut luau_from_store = 0usize;
    let mut bjson_from_store = 0usize;

    for (rel, bytes) in root_raw {
        if raw_seen.insert(rel.clone()) {
            let (offset, len, check) = push_payload(&mut out, &bytes);
            raw_entries.push((rel, PackedRaw { offset, len, check }));
        }
    }

    for item in cooked {
        match item {
            CookedFile::Luau { rel, source_len, sha, bytecode, from_store, also_raw } => {
                if from_store {
                    luau_from_store += 1;
                }
                let (offset, len, check) = push_payload(&mut out, &bytecode);
                luau_entries.push((rel.clone(), PackedLuau { source_len, source_sha256: sha, offset, len, check }));
                if let Some(raw) = also_raw
                    && raw_seen.insert(rel.clone())
                {
                    let (r_off, r_len, r_chk) = push_payload(&mut out, &raw);
                    raw_entries.push((rel, PackedRaw { offset: r_off, len: r_len, check: r_chk }));
                }
            }
            CookedFile::Bjson { rel, bjson, from_store } => {
                if from_store {
                    bjson_from_store += 1;
                }
                let (offset, len, check) = push_payload(&mut out, &bjson);
                bjson_entries.push((rel, PackedBjson { offset, len, check, runs_source: false }));
            }
            CookedFile::BjsonRunsSource { rel, raw } => {
                bjson_entries.push((rel.clone(), PackedBjson { offset: 0, len: 0, check: 0, runs_source: true }));
                if raw_seen.insert(rel.clone()) {
                    let (offset, len, check) = push_payload(&mut out, &raw);
                    raw_entries.push((rel, PackedRaw { offset, len, check }));
                }
            }
            CookedFile::Raw { rel, raw } => {
                if raw_seen.insert(rel.clone()) {
                    let (offset, len, check) = push_payload(&mut out, &raw);
                    raw_entries.push((rel, PackedRaw { offset, len, check }));
                }
            }
            CookedFile::Skip => {}
        }
    }

    let mut engine_entries: Vec<PackedEngineChunk> = Vec::with_capacity(compiled_engine.len());
    for (sha, source_len, bc) in compiled_engine {
        let (offset, len, check) = push_payload(&mut out, &bc);
        engine_entries.push(PackedEngineChunk { source_sha256: sha, source_len, offset, len, check });
    }

    // Encode TOC
    let mut toc = Writer::new(2 * 1024 * 1024);
    toc.u32(dir_ids.len() as u32);
    for d in &dir_ids {
        toc.str(&d.rel_path);
        toc.u64(d.volume);
        toc.u64(d.file[0]);
        toc.u64(d.file[1]);
    }
    toc.u32(anchors.len() as u32);
    for a in &anchors {
        toc.str(&a.rel_path);
        toc.u8(u8::from(a.present));
        if a.present {
            toc.opt_stamp(a.stamp);
            toc.bytes(&a.sha256);
        }
    }
    toc.u32(layout_roots.len() as u32);
    for (rel_root, children) in &layout_roots {
        toc.str(rel_root);
        toc.u32(children.len() as u32);
        for (name, idx) in children {
            toc.str(name);
            toc.u32(*idx);
        }
    }
    toc.u32(data_roots_entries.len() as u32);
    for (rel_src, subpaths) in &data_roots_entries {
        toc.str(rel_src);
        toc.u32(subpaths.len() as u32);
        for sub in subpaths {
            toc.str(sub);
        }
    }
    match &data_roots_external {
        Some(ext) => {
            toc.u8(1);
            toc.str(ext);
        }
        None => toc.u8(0),
    }
    toc.u32(data_roots_noted.len() as u32);
    for p in &data_roots_noted {
        toc.str(p);
    }
    toc.u32(dirs.len() as u32);
    for d in &dirs {
        toc.str(&d.rel_path);
        toc.u32(d.entries.len() as u32);
        for e in d.entries.iter() {
            toc.str(e);
        }
        toc.u32(d.child_dirs.len() as u32);
        for (name, idx) in &d.child_dirs {
            toc.str(name);
            toc.u32(*idx);
        }
        toc.u8(u8::from(d.unlisted));
        toc.u32(d.approx_instances as u32);
        toc.u8(u8::from(d.meta_files));
    }
    toc.u32(luau_entries.len() as u32);
    for (rel, e) in &luau_entries {
        toc.str(rel);
        toc.u64(e.source_len);
        toc.bytes(&e.source_sha256);
        toc.u64(e.offset);
        toc.u32(e.len);
        toc.u64(e.check);
    }
    toc.u32(bjson_entries.len() as u32);
    for (rel, e) in &bjson_entries {
        toc.str(rel);
        toc.u64(e.offset);
        toc.u32(e.len);
        toc.u64(e.check);
        toc.u8(u8::from(e.runs_source));
    }
    toc.u32(raw_entries.len() as u32);
    for (rel, e) in &raw_entries {
        toc.str(rel);
        toc.u64(e.offset);
        toc.u32(e.len);
        toc.u64(e.check);
    }
    toc.u32(engine_entries.len() as u32);
    for e in &engine_entries {
        toc.bytes(&e.source_sha256);
        toc.u64(e.source_len);
        toc.u64(e.offset);
        toc.u32(e.len);
        toc.u64(e.check);
    }

    let pad = (4 - (out.len() & 3)) & 3;
    out.resize(out.len() + pad, 0);
    let toc_offset = out.len() as u64;
    let toc_len = toc.buf.len() as u64;
    let toc_sha = store::sha256(&toc.buf);
    out.extend_from_slice(&toc.buf);
    out.extend_from_slice(TRAILER);

    // Fill 128-byte header
    let luau_abi = store::abi_info().0;
    let engine_digest = *modules::engine_compiler_digest();
    out[0..8].copy_from_slice(MAGIC);
    out[8..12].copy_from_slice(&VERSION.to_le_bytes());
    out[12..16].copy_from_slice(&0u32.to_le_bytes());
    out[16..48].copy_from_slice(&luau_abi);
    out[48..80].copy_from_slice(&engine_digest);
    out[80..88].copy_from_slice(&toc_offset.to_le_bytes());
    out[88..96].copy_from_slice(&toc_len.to_le_bytes());
    out[96..128].copy_from_slice(&toc_sha);

    // Atomic write to out_path
    if let Some(parent) = options.out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let tmp_name = format!(
        "{}.tmp.{}",
        options.out_path.file_name().and_then(|n| n.to_str()).unwrap_or("boot.r-interface-boot"),
        std::process::id()
    );
    let tmp_path = options.out_path.with_file_name(tmp_name);
    std::fs::write(&tmp_path, &out).map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
    #[cfg(windows)]
    if options.out_path.exists() {
        let _ = std::fs::remove_file(&options.out_path);
    }
    if let Err(e) = std::fs::rename(&tmp_path, &options.out_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("rename {} -> {}: {e}", tmp_path.display(), options.out_path.display()));
    }

    Ok(CookStats {
        dirs: dirs.len(),
        luau: luau_entries.len(),
        luau_from_store,
        bjson: bjson_entries.len(),
        bjson_from_store,
        raw: raw_entries.len(),
        engine_chunks: engine_entries.len(),
        total_bytes: out.len() as u64,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Opens, validates and activates `pack_path` for `project_root`. Returns an [`ActiveGuard`] that
/// keeps the pack active until dropped. Fails cleanly (without activating) if `R_INTERFACE_BOOT_PACK=0`,
/// the file is missing/corrupt, compiler ABI differs, or any directory id / anchor file changed.
pub fn activate(pack_path: &Path, project_root: &Path) -> Result<(ActiveGuard, OpenStats), String> {
    if disabled() {
        return Err("disabled by R_INTERFACE_BOOT_PACK=0".to_string());
    }
    let started = Instant::now();
    let (backing, mapped) = match Mapping::open(pack_path) {
        Some(m) => (Arc::new(PackBacking::Mapped(m)), true),
        None => {
            let bytes = std::fs::read(pack_path).map_err(|e| format!("{}: {e}", pack_path.display()))?;
            (Arc::new(PackBacking::Owned(Arc::from(bytes.into_boxed_slice()))), false)
        }
    };
    let raw = backing.bytes();
    if raw.len() < HEADER_LEN + TRAILER.len() {
        return Err("boot pack too small".to_string());
    }
    if &raw[0..8] != MAGIC || &raw[raw.len() - 8..] != TRAILER {
        return Err("boot pack bad magic or trailer".to_string());
    }
    let version = u32::from_le_bytes(raw[8..12].try_into().unwrap());
    if version != VERSION {
        return Err(format!("boot pack version mismatch: got {version}, want {VERSION}"));
    }
    let expected_abi = store::abi_info().0;
    if raw[16..48] != expected_abi {
        return Err("boot pack Luau compiler ABI mismatch".to_string());
    }
    let expected_engine = *modules::engine_compiler_digest();
    if raw[48..80] != expected_engine {
        return Err("boot pack engine compiler digest mismatch".to_string());
    }
    let toc_offset = u64::from_le_bytes(raw[80..88].try_into().unwrap()) as usize;
    let toc_len = u64::from_le_bytes(raw[88..96].try_into().unwrap()) as usize;
    let toc_end = toc_offset.checked_add(toc_len).ok_or_else(|| "boot pack TOC offset overflow".to_string())?;
    if toc_offset < HEADER_LEN || toc_end != raw.len() - TRAILER.len() {
        return Err("boot pack TOC bounds mismatch".to_string());
    }
    let toc_bytes = &raw[toc_offset..toc_end];
    if store::sha256(toc_bytes) != raw[96..128] {
        return Err("boot pack TOC checksum mismatch".to_string());
    }

    let mut r = Reader::new(toc_bytes);
    let dir_id_count = r.u32()? as usize;
    for _ in 0..dir_id_count {
        let rel = r.str()?;
        let volume = r.u64()?;
        let fid = [r.u64()?, r.u64()?];
        let full = if rel.is_empty() { project_root.to_path_buf() } else { project_root.join(&rel) };
        let current = files::dir_id(&full).ok_or_else(|| format!("directory {} missing", full.display()))?;
        if current != (volume, fid) {
            return Err(format!("directory {} replaced since pack was cooked", full.display()));
        }
    }

    let anchor_count = r.u32()? as usize;
    for _ in 0..anchor_count {
        let rel_path = r.str()?;
        let present = r.u8()? != 0;
        let (stamp, sha256) = if present { (r.opt_stamp()?, r.hash32()?) } else { (None, [0u8; 32]) };
        let anchor = Anchor { rel_path, present, stamp, sha256 };
        verify_anchor(project_root, &anchor)?;
    }

    let layout_count = r.u32()? as usize;
    let mut layout_roots = FxHashMap::with_capacity_and_hasher(layout_count, Default::default());
    for _ in 0..layout_count {
        let rel_root = r.str()?;
        let child_count = r.u32()? as usize;
        let mut children = Vec::with_capacity(child_count);
        for _ in 0..child_count {
            let name = r.str()?;
            let idx = r.u32()?;
            children.push((name, idx));
        }
        layout_roots.insert(rel_root, children);
    }

    let data_count = r.u32()? as usize;
    let mut data_roots_entries = Vec::with_capacity(data_count);
    for _ in 0..data_count {
        let rel_src = r.str()?;
        let sub_count = r.u32()? as usize;
        let mut subs = Vec::with_capacity(sub_count);
        for _ in 0..sub_count {
            subs.push(r.str()?);
        }
        data_roots_entries.push((rel_src, subs));
    }
    let data_roots_external = if r.u8()? != 0 { Some(r.str()?) } else { None };
    let noted_count = r.u32()? as usize;
    let mut data_roots_noted = Vec::with_capacity(noted_count);
    for _ in 0..noted_count {
        data_roots_noted.push(r.str()?);
    }

    let dir_count = r.u32()? as usize;
    let mut dirs = Vec::with_capacity(dir_count);
    let mut dir_index = FxHashMap::with_capacity_and_hasher(dir_count, Default::default());
    for idx in 0..dir_count {
        let rel_path = r.str()?;
        let entry_count = r.u32()? as usize;
        let mut entries = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            entries.push(r.str()?);
        }
        let child_count = r.u32()? as usize;
        let mut child_dirs = Vec::with_capacity(child_count);
        for _ in 0..child_count {
            let name = r.str()?;
            let cidx = r.u32()?;
            if (cidx as usize) >= dir_count {
                return Err("boot pack invalid child dir index".to_string());
            }
            child_dirs.push((name, cidx));
        }
        let unlisted = r.u8()? != 0;
        let approx_instances = r.u32()? as usize;
        let meta_files = r.u8()? != 0;
        dir_index.insert(rel_path.clone(), idx as u32);
        dirs.push(PackedDir { rel_path, entries: entries.into(), child_dirs, unlisted, approx_instances, meta_files });
    }
    for children in layout_roots.values() {
        for (_, idx) in children {
            if (*idx as usize) >= dirs.len() {
                return Err("boot pack invalid layout dir index".to_string());
            }
        }
    }

    let luau_count = r.u32()? as usize;
    let mut luau = FxHashMap::with_capacity_and_hasher(luau_count, Default::default());
    for _ in 0..luau_count {
        let rel = r.str()?;
        let source_len = r.u64()?;
        let source_sha256 = r.hash32()?;
        let offset = r.u64()?;
        let len = r.u32()?;
        let check = r.u64()?;
        if offset < HEADER_LEN as u64 || offset.saturating_add(u64::from(len)) > toc_offset as u64 {
            return Err("boot pack Luau entry out of bounds".to_string());
        }
        luau.insert(rel, PackedLuau { source_len, source_sha256, offset, len, check });
    }

    let bjson_count = r.u32()? as usize;
    let mut bjson = FxHashMap::with_capacity_and_hasher(bjson_count, Default::default());
    for _ in 0..bjson_count {
        let rel = r.str()?;
        let offset = r.u64()?;
        let len = r.u32()?;
        let check = r.u64()?;
        let runs_source = r.u8()? != 0;
        if !runs_source && (offset < HEADER_LEN as u64 || offset.saturating_add(u64::from(len)) > toc_offset as u64) {
            return Err("boot pack BJSON entry out of bounds".to_string());
        }
        bjson.insert(rel, PackedBjson { offset, len, check, runs_source });
    }

    let raw_count = r.u32()? as usize;
    let mut raw_map = FxHashMap::with_capacity_and_hasher(raw_count, Default::default());
    for _ in 0..raw_count {
        let rel = r.str()?;
        let offset = r.u64()?;
        let len = r.u32()?;
        let check = r.u64()?;
        if offset < HEADER_LEN as u64 || offset.saturating_add(u64::from(len)) > toc_offset as u64 {
            return Err("boot pack raw entry out of bounds".to_string());
        }
        raw_map.insert(rel, PackedRaw { offset, len, check });
    }

    let engine_count = r.u32()? as usize;
    let mut engine_chunks = Vec::with_capacity(engine_count);
    for _ in 0..engine_count {
        let source_sha256 = r.hash32()?;
        let source_len = r.u64()?;
        let offset = r.u64()?;
        let len = r.u32()?;
        let check = r.u64()?;
        if offset < HEADER_LEN as u64 || offset.saturating_add(u64::from(len)) > toc_offset as u64 {
            return Err("boot pack engine chunk out of bounds".to_string());
        }
        engine_chunks.push(PackedEngineChunk { source_sha256, source_len, offset, len, check });
    }
    if r.pos != toc_bytes.len() {
        return Err("boot pack trailing bytes in TOC".to_string());
    }

    let project_root_norm = norm_path_buf(project_root);
    #[cfg(windows)]
    let project_root_lower = project_root_norm.to_ascii_lowercase();
    let stats = OpenStats {
        dirs: dirs.len(),
        luau: luau.len(),
        bjson: bjson.len(),
        raw: raw_map.len(),
        engine_chunks: engine_chunks.len(),
        file_bytes: raw.len() as u64,
        open_ms: started.elapsed().as_secs_f64() * 1000.0,
        mapped,
    };
    let pack = Arc::new(BootPack {
        project_root_norm,
        #[cfg(windows)]
        project_root_lower,
        backing,
        dirs,
        dir_index,
        layout_roots,
        data_roots_entries,
        data_roots_external,
        data_roots_noted,
        luau,
        bjson,
        raw: raw_map,
        engine_chunks,
    });
    {
        let mut state = active_lock().write().map_err(|_| "boot pack lock poisoned".to_string())?;
        state.pack = Some(pack.clone());
        state.refs = 1;
    }
    Ok((ActiveGuard { pack }, stats))
}

// Also held by the Rojo prescan tests: freezing a batch disables scheduling process-wide.
#[doc(hidden)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
