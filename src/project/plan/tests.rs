use super::*;

/// A plan is a few arrays that cross threads; its values are distinct by their bits.
#[test]
fn plans_are_shared_and_values_distinct_by_bits() {
    fn shared<T: Send + Sync>() {}
    shared::<ModelPlan>();
    let mut key = Vec::new();
    assert!(value_key(&PlanVal::Number(0.0), &mut key));
    let zero = key.clone();
    assert!(value_key(&PlanVal::Number(-0.0), &mut key));
    assert_ne!(zero, key, "-0 is not 0");
    assert!(!variant_key(&Variant::Ray(dom::Ray::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Vector3::new(1.0, 0.0, 0.0))), &mut key), "floats a key leaves out");
}

/// Shared plan instantiation attaches `Props::Plan` backed by `Rc<PlanProps>` while preserving
/// unmodeled properties on the instantiated instances.
#[test]
fn instantiate_shared_uses_plan_props_and_preserves_unmodeled() {
    use rbx_dom_weak::{InstanceBuilder, types::BinaryString};

    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(
                InstanceBuilder::new("Part")
                    .with_name("PlainPart")
                    .with_property("Transparency", Variant::Float32(0.5)),
            )
            .with_child(
                InstanceBuilder::new("MeshPart")
                    .with_name("CollMesh")
                    .with_property("PhysicalConfigData", Variant::BinaryString(BinaryString::from(b"CSGPHS".to_vec()))),
            ),
    );

    let engine = Engine::new(crate::Options::default()).unwrap();
    let plan = Arc::new(ModelPlan::new(&engine.reflection, &dom, dom.root().children()));
    let ids = plan.instantiate_shared(&engine, None);
    let state = engine.state.borrow();
    assert!(matches!(state.dom.at(ids[0]).props(), crate::dom::Props::Plan(..)), "instantiate_shared uses Props::Plan");
    assert!(state.dom.at(ids[1]).cold().unmodeled.as_ref().and_then(|u| u.bytes("PhysicalConfigData")).is_some());
}

/// A file keeps a label's picture as its ImageContent, a view of Image: the instance stores Image alone. With a copy of the
/// Content beside it, what reads the stored Content (r-interface's drawing) kept the file's picture after a script wrote another.
#[test]
fn a_files_content_is_stored_as_the_string_it_is_a_view_of() {
    use crate::value::Value;
    use rbx_dom_weak::{InstanceBuilder, types::Content};

    let held = |class: &str, name: &str| InstanceBuilder::new(class).with_property(name, Content::from_uri("rbxassetid://1"));
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(held("ImageLabel", "ImageContent"))
            .with_child(held("Decal", "TextureContent"))
            .with_child(held("Animation", "AnimationContent")),
    );
    let engine = Engine::new(crate::Options::default()).unwrap();
    let plan = Arc::new(ModelPlan::new(&engine.reflection, &dom, dom.root().children()));
    for ids in [plan.instantiate(&engine, None), plan.instantiate_shared(&engine, None)] {
        let state = engine.state.borrow();
        for (id, text, content) in [(ids[0], "Image", "ImageContent"), (ids[1], "Texture", "TextureContent"), (ids[2], "AnimationId", "AnimationContent")] {
            let stored = |name: &str| state.dom.at(id).stored(engine.reflection.name_id(name).unwrap());
            assert!(matches!(stored(text), Some(Value::String(uri)) if uri.as_bytes() == b"rbxassetid://1"), "{text}: {:?}", stored(text));
            assert!(stored(content).is_none(), "{content}: {:?}", stored(content));
        }
    }
}

