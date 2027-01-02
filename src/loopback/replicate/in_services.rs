//! The `loopback::replicate` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::dom::cframe_bits_eq;

/// A copy's property that holds an instance, as the copy is made: the client's copy of the server's `target`, or nil until that
/// arrives ([`Unresolved`])
#[doc(hidden)]
pub fn store_ref(state: &mut State, holder: InstanceId, name: NameId, target: InstanceId, copy: Option<InstanceId>) {
    state.dom.at_mut(holder).store(name, copy.map_or(Value::Nil, Value::Instance));
    if copy.is_none() {
        state.unresolved.note(holder, name, target);
    }
}

/// The properties that waited for the copies just made (`arrived`: the server's instance, its copy) take them ([`Unresolved`])
#[doc(hidden)]
pub fn resolve(client: &Engine, arrived: impl Iterator<Item = (InstanceId, InstanceId)>) {
    if client.state.borrow().unresolved.waiting.is_empty() {
        return;
    }
    let hooks = client.hooks.borrow();
    let mut state = client.state.borrow_mut();
    for (target, copy) in arrived {
        for (holder, name) in state.unresolved.arrived(target) {
            let waits = state.dom.get(holder).is_some_and(|instance| instance.flags & flags::DESTROYED == 0) && state.dom.raw_get(holder, name).is_none_or(|value| matches!(value, Value::Nil));
            if waits {
                // (a sensor's SensedPart: Studio 0.751, tools/parity/probes/loopback/unsent_properties.luau)
                let told = if with_the_whole(&client.reflection, state.dom.at(holder).class, name).is_some() { Told::Silently } else { Told::Changed };
                write_prop(&mut state, &client.reflection, &hooks, holder, name, (Value::Instance(copy), None), told);
            }
        }
    }
}

/// Whether a server's write of property `name` of an instance of `class` goes to its clients ([`NOT_REPLICATED`], [`WITH_THE_WHOLE`]),
/// without a [`Filter`]. A part's velocities count as they do in a world ([`replicates_in_a_world`]).
pub fn property_replicates(reflection: &Reflection, class: ClassId, name: NameId) -> bool {
    if name == K::Parent as NameId {
        return false;
    }
    let property = reflection.name(name);
    !NOT_REPLICATED.iter().any(|&(owner, denied)| match owner {
        None => denied == property,
        // (no class derives from one with a `*`)
        Some(owner) if denied == "*" => *reflection.class(class).name == *owner && reflection.own_properties(class).any(|own| own.name == name),
        Some(owner) => denied == property && reflection.is_a(class, owner),
    }) && with_the_whole(reflection, class, name).is_none_or(|owner| owner == "BasePart")
}

/// Whether a server's write of `name` goes to its clients only while the instance is in a world: a part's velocities
pub fn replicates_in_a_world(reflection: &Reflection, class: ClassId, name: NameId) -> bool {
    with_the_whole(reflection, class, name) == Some("BasePart")
}

/// The class `name` is listed with in [`WITH_THE_WHOLE`], if an instance of `class` has it from there
fn with_the_whole(reflection: &Reflection, class: ClassId, name: NameId) -> Option<&'static str> {
    let property = reflection.name(name);
    WITH_THE_WHOLE.iter().find(|&&(owner, whole, _)| whole == property && reflection.is_a(class, owner)).map(|&(owner, ..)| owner)
}

/// The copy flags an instance's copy takes of it: whether it is a Studio-only placeholder, whether its Studio children were
/// made (lazy.rs), whether it is a bundle's placeholder (project::model_assets: the client's copy waits for the server to
/// import it), and whether bundles wait below it (a move of the copy into the client's world imports them first)
const COPIED_FLAGS: u16 = flags::STUDIO_ONLY | flags::MATERIALIZED | flags::BUNDLE_ROOT | flags::LAZY_ABOVE;

/// What a copy keeps of its original's place in the Studio snapshot and its lazy state: the node (none for a script's
/// instance) and [`COPIED_FLAGS`]
#[inline]
fn studio_of(instance: &crate::dispatch::dom::Instance) -> (crate::dispatch::dom::StudioNode, u16) {
    let node = if instance.flags & flags::SCRIPT_CREATED != 0 { crate::dispatch::dom::StudioNode::None } else { instance.studio_node() };
    (node, instance.flags & COPIED_FLAGS)
}

