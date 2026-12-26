//! Explicit offline animation sources. A model can hold many clips. Use the id its author
//! attached to each one, or an exact path from a JSON map for clips with no id of their own.

use super::{Arc, Clip, Engine, FileTree, FxHashMap, Kept, ModelPlan, Path, PathBuf, Tree, WeakDom, content_id, files, kept, loader};
use rbx_dom_weak::{types::{ContentType, Ref, Variant}, ustr};

/// Read a shared asset cache in place. FNV-1a-128 selects a candidate, never the identity of the asset.
/// A mismatched sidecar or an incomplete write is a miss. Only the normal model decoder can accept the bytes.
pub(super) fn cached(directory: &Path, id: u64) -> Option<PathBuf> {
    #[derive(serde::Deserialize)]
    struct Metadata {
        uri: String,
        size: u64,
        kind: String,
    }

    let uri = format!("rbxassetid://{id}");
    let hash = uri.bytes().fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(0x0100_0000_0000_0000_0000_013b)
    });
    let stem = format!("{hash:032x}");
    let base = directory.join(&stem[..2]).join(&stem);
    let meta = base.with_extension("json");
    files::note(&meta);
    if !files::is_file(&meta) {
        return None;
    }
    let meta: Metadata = serde_json::from_slice(&std::fs::read(&meta).ok()?).ok()?;
    if meta.uri != uri || !matches!(meta.kind.as_str(), "rbxm" | "rbxmx" | "rbx") {
        return None;
    }
    let bytes = base.with_extension("bin");
    files::note(&bytes);
    let stored = std::fs::metadata(&bytes).ok()?;
    (stored.is_file() && stored.len() == meta.size && meta.size > 0).then_some(bytes)
}

#[doc(hidden)]
pub struct Saved {
    #[doc(hidden)]
    pub clip: Arc<Clip>,
    #[doc(hidden)]
    pub original: Arc<ModelPlan>,
    #[doc(hidden)]
    pub sequence: Arc<ModelPlan>,
}

#[derive(Default)]
struct Library {
    ids: FxHashMap<u64, Option<Arc<Saved>>>,
    paths: FxHashMap<Vec<String>, Option<Arc<Saved>>>,
}

fn id(value: &Variant) -> Option<u64> {
    let text = match value {
        Variant::ContentId(id) => id.as_str(),
        Variant::Content(content) => match content.value() {
            ContentType::Uri(uri) => uri.as_str(),
            _ => return None,
        },
        Variant::String(text) => text.as_str(),
        Variant::BinaryString(bytes) => std::str::from_utf8(bytes.as_ref()).ok()?,
        Variant::Int64(n) => return u64::try_from(*n).ok().filter(|&id| id > 0),
        _ => return None,
    };
    content_id::animation(text).ok().flatten().or_else(|| text.parse().ok()).filter(|&id| id > 0)
}

fn asset(dom: &WeakDom, node: Ref) -> Option<u64> {
    let clip = dom.get_by_ref(node)?;
    for prop in ["Attributes", "AttributesSerialize"] {
        if let Some(Variant::Attributes(attributes)) = clip.properties.get(&ustr(prop))
            && let Some(number) = attributes.get("AssetId").and_then(id)
        {
            return Some(number);
        }
    }
    let parent = dom.get_by_ref(clip.parent())?;
    if parent.class == "Animation" {
        return ["AnimationId", "AnimationContent"].iter().find_map(|prop| parent.properties.get(&ustr(prop)).and_then(id));
    }
    None
}

fn index(engine: &Engine, dom: &WeakDom) -> Library {
    let mut library = Library::default();
    let tree = FileTree(dom);
    let mut pending = tree.children(dom.root_ref());
    while let Some(node) = pending.pop() {
        let curve = match tree.class(node) {
            "KeyframeSequence" => false,
            "CurveAnimation" => true,
            _ => {
                pending.extend(tree.children(node));
                continue;
            }
        };
        let mut path = Vec::new();
        let mut at = node;
        while at != dom.root_ref() {
            let Some(instance) = dom.get_by_ref(at) else { break };
            path.push(instance.name.clone());
            at = instance.parent();
        }
        path.reverse();
        let original = Arc::new(ModelPlan::new(&engine.reflection, dom, &[node]));
        let sequence = if curve {
            let (made, sequence) = super::super::curve_clip::sequence(&tree, node);
            Arc::new(ModelPlan::new(&engine.reflection, &made, &[sequence]))
        } else {
            original.clone()
        };
        let saved = Arc::new(Saved { clip: Arc::new(Clip::of(&tree, node, curve)), original, sequence });
        if let Some(id) = asset(dom, node) {
            library.ids.entry(id).and_modify(|slot| *slot = None).or_insert_with(|| Some(saved.clone()));
        }
        library.paths.entry(path).and_modify(|slot| *slot = None).or_insert(Some(saved));
    }
    library
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binding {
    file: PathBuf,
    path: Vec<String>,
}

pub(super) type Bindings = FxHashMap<u64, Binding>;

fn bindings(engine: &Engine, file: &Path) -> Result<Arc<Bindings>, String> {
    files::note(file);
    if let Some(known) = loader(engine).borrow().bindings.get(file) {
        return known.clone();
    }
    let result = std::fs::read(file).map_err(|why| why.to_string())
        .and_then(|bytes| serde_json::from_slice(&bytes).map(Arc::new).map_err(|why| why.to_string()))
        .map_err(|why| format!("{}: {why}", file.display()));
    loader(engine).borrow_mut().bindings.insert(file.to_owned(), result.clone());
    result
}

pub(super) fn find(engine: &Engine, file: &Path, id: u64) -> Result<Option<Arc<Saved>>, String> {
    static LIBRARIES: std::sync::OnceLock<Kept<Library>> = std::sync::OnceLock::new();
    let library = |path: &Path| kept(engine, LIBRARIES.get_or_init(Default::default), path, |dom| Ok(index(engine, dom)));
    if file.extension().is_some_and(|ext| ext == "json") {
        let bindings = bindings(engine, file)?;
        let Some(binding) = bindings.get(&id) else { return Ok(None) };
        let model = file.with_file_name(&binding.file);
        let clips = library(&model)?;
        let found = clips.paths.get(&binding.path).ok_or_else(|| format!("{}: no clip at {:?} for {id}", model.display(), binding.path))?;
        return found.clone().map(Some).ok_or_else(|| format!("{}: ambiguous clip at {:?} for {id}", model.display(), binding.path));
    }
    library(file)?.ids.get(&id).map(|found| found.clone().ok_or_else(|| format!("{}: more than one clip for {id}", file.display()))).transpose()
}