/// A place that saves a picture as none, or as an empty URI, keeps that and no string beside it. The instance stores the empty
/// string, as it does when a script writes Content.none. With nothing stored it has its class's default (an emitter's sparkles, a
/// scroll bar's images, a sky's faces), and a server's PreloadAsync never returns from that picture. A Content of an object reads ""
/// as its string too (tools/parity/probes/editable_image_content.luau). Every pair of every class; what the file leaves out stays out.
#[test]
fn a_files_empty_content_is_stored_as_an_empty_string() {
    use crate::{RunContext, reflection::NameId, test_script, value::Value};
    use rbx_dom_weak::{InstanceBuilder, types::{Content, Ref}};

    let (lua, engine) = test_script::start_as(RunContext::Server);
    let reflection = &engine.reflection;
    let classes: Vec<(&str, Vec<(NameId, NameId)>)> =
        reflection.classes.iter().map(|class| (&*class.name, reflection.content_siblings(class.id))).filter(|(_, pairs)| !pairs.is_empty()).collect();
    let folder = |name: &str, saved: Option<Content>| {
        let held = |(class, pairs): &(&str, Vec<(NameId, NameId)>)| {
            InstanceBuilder::new(*class).with_properties(pairs.iter().filter_map(|&(_, view)| Some((reflection.name(view), saved.clone()?))))
        };
        InstanceBuilder::new("Folder").with_name(name).with_children(classes.iter().map(held))
    };
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(folder("none", Some(Content::none())))
            .with_child(folder("empty", Some(Content::from_uri(""))))
            .with_child(folder("object", Some(Content::from_referent(Ref::new()))))
            .with_child(folder("left out", None)),
    );
    let plan = Arc::new(ModelPlan::new(reflection, &dom, dom.root().children()));
    let parent = Some(engine.world().workspace);
    for folders in [plan.instantiate(&engine, parent), plan.instantiate_shared(&engine, parent)] {
        let state = engine.state.borrow();
        for (folder, empty) in folders.into_iter().zip([true, true, true, false]) {
            for (&id, (class, pairs)) in state.dom.children_of(folder).iter().zip(&classes) {
                for &(text, view) in pairs {
                    let held = state.dom.at(id).stored(text);
                    let right = if empty { matches!(held, Some(Value::String(uri)) if uri.is_empty()) } else { held.is_none() };
                    assert!(right && state.dom.at(id).stored(view).is_none(), "{class}.{}: {held:?}", reflection.name(text));
                }
            }
        }
    }
    let lines = test_script::run_script(
        &lua,
        &engine,
        r#"
        for _, Folder in workspace:GetChildren() do
            if Folder:IsA("Folder") then
                task.spawn(function()
                    game:GetService("ContentProvider"):PreloadAsync({ Folder }, function(Id) print(Folder.Name, Id) end)
                    print(Folder.Name, "returned")
                end)
            end
        end
        "#,
        1.0,
    );
    let returned = ["print: none returned", "print: empty returned", "print: object returned"];
    assert_eq!(lines, returned.repeat(2), "a server never ends the default pictures of what is left out");
}

/// A URI goes before an empty Content, whether the string holds it or the other of a Decal's two Contents of one string, and whether the
/// empty one is none or an empty URI. Neither view is stored beside the string.
#[test]
fn a_files_uri_goes_before_an_empty_content() {
    use crate::value::Value;
    use rbx_dom_weak::{InstanceBuilder, types::{Content, ContentId}};

    let uri = "rbxassetid://1";
    let mut root = InstanceBuilder::new("DataModel");
    for empty in [Content::none(), Content::from_uri("")] {
        let held = |class: &str, name: &str, value: Variant, view: &str| {
            InstanceBuilder::new(class).with_property(name, value).with_property(view, empty.clone())
        };
        root = root
            .with_child(held("ParticleEmitter", "Texture", ContentId::from(uri).into(), "TextureContent"))
            .with_child(held("Decal", "TextureContent", Content::from_uri(uri).into(), "ColorMapContent"))
            .with_child(held("Decal", "ColorMapContent", Content::from_uri(uri).into(), "TextureContent"));
    }
    let dom = WeakDom::new(root);
    let engine = Engine::new(crate::Options::default()).unwrap();
    let plan = Arc::new(ModelPlan::new(&engine.reflection, &dom, dom.root().children()));
    let [texture, views @ ..] = ["Texture", "TextureContent", "ColorMapContent"].map(|name| engine.reflection.name_id(name).unwrap());
    for ids in [plan.instantiate(&engine, None), plan.instantiate_shared(&engine, None)] {
        assert_eq!(ids.len(), 6);
        for (at, id) in ids.into_iter().enumerate() {
            let state = engine.state.borrow();
            let stored = |name| state.dom.at(id).stored(name);
            assert!(matches!(stored(texture), Some(Value::String(held)) if held.as_bytes() == uri.as_bytes()), "{at}: {:?}", stored(texture));
            assert!(views.iter().all(|&view| stored(view).is_none()), "{at}: {:?}", views.map(stored));
        }
    }
}