/// Notes on the client which of the copies `ids` maps the server's instances `originals` to wait for bundles the server
/// imports when the client looks (project::model_assets `waits_remotely`)
#[cfg(feature = "bundles")]
#[doc(hidden)]
pub fn mirror_waiting(server: &State, client: &mut State, ids: &super::super::bridge::Ids, originals: impl Iterator<Item = InstanceId>) {
    for original in originals {
        if let Some(copy) = ids.to_client.get(original)
            && client.dom.get(copy).is_some()
        {
            let keys = server.project.model_assets.waiting_keys(original).cloned();
            client.project.model_assets.set_remote(copy, keys);
        }
    }
}

/// An attribute's instance as the client holds it: its copy, or an InstanceHandle of none for one it lacks (measured, Studio
/// 0.748, a play session's server and client: an attribute holding an Instance or a handle of a server-only or parentless
/// instance reads as a handle of none on the client, set before the join and after;
/// tools/parity/probes/loopback/remote_instance_handles.luau)
#[doc(hidden)]
pub fn attribute_ref(copy: Option<InstanceId>) -> Value {
    copy.map_or(Value::NoInstance, Value::Instance)
}

/// Gives a copy's attribute `name`, which holds the server's instance, the client's ([`attribute_ref`]), once every copy is made
#[doc(hidden)]
pub fn set_attribute_ref(state: &mut State, copy: InstanceId, name: &Str, target: Option<InstanceId>) {
    if state.dom.at(copy).has_cold()
        && let Some(slot) = state.dom.at_mut(copy).cold_mut().attributes.own_mut().iter_mut().find(|(held, _)| held.as_bytes() == name.as_bytes())
    {
        slot.1 = attribute_ref(target);
    }
}

/// Copies an instance's name, replicated properties, attributes, tags and script source into its client copy
/// (properties and attributes holding instances are noted in `refs`, set once every copy is made)
/// (a `fresh` copy, made for it, takes them as one vector in the server's name order, as Clone gives a copy its own; a
/// paired one of the client's keeps what it has, a service's camera say; `tag` notes each of its tags: the join's
/// [`crate::dispatch::services::tag_added`], a bundle import's copy [`crate::dispatch::services::note_tag`], as the import itself notes them)
/// Whether loopback replication shares immutable server `Props::Plan` and `Attributes::Plan`
/// handles zero-copy with the client when all entries replicate bit-identically
/// (`R_ENGINE_LOOPBACK_SHARE_PLAN=0` disables).
fn loopback_share_plan_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::dispatch::env_track::cached(crate::dispatch::env_track::Key::R_ENGINE_LOOPBACK_SHARE_PLAN, &ENABLED, |v| v.map(str::trim) != Some("0"))
}

fn can_share_plan_props(
    state: &State,
    reflection: &Reflection,
    filter: &Filter,
    class: ClassId,
    id: InstanceId,
    table: &crate::dispatch::project::PlanProps,
    node: u32,
) -> bool {
    if crate::dispatch::world::sound::copy_read(state, class, id).is_some() {
        return false;
    }
    for (name, value) in table.iter(node) {
        if !filter.replicates(reflection, class, name) {
            return false;
        }
        if matches!(value, Value::Lua(_) | Value::Instance(_)) {
            return false;
        }
        if let Value::Dom(variant) = value
            && let rbx_dom_weak::types::Variant::CFrame(cframe) = &**variant
        {
            let rep = crate::dispatch::project::received::replicated_cframe(cframe, false);
            if !cframe_bits_eq(&rep, cframe)
                || crate::dispatch::lua::instance::stored_cframe(reflection, class, name, &rep).is_some_and(|stored| !cframe_bits_eq(&stored, cframe))
            {
                return false;
            }
        }
    }
    true
}

/// A MaterialVariant's maps, as its reference page lists them: each as a Content, and all but the EmissiveMask as an asset id too. Only
/// a plugin may write them, so data/reflection.json lacks them and the engine keeps a file's beside the properties.
#[doc(hidden)]
pub const VARIANT_MAPS: [&str; 9] = [
    "ColorMap", "ColorMapContent", "EmissiveMaskContent", "MetalnessMap", "MetalnessMapContent", "NormalMap", "NormalMapContent", "RoughnessMap",
    "RoughnessMapContent",
];

