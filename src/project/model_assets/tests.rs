#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use serde_json::json;

#[test]
fn worker_paths_resolve_directories_and_leave_names_for_native_search() {
    // a bare name stays bare on Unix; Windows searches for it in the client, and a missing one is a lookup failure
    #[cfg(not(windows))]
    assert_eq!(resolve_executable(Path::new("worker")).unwrap(), Path::new("worker"));
    #[cfg(windows)]
    assert!(resolve_executable(Path::new("r_engine_missing_test_worker.exe")).unwrap_err().contains("program not found"));
    assert_eq!(resolve_executable(Path::new("./worker")).unwrap(), absolute_path(Path::new("./worker")).unwrap());
    assert_eq!(resolve_executable(Path::new("helpers/worker")).unwrap(), absolute_path(Path::new("helpers/worker")).unwrap());
    #[cfg(windows)]
    assert_eq!(resolve_executable(Path::new(r"helpers\worker.exe")).unwrap(), absolute_path(Path::new(r"helpers\worker.exe")).unwrap());
}

/// Bundles from a source: a model file per key
struct Files(PathBuf);

impl BundleSource for Files {
    fn catalog(&mut self, _: &Path) -> Result<Vec<String>, String> {
        Ok(vec!["Models/Clone".into(), "Models/Descendants".into(), "Models/Query".into()])
    }

    fn bundle(&mut self, _: &Path, _: &str) -> Result<PathBuf, String> {
        Ok(self.0.clone())
    }
}