/// What a client's copy of a solid (a PartOperation) takes beside its properties: the values its file or the operation that made
/// it gave it that the engine does not model, its mesh, the asset that holds its mesh and the size it was made at among them. A
/// recording draws the client's copy from them; without them it drew no solid a place saves. Both sides share one block, so a
/// copy costs no mesh data. A MaterialVariant's takes its maps ([`VARIANT_MAPS`]), without which a part of the variant drew as its
/// plain colour, and nothing else its file gave it (SerializedOverrides is one rbx-dom's database marks NotReplicated). Other
/// classes' copies take none: what draws them replicates as properties.
fn unmodeled_values(reflection: &Reflection, filter: &Filter, instance: &crate::dispatch::dom::Instance) -> Option<crate::dispatch::project::Unmodeled> {
    if !instance.has_cold() {
        return None;
    }
    let held = instance.cold().unmodeled.as_ref()?;
    if filter.variant == Some(instance.class) {
        let maps: Vec<_> = held.iter_but(|name| !VARIANT_MAPS.contains(&name)).map(|(name, value)| (name.to_string(), value)).collect();
        return (!maps.is_empty()).then(|| crate::dispatch::project::Unmodeled::of(&maps));
    }
    reflection.class(instance.class).is_a(filter.solid?).then(|| held.clone())
}

#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn copy_values(
    server: &State, client: &mut State, reflection: &Reflection, filter: &Filter, from: InstanceId, to: InstanceId, fresh: bool,
    (refs, attribute_refs): RefLists<'_>, tag: fn(&mut State, InstanceId, &Str),
) {
    let source = server.dom.at(from);
    let class = source.class;
    let script = script_source(reflection, source);
    let solid = unmodeled_values(reflection, filter, source);
    let share = loopback_share_plan_enabled();
    let shared_props = if fresh && share
        && let crate::dispatch::dom::Props::Plan(table, node) = source.props()
        && can_share_plan_props(server, reflection, filter, class, from, table, *node)
    {
        Some(crate::dispatch::dom::Props::Plan(table.clone(), *node))
    } else {
        None
    };
    let props = if shared_props.is_some() {
        Vec::new()
    } else {
        let mut props: Vec<(NameId, Value)> = Vec::with_capacity(source.props().len());
        for (name, value) in source.props().iter() {
            if !filter.replicates(reflection, class, name) || filter.kept_seat(server, from, name, value) {
                continue;
            }
            if let Some(target) = value.as_instance() {
                refs.push((to, name, target));
                continue;
            }
            if let Some(value) = super::super::wire::portable_property(reflection, class, name, value) {
                props.push((name, value));
            }
        }
        crate::dispatch::world::sound::put_read(server, class, from, &mut props);
        props
    };
    let (attributes, tags) = if source.has_cold() {
        let cold = source.cold();
        let attributes: crate::dispatch::dom::Attributes = if share
            && let crate::dispatch::dom::Attributes::Plan(table, node) = &cold.attributes
            && table.attributes_portable_unchanged(*node)
        {
            crate::dispatch::dom::Attributes::Plan(table.clone(), *node)
        } else if cold.attributes.is_empty() {
            Default::default()
        } else {
            let own: crate::dispatch::dom::Attributes = cold.attributes.iter().filter_map(|(name, value)| super::super::wire::portable_attribute(value).map(|value| (name.clone(), value))).collect::<Vec<_>>().into();
            for (name, value) in own.iter() {
                if let Value::Instance(target) = value {
                    attribute_refs.push((to, name.clone(), *target));
                }
            }
            own
        };
        (attributes, cold.tags.clone())
    } else {
        (Default::default(), Default::default())
    };
    let json = source.flags & flags::JSON_MODULE;
    let (studio, studio_flags) = studio_of(source);
    let target = client.dom.at_mut(to);
    target.set_studio_node(studio);
    target.flags |= studio_flags;
    if let Some(plan_props) = shared_props {
        target.set_props(plan_props);
    } else if fresh {
        target.set_props(crate::dispatch::dom::Props::from(props));
    } else {
        for (name, value) in props {
            target.store(name, value);
        }
    }
    if !fresh || !attributes.is_empty() {
        target.set_attributes(attributes);
    }
    for tag in tags.iter() {
        if !target.cold().tags.contains(tag) {
            target.cold_mut().tags.push(tag.clone());
        }
    }
    target.flags |= json;
    if let Some(script) = script {
        target.cold_mut().script = Some(Box::new(script));
    }
    if solid.is_some() {
        target.set_unmodeled(solid);
    }
    if studio_flags & flags::BUNDLE_ROOT != 0 {
        client.dom.note_unready();
    }
    // (a paired copy's values changed in place: the spatial queries' broadphase reads it again, world/broadphase.rs)
    if !fresh {
        client.dom.note_written(to);
    }
    crate::dispatch::derived::copied_file_mesh(client, reflection, to, &[K::MeshId, K::TextureId]);
    client.dom.refresh_name(reflection, to);
    if let Some(mesh) = crate::dispatch::meshes_collision::binding(server, from) {
        crate::dispatch::meshes_collision::receive(client, to, mesh);
    }
    for name in tags.iter() {
        tag(client, to, name);
    }
}

/// What source a client copy of a script gets: a LocalScript's, a ModuleScript's and a Client-context Script's, not a server
/// Script's
fn script_source(reflection: &Reflection, instance: &crate::dispatch::dom::Instance) -> Option<crate::dispatch::dom::ScriptSource> {
    let script = instance.cold().script.as_deref()?;
    let class = &*reflection.class(instance.class).name;
    let runs_on_client = match class {
        "LocalScript" | "ModuleScript" => true,
        "Script" => {
            let client = reflection.enum_item("RunContext", "Client");
            reflection.name_id("RunContext").and_then(|name| instance.props().get(name)).and_then(Value::as_enum).is_some_and(|item| Some(item) == client)
        }
        _ => false,
    };
    runs_on_client.then(|| script.clone())
}
/// Object-valued properties and attributes whose referents are resolved once every copy exists.
#[doc(hidden)]
pub type RefLists<'a> = (&'a mut Vec<(InstanceId, NameId, InstanceId)>, &'a mut Vec<(InstanceId, Str, InstanceId)>);

/// Instance `id`'s replicated properties as a client copy takes them, in name order, as the instance stores them (the copy takes the
/// vector as it is)
#[doc(hidden)]
pub fn replicated_props(state: &State, reflection: &Reflection, filter: &Filter, id: InstanceId) -> Vec<(NameId, Value)> {
    let instance = state.dom.at(id);
    let class = instance.class;
    let mut props: Vec<(NameId, Value)> = Vec::with_capacity(instance.props().len());
    for (name, value) in instance.props().iter() {
        if filter.replicates(reflection, class, name)
            && !filter.kept_seat(state, id, name, value)
            && let Some(value) = super::super::wire::portable_property(reflection, class, name, value)
        {
            props.push((name, value));
        }
    }
    crate::dispatch::world::sound::put_read(state, class, id, &mut props);
    props
}

/// Instance `id` as a client copy is made of it (`parent`: its parent's index among the nodes made with it)
#[doc(hidden)]
pub fn node_of(state: &State, reflection: &Reflection, filter: &Filter, id: InstanceId, parent: Option<u32>) -> Node {
    let instance = state.dom.at(id);
    let class = instance.class;
    let share = loopback_share_plan_enabled();
    let plan_props = if share
        && let crate::dispatch::dom::Props::Plan(table, node) = instance.props()
        && can_share_plan_props(state, reflection, filter, class, id, table, *node)
    {
        Some((table.clone(), *node))
    } else {
        None
    };
    let props = if plan_props.is_some() { Vec::new() } else { replicated_props(state, reflection, filter, id) };
    let (attributes, plan_attributes, tags) = if instance.has_cold() {
        let cold = instance.cold();
        let (attributes, plan_attributes) = if share
            && let crate::dispatch::dom::Attributes::Plan(table, node) = &cold.attributes
            && table.attributes_portable_unchanged(*node)
        {
            (Vec::new(), Some((table.clone(), *node)))
        } else if cold.attributes.is_empty() {
            (Vec::new(), None)
        } else {
            let own = cold.attributes.iter().filter_map(|(name, value)| super::super::wire::portable_attribute(value).map(|value| (name.clone(), value))).collect();
            (own, None)
        };
        let tags = if cold.tags.is_empty() { Vec::new() } else { cold.tags.iter().cloned().collect() };
        (attributes, plan_attributes, tags)
    } else {
        (Vec::new(), None, Vec::new())
    };
    let (studio, studio_flags) = studio_of(instance);
    Node {
        id,
        class,
        parent,
        props,
        plan_props,
        attributes,
        plan_attributes,
        tags,
        source: script_source(reflection, instance),
        mesh: crate::dispatch::meshes_collision::binding(state, id),
        solid: unmodeled_values(reflection, filter, instance),
        json: instance.flags & flags::JSON_MODULE != 0,
        studio,
        studio_flags,
        waits: waiting_keys(state, id),
    }
}

/// The keys of the bundles that wait at the server's `id` (none without bundles)
fn waiting_keys(state: &State, id: InstanceId) -> Vec<String> {
    #[cfg(feature = "bundles")]
    return state.project.model_assets.waiting_keys(id).cloned().unwrap_or_default();
    #[cfg(not(feature = "bundles"))]
    {
        let _ = (state, id);
        Vec::new()
    }
}