#[test]
fn cloning_and_enumerating_materialize_real_bundle_children() {
    use crate::{Options, lua};
    use rbx_dom_weak::{InstanceBuilder, types::Vector3};
    let directory = scratch("model-mount");
    let model_file = directory.join("model.rbxm");
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Part").with_name("RealPart").with_property("Size", Vector3::new(2., 3., 4.))));
    write_model(&model_file, &dom);
    let engine = Engine::new(Options::default()).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    let root = folder(&engine, engine.world().game, "TestModels");
    let mut pending = FxHashMap::default();
    for name in ["Clone", "Descendants", "Query"] {
        pending.insert(folder(&engine, root, name), vec![format!("Models/{name}")]);
    }
    engine.state.borrow_mut().project.model_assets = ModelAssets { source: Some(Box::new(Files(model_file))), project: directory.clone(), pending, ..Default::default() };
    let (_, env) = script_env(&vm, &engine, "Models", root);
    vm.load_in("=Test", r#"
            local Copy = Models:FindFirstChild("Clone"):Clone()
            assert(Copy.RealPart.Size == Vector3.new(2, 3, 4))
            local Descendants = Models.Descendants:GetDescendants()
            assert(#Descendants == 1 and Descendants[1].Name == "RealPart")
            local Results = Models.Query:QueryDescendants("Part")
            assert(#Results == 1 and Results[1].Name == "RealPart")
        "#, &env).and_then(|f| f.call_void(&[])).unwrap();
    let mut state = engine.state.borrow_mut();
    assert!(state.project.model_assets.pending.is_empty());
    state.project.model_assets.source = None;
    drop(state);
}

/// Bundles as uploaded (a model file per key), and the keys fetched in order
struct Uploaded(FxHashMap<String, PathBuf>, Rc<RefCell<Vec<String>>>);

impl BundleSource for Uploaded {
    fn catalog(&mut self, _: &Path) -> Result<Vec<String>, String> {
        Ok(self.0.keys().cloned().collect())
    }

    fn bundle(&mut self, _: &Path, key: &str) -> Result<PathBuf, String> {
        self.1.borrow_mut().push(key.to_string());
        self.0.get(key).cloned().ok_or_else(|| format!("no bundle {key}"))
    }

    fn shape(&self) -> BundleShape {
        BundleShape::Uploaded
    }
}

fn write_model(file: &Path, dom: &WeakDom) {
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, dom, dom.root().children()).unwrap();
    std::fs::write(file, bytes).unwrap();
}

/// A new ModuleScript and its script environment, with `root` as the global `name`
fn script_env(vm: &crate::luau::Lua, engine: &Rc<Engine>, name: &str, root: InstanceId) -> (InstanceId, crate::luau::Table) {
    let module = {
        let mut state = engine.state.borrow_mut();
        core::create_named(&mut state, &engine.reflection, engine.reflection.class_id("ModuleScript").unwrap(), "Test")
    };
    let env = crate::lua::modules::environment(vm, engine, module).unwrap();
    env.put(name, crate::lua::instance_value(vm, engine, root).unwrap()).unwrap();
    (module, env)
}

/// A machine as uploaded: a Model with a PrimaryPart, attributes and tags.
fn machine(name: &str) -> WeakDom {
    use rbx_dom_weak::{
        InstanceBuilder,
        types::{Attributes, Tags, Variant, Vector3},
    };
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let mut attributes = Attributes::new();
    attributes.insert("Reach".into(), Variant::Float64(5.0));
    let mut tags = Tags::new();
    tags.push("Machine");
    let model = dom.insert(dom.root_ref(), InstanceBuilder::new("Model").with_name(name).with_property("Attributes", attributes).with_property("Tags", tags));
    let controller = dom.insert(model, InstanceBuilder::new("AnimationController"));
    dom.insert(controller, InstanceBuilder::new("Animator"));
    let body = dom.insert(model, InstanceBuilder::new("MeshPart").with_name("Body").with_property("Size", Vector3::new(4., 5., 6.)));
    let bone = dom.insert(body, InstanceBuilder::new("Bone").with_name("Root"));
    dom.insert(bone, InstanceBuilder::new("Bone").with_name("Neck"));
    dom.get_by_ref_mut(model).unwrap().properties.insert("PrimaryPart".into(), Variant::Ref(body));
    dom
}

/// The instance at an uploaded bundle's path is the bundle's own, however a script reaches it:
/// indexed, found, waited for, listed then touched, tested by class or listed among descendants,
/// and it is the one instance a script holds; a folder bundle keeps its folder (and its values),
/// a bundle at a path below it lands inside it, a loose bundle's members go into the folder above,
/// one that is not one instance mounts in a folder as before, and a bundle nothing looked at is
/// not fetched, until CollectionService lists a tag its instances carry (GetTagged imports it).
#[test]
fn an_uploaded_bundle_is_its_instance_at_its_path() {
    use crate::{Options, lua};
    use rbx_dom_weak::{
        InstanceBuilder,
        types::{Attributes, Variant},
    };
    let directory = scratch("uploaded");
    let machine_file = directory.join("machine.rbxm");
    write_model(&machine_file, &machine("Machine File"));
    let units_file = directory.join("units.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let mut attributes = Attributes::new();
        attributes.insert("Version".into(), Variant::Float64(3.0));
        let units = dom.insert(dom.root_ref(), InstanceBuilder::new("Folder").with_name("Units").with_property("Attributes", attributes));
        let old = dom.insert(units, InstanceBuilder::new("Model").with_name("Old"));
        let torso = dom.insert(old, InstanceBuilder::new("Part").with_name("Torso"));
        dom.get_by_ref_mut(old).unwrap().properties.insert("PrimaryPart".into(), Variant::Ref(torso));
        write_model(&units_file, &dom);
    }
    let nested_file = directory.join("nested.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let nested = dom.insert(dom.root_ref(), InstanceBuilder::new("Model").with_name("Nested"));
        dom.insert(nested, InstanceBuilder::new("Part").with_name("Head"));
        write_model(&nested_file, &dom);
    }
    let loose_file = directory.join("loose.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let content = dom.insert(dom.root_ref(), InstanceBuilder::new("Folder").with_name("Content"));
        dom.insert(content, InstanceBuilder::new("Model").with_name("Sword"));
        dom.insert(content, InstanceBuilder::new("Part").with_name("Shield"));
        write_model(&loose_file, &dom);
    }
    let two_file = directory.join("two.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        dom.insert(dom.root_ref(), InstanceBuilder::new("Part").with_name("A"));
        dom.insert(dom.root_ref(), InstanceBuilder::new("Part").with_name("B"));
        write_model(&two_file, &dom);
    }
    let mut files: FxHashMap<String, PathBuf> = FxHashMap::default();
    for name in ["ByIndex", "ByFind", "ByWait", "ByList", "Untouched"] {
        files.insert(format!("Models/Machines/{name}"), machine_file.clone());
    }
    files.insert("Models/Classes/ByClass".into(), machine_file.clone());
    files.insert("Models/WhichIsA/ByWhichIsA".into(), machine_file.clone());
    files.insert("Models/Deep/Below/ByDescendants".into(), machine_file.clone());
    files.insert("Models/Units".into(), units_file);
    files.insert("Models/Units/Nested".into(), nested_file);
    files.insert("Models/Items/_Loose".into(), loose_file);
    files.insert("Models/Odd/Two".into(), two_file);
    let mut keys: Vec<String> = files.keys().cloned().collect();
    crate::sort::ord(&mut keys);

    let engine = Engine::new(Options::default()).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    let root = folder(&engine, engine.world().game, "Assets");
    let pending = place_all(&engine, root, keys.iter().map(String::as_str), BundleShape::Uploaded);
    let fetched = Rc::new(RefCell::new(Vec::new()));
    engine.state.borrow_mut().project.model_assets = ModelAssets { source: Some(Box::new(Uploaded(files, fetched.clone()))), shape: BundleShape::Uploaded, project: directory.clone(), pending, ..Default::default() };
    let untouched = {
        let state = engine.state.borrow();
        let machines = state.dom.find_child(state.dom.find_child(root, b"Models").unwrap(), b"Machines").unwrap();
        state.dom.find_child(machines, b"Untouched").unwrap()
    };
    let (module, env) = script_env(&vm, &engine, "Assets", root);
    vm.load_in("=Test", r#"
            local Machines = Assets.Models.Machines
            local function Check(Machine, Name, Parent)
                assert(Machine.Name == Name, Name)
                assert(Machine.ClassName == "Model" and Machine:IsA("Model"), Name .. " is a " .. Machine.ClassName)
                assert(Machine.Parent == Parent, Name)
                assert(Machine.PrimaryPart == Machine.Body, Name)
                assert(Machine:GetAttribute("Reach") == 5 and Machine:HasTag("Machine"), Name)
                assert(#Machine:GetChildren() == 2 and Machine.Body.Root.Neck:IsA("Bone"), Name)
            end
            local ByIndex = Machines.ByIndex
            Check(ByIndex, "ByIndex", Machines)
            assert(Machines:FindFirstChild("ByIndex") == ByIndex and Machines:WaitForChild("ByIndex") == ByIndex)
            Check(Machines:FindFirstChild("ByFind"), "ByFind", Machines)
            Check(Machines:WaitForChild("ByWait"), "ByWait", Machines)
            local Listed
            for _, Child in Machines:GetChildren() do
                if Child.Name == "ByList" then
                    Listed = Child
                end
            end
            assert(Listed:IsA("Model") and Machines.ByList == Listed)
            Check(Listed, "ByList", Machines)
            Check(Assets.Models.Classes:FindFirstChildOfClass("Model"), "ByClass", Assets.Models.Classes)
            Check(Assets.Models.WhichIsA:FindFirstChildWhichIsA("Model"), "ByWhichIsA", Assets.Models.WhichIsA)
            local Found
            for _, Item in Assets.Models.Deep:GetDescendants() do
                if Item.Name == "ByDescendants" then
                    Found = Item
                end
            end
            Check(Found, "ByDescendants", Assets.Models.Deep.Below)
            local Copy = ByIndex:Clone()
            assert(Copy.ClassName == "Model" and Copy.PrimaryPart == Copy.Body and Copy:GetAttribute("Reach") == 5)

            local Units = Assets.Models.Units
            assert(Units.ClassName == "Folder" and Units:GetAttribute("Version") == 3)
            assert(Units.Old.ClassName == "Model" and Units.Old.PrimaryPart == Units.Old.Torso)
            assert(Units.Nested.ClassName == "Model" and Units.Nested.Head:IsA("Part") and Units.Nested.Parent == Units)
            assert(#Units:GetChildren() == 2)

            local Items = Assets.Models.Items
            assert(Items.ClassName == "Folder" and Items.Sword.ClassName == "Model" and Items.Shield.ClassName == "Part")
            assert(Items:FindFirstChild("Content") == nil and #Items:GetChildren() == 2)

            local Two = Assets.Models.Odd.Two
            assert(Two.ClassName == "Folder" and Two.A:IsA("Part") and Two.B:IsA("Part"))
        "#, &env).and_then(|f| f.call_void(&[])).unwrap();

    let fetched = fetched.borrow();
    assert!(!fetched.iter().any(|key| key == "Models/Machines/Untouched"), "fetched only what was looked at: {fetched:?}");
    assert_eq!(fetched.len(), keys.len() - 1, "{fetched:?}");
    let state = engine.state.borrow();
    let assets = &state.project.model_assets;
    assert_eq!(assets.pending.len(), 1, "the untouched bundle still waits");
    assert_eq!(assets.pending.get(&untouched).map(Vec::as_slice), Some(&["Models/Machines/Untouched".to_string()][..]));
    let placeholder = state.dom.at(untouched);
    assert!(placeholder.has(flags::BUNDLE_ROOT) && &*engine.reflection.class(placeholder.class).name == "Folder");
    drop(state);
    drop(fetched);
    // CollectionService lists every machine, the untouched one imported for it, as the game has every bundle in place
    let env = lua::modules::environment(&vm, &engine, module).unwrap();
    env.put("Assets", lua::instance_value(&vm, &engine, root).unwrap()).unwrap();
    vm.load_in("=Test", r#"
            local Tagged = game:GetService("CollectionService"):GetTagged("Machine")
            assert(#Tagged == 8, #Tagged)
            assert(table.find(Tagged, Assets.Models.Machines.ByIndex) and table.find(Tagged, Assets.Models.Machines.Untouched))
            assert(Assets.Models.Machines.Untouched.ClassName == "Model")
        "#, &env).and_then(|f| f.call_void(&[])).unwrap();
    let mut state = engine.state.borrow_mut();
    assert!(state.project.model_assets.pending.is_empty(), "the untouched bundle waits");
    state.project.model_assets.source = None;
    drop(state);
}

/// A source that answers nothing, its bundle files counted as asked for (the tag lookups below read the index only)
struct Silent(Rc<RefCell<usize>>, BundleShape);

impl BundleSource for Silent {
    fn catalog(&mut self, _: &Path) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn bundle(&mut self, _: &Path, key: &str) -> Result<PathBuf, String> {
        *self.0.borrow_mut() += 1;
        Err(format!("no bundle {key}"))
    }

    fn cached(&mut self, _: &Path, _: &str) -> Option<PathBuf> {
        *self.0.borrow_mut() += 1;
        None
    }

    fn shape(&self) -> BundleShape {
        self.1
    }
}

/// An engine with a project at `directory` whose bundles come from `source` (no mount: the tag lookups alone), its tag index
/// the test's own file (other tests write the state dir's at once)
fn tag_engine(directory: &Path, source: Box<dyn BundleSource>, shape: BundleShape) -> Rc<Engine> {
    tag_engine_at(directory, &directory.join("tags.json"), source, shape)
}

/// [`tag_engine`] with the tag index in `index` (a state dir's, which the projects run from it share)
fn tag_engine_at(directory: &Path, index: &Path, source: Box<dyn BundleSource>, shape: BundleShape) -> Rc<Engine> {
    let engine = Engine::new(crate::Options::default()).unwrap();
    let tags = Some(Box::new(TagIndex::load(index.to_path_buf())));
    engine.state.borrow_mut().project.model_assets = ModelAssets { source: Some(source), shape, project: directory.to_path_buf(), tags, ..Default::default() };
    engine
}

/// The tags of a bundle whose manifest line pins its asset version are read once and kept: a later engine (another run) finds
/// them in the index without asking its source anything, for a source of the same shape only; and one that cannot be read
/// is asked again only once the retry wait has passed
#[test]
fn a_versions_tags_are_read_once_and_a_failure_is_asked_again_later() {
    let directory = scratch("tag-versions");
    let manifest = directory.join(MANIFEST);
    std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    let id = 8_000_000_000u64 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() % 1_000_000_000) as u64;
    std::fs::write(&manifest, format!("return {{\n\t[\"Models/Machine\"] = {{ AssetId = {id}, Version = 1 }},\n}}\n")).unwrap();
    let machine_file = directory.join("machine.rbxm");
    write_model(&machine_file, &machine("Machine"));
    let mut files: FxHashMap<String, PathBuf> = FxHashMap::default();
    files.insert("Models/Machine".into(), machine_file);
    let fetched = Rc::new(RefCell::new(Vec::new()));
    let first = tag_engine(&directory, Box::new(Uploaded(files, fetched.clone())), BundleShape::Uploaded);
    let key = vec!["Models/Machine".to_string()];
    assert_eq!(tags_for(&first, &key).get("Models/Machine").map(Vec::as_slice), Some(&["Machine".to_string()][..]));
    assert_eq!(fetched.borrow().len(), 1, "the first read fetched the bundle once");
    remember(&first);
    let asked = Rc::new(RefCell::new(0));
    let later = tag_engine(&directory, Box::new(Silent(asked.clone(), BundleShape::Uploaded)), BundleShape::Uploaded);
    assert_eq!(tags_for(&later, &key).get("Models/Machine").map(Vec::as_slice), Some(&["Machine".to_string()][..]));
    assert_eq!(*asked.borrow(), 0, "a later run asked its source for a version the index holds");
    // (another shape: not that entry; its source is asked, fails, and is asked again only after the wait)
    let members = tag_engine(&directory, Box::new(Silent(asked.clone(), BundleShape::Members)), BundleShape::Members);
    assert!(tags_for(&members, &key).is_empty());
    let once = *asked.borrow();
    assert!(once > 0, "a members source was answered by an uploaded file's tags");
    assert!(tags_for(&members, &key).is_empty());
    assert_eq!(*asked.borrow(), once, "a failure was asked again at once");
    std::thread::sleep(tag_retry() + std::time::Duration::from_millis(50));
    assert!(tags_for(&members, &key).is_empty());
    assert!(*asked.borrow() > once, "a failure was not asked again after the wait");
    for engine in [first, later, members] {
        engine.state.borrow_mut().project.model_assets.source = None;
    }
}

/// The tag index reads none from a file that is not one, keeps a version's entry for good and a file's while that file is as
/// it was (an older stamp of a path that is still there, and a file that is gone, drop out), and merges what another run
/// wrote there meanwhile
#[test]
fn the_tag_index_merges_and_keeps_only_current_files() {
    let directory = scratch("tag-index");
    let file = directory.join("tags.json");
    std::fs::write(&file, b"not an index").unwrap();
    let mut index = TagIndex::load(file.clone());
    assert!(index.entries.is_empty(), "a file that is not an index read as one");
    let bundle = directory.join("bundle.rbxm");
    std::fs::write(&bundle, b"bundle").unwrap();
    let current = file_entry(&bundle).unwrap();
    index.entries.insert("v:asset-1-v2".into(), vec!["Tagged".into()]);
    index.entries.insert(current.clone(), vec!["Here".into()]);
    index.entries.insert(format!("f:{}|1|1", bundle.display()), vec!["Older".into()]);
    index.entries.insert(format!("f:{}|5|5", directory.join("gone.rbxm").display()), vec!["Gone".into()]);
    index.learned = true;
    // (another run's, written after this one read the file)
    std::fs::write(&file, br#"{"v:asset-9-v9":["Other"]}"#).unwrap();
    index.save();
    let mut entries: Vec<String> = read_tag_entries(&file).into_keys().collect();
    crate::sort::ord(&mut entries);
    let mut expected = vec!["v:asset-1-v2".to_string(), "v:asset-9-v9".to_string(), current];
    crate::sort::ord(&mut expected);
    assert_eq!(entries, expected);
    let reloaded = TagIndex::load(file);
    assert_eq!(reloaded.entries.get("v:asset-1-v2").map(Vec::as_slice), Some(&["Tagged".to_string()][..]));
}

/// Projects (or branches) run from one state dir share its tag index: each one's save keeps the versions the others learned,
/// one whose manifest does not read too, so a later run of the first finds its versions' tags without asking its source
#[test]
fn projects_sharing_a_tag_index_keep_each_others_versions() {
    let directory = scratch("tag-index-projects");
    let index = directory.join("state").join("tags.json");
    let id = 7_000_000_000u64 + (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() % 1_000_000_000) as u64;
    // a project at `name` pinning `pins` (key, asset id), its bundles in its own folder
    let project = |name: &str, pins: &[(&str, u64)]| {
        let at = directory.join(name);
        let manifest = at.join(MANIFEST);
        std::fs::create_dir_all(manifest.parent().unwrap()).unwrap();
        let lines: Vec<String> = pins.iter().map(|(key, asset)| format!("	[\"{key}\"] = {{ AssetId = {asset}, Version = 1 }},")).collect();
        std::fs::write(&manifest, format!("return {{
{}
}}
", lines.join("
"))).unwrap();
        let mut files: FxHashMap<String, PathBuf> = FxHashMap::default();
        for (key, _) in pins {
            let file = at.join(format!("{}.rbxm", key.replace('/', "_")));
            write_model(&file, &machine("Machine"));
            files.insert(key.to_string(), file);
        }
        (at, files)
    };
    let learn = |at: &Path, files: FxHashMap<String, PathBuf>, key: &str| {
        let engine = tag_engine_at(at, &index, Box::new(Uploaded(files, Rc::new(RefCell::new(Vec::new())))), BundleShape::Uploaded);
        assert_eq!(tags_for(&engine, &[key.to_string()]).get(key).map(Vec::as_slice), Some(&["Machine".to_string()][..]), "{key}");
        remember(&engine);
        engine.state.borrow_mut().project.model_assets.source = None;
    };
    let (first, first_files) = project("first", &[("Models/Machine", id)]);
    learn(&first, first_files, "Models/Machine");
    let (second, second_files) = project("second", &[("Models/Other", id + 1)]);
    learn(&second, second_files, "Models/Other");
    // (a project whose manifest does not read: its bundles are known by file alone)
    let (broken, broken_files) = project("broken", &[("Models/Broken", id + 2)]);
    std::fs::write(broken.join(MANIFEST), "return {").unwrap();
    learn(&broken, broken_files, "Models/Broken");
    let entries = read_tag_entries(&index);
    for asset in [id, id + 1] {
        let entry = format!("v:uploaded:asset-{asset}-v1");
        assert_eq!(entries.get(&entry).map(Vec::as_slice), Some(&["Machine".to_string()][..]), "{entry} went: {entries:?}");
    }
    let asked = Rc::new(RefCell::new(0));
    let again = tag_engine_at(&first, &index, Box::new(Silent(asked.clone(), BundleShape::Uploaded)), BundleShape::Uploaded);
    assert_eq!(tags_for(&again, &["Models/Machine".to_string()]).get("Models/Machine").map(Vec::as_slice), Some(&["Machine".to_string()][..]));
    assert_eq!(*asked.borrow(), 0, "the first project's later run asked its source for a version the index held");
    again.state.borrow_mut().project.model_assets.source = None;
}

/// An alias line (`AliasOf`) is a copy of the model it names, made at the alias's path when a script asks for that path,
/// as the game's installer makes it: found, waited for or indexed by name (its folders too), named as its path's last
/// segment, its model's bundle imported for it and left in place. An alias of a model inside a folder bundle lands in
/// that bundle's own folder, an alias of an alias is followed, an alias nothing asked for is not made (a listing does
/// not make it), and an alias of a part, of a path no bundle holds or of itself is not made.
#[test]
fn an_alias_is_a_copy_of_the_model_it_names() {
    use crate::{Options, lua};
    use rbx_dom_weak::{InstanceBuilder, types::Variant};
    let directory = scratch("aliases");
    let file = directory.join(MANIFEST);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"return {
	["Models/Racing/Steed"] = { AliasOf = "Models/Stables/Horse", ModelHash = "1:2" },
	["Models/Racing/Pony"] = { AliasOf = "Models/Racing/Steed" },
	["Models/Racing/Shield"] = { AliasOf = "Models/Arena/Hall/Shield" },
	["Models/Racing/Missing"] = { AliasOf = "Models/Stables/Nothing" },
	["Models/Arena/Hall/Copy"] = { AliasOf = "Models/Arena/Hall/Giant" },
	["Models/Arena/Hall/Spare"] = { AliasOf = "Models/Arena/Hall/Giant" },
	["Models/Loop/A"] = { AliasOf = "Models/Loop/B" },
	["Models/Loop/B"] = { AliasOf = "Models/Loop/A" },
	["Models/Stables/Horse"] = { AssetId = 1, Version = 1 },
	["Models/Arena"] = { AssetId = 2, Version = 1 },
}
"#).unwrap();
    let aliases = aliases_in(&directory);
    assert_eq!(aliases.len(), 8);
    assert_eq!(aliases["Models/Racing/Pony"], "Models/Stables/Horse");
    assert_eq!(aliases["Models/Loop/A"], "Models/Loop/A");
    assert!(!aliases.contains_key("Models/Stables/Horse"));
    let horse_file = directory.join("horse.rbxm");
    write_model(&horse_file, &machine("Horse File"));
    let arena_file = directory.join("arena.rbxm");
    {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let arena = dom.insert(dom.root_ref(), InstanceBuilder::new("Folder").with_name("Arena"));
        let hall = dom.insert(arena, InstanceBuilder::new("Folder").with_name("Hall"));
        let giant = dom.insert(hall, InstanceBuilder::new("Model").with_name("Giant"));
        let torso = dom.insert(giant, InstanceBuilder::new("Part").with_name("Torso"));
        dom.get_by_ref_mut(giant).unwrap().properties.insert("PrimaryPart".into(), Variant::Ref(torso));
        dom.insert(hall, InstanceBuilder::new("Part").with_name("Shield"));
        write_model(&arena_file, &dom);
    }
    let mut files: FxHashMap<String, PathBuf> = FxHashMap::default();
    files.insert("Models/Stables/Horse".into(), horse_file);
    files.insert("Models/Arena".into(), arena_file);
    let mut keys: Vec<String> = files.keys().cloned().collect();
    crate::sort::ord(&mut keys);

    let engine = Engine::new(Options::default()).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    let root = folder(&engine, engine.world().game, "Assets");
    let pending = place_all(&engine, root, keys.iter().map(String::as_str), BundleShape::Uploaded);
    let fetched = Rc::new(RefCell::new(Vec::new()));
    engine.state.borrow_mut().project.model_assets = ModelAssets {
        source: Some(Box::new(Uploaded(files, fetched.clone()))),
        shape: BundleShape::Uploaded,
        project: directory.clone(),
        pending,
        root: Some(root),
        aliases,
        ..Default::default()
    };
    let (_, env) = script_env(&vm, &engine, "Assets", root);
    vm.load_in("=Test", r#"
            assert(#Assets.Models:GetChildren() == 2, "a listing makes no alias or alias folder")
            local Racing = Assets.Models:FindFirstChild("Racing")
            assert(Racing and Racing.ClassName == "Folder", "the aliases' folder, asked for")
            local Steed = Racing:FindFirstChild("Steed")
            assert(Steed and Steed.ClassName == "Model" and Steed.Name == "Steed" and Steed.Parent == Racing, "the alias")
            assert(Steed.PrimaryPart == Steed.Body and Steed:GetAttribute("Reach") == 5 and Steed:HasTag("Machine"), "a copy of the horse")
            assert(Racing:FindFirstChild("Steed") == Steed, "made once")
            local Horse = Assets.Models.Stables.Horse
            assert(Horse ~= Steed and Horse.Name == "Horse" and Horse.PrimaryPart == Horse.Body, "the horse stays where it is")
            assert(Racing:WaitForChild("Pony").PrimaryPart.Name == "Body", "an alias of an alias")
            assert(Racing:FindFirstChild("Shield") == nil and Racing:FindFirstChild("Missing") == nil, "an alias of a part or of nothing")
            assert(#Racing:GetChildren() == 2, "the aliases asked for")
            local Arena = Assets.Models.Arena
            assert(Arena.ClassName == "Folder" and #Arena:GetChildren() == 1, "the bundle has its one hall")
            assert(#Arena.Hall:GetChildren() == 2, "the hall as the bundle holds it")
            local Copy = Arena.Hall.Copy
            assert(Copy.ClassName == "Model" and Copy.PrimaryPart == Copy.Torso and Copy ~= Arena.Hall.Giant, "an alias inside a folder bundle")
            assert(#Arena.Hall:GetChildren() == 3, "the hall holds the giant, the shield and the copy, not the spare")
            assert(Assets.Models.Loop:FindFirstChild("A") == nil and Assets.Models.Loop:FindFirstChild("B") == nil, "a loop")
        "#, &env).and_then(|f| f.call_void(&[])).unwrap();

    let mut fetched = fetched.borrow().clone();
    crate::sort::ord(&mut fetched);
    assert_eq!(fetched, ["Models/Arena", "Models/Stables/Horse"], "each bundle fetched once");
    let mut state = engine.state.borrow_mut();
    assert!(state.project.model_assets.pending.is_empty());
    state.project.model_assets.source = None;
    drop(state);
}

/// r-interface.json `modelAssets.policy` names a module of the project the run requires and asks, as a game's asset installer asks
/// its policy before it makes an alias: `IsUnavailable(path)` for each alias's own path, then, when that is available,
/// for the path its aliases end at. A truthy answer for either withholds the alias, and so its folders made for it; the
/// others are made as without a policy. A policy that cannot answer is reported, and then no alias is made.
#[test]
fn a_policy_module_withholds_the_aliases_it_calls_unavailable() {
    use crate::{Options, lua};
    let directory = scratch("alias-policy");
    let file = directory.join(MANIFEST);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"return {
	["Models/Racing/Steed"] = { AliasOf = "Models/Stables/Horse" },
	["Models/Racing/Steed_Hidden"] = { AliasOf = "Models/Stables/Horse" },
	["Models/Racing/Pony"] = { AliasOf = "Models/Racing/Foal" },
	["Models/Racing/Foal"] = { AliasOf = "Models/Stables/Mare_Hidden" },
	["Models/Racing/Odd"] = { AliasOf = "Models/Stables/Horse" },
	["Models/Shy/Colt_Hidden"] = { AliasOf = "Models/Stables/Horse" },
	["Models/Stables/Horse"] = { AssetId = 1, Version = 1 },
	["Models/Stables/Mare_Hidden"] = { AssetId = 2, Version = 1 },
}
"#).unwrap();
    let horse_file = directory.join("horse.rbxm");
    write_model(&horse_file, &machine("Horse File"));
    let mut files: FxHashMap<String, PathBuf> = FxHashMap::default();
    files.insert("Models/Stables/Horse".into(), horse_file.clone());
    files.insert("Models/Stables/Mare_Hidden".into(), horse_file);
    let mut keys: Vec<String> = files.keys().cloned().collect();
    crate::sort::ord(&mut keys);
    let policy_source = r#"
            local Policy = { Asked = {} }
            function Policy.IsUnavailable(Path)
                table.insert(Policy.Asked, Path)
                if Path == "Models/Racing/Odd" then
                    return "yes"
                end
                return string.sub(Path, -7) == "_Hidden"
            end
            return Policy
        "#;
    // (a run with the policy at `policy`, a module of `source` at ReplicatedStorage.Rules.AssetPolicy; the script's
    // output and the run's warnings)
    let run = |policy: &str, source: &str, script: &str| -> Vec<String> {
        let engine = Engine::new(Options::default()).unwrap();
        let vm = crate::luau::Lua::new().expect("VM");
        lua::start(&vm, &engine).unwrap();
        let root = folder(&engine, engine.world().game, "Assets");
        let pending = place_all(&engine, root, keys.iter().map(String::as_str), BundleShape::Uploaded);
        {
            let storage = services::get_service(&engine, engine.world().game, "ReplicatedStorage").unwrap();
            let rules = folder(&engine, storage, "Rules");
            let mut state = engine.state.borrow_mut();
            let module = core::create_named(&mut state, &engine.reflection, engine.reflection.class_id("ModuleScript").unwrap(), "AssetPolicy");
            state.dom.at_mut(module).set_source(Some(Rc::from(source.as_bytes())));
            state.dom.attach(module, rules);
        }
        engine.state.borrow_mut().project.model_assets = ModelAssets {
            source: Some(Box::new(Uploaded(files.clone(), Rc::new(RefCell::new(Vec::new()))))),
            shape: BundleShape::Uploaded,
            project: directory.clone(),
            pending,
            root: Some(root),
            aliases: aliases_in(&directory),
            policy: Some(policy.to_string()),
            policy_setting: Some(policy.to_string()),
            ..Default::default()
        };
        let (_, env) = script_env(&vm, &engine, "Assets", root);
        let printed: Vec<String> = vm.load_in("=Test", script, &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read::<Vec<String>>()).unwrap();
        let warned = engine.state.borrow().output.entries.iter().filter(|entry| entry.kind == "warn").map(|entry| format!("warn: {}", entry.message)).collect::<Vec<_>>();
        engine.state.borrow_mut().project.model_assets.source = None;
        printed.into_iter().chain(warned).collect()
    };
    let made = run(
        "ReplicatedStorage.Rules.AssetPolicy",
        policy_source,
        r#"
            local Racing = Assets.Models.Racing
            local Found = {}
            for _, Name in { "Steed", "Steed_Hidden", "Pony", "Foal", "Odd" } do
                table.insert(Found, Name .. "=" .. (if Racing:FindFirstChild(Name) then Racing[Name].ClassName else "nil"))
            end
            table.insert(Found, "Shy=" .. tostring(Assets.Models:FindFirstChild("Shy")))
            local Asked = require(game:GetService("ReplicatedStorage").Rules.AssetPolicy).Asked
            table.insert(Found, "asked " .. table.concat(Asked, ", "))
            return Found
            "#,
    );
    assert_eq!(
        made,
        [
            "Steed=Model",
            "Steed_Hidden=nil",
            "Pony=nil",
            "Foal=nil",
            "Odd=nil",
            "Shy=nil",
            "asked Models/Racing/Foal, Models/Stables/Mare_Hidden, Models/Racing/Odd, Models/Racing/Pony, Models/Stables/Mare_Hidden, Models/Racing/Steed, Models/Stables/Horse, Models/Racing/Steed_Hidden, Models/Shy/Colt_Hidden",
        ]
    );
    // (a policy that cannot answer: no alias is made, and the run says why)
    let script = r#"return { "Racing=" .. tostring(Assets.Models:FindFirstChild("Racing")) }"#;
    assert_eq!(run("ReplicatedStorage.Rules.Missing", policy_source, script), ["Racing=nil", "warn: modelAssets.policy ReplicatedStorage.Rules.Missing: no Missing in ReplicatedStorage.Rules; no alias is made"]);
    let raising = "return { IsUnavailable = function(Path) error(\"no verdict for \" .. Path, 0) end }";
    assert_eq!(run("ReplicatedStorage.Rules.AssetPolicy", raising, script), ["Racing=nil", "warn: modelAssets.policy ReplicatedStorage.Rules.AssetPolicy: IsUnavailable(\"Models/Racing/Foal\") raised: no verdict for Models/Racing/Foal; no alias is made"]);
}

/// A bundle's placeholder a listing handed out becomes the bundle's instance when its name and
/// parent alone are not what a script reads: a write, a method call, any other property.
#[test]
fn a_listed_placeholder_becomes_the_instance_when_touched() {
    use crate::{Options, lua};
    let directory = scratch("touched");
    let machine_file = directory.join("machine.rbxm");
    write_model(&machine_file, &machine("Machine File"));
    let mut files: FxHashMap<String, PathBuf> = FxHashMap::default();
    for name in ["Named", "Written", "Called", "Read"] {
        files.insert(format!("Machines/{name}"), machine_file.clone());
    }
    let keys: Vec<String> = files.keys().cloned().collect();
    let engine = Engine::new(Options::default()).unwrap();
    let vm = crate::luau::Lua::new().expect("VM");
    lua::start(&vm, &engine).unwrap();
    let root = folder(&engine, engine.world().game, "Assets");
    let pending = place_all(&engine, root, keys.iter().map(String::as_str), BundleShape::Uploaded);
    let fetched = Rc::new(RefCell::new(Vec::new()));
    engine.state.borrow_mut().project.model_assets = ModelAssets { source: Some(Box::new(Uploaded(files, fetched.clone()))), shape: BundleShape::Uploaded, project: directory.clone(), pending, ..Default::default() };
    let (_, env) = script_env(&vm, &engine, "Assets", root);
    vm.load_in("=Test", r#"
            local Listed = {}
            for _, Child in Assets.Machines:GetChildren() do
                Listed[Child.Name] = Child
                assert(Child.Parent == Assets.Machines)
            end
            Listed.Written.Name = "Renamed"
            assert(Listed.Written.ClassName == "Model" and Listed.Written.Name == "Renamed")
            assert(Listed.Called:GetAttribute("Reach") == 5)
            assert(Listed.Read.PrimaryPart.Name == "Body")
            assert(Assets.Machines.Renamed == Listed.Written)
        "#, &env).and_then(|f| f.call_void(&[])).unwrap();
    let mut fetched = fetched.borrow().clone();
    crate::sort::ord(&mut fetched);
    assert_eq!(fetched, ["Machines/Called", "Machines/Read", "Machines/Written"], "a name read fetched nothing");
    engine.state.borrow_mut().project.model_assets.source = None;
}

/// Bundles "downloaded" from one model into a folder, with the thread each download ran on
#[derive(Clone)]
struct Downloads {
    model: PathBuf,
    folder: PathBuf,
    #[allow(clippy::type_complexity)]
    ran: Arc<Mutex<Vec<(String, Option<String>)>>>,
    gate: Arc<(Mutex<bool>, Condvar)>,
}

impl Downloads {
    fn file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{}.rbxm", key.replace('/', "-")))
    }
}

impl BundleSource for Downloads {
    fn catalog(&mut self, _: &Path) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn bundle(&mut self, _: &Path, key: &str) -> Result<PathBuf, String> {
        let file = self.file(key);
        if !file.is_file() {
            self.ran.lock().unwrap().push((key.into(), std::thread::current().name().map(str::to_string)));
            let mut open = self.gate.0.lock().unwrap();
            while !*open {
                open = self.gate.1.wait(open).unwrap();
            }
            drop(open);
            std::fs::copy(&self.model, &file).map_err(|error| error.to_string())?;
        }
        Ok(file)
    }

    fn cached(&mut self, _: &Path, key: &str) -> Option<PathBuf> {
        Some(self.file(key)).filter(|file| file.is_file())
    }

    fn shape(&self) -> BundleShape {
        BundleShape::Uploaded
    }

    fn beside(&self) -> Option<Box<dyn BundleSource + Send>> {
        Some(Box::new(self.clone()))
    }
}

/// A live host's bundles are downloaded and converted beside its frames: the import a script's look causes does neither, one
/// whose download is under way is waited for and not started again, and the instances are those of an import that did it all
/// itself.
#[test]
fn bundles_are_ready_before_a_script_looks() {
    use crate::{Options, lua};
    let directory = scratch("prepared-ahead");
    let model = directory.join("machine.rbxm");
    write_model(&model, &machine("Machine File"));
    let keys: Vec<String> = (0..6).map(|index| format!("Machines/M{index}")).collect();
    let made = |name: &str, ahead: bool| {
        let kept = directory.join(name);
        std::fs::create_dir_all(&kept).unwrap();
        let source = Downloads { model: model.clone(), folder: kept, ran: Default::default(), gate: Arc::new((Mutex::new(!ahead), Condvar::new())) };
        let engine = Engine::new(Options::default()).unwrap();
        let vm = crate::luau::Lua::new().expect("VM");
        lua::start(&vm, &engine).unwrap();
        let root = folder(&engine, engine.world().game, "Assets");
        let pending = place_all(&engine, root, keys.iter().map(String::as_str), BundleShape::Uploaded);
        engine.state.borrow_mut().project.model_assets = ModelAssets { source: Some(Box::new(source.clone())), shape: BundleShape::Uploaded, project: directory.clone(), pending, ..Default::default() };
        let child = |at: InstanceId, name: &str| {
            let state = engine.state.borrow();
            state.dom.find_child(at, name.as_bytes()).unwrap()
        };
        let machines = child(root, "Machines");
        if ahead {
            prepare_ahead(&engine);
            // (each thread holds a download: M0's and M1's)
            while source.ran.lock().unwrap().len() < PREPARERS {
                std::thread::yield_now();
            }
            let gate = source.gate.clone();
            let opener = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                *gate.0.lock().unwrap() = true;
                gate.1.notify_all();
            });
            materialize(&engine, child(machines, "M0"));
            opener.join().unwrap();
            let preparing = engine.state.borrow().project.model_assets.preparing.clone().unwrap();
            let mut state = preparing.state.lock().unwrap();
            while !state.queue.is_empty() || !state.running.is_empty() {
                state = preparing.done.wait(state).unwrap();
            }
            drop(state);
            for key in &keys {
                let file = source.file(key);
                assert!(converted_path(&file, &converted_key(&file).unwrap()).is_file(), "{key}'s plan is written");
            }
        }
        let mut looks = Vec::new();
        for index in 0..keys.len() {
            let id = child(machines, &format!("M{index}"));
            materialize(&engine, id);
            let state = engine.state.borrow();
            let children: Vec<String> = state.dom.at(id).children.iter().map(|&child| format!("{:?}", state.dom.at(child).name)).collect();
            looks.push(format!("{:?} {} {children:?}", state.dom.at(id).name, engine.reflection.class(state.dom.at(id).class).name));
        }
        stop(&engine);
        let ran = source.ran.lock().unwrap().clone();
        (looks, ran)
    };
    let (plain, at_the_look) = made("plain", false);
    let (ready, ahead) = made("ahead", true);
    assert_eq!(plain, ready);
    assert!(plain[0].contains(" Model [\""), "{plain:?}");
    assert_eq!((at_the_look.len(), ahead.len()), (keys.len(), keys.len()), "each downloaded once");
    let beside = |ran: &[(String, Option<String>)]| ran.iter().filter(|(_, thread)| thread.as_deref() == Some("r-engine-bundles-ahead")).count();
    assert_eq!((beside(&at_the_look), beside(&ahead)), (0, keys.len()), "{ahead:?}");
}

/// The asset version a manifest line pins, as the asset worker names it: fields
/// read whole (AssetVersionId is not Version) in any order, a missing version the current one.
#[test]
fn manifest_lines_name_the_asset_version_they_pin() {
    let project = scratch("manifest");
    let file = project.join(MANIFEST);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"return {
	["Models/Props/Old Lamp"] = { AssetId = 120000000000001, Version = 1, AssetVersionId = 60000000000001, Hash = "78:sha256:1d9d", CloudEdited = true },
	["Models/Reordered"] = { AssetVersionId = 9, Version = 4, AssetId = 7 },
	["Models/Current"] = { AssetId = 8, AssetVersionId = 9 },
	["Models/Props/Lamp (Tall)"] = { AliasOf = "Models/Props/Lamp" },
}
"#).unwrap();
    let manifest = Manifest::read(&project).unwrap();
    assert_eq!(manifest.uri("Models/Props/Old Lamp").as_deref(), Some("rbxassetid://120000000000001?version=1"));
    assert_eq!(manifest.file_name("Models/Props/Old Lamp").as_deref(), Some("asset-120000000000001-v1.rbxm"));
    assert_eq!(manifest.uri("Models/Reordered").as_deref(), Some("rbxassetid://7?version=4"));
    assert_eq!(manifest.uri("Models/Current").as_deref(), Some("rbxassetid://8"));
    assert!(manifest.file_name("Models/Current").is_some_and(|name| name.starts_with("asset-8-") && name.ends_with(".rbxm") && !name.contains("-v")));
    assert_eq!(manifest.uri("Models/Props/Lamp (Tall)"), None);
    assert_eq!(manifest.file_name("Models/Missing"), None);
}

fn scratch(name: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(name)
}

fn write_manifest(project: &Path, entries: &[(&str, u64, u64)]) {
    let file = project.join(MANIFEST);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let lines: Vec<String> = entries.iter().map(|(key, id, version)| format!("\t[\"{key}\"] = {{ AssetId = {id}, Version = {version}, Hash = \"x\" }},")).collect();
    std::fs::write(file, format!("return {{\n{}\n}}\n", lines.join("\n"))).unwrap();
}

/// A bundle file is named by the asset version its manifest line pins, as uploaded: a new version of
/// one bundle is another file and the others keep theirs, every project folder pinning a version uses
/// its one file, and the catalog and files a worker wrote are used without it while the manifest holds.
#[test]
fn bundle_files_follow_their_manifest_entries() {
    let (project, other_project, repo) = (scratch("project"), scratch("other-project"), scratch("repo"));
    write_manifest(&project, &[("Visuals/Hazards", 1, 3), ("Models/Units", 2, 7)]);
    write_manifest(&other_project, &[("Visuals/Hazards", 1, 3)]);
    let mut worker = AssetWorker::new(&repo, true);
    assert_eq!(worker.shape(), BundleShape::Uploaded);
    let hazards = worker.bundle_file(&project, "Visuals/Hazards").unwrap();
    let units = worker.bundle_file(&project, "Models/Units").unwrap();
    assert_eq!(hazards.file_name().unwrap(), "asset-1-v3.rbxm");
    assert_eq!(units.file_name().unwrap(), "asset-2-v7.rbxm");
    assert_eq!(worker.bundle_file(&other_project, "Visuals/Hazards").unwrap(), hazards, "one file for every checkout pinning the version");
    assert_eq!(Manifest::read(&project).unwrap().uri("Visuals/Hazards").as_deref(), Some("rbxassetid://1?version=3"));
    assert!(worker.cached(&project, "Visuals/Hazards").is_none(), "not written yet");
    std::fs::write(&hazards, b"bundle").unwrap();
    assert_eq!(worker.cached(&project, "Visuals/Hazards").as_deref(), Some(hazards.as_path()));
    assert_eq!(worker.bundle(&project, "Visuals/Hazards").unwrap(), hazards, "a current file is used without the worker");

    let catalog = worker.directory().unwrap().join(format!("catalog-{}.json", short_digest(&serde_json::to_string(&json!([project.path()])).unwrap())));
    std::fs::write(&catalog, json!({ "manifest": Manifest::read(&project).unwrap().digest, "bundles": ["Models/Units", "Visuals/Hazards"] }).to_string()).unwrap();
    assert_eq!(worker.catalog(&project).unwrap(), ["Models/Units", "Visuals/Hazards"]);

    write_manifest(&project, &[("Visuals/Hazards", 1, 4), ("Models/Units", 2, 7)]);
    let mut worker = AssetWorker::new(&repo, true);
    assert_ne!(worker.bundle_file(&project, "Visuals/Hazards").unwrap(), hazards, "a new version is another file");
    assert_eq!(worker.bundle_file(&project, "Models/Units").unwrap(), units, "the other bundles keep theirs");
    assert!(worker.cached(&project, "Visuals/Hazards").is_none());
    assert_eq!(worker.cached(&other_project, "Visuals/Hazards").as_deref(), Some(hazards.as_path()), "a checkout pinning the old version keeps it");
}

/// A host's catalog cache is keyed by the project path as the host passed it, relative or not, and a cached catalog
/// needs no worker.
#[test]
fn a_host_reads_a_cached_catalog_for_a_relative_project_without_a_worker() {
    let repo = scratch("catalog-host");
    let relative = crate::test_temp::Temp::in_dir(Path::new("."), "catalog");
    let project = relative.join("project");
    write_manifest(&project, &[("Models/Props", 1, 2)]);
    let mut worker = AssetWorker::new(&repo, true);
    let directory = repo.join("model-bundles");
    std::fs::create_dir_all(&directory).unwrap();
    worker.directory = Some(directory.clone());
    // the cache file a host's earlier run wrote, named by the relative project path
    let key = short_digest(&serde_json::to_string(&json!([project])).unwrap());
    let catalog = directory.join(format!("catalog-{key}.json"));
    let cached = json!({ "manifest": Manifest::read(&project).unwrap().digest, "bundles": ["Models/Props"] });
    std::fs::write(&catalog, cached.to_string()).unwrap();

    assert_eq!(worker.catalog(&project).unwrap(), ["Models/Props"]);
    assert!(worker.worker.is_none(), "a cached catalog must not start a worker");
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1, "no second cache file under another key");
}

/// A kept plan goes once its bundle file changes or is gone; one whose file holds stays.
#[test]
fn kept_plans_of_changed_files_are_dropped() {
    use rbx_dom_weak::InstanceBuilder;
    let directory = scratch("kept");
    let reflection = crate::Reflection::shared().unwrap();
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Part")));
    keep_bundles();
    let (kept, changed) = (directory.join("kept.rbxm"), directory.join("changed.rbxm"));
    for file in [&kept, &changed] {
        std::fs::write(file, b"bundle").unwrap();
        keep(file, Arc::new(ModelPlan::new(&reflection, &dom, dom.root().children())));
    }
    std::fs::write(&changed, b"a newer bundle").unwrap();
    forget_stale_bundles();
    assert!(kept_plan(&kept).is_some(), "unchanged");
    assert!(kept_plan(&changed).is_none(), "changed");
    std::fs::remove_file(&kept).unwrap();
    forget_stale_bundles();
    assert!(kept_plan(&kept).is_none(), "gone");
}

/// A plan's file is one conversion's of the bundle file as it is: another's plan has another file, a plan that is there
/// stays, one cut short or zeroed is converted again, and one whose memory was lost is made again by the next import or
/// raises an error, whichever walks it.
#[test]
fn plans_are_kept_by_conversion_and_never_walked_when_broken() {
    use rbx_dom_weak::InstanceBuilder;
    let directory = scratch("plans");
    let reflection = crate::Reflection::shared().unwrap();
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Model").with_child(InstanceBuilder::new("Part")).with_child(InstanceBuilder::new("Part"))));
    let file = directory.join("bundle.rbxm");
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
    std::fs::write(&file, bytes).unwrap();
    let key = converted_key(&file).unwrap();
    let cache = converted_path(&file, &key);
    assert_ne!(cache, converted_path(&file, b"another conversion"));
    let plan = || convert_file(&reflection, &file).unwrap().0;
    let shown = format!("{:?}", plan());
    let written = std::fs::read(&cache).unwrap();
    assert_eq!(format!("{:?}", plan()), shown, "read back");
    assert_eq!(std::fs::read(&cache).unwrap(), written);
    for broken in [vec![0; written.len()], written[..written.len() / 2].to_vec()] {
        std::fs::write(&cache, broken).unwrap();
        assert_eq!(format!("{:?}", plan()), shown, "converted again");
        assert_eq!(std::fs::read(&cache).unwrap(), written, "and its file made good");
    }

    keep_bundles();
    let zeroed = Arc::new(plan().zeroed());
    assert!(plan().whole() && !zeroed.whole());
    keep(&file, zeroed.clone());
    assert!(kept_plan(&file).is_none(), "a kept plan that lost its memory is not used");
    assert!(std::panic::catch_unwind(|| zeroed.root_count()).is_err(), "its roots");
    assert!(std::panic::catch_unwind(|| zeroed.first_root_child_names().count()).is_err(), "its root's children");
}

/// The last used plans of each bundle file are kept, and none that no run used for long.
#[test]
fn old_plans_are_swept() {
    let directory = scratch("sweep");
    let now = std::time::SystemTime::now();
    let write = |name: &str, days: u64| {
        let file = std::fs::File::create(directory.join(name)).unwrap();
        file.set_modified(now - Duration::from_secs(days * 24 * 60 * 60)).unwrap();
    };
    for age in 0..6 {
        write(&format!("asset-1-v2.rbxm.{age:016x}.plan"), age);
    }
    write("asset-1-v2.rbxm.plan", 1);
    write("asset-3-v4.rbxm.00000000000000aa.plan", 13);
    write("asset-3-v4.rbxm.00000000000000bb.plan", 15);
    write("asset-5-v6.rbxm.plan", 15);
    write("asset-5-v6.rbxm", 400);
    sweep_plans(&directory, now);
    let mut left: Vec<String> = std::fs::read_dir(&directory).unwrap().flatten().map(|entry| entry.file_name().into_string().unwrap()).collect();
    left.sort();
    let expected = ["asset-1-v2.rbxm.0000000000000000.plan", "asset-1-v2.rbxm.0000000000000001.plan", "asset-1-v2.rbxm.0000000000000002.plan", "asset-1-v2.rbxm.plan", "asset-3-v4.rbxm.00000000000000aa.plan", "asset-5-v6.rbxm"];
    assert_eq!(left, expected);

    // (a plan in use, mapped as a run has it, says so in its time)
    let (old, time) = (directory.join("asset-3-v4.rbxm.00000000000000aa.plan"), |path: &Path| std::fs::metadata(path).unwrap().modified().unwrap());
    std::fs::write(&old, b"plan").unwrap();
    std::fs::OpenOptions::new().write(true).open(&old).unwrap().set_modified(now - Duration::from_secs(3 * 24 * 60 * 60)).unwrap();
    let view = Mapping::open(&old);
    used(&old);
    assert!(time(&old) >= now);
    drop(view);
}

/// Each scene decodes ahead what its own last run imported: one that imported nothing decodes nothing
/// (its empty list is kept), and a scene's first run guesses what the mount's last run imported.
#[test]
fn a_scene_decodes_ahead_what_its_last_run_imported() {
    use crate::Options;
    let repo = scratch("scenes");
    let project = repo.join("project");
    let prefixes = vec!["Models".to_string()];
    let engine = Engine::new(Options::default()).unwrap();
    let run = |scene: &str, imported: &[&str]| -> Vec<String> {
        let (recent, lists) = recent_lists(&repo, &project, "ReplicatedStorage.Bundles", &prefixes, Some(scene));
        let decoded = ahead(&recent, &lists).cloned().unwrap_or_default();
        engine.state.borrow_mut().project.model_assets = ModelAssets { recent, scene: lists, imported: imported.iter().map(|key| key.to_string()).collect(), ..Default::default() };
        remember(&engine);
        decoded
    };
    assert!(run("hud", &["Models/A", "Models/B"]).is_empty(), "nothing ran before");
    assert_eq!(run("rigs", &[]), ["Models/A", "Models/B"], "a first run guesses the mount's last run");
    assert!(run("rigs", &[]).is_empty(), "the scene imported nothing last time");
    assert_eq!(run("hud", &["Models/B"]), ["Models/A", "Models/B"]);
    assert_eq!(run("hud", &["Models/B"]), ["Models/B"]);
    assert_eq!(run("lobby", &[]), ["Models/B", "Models/A"], "the mount's last run imported B, the one before it A as well");
    let (one, other) = (recent_file(&repo, &project, "M", &prefixes, Some("a")), recent_file(&repo, &project, "M", &prefixes, Some("b")));
    assert!(one.is_some() && one != other && one != recent_file(&repo, &project, "M", &prefixes, None));
}

/// A short start must not replace the list the visits before it left: the mount's list keeps its last three runs'
/// imports, newest first, and a list from before (one key a line) reads as one run.
#[test]
fn a_short_run_adds_to_the_mount_list_instead_of_replacing_it() {
    let visit = "A\nB\nC\nD";
    assert_eq!(merged(&["A", "E"], visit, RECENT_RUNS).as_deref(), Some("A\nE\n\nB\nC\nD"), "a short run's keys first, the visit's after them");
    assert_eq!(merged(&["A", "E"], "A\nE\n\nB\nC\nD", RECENT_RUNS), None, "the same run again leaves it");
    assert_eq!(merged(&[], visit, RECENT_RUNS), None, "a run that imported nothing leaves it");
    let third = merged(&["F"], "A\nE\n\nB\nC\nD", RECENT_RUNS).unwrap();
    assert_eq!(third, "F\n\nA\nE\n\nB\nC\nD");
    assert_eq!(merged(&["G"], &third, RECENT_RUNS).as_deref(), Some("G\n\nF\n\nA\nE"), "a fourth run drops the oldest run's keys");
    assert_eq!(merged(&["B", "A"], "A\nE\n\nB\nC\nD", RECENT_RUNS).as_deref(), Some("B\nA\n\nE\n\nC\nD"), "a key is kept once, in its newest run");
    assert_eq!(merged(&["X"], "A\r\n\r\nB\r\n", RECENT_RUNS).as_deref(), Some("X\n\nA\n\nB"));
    // (R_ENGINE_RECENT_MERGE=0: a run's imports replace the list, as before)
    assert_eq!(merged(&["A", "E"], visit, 1).as_deref(), Some("A\nE"));
    assert_eq!(merged(&["A", "E"], "A\nE\n\nB", 1), None);
    // (what a reader decodes ahead: every key, newest run first)
    let repo = scratch("merged");
    let project = repo.join("project");
    let engine = Engine::new(crate::Options::default()).unwrap();
    let prefixes = vec!["Models".to_string()];
    let path = recent_file(&repo, &project, "M", &prefixes, None).unwrap();
    std::fs::write(&path, visit).unwrap();
    let (recent, _) = recent_lists(&repo, &project, "M", &prefixes, None);
    engine.state.borrow_mut().project.model_assets = ModelAssets { recent, imported: vec!["E".into(), "A".into()], ..Default::default() };
    remember(&engine);
    let (recent, _) = recent_lists(&repo, &project, "M", &prefixes, None);
    assert_eq!(recent.unwrap().1, ["E", "A", "B", "C", "D"]);
}

/// Bundle files decoded and converted ahead are taken by the imports that need them; a bundle
/// nobody queued is the caller's to decode.
#[test]
fn bundles_decode_ahead() {
    use rbx_dom_weak::InstanceBuilder;
    let directory = scratch("decoding");
    let mut files = Vec::new();
    for index in 0..6 {
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Part").with_name(format!("Part{index}"))));
        let mut bytes = Vec::new();
        rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
        let file = directory.join(format!("{index}.rbxm"));
        std::fs::write(&file, bytes).unwrap();
        files.push((format!("Models/{index}"), file));
    }
    let reflection = crate::Reflection::shared().unwrap();
    let decoding = Decoding::start(files.clone(), reflection.clone()).expect("decoding");
    for (index, (key, file)) in files.iter().enumerate().rev() {
        match decoding.take(key) {
            Some((path, Ok((plan, _)))) => {
                assert_eq!(&path, file);
                let names: Vec<&[u8]> = plan.root_names().collect();
                assert_eq!(names, [format!("Part{index}").as_bytes()]);
            }
            Some((_, Err(error))) => panic!("{error}"),
            // not started yet: the import decodes it
            None => {}
        }
        assert!(decoding.take(key).is_none(), "taken once");
    }
    assert!(decoding.take("Models/Other").is_none());
    assert!(Decoding::start(Vec::new(), reflection).is_none());
    // a reader that panics leaves an answer behind, so the import waiting for the file goes on
    assert!(never_unwinding(|| panic!("a reader's own check")).is_err_and(|why| why.contains("damaged")));
}

/// A catalog reply without a list of bundles is a failure (an empty list is a catalog); a manifest with a byte that is no UTF-8 keeps its
/// aliases, as it keeps its entries
#[test]
fn a_catalog_reply_has_its_bundles_and_a_manifest_is_read_past_a_bad_byte() {
    assert_eq!(catalog_bundles(&json!({ "bundles": [] })), Ok(Vec::new()));
    assert_eq!(catalog_bundles(&json!({ "bundles": ["Models/Units"] })), Ok(vec!["Models/Units".to_string()]));
    for reply in [json!({}), json!({ "bundles": "Models/Units" }), json!([])] {
        assert!(catalog_bundles(&reply).is_err(), "{reply}");
    }
    let project = scratch("manifest-bytes");
    let file = project.join(MANIFEST);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"return { -- caf\xe9\n\t[\"Models/Pony\"] = { AliasOf = \"Models/Horse\" },\n\t[\"Models/Horse\"] = { AssetId = 1, Version = 1 },\n}\n").unwrap();
    assert_eq!(aliases_in(&project)["Models/Pony"], "Models/Horse");
    assert_eq!(Manifest::read(&project).unwrap().entries.len(), 1);
}

#[path = "../../../build/conversion.rs"]
mod build_conversion;
#[allow(dead_code)]
#[path = "../../../build/digest.rs"]
mod build_digest;

#[test]
fn conversion_digest_tracks_the_reflection_parser_but_not_its_tests() {
    let root = scratch("digest-reflection");
    let reflection = root.join("src/reflection");
    std::fs::create_dir_all(reflection.join("members")).unwrap();
    // Both the plan and clip build scripts use these inputs with Base.
    let material = || build_digest::material_at(root.path(), build_conversion::INPUTS, &["base"]);
    let parser = reflection.join("members.rs");
    std::fs::write(&parser, b"before").unwrap();
    let before = material();
    std::fs::write(&parser, b"after").unwrap();
    let after = material();
    assert_ne!(before, after);
    std::fs::write(reflection.join("tests.rs"), b"test").unwrap();
    std::fs::write(reflection.join("members/tests.rs"), b"test").unwrap();
    assert_eq!(material(), after);
}

#[test]
fn conversion_digest_exceptions_still_belong_to_tests() {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    for file in build_digest::TEST_MODULES {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(source.lines().any(|line| line.trim() == "#[test]"), "review digest exclusion for {file}");
    }
    let curves = std::fs::read_to_string(root.join("src/animation/curve_tests.rs")).unwrap();
    for name in build_digest::CURVE_GOLDENS {
        for extension in ["luau", "txt"] {
            let file = format!("curve_golden/{name}.{extension}");
            assert!(curves.contains(&format!("include_str!(\"{file}\")")), "review digest exclusion for {file}");
        }
    }
}

#[test]
fn conversion_digest_keeps_new_inputs_and_ignores_only_known_tests() {
    let root = scratch("digest-inputs");
    let write = |name: &str, bytes: &[u8]| {
        let file = root.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    };
    let material = || build_digest::material_at(root.path(), &[("src/project", ""), ("src/animation", "")], &["engine", "anim"]);
    write("src/project/plan.rs", b"one\r\n");
    let original = material();
    assert_eq!(original.as_slice(), b"src/project/plan.rs\0one\n\0");
    for file in ["src/project/plan/tests.rs", "src/project/root_listing_tests.rs", "src/animation/curve_tests.rs",
                 "src/animation/curve_golden/keys.luau", "src/animation/curve_golden/keys.txt"] {
        write(file, b"before");
        assert_eq!(material(), original);
        write(file, b"after");
        assert_eq!(material(), original);
    }
    for file in ["src/project/new/tests.rs", "src/project/parser_tests.rs", "src/animation/curve_golden/new.txt", "src/animation/curve_golden/new/keys.txt",
                 "src/animation/curve_golden/keys.rs", "src/animation/keys.rs", "src/project/plan/in_engine.rs"] {
        write(file, b"before");
        let added = material();
        assert_ne!(added, original, "{file}");
        write(file, b"after");
        assert_ne!(material(), added, "{file}");
        std::fs::remove_file(root.join(file)).unwrap();
        assert_eq!(material(), original, "{file}");
    }
}

/// `R_ENGINE_CONVERSION_DIGEST` included from `OUT_DIR/conversion_digest.rs` matches `build/digest.rs`'s
/// FNV-1a digest over `INPUTS` and keys `<bundle>.plan` identically.
#[test]
fn conversion_digest_matches_build_script_and_keys_plans() {
    fn walk(path: &Path, out: &mut Vec<PathBuf>) {
        if path.is_dir() {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(path).map(|read| read.flatten().map(|entry| entry.path()).collect()).unwrap_or_default();
            crate::sort::ord(&mut entries);
            for entry in entries {
                walk(&entry, out);
            }
        } else if path.is_file() {
            out.push(path.to_path_buf());
        }
    }
    fn fnv(basis: u64, bytes: impl Iterator<Item = u8>) -> u64 {
        bytes.fold(basis, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3))
    }

    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    // the strings of a list in a build script
    let strings = |file: &str, head: &str| -> Vec<String> {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        let block = source.split(head).nth(1).unwrap().split("];").next().unwrap();
        block.split('"').skip(1).step_by(2).map(str::to_owned).collect()
    };
    // each input with the crate that has the file, and the crates that take part in a conversion: theirs are the files that count
    let inputs = strings("build/conversion.rs", "INPUTS: &[(&str, &str)] = &[");
    let crates = strings("crates/r-engine-engine/build.rs", "CRATES: &[&str] = &[");
    assert!(!inputs.is_empty() && inputs.len() % 2 == 0 && !crates.is_empty());

    let mut list = Vec::new();
    for input in inputs.chunks(2) {
        let (input, home) = (&input[0], &input[1]);
        if home.is_empty() || crates.contains(home) {
            walk(&root.join(input), &mut list);
        }
        if let Some(module) = input.strip_suffix(".rs") {
            let folder = module.strip_suffix("/lib").or(module.strip_suffix("/mod")).unwrap_or(module);
            for name in &crates {
                walk(&root.join(format!("{folder}/in_{name}.rs")), &mut list);
            }
        }
    }
    list.retain(|file| {
        let part = file.file_stem().and_then(|stem| stem.to_str()).and_then(|stem| stem.strip_prefix("in_"));
        part.is_none_or(|name| crates.iter().any(|one| one == name))
    });
    crate::sort::ord(&mut list);
    list.dedup();
    let mut material = Vec::new();
    for file in &list {
        let relative = file.strip_prefix(root).unwrap_or(file);
        if build_digest::TEST_MODULES.iter().any(|name| relative == Path::new(name)) {
            continue;
        }
        let relative = relative.to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(file).unwrap_or_default();
        material.extend_from_slice(relative.as_bytes());
        material.push(0);
        material.extend(bytes.iter().copied().filter(|&byte| byte != b'\r'));
        material.push(0);
    }
    let low = fnv(0xcbf2_9ce4_8422_2325, material.iter().copied());
    let high = fnv(0x6c62_272e_07bb_0142, material.iter().copied().rev());
    let expected = format!("{high:016x}{low:016x}");

    let actual = conversion_digest::get();
    assert_eq!(actual.len(), 32);
    assert!(actual.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    assert_eq!(actual, expected);

    let directory = scratch("digest-key");
    let file = directory.join("bundle.rbxm");
    std::fs::write(&file, b"payload").unwrap();
    let stamp = crate::files::stamp(&file).unwrap();
    assert_eq!(converted_key(&file).unwrap(), format!("conversion {expected}|{}|{}", stamp.len, stamp.modified).into_bytes());
}

#[test]
fn worker_args_parser_handles_subcommands_quotes_and_errors() {
    assert_eq!(parse_worker_args("viewport-worker").unwrap(), vec!["viewport-worker"]);
    assert_eq!(parse_worker_args("  viewport-worker   --refresh  ").unwrap(), vec!["viewport-worker", "--refresh"]);
    // Windows command-line backslash rules inside "...": backslashes stay literal unless immediately
    // before `"`, preserving UNC paths and allowing doubled trailing backslashes; `'...'` is verbatim.
    assert_eq!(
        parse_worker_args(r#"worker.mjs --dir "C:\my cache\dir" 'two words' "a\"b\\c" "a\\\"b""#).unwrap(),
        vec!["worker.mjs", "--dir", r"C:\my cache\dir", "two words", r#"a"b\\c"#, r#"a\"b"#]
    );
    assert_eq!(
        parse_worker_args(r#""\\nas\My Tools\w.mjs" "C:\my dir\\" 'C:\my dir\' '\\nas\My Tools\w.mjs'"#).unwrap(),
        vec![r"\\nas\My Tools\w.mjs", r"C:\my dir\", r"C:\my dir\", r"\\nas\My Tools\w.mjs"]
        );
        assert!(parse_worker_args("   ").unwrap().is_empty());
        assert!(parse_worker_args(r#""unclosed"#).unwrap_err().contains("unclosed \" quote"));
    let trailing_slash_err = parse_worker_args(r#""C:\my dir\""#).unwrap_err();
    assert!(trailing_slash_err.contains("unclosed \" quote"), "{trailing_slash_err}");
    assert!(trailing_slash_err.contains("single quotes"), "{trailing_slash_err}");
    assert!(parse_worker_args("'unclosed").unwrap_err().contains("unclosed ' quote"));
}

#[test]
fn standalone_missing_worker_error_explains_reason_and_remedy() {
    let exe = PathBuf::from(r"C:\tools\r-engine.exe");
    let standalone_msg = format_worker_not_named(Some(&[exe]));
    assert!(standalone_msg.contains("standalone mode"), "{standalone_msg}");
    assert!(standalone_msg.contains("Cargo.toml + Cargo.lock"), "{standalone_msg}");
    assert!(standalone_msg.contains(r"C:\tools\r-engine.exe"), "{standalone_msg}");
    assert!(standalone_msg.contains("set R_ENGINE_ASSET_WORKER"), "{standalone_msg}");
    assert!(standalone_msg.contains("R_ENGINE_ASSET_WORKER_ARGS"), "{standalone_msg}");
    assert!(standalone_msg.contains("state dir"), "{standalone_msg}");
    assert!(standalone_msg.contains("checkout"), "{standalone_msg}");

    let plain_msg = format_worker_not_named(None);
    assert!(plain_msg.contains("set R_ENGINE_ASSET_WORKER"), "{plain_msg}");
    assert!(plain_msg.contains("R_ENGINE_ASSET_WORKER_ARGS"), "{plain_msg}");
    assert!(!plain_msg.contains("standalone mode"), "{plain_msg}");
}


/// A model file loaded by its id: a Model of parts with rotations, references, attributes, tags and a class no build knows
fn loaded_model(directory: &Path, name: &str, parts: usize) -> PathBuf {
    use rbx_dom_weak::InstanceBuilder;
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let root = dom.root_ref();
    let model = dom.insert(root, InstanceBuilder::new("Model").with_name("Loaded"));
    let mut first = None;
    for index in 0..parts {
        let turn = index as f32 * 0.7;
        let part = dom.insert(
            model,
            InstanceBuilder::new("Part")
                .with_name(format!("Part{index}"))
                .with_property("Size", rbx_dom_weak::types::Vector3::new(1.0 + index as f32, 2.0, 0.1 + 0.2))
                .with_property(
                    "CFrame",
                    rbx_dom_weak::types::CFrame::new(
                        rbx_dom_weak::types::Vector3::new(turn, -0.0, 3.0),
                        rbx_dom_weak::types::Matrix3::new(
                            rbx_dom_weak::types::Vector3::new(turn.cos(), 0.0, turn.sin()),
                            rbx_dom_weak::types::Vector3::new(0.0, 1.0, 0.0),
                            rbx_dom_weak::types::Vector3::new(-turn.sin(), 0.0, turn.cos()),
                        ),
                    ),
                )
                .with_property("Tags", rbx_dom_weak::types::Tags::from(vec![format!("Tag{}", index % 3)])),
        );
        let first = *first.get_or_insert(part);
        dom.insert(part, InstanceBuilder::new("ObjectValue").with_name("Link").with_property("Value", rbx_dom_weak::types::Variant::Ref(first)));
    }
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, &dom, &[model]).unwrap();
    let file = directory.join(name);
    std::fs::write(&file, bytes).unwrap();
    file
}

/// Every instance under `roots`, a root before its children: its class, name, place of its parent, stored properties (a
/// reference as its target's place), tags and attributes
fn shown(engine: &Engine, roots: &[InstanceId]) -> Vec<String> {
    let state = engine.state.borrow();
    let mut order = Vec::new();
    let mut stack: Vec<InstanceId> = roots.iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        order.push(id);
        stack.extend(state.dom.children_of(id).into_iter().rev().copied());
    }
    let place = |id: InstanceId| order.iter().position(|other| *other == id);
    order
        .iter()
        .map(|id| {
            let instance = state.dom.at(*id);
            let properties: Vec<String> = instance
                .props()
                .iter()
                .map(|(name, value)| match value {
                    crate::value::Value::Instance(target) => format!("{}=-> {:?}", engine.reflection.name(name), place(*target)),
                    value => format!("{}={value:?}", engine.reflection.name(name)),
                })
                .collect();
            let parent = state.dom.parent_of(*id).and_then(place);
            format!("{:?} {:?} in {parent:?}: {} tags {:?} attributes {:?}", state.dom.class_of(*id), instance.name, properties.join(", "), &instance.cold().tags[..], instance.cold().attributes)
        })
        .collect()
}

/// A kept plan, read back from its file or from memory, makes the instances the file's own decoding makes: the plan made on
/// another thread is the one the engine's thread makes, byte for byte, and a script sees the same tree
#[test]
fn a_loaded_models_kept_plan_makes_what_its_file_does() {
    let directory = scratch("loaded-plans");
    let engine = Engine::new(crate::Options::default()).unwrap();
    let file = loaded_model(&directory, "asset-5-v1.rbxm", 12);
    let bytes = std::fs::read(&file).unwrap();
    let (dom, _) = crate::project::decode_model(&bytes).unwrap();
    let own = crate::project::plan::convert_instances(&engine, &dom, dom.root().children(), None);
    let expected = shown(&engine, &own);
    assert!(expected.len() == 25 && expected.iter().any(|line| line.contains("=-> Some(1)")), "{expected:?}");
    let own_plan = format!("{:?}", ModelPlan::new(&engine.reflection, &dom, dom.root().children()));

    let made = loaded_plan(&engine.reflection, &file).unwrap();
    assert_eq!(format!("{made:?}"), own_plan);
    assert_eq!(shown(&engine, &made.instantiate(&engine, None)), expected, "made at the call");
    assert!(Arc::ptr_eq(&made, &loaded_plan(&engine.reflection, &file).unwrap()), "kept in memory");
    let content = crate::lua::modules::store::sha256(&bytes);
    let cache = loaded_plan_file(&file, &loaded_key(&content));
    // (4,000 looks, 20 s at least: a PC that holds everything up holds the count up as well)
    for _ in 0..4000 {
        if cache.is_file() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(loaded_before(&directory), std::slice::from_ref(&file), "known to a later run");

    // another process: no plan in memory, its thread reads the kept one
    let reflection = engine.reflection.clone();
    let (from, key) = (cache.clone(), loaded_key(&content));
    let read = std::thread::spawn(move || {
        let plan = read_plan(&from, &key).expect("kept beside the file");
        (format!("{plan:?}"), plan, reflection)
    });
    let (debug, plan, _) = read.join().unwrap();
    assert_eq!(debug, own_plan, "the plan another thread reads");
    assert_eq!(shown(&engine, &plan.instantiate(&engine, None)), expected, "made from the kept plan");

    // the file's content changes under the same name, as an asset's latest version does: its own plan, and the other stays
    loaded_model(&directory, "asset-5-v1.rbxm", 3);
    let newer = loaded_plan(&engine.reflection, &file).unwrap();
    assert_eq!(shown(&engine, &newer.instantiate(&engine, None)).len(), 7);
    // the same content under another name: the same plan, without reading it again
    let copy = directory.join("asset-6-latest.rbxm");
    std::fs::write(&copy, &bytes).unwrap();
    assert!(Arc::ptr_eq(&loaded_plan(&engine.reflection, &copy).unwrap(), &made), "by content");
}

/// The plans kept in memory stay under their cap, the last used kept
#[test]
fn loaded_plans_keep_the_last_used_under_their_cap() {
    let directory = scratch("loaded-cap");
    let reflection = crate::Reflection::shared().unwrap();
    let bytes = std::fs::read(loaded_model(&directory, "model.rbxm", 40)).unwrap();
    let (dom, _) = crate::project::decode_model(&bytes).unwrap();
    let plan = Arc::new(ModelPlan::new(&reflection, &dom, dom.root().children()));
    let (mut loaded, count) = (LoadedPlans::default(), LOADED_PLANS_KEPT / plan.held_bytes() + 5);
    assert!(plan.held_bytes() > 4096, "{}", plan.held_bytes());
    for index in 0..count {
        let mut content = [0; 32];
        content[..8].copy_from_slice(&index.to_le_bytes());
        loaded.keep(content, &plan);
        assert!(loaded.of_content(&[0; 32]).is_some(), "the first, used each time, stays");
    }
    assert!(loaded.bytes <= LOADED_PLANS_KEPT && loaded.plans.len() == LOADED_PLANS_KEPT / plan.held_bytes(), "{} plans", loaded.plans.len());
    let mut dropped = [0; 32];
    dropped[..8].copy_from_slice(&1usize.to_le_bytes());
    assert!(loaded.of_content(&dropped).is_none(), "the longest unused went first");
}