/// What an import made below `original` (the subtrees `made`) as it is now, for a client copy of `original` still on its way
/// ([`Deferred`]): `original` itself, the subtrees in GetDescendants' order, their WorldModels' groups, what it took out
#[doc(hidden)]
pub fn snapshot_import(server: &Engine, filter: &Filter, original: InstanceId, made: &[InstanceId], removed: Vec<InstanceId>) -> super::super::bridge::Deferred {
    let reflection = &server.reflection;
    let (root, nodes) = {
        let state = server.state.borrow();
        let root = node_of(&state, reflection, filter, original, None);
        let mut nodes: Vec<Node> = Vec::new();
        let mut stack: Vec<(InstanceId, Option<u32>)> = made.iter().rev().map(|&made| (made, None)).collect();
        while let Some((id, parent)) = stack.pop() {
            if state.dom.get(id).is_none() || filter.withheld.holds(&state, reflection, id) {
                continue;
            }
            let index = nodes.len() as u32;
            nodes.push(node_of(&state, reflection, filter, id, parent));
            stack.extend(state.dom.at(id).children.iter().rev().map(|&child| (child, Some(index))));
        }
        (root, nodes)
    };
    let groups = crate::dispatch::services::physics::sent_models(server, nodes.iter().map(|node| node.id));
    super::super::bridge::Deferred { root, nodes, groups, removed }
}

/// A client copy that arrived in a tree takes what a bundle import made below its server instance while the tree was on its
/// way, as it was at the import ([`Deferred`]), before the tree enters: what the import took out leaves the copy, a copy that
/// stood for the bundle's root takes its class and values, and the import's instances are made below it. Returns how many.
#[doc(hidden)]
pub fn take_deferred(client: &Engine, bridge: &Bridge, copy: InstanceId, deferred: super::super::bridge::Deferred) -> u64 {
    let super::super::bridge::Deferred { mut root, mut nodes, groups, removed } = deferred;
    let reflection = &client.reflection;
    let mut refs: Vec<(InstanceId, NameId, InstanceId)> = Vec::new();
    let mut attribute_refs: Vec<(InstanceId, Str, InstanceId)> = Vec::new();
    let mut made: Vec<InstanceId> = Vec::with_capacity(nodes.len());
    {
        let mut state = client.state.borrow_mut();
        let mut ids = bridge.ids.borrow_mut();
        // (with no event, as on the server: copy_import)
        for &child in &removed {
            if let Some(child) = ids.to_client.get(child)
                && state.dom.get(child).is_some_and(|instance| instance.parent == Some(copy))
            {
                state.dom.detach(child);
            }
        }
        let placeholder = state.dom.at(copy).has(flags::BUNDLE_ROOT);
        if placeholder {
            state.dom.set_class(reflection, copy, root.class);
            let kept = root.studio_flags;
            fill_copy(&mut state, reflection, copy, &mut root, (&mut refs, &mut attribute_refs));
            state.dom.at_mut(copy).flags &= !((flags::STUDIO_ONLY | flags::BUNDLE_ROOT) & !kept);
            state.dom.refresh_name(reflection, copy);
            state.dom.note_written(copy);
        }
        for node in nodes.iter_mut() {
            let made_copy = core::create(&mut state, reflection, node.class);
            fill_copy(&mut state, reflection, made_copy, node, (&mut refs, &mut attribute_refs));
            state.dom.refresh_name(reflection, made_copy);
            state.dom.attach(made_copy, node.parent.map_or(copy, |index| made[index as usize]));
            ids.pair(node.id, made_copy);
            made.push(made_copy);
        }
        // (a tag's signal says nothing of an import, whether the copy is in the DataModel already or enters with its tree)
        for (node, &made_copy) in nodes.iter().zip(&made) {
            for tag in &node.tags {
                crate::dispatch::services::note_tag(&mut state, made_copy, tag);
            }
        }
        if placeholder {
            for tag in &root.tags {
                crate::dispatch::services::note_tag(&mut state, copy, tag);
            }
        }
        for (holder, name, target) in refs {
            store_ref(&mut state, holder, name, target, ids.to_client.get(target));
        }
        for (holder, name, target) in attribute_refs {
            set_attribute_ref(&mut state, holder, &name, ids.to_client.get(target));
        }
        for &made_copy in &made {
            crate::dispatch::world::joints::made_in_place(&mut state, reflection, made_copy);
        }
        if placeholder {
            crate::dispatch::world::joints::made_in_place(&mut state, reflection, copy);
        }
        #[cfg(feature = "bundles")]
        state.project.model_assets.set_remote(copy, Some(std::mem::take(&mut root.waits)));
    }
    for (index, snapshot) in groups {
        if let Some(&made_copy) = made.get(index as usize) {
            crate::dispatch::services::physics::apply_model_snapshot(client, made_copy, snapshot);
        }
    }
    resolve(client, nodes.iter().map(|node| node.id).zip(made.iter().copied()));
    let count = made.len() as u64;
    bridge.stats.borrow_mut().created += count;
    count
}

/// What a bundle import made at the server's instance `id`, as it was at the import (a pair that steps ahead: [`Msg::Import`], or
/// at once when the client's look made it, lazy.rs): the client's copy of `id` takes it as a copy on its way would
/// ([`take_deferred`]), but in the DataModel. A destroyed copy a script holds takes the root alone, as the game's destroyed
/// instance holds it; a copy gone takes nothing.
#[doc(hidden)]
pub fn take_import(client: &Engine, endpoint: &Endpoint, id: InstanceId, mut import: super::super::bridge::Deferred) {
    let Some(copy) = super::super::lazy::to_client(client, endpoint, id) else { return };
    let destroyed = match client.state.borrow().dom.get(copy) {
        None => return,
        Some(instance) => instance.flags & flags::DESTROYED != 0,
    };
    if destroyed {
        import.nodes.clear();
        import.groups.clear();
        import.removed.clear();
    }
    take_deferred(client, &endpoint.bridge, copy, import);
    // (made in place: the client's style pass takes what is below the copy whole, as copy_import's)
    crate::dispatch::styles::attached(&mut client.state.borrow_mut(), copy);
}

/// A client copy takes a node's values (instance values noted in `refs`, set once every copy is made): its properties as one
/// vector in the server's name order, its attributes, tags, source and flags
#[doc(hidden)]
pub fn fill_copy(state: &mut State, reflection: &Reflection, copy: InstanceId, node: &mut Node, (refs, attribute_refs): RefLists<'_>) {
    if let Some(mesh) = node.mesh.take() { crate::dispatch::meshes_collision::receive(state, copy, mesh); }
    let next_props = if let Some((table, idx)) = node.plan_props.take() {
        crate::dispatch::dom::Props::Plan(table, idx)
    } else {
        let mut props = std::mem::take(&mut node.props);
        props.retain(|(name, value)| match value.as_instance() {
            Some(instance) => {
                refs.push((copy, *name, instance));
                false
            }
            None => true,
        });
        crate::dispatch::dom::Props::from(props)
    };
    let plan_attrs = node.plan_attributes.take();
    if plan_attrs.is_none() {
        for (name, value) in node.attributes.iter() {
            if let Value::Instance(instance) = value {
                attribute_refs.push((copy, name.clone(), *instance));
            }
        }
    }
    let target = state.dom.at_mut(copy);
    target.set_props(next_props);
    if let Some((table, idx)) = plan_attrs {
        target.set_attributes(crate::dispatch::dom::Attributes::Plan(table, idx));
    } else if !node.attributes.is_empty() {
        target.set_attributes(std::mem::take(&mut node.attributes).into());
    }
    if !node.tags.is_empty() {
        target.set_tags(node.tags.clone().into());
    }
    if node.json {
        target.flags |= flags::JSON_MODULE;
    }
    if let Some(source) = &node.source {
        target.cold_mut().script = Some(Box::new(source.clone()));
    }
    if node.solid.is_some() {
        target.set_unmodeled(node.solid.clone());
    }
    target.set_studio_node(node.studio);
    target.flags |= node.studio_flags;
    crate::dispatch::derived::copied_file_mesh(state, reflection, copy, &[K::MeshId, K::TextureId]);
    if node.studio_flags & flags::BUNDLE_ROOT != 0 {
        state.dom.note_unready();
    }
}

/// Makes the levels a lazy import left for later in the subtrees `made` (what an import made): they would be made without the
/// engine's hooks, so nothing would send them; a client's copy and a tree take them whole
#[doc(hidden)]
pub fn make_whole(server: &Engine, made: &[InstanceId]) {
    let mut state = server.state.borrow_mut();
    let mut stack: Vec<InstanceId> = made.to_vec();
    while let Some(node) = stack.pop() {
        if state.dom.get(node).is_none() {
            continue;
        }
        if state.dom.at(node).has(flags::LAZY_PENDING) {
            crate::dispatch::project::materialize_lazy(&mut state, &server.reflection, node);
        }
        state.dom.at(node).children.copy_to(&mut stack);
    }
}

/// Marks the subtrees `made` (what an import made below an instance the client has a copy of, or will have) [`flags::SENT`],
/// and [`flags::STALE`] too when that instance is out of the containers: its client copy holds them
#[doc(hidden)]
pub fn mark_sent(state: &mut State, reflection: &Reflection, filter: &Filter, original: InstanceId, made: &[InstanceId]) {
    let stale = state.dom.at(original).flags & flags::STALE;
    flag_sent(state, reflection, &filter.withheld, made.to_vec(), flags::SENT | stale);
}

/// Sets `given` (flags::SENT, and what goes with it) on the subtrees of `stack`, but for what is withheld in them
#[doc(hidden)]
pub fn flag_sent(state: &mut State, reflection: &Reflection, withheld: &Withheld, mut stack: Vec<InstanceId>, given: u16) {
    while let Some(node) = stack.pop() {
        if state.dom.get(node).is_none() || withheld.holds(state, reflection, node) {
            continue;
        }
        state.dom.at_mut(node).flags |= given;
        state.dom.at(node).children.copy_to(&mut stack);
    }
}

/// A bundle import on the server at `original`, which the client holds `copy` of (lazy.rs `bundle_imported`; `made`: the
/// children the import made there, `removed`: those it took out): the copy takes what the import made at once, as the join
/// copies, with no event. The bundles were the place's from the join on, made when first looked at, as a plain run makes
/// them; so the client gets the instances as they were made, whichever side looked first and in whichever frame (a server's
/// write after it reaches the client as any other). Only what the import made is copied: a child a script parented there
/// meanwhile arrives as the server's changes do. What the import made is made whole on the server first ([`make_whole`]) and
/// replicates from now on as the join's copy does. A copy that stood for the bundle's root (its placeholder) becomes that root
/// in place, as the server's did: its class, values and flags. The children the import took out (the Studio-only placeholders
/// a bundle's members replace) leave the copy first, with no event as the server's install takes them out, so both lists keep
/// one order. Returns how many instances the client made.
#[doc(hidden)]
pub fn copy_import(server: &Engine, client: &Engine, bridge: &Bridge, original: InstanceId, copy: InstanceId, made: &[InstanceId], removed: &[InstanceId]) -> u64 {
    let Some(filter) = bridge.filter.borrow().clone() else { return 0 };
    // the client's copies of what the import took out, out of the copy
    let gone: Vec<InstanceId> = {
        let client_state = client.state.borrow();
        let ids = bridge.ids.borrow();
        removed.iter().filter_map(|&child| ids.to_client.get(child)).filter(|&child| client_state.dom.get(child).is_some_and(|instance| instance.parent == Some(copy))).collect()
    };
    // (with no event, as the server's install takes them out: never in a script's view)
    if !gone.is_empty() {
        let mut state = client.state.borrow_mut();
        for child in gone {
            state.dom.detach(child);
        }
    }
    make_whole(server, made);
    let reflection = &client.reflection;
    let mut copied: Vec<(InstanceId, InstanceId)> = Vec::new();
    {
        let mut server_state = server.state.borrow_mut();
        let mut client_state = client.state.borrow_mut();
        let mut ids = bridge.ids.borrow_mut();
        let mut refs: Vec<(InstanceId, NameId, InstanceId)> = Vec::new();
        let mut attribute_refs: Vec<(InstanceId, Str, InstanceId)> = Vec::new();
        // a placeholder becomes the bundle's root in place: the class, values and flags the server's took
        let placeholder = client_state.dom.at(copy).has(flags::BUNDLE_ROOT);
        if placeholder {
            client_state.dom.set_class(reflection, copy, server_state.dom.at(original).class);
            copy_values(&server_state, &mut client_state, reflection, &filter, original, copy, true, (&mut refs, &mut attribute_refs), crate::dispatch::services::note_tag);
            let (_, kept) = studio_of(server_state.dom.at(original));
            client_state.dom.at_mut(copy).flags &= !((flags::STUDIO_ONLY | flags::BUNDLE_ROOT) & !kept);
            client_state.dom.note_written(copy);
        }
        // what the import made the client lacks, each with what is below it, after the copy's own children, in the server's
        // order (each list in its order: a node's children are pushed last first)
        let lacks = |ids: &super::super::bridge::Ids, client_state: &State, node: InstanceId| ids.to_client.get(node).is_none_or(|copy| client_state.dom.get(copy).is_none());
        let mut stack: Vec<(InstanceId, InstanceId)> = Vec::new();
        stack.extend(made.iter().rev().filter(|&&root| server_state.dom.get(root).is_some_and(|instance| instance.parent == Some(original)) && lacks(&ids, &client_state, root)).map(|&root| (root, copy)));
        while let Some((node, parent)) = stack.pop() {
            if filter.withheld.holds(&server_state, reflection, node) {
                continue;
            }
            let class = server_state.dom.at(node).class;
            let made_copy = core::create(&mut client_state, reflection, class);
            client_state.dom.attach(made_copy, parent);
            ids.pair(node, made_copy);
            copy_values(&server_state, &mut client_state, reflection, &filter, node, made_copy, true, (&mut refs, &mut attribute_refs), crate::dispatch::services::note_tag);
            copied.push((node, made_copy));
            stack.extend(server_state.dom.at(node).children.iter().rev().map(|&child| (child, made_copy)));
        }
        mark_sent(&mut server_state, reflection, &filter, original, made);
        // instance values, every copy made: the client's copy, or nil for one it lacks
        for (holder, name, target) in refs {
            store_ref(&mut client_state, holder, name, target, ids.to_client.get(target));
        }
        for (holder, name, target) in attribute_refs {
            set_attribute_ref(&mut client_state, holder, &name, ids.to_client.get(target));
        }
        // (made in place, as the import made the server's: their joints are indexed as theirs are)
        for &(_, made_copy) in &copied {
            crate::dispatch::world::joints::made_in_place(&mut client_state, reflection, made_copy);
        }
        if placeholder {
            crate::dispatch::world::joints::made_in_place(&mut client_state, reflection, copy);
        }
        // (what still waits at it: loose bundles a look inside imports)
        #[cfg(feature = "bundles")]
        mirror_waiting(&server_state, &mut client_state, &ids, std::iter::once(original));
    }
    // the own collision groups of the WorldModels among them
    for (index, snapshot) in crate::dispatch::services::physics::sent_models(server, copied.iter().map(|&(node, _)| node)) {
        if let Some(&(_, made_copy)) = copied.get(index as usize) {
            crate::dispatch::services::physics::apply_model_snapshot(client, made_copy, snapshot);
        }
    }
    // (made in place: the client's style pass takes what is below the copy whole)
    crate::dispatch::styles::attached(&mut client.state.borrow_mut(), copy);
    resolve(client, copied.iter().copied());
    let count = copied.len() as u64;
    bridge.stats.borrow_mut().created += count;
    count
}

/// Applies one property write with `state` and `hooks` already held (the value, and what it names that the client lacks: [`received`])
#[inline]
#[doc(hidden)]
pub fn write_prop(state: &mut State, reflection: &Reflection, hooks: &crate::dispatch::Hooks, copy: InstanceId, name: NameId, (value, lacks): (Value, Option<InstanceId>), told: Told) {
    match lacks {
        Some(target) => state.unresolved.note(copy, name, target),
        None => state.unresolved.written(copy, name),
    }
    let moved = told == Told::Moved;
    if told == Told::Back {
        state.ownership.unheard.remove(&copy);
        // (a NaN that is there already is no change)
        if state.dom.number(copy, name).is_some_and(f64::is_nan) && matches!(value, Value::Number(value) if value.is_nan()) { return }
    }
    // (what came back has the server's inputs, whatever is still on its way there: the answer to that sets them again, `drove`)
    if told != Told::Back && state.ownership.outdated_input(copy, name) || crate::dispatch::world::ownership::keeps_own_motion(state, reflection, copy, name, &value, moved) {
        return;
    }
    let Some(value) = crate::dispatch::world::ownership::buffer_write(state, reflection, copy, name, value, moved) else { return };
    if (name == state.sounds.time_position_name || name == state.sounds.playing_name) && state.dom.at(copy).class == state.sounds.sound_class {
        if name == state.sounds.playing_name {
            crate::dispatch::world::sound::replicated_playing(&mut state.sounds, copy, matches!(value, Value::Bool(true)));
        } else {
            crate::dispatch::world::sound::replicated_seek(state, reflection, copy, &value);
        }
    }
    state.ownership.writing_replica_property = true;
    if matches!(told, Told::Silently | Told::Moved) {
        // (a model's stored pivot, which its server's PivotTo or ScaleTo wrote with no Changed of its own: its client hears WorldPivot,
        // as an unmodified Studio 0.751 play test's client does: recording parity-loopback/replicated_model_moves)
        if core::raw_set_unsignalled(state, reflection, hooks, copy, name, value) {
            if reflection.name(name) == "WorldPivotData"
                && let Some(pivot) = reflection.name_id("WorldPivot")
            {
                core::fire_computed_changed(state, reflection, copy, pivot);
            }
            crate::dispatch::world::joints::told_quietly(state, reflection, hooks, copy, name);
        }
    } else if crate::dispatch::services::players::is_character(state, copy, name) {
        crate::dispatch::services::players::set_character(state, reflection, hooks, copy, value, false, crate::dispatch::services::players::Spawn::No);
    } else {
        core::raw_set(state, reflection, hooks, copy, name, value);
    }
    state.ownership.writing_replica_property = false;
}
