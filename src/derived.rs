//! Derived properties (port of `runtime/engine/derived.luau` and instance.luau Derive): views of
//! another stored property with Studio's conversions and change-event behaviour. Font -> FontFace,
//! FontSize -> TextSize, TextWrap -> TextWrapped, TextColor / BackgroundColor / BorderColor ->
//! *Color3, Transparency -> BackgroundTransparency (and TextTransparency on text objects),
//! IgnoreGuiInset -> ScreenInsets, Localize -> AutoLocalize, *Content -> string asset ids.
//!
//! A view's getter reads the source and converts; its setter coerces, converts back and stores the
//! source (through RawSet, so the source's own events fire). Measured: a view's change events fire
//! only when its value changes, some before and some after the source's events, some views
//! (Transparency, TextWrap, Localize) fire none, and a GUI object's brick colours and FontSize fire at
//! every change of their source, also one that leaves what they read.

use std::{cell::RefCell, rc::Rc};

use rbx_dom_weak::types::{self as dom, Variant};
use rustc_hash::FxHashMap;

use super::{ClassId, Hooks, InstanceId, NameId, Reflection, State, instance as core, reflection::K, value::Value};

#[doc(hidden)]
pub use r_engine_base::derived::in_base;
pub(crate) use in_base::{MATERIAL_PHYSICAL_PROPERTIES, VariantNames, material_variant_physics};
pub use in_base::{AttachmentEvents, Companions, ReadFn, ViewEvents};
pub type WriteFn = Rc<dyn Fn(&mut State, &Reflection, &Hooks, InstanceId, Value)>;

pub struct DerivedView {
    pub name: NameId,
    pub source: NameId,
    pub events: ViewEvents,
    pub read: ReadFn,
    pub write: WriteFn,
}

impl DerivedView {
    /// What it reads on a new instance of `class`
    pub fn default(&self, state: &State, class: ClassId) -> Value {
        (self.read)(state.dom.defaults.get(class, self.source))
    }
}

/// The views one source change must consider, shared ([`DerivedViews::views_for`])
#[doc(hidden)]
pub type ViewList = Rc<[Rc<DerivedView>]>;

/// Views by the class that declares them, and a per-(class, source) cache of the views an
/// instance's source change must consider (DerivedFor).
pub struct DerivedViews {
    #[doc(hidden)]
    pub accessories: Option<Rc<AccessoryFields>>,
    #[doc(hidden)]
    pub by_class: FxHashMap<(ClassId, NameId), Vec<Rc<DerivedView>>>,
    /// The same views by the class that declares them and their own name ([`DerivedViews::named`])
    #[doc(hidden)]
    pub by_name: FxHashMap<(ClassId, NameId), Rc<DerivedView>>,
    /// What a new instance reads under a name the engine computes and scripts can write, by the class that declares it (an
    /// Attachment's World names, a Camera's DiagonalFieldOfView and MaxAxisFieldOfView), or keeps beside another that a write of it
    /// sets too (a CharacterMesh's MeshId and MeshContent): IsPropertyModified compares with it, and ResetPropertyToDefault writes it
    /// ([`DerivedViews::computed_default`])
    #[doc(hidden)]
    pub computed: FxHashMap<(ClassId, NameId), Value>,
    #[doc(hidden)]
    pub cache: RefCell<FxHashMap<(ClassId, NameId), ViewList>>,
    /// Flat NameId filter: true only for the ~35 property names that are a derived source on any class.
    #[doc(hidden)]
    pub has_source: Vec<bool>,
    /// Stored names scripts can't reach and the names their events are fired as: Model's WorldPivotData (WorldPivot) and TrussPart's
    /// style (Style)
    pub renamed: Vec<(NameId, NameId)>,
    /// Shared empty slice returned without RefCell/hash lookup when `!has_source[source]`.
    #[doc(hidden)]
    pub empty: Rc<[Rc<DerivedView>]>,
    /// BasePart, and the events a part fires beside a change of each source ([`Companions`])
    #[doc(hidden)]
    pub part: Option<ClassId>,
    #[doc(hidden)]
    pub part_companions: FxHashMap<NameId, Rc<Companions>>,
    /// Flat NameId filter for the 7 BasePart companion sources.
    #[doc(hidden)]
    pub has_companion: Vec<bool>,
    /// An Attachment's CFrame change events ([`AttachmentEvents`])
    #[doc(hidden)]
    pub attachment: Option<Rc<AttachmentEvents>>,
    #[doc(hidden)]
    pub description: Option<Rc<DescriptionParts>>,
}

impl Default for DerivedViews {
    fn default() -> Self {
        DerivedViews {
            accessories: None,
            by_class: FxHashMap::default(),
            by_name: FxHashMap::default(),
            computed: FxHashMap::default(),
            renamed: Vec::new(),
            cache: RefCell::new(FxHashMap::default()),
            has_source: Vec::new(),
            empty: Rc::from([]),
            part: None,
            part_companions: FxHashMap::default(),
            has_companion: Vec::new(),
            attachment: None,
            description: None,
        }
    }
}

/// What `map` has of `name` for `class` or the nearest class above it
fn declared<'a, T>(map: &'a FxHashMap<(ClassId, NameId), T>, reflection: &Reflection, class: ClassId, name: NameId) -> Option<&'a T> {
    let mut current = Some(class);
    while let Some(id) = current {
        if let Some(found) = map.get(&(id, name)) {
            return Some(found);
        }
        current = reflection.class(id).superclass;
    }
    None
}

impl DerivedViews {
    #[doc(hidden)]
    pub fn add(&mut self, class: ClassId, view: DerivedView) {
        let source = view.source as usize;
        if self.has_source.len() <= source {
            self.has_source.resize(source + 1, false);
        }
        self.has_source[source] = true;
        let view = Rc::new(view);
        self.by_name.insert((class, view.name), view.clone());
        self.by_class.entry((class, view.source)).or_default().push(view);
        self.cache.borrow_mut().clear();
    }

    /// The view property `name` of `class` is (its own class's first), if it is one
    pub fn named(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<Rc<DerivedView>> {
        declared(&self.by_name, reflection, class, name).cloned()
    }

    /// What a new `class` reads under `name`, where the engine computes it ([`DerivedViews::computed`])
    pub fn computed_default(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<Value> {
        declared(&self.computed, reflection, class, name).cloned()
    }

    /// Whether `source` is a derived-view source on any class (flat lookup, no `Rc` clone)
    #[inline]
    pub fn has_source(&self, source: NameId) -> bool {
        self.has_source.get(source as usize).copied().unwrap_or(false)
    }

    /// Whether `source` is a BasePart companion source (flat lookup)
    #[inline]
    pub fn has_companion(&self, source: NameId) -> bool {
        self.has_companion.get(source as usize).copied().unwrap_or(false)
    }

    /// DerivedFor: the views of `source` on `class` and its superclasses (own class first).
    #[inline]
    pub fn views_for(&self, reflection: &Reflection, class: ClassId, source: NameId) -> Rc<[Rc<DerivedView>]> {
        if !self.has_source(source) {
            return self.empty.clone();
        }
        self.views_for_slow(reflection, class, source)
    }

    #[inline(never)]
    fn views_for_slow(&self, reflection: &Reflection, class: ClassId, source: NameId) -> Rc<[Rc<DerivedView>]> {
        if let Some(found) = self.cache.borrow().get(&(class, source)) {
            return found.clone();
        }
        let mut found = Vec::new();
        let mut current = Some(class);
        while let Some(id) = current {
            if let Some(views) = self.by_class.get(&(id, source)) {
                found.extend(views.iter().cloned());
            }
            current = reflection.class(id).superclass;
        }
        let found: Rc<[Rc<DerivedView>]> = if found.is_empty() { self.empty.clone() } else { found.into() };
        self.cache.borrow_mut().insert((class, source), found.clone());
        found
    }

    pub fn is_empty(&self) -> bool {
        self.by_class.is_empty()
    }

    /// The events an instance of `class` fires beside a change of `source`, if it is a part with some.
    #[inline]
    pub fn companions_for(&self, reflection: &Reflection, class: ClassId, source: NameId) -> Option<Rc<Companions>> {
        if !self.has_companion.get(source as usize).copied().unwrap_or(false)
            || !self.part.is_some_and(|part| reflection.class(class).is_a(part))
        {
            return None;
        }
        self.part_companions.get(&source).cloned()
    }

    /// An Attachment's CFrame events, when `source` is its CFrame ([`AttachmentEvents`]).
    #[inline]
    pub fn attachment_events(&self, reflection: &Reflection, class: ClassId, source: NameId) -> Option<&AttachmentEvents> {
        self.attachment.as_deref().filter(|events| events.cframe == source && reflection.class(class).is_a(events.class))
    }

    #[doc(hidden)]
    pub fn add_attachment_events(&mut self, reflection: &Reflection) {
        let id = |name: &str| reflection.name_id(name);
        let names = |list: &[&str]| list.iter().filter_map(|name| id(name)).collect::<Vec<_>>();
        let (Some(class), Some(cframe), Some(world_cframe)) = (reflection.class_id("Attachment"), id("CFrame"), id("WorldCFrame")) else { return };
        self.attachment = Some(Rc::new(AttachmentEvents {
            class,
            cframe,
            rotation: names(&["Axis", "WorldAxis", "SecondaryAxis", "WorldSecondaryAxis", "Orientation", "WorldOrientation"]),
            axis: names(&["Axis", "WorldAxis"]),
            secondary: names(&["SecondaryAxis", "WorldSecondaryAxis"]),
            position: names(&["Position", "WorldPosition"]),
            world_cframe,
        }));
    }

    #[doc(hidden)]
    pub fn add_part_companions(&mut self, reflection: &Reflection) {
        let id = |name: &str| reflection.name_id(name);
        let names = |list: &[&str]| list.iter().filter_map(|name| id(name)).collect::<Vec<_>>();
        self.part = reflection.class_id("BasePart");
        for (source, before, after) in [
            ("CFrame", &[][..], &["Position", "AssemblyCenterOfMass", "Orientation", "Rotation"][..]),
            ("Size", &[], &["AssemblyMass", "Mass"]),
            ("Color", &["BrickColor"], &[]),
            ("Material", &[], &["CurrentPhysicalProperties"]),
            ("CustomPhysicalProperties", &["CurrentPhysicalProperties"], &["AssemblyMass", "AssemblyCenterOfMass"]),
            ("Massless", &[], &["AssemblyMass"]),
            ("Anchored", &[], &["AssemblyMass", "AssemblyCenterOfMass"]),
        ] {
            if let Some(source) = id(source) {
                let idx = source as usize;
                if self.has_companion.len() <= idx {
                    self.has_companion.resize(idx + 1, false);
                }
                self.has_companion[idx] = true;
                self.part_companions.insert(source, Rc::new(Companions { before: names(before), after: names(after) }));
            }
        }
    }
}

/// What a SpecialMesh's MeshType becomes when it is given a MeshId or a TextureId: FileMesh, whatever shape it had (measured, Studio
/// 0.751: tools/parity/probes/studio_special_mesh_type.luau). A write that changes MeshId, MeshContent, TextureId or TextureContent, to
/// empty too, sets it before the id's own events; a MeshType written later stays, until the next id. None for another class or property.
#[doc(hidden)]
pub fn file_mesh(reflection: &Reflection, class: ClassId, name: NameId) -> Option<Value> {
    if (name != K::MeshId as NameId && name != K::TextureId as NameId) || &*reflection.class(class).name != "SpecialMesh" {
        return None;
    }
    reflection.enum_item("MeshType", "FileMesh").map(Value::EnumItem)
}

/// Makes a copy that has its original's values a FileMesh when it is a SpecialMesh with one of `ids` that isn't empty, as it takes them
/// after its MeshType, with no event: both ids for a Clone and for a client's copy of the server's (which ends as a FileMesh where the
/// server's keeps the shape it was given last: tools/parity/probes/loopback/special_mesh_type.luau). A file's properties come in the
/// order of their names, MeshId, MeshType, TextureId, so there only the TextureId does it.
#[doc(hidden)]
pub fn copied_file_mesh(state: &mut State, reflection: &Reflection, copy: InstanceId, ids: &[K]) {
    let instance = state.dom.at(copy);
    if &*reflection.class(instance.class).name != "SpecialMesh" {
        return;
    }
    let Some(&id) = ids.iter().find(|&&id| instance.props().get(id as NameId).and_then(Value::as_str).is_some_and(|id| !id.is_empty())) else { return };
    let Some(shape) = file_mesh(reflection, instance.class, id as NameId) else { return };
    // (writing an equal value stores nothing, but gives a copy that shares its properties with a plan a table of its own)
    if instance.props().get(K::MeshType as NameId).is_none_or(|held| !held.same(&shape)) {
        core::raw_set_silent(state, reflection, copy, K::MeshType as NameId, shape);
    }
}

/// The CustomPhysicalProperties a part takes from its MaterialVariant: the variant is the one GetMaterialVariant finds (of
/// the part's MaterialVariant name and its Material as BaseMaterial, anywhere under MaterialService), and it counts only
/// when its CustomPhysicalProperties is set with explicit values. A part's own CustomPhysicalProperties comes first (the
/// reference pages of MaterialVariant.CustomPhysicalProperties and BasePart.CurrentPhysicalProperties). Pending a new
/// recording of tools/parity/probes/studio_material_variant_physics.luau: CurrentPhysicalProperties follows an edit to the
/// variant at once. Of two matching variants the one made last counts ([`counting_variant`]). Its takes of 2026-12-18
/// (automation/server/studio_material_variant_physics/20261218T165540Z-a93a and
/// automation/client/studio_material_variant_physics/20261218T171416Z-9a0c) came from places that held two probes,
/// quarantined on 2026-12-19. Unverified in Studio: how a part slides on its variant's friction. r-engine's simulation does
/// not follow edits to a variant after a part takes it. Kill switch: [`material_variant_physics`].
#[doc(hidden)]
pub fn material_variant_properties<'a>(dom: &'a crate::dom::Dom, names: &VariantNames, part: InstanceId) -> Option<&'a Value> {
    if !material_variant_physics() { return None; }
    let wanted = dom.raw_get(part, names.variant)?.as_str()?;
    if wanted.as_bytes().is_empty() { return None; }
    let material = dom.raw_get(part, names.material).and_then(Value::as_enum).unwrap_or(names.plastic);
    // (the DataModel is the part's topmost ancestor)
    let mut game = part;
    while let Some(parent) = dom.at(game).parent { game = parent; }
    let service = dom.at(game).children.iter().copied().find(|&child| dom.at(child).class == names.service)?;
    let found = counting_variant(dom, names, service, wanted.as_bytes(), material)?;
    match dom.raw_get(found, names.custom)? {
        value @ Value::Dom(variant) if matches!(**variant, Variant::PhysicalProperties(dom::PhysicalProperties::Custom(_))) => Some(value),
        value @ Value::Lua(_) => Some(value),
        _ => None,
    }
}

/// The MaterialVariant that counts for `name` and `material` under `service` (MaterialService:GetMaterialVariant's answer, what a part
/// draws and takes the physical properties of): of those anywhere under it with that name and BaseMaterial, the one made last,
/// wherever it is and whenever it came in or took the name (measured, Studio 0.752, client and server alike:
/// tools/parity/probes/material_variant_twins.luau; a place's own are made in its file's order, and its clients' copies too:
/// loopback/material_variant_twins_place.luau). A clone is made when it is cloned.
#[doc(hidden)]
pub fn counting_variant(dom: &crate::dom::Dom, names: &VariantNames, service: InstanceId, name: &[u8], material: crate::reflection::EnumItemId) -> Option<InstanceId> {
    let matches = |id: InstanceId| dom.at(id).name.as_bytes() == name && variant_material(dom, names, id) == material;
    dom.descendants_where(service, |obj| obj.class == names.variant_class).into_iter().filter(|&id| matches(id)).max_by_key(|&id| dom.at(id).serial)
}

/// A MaterialVariant's BaseMaterial (Plastic, its default, where it holds none)
#[doc(hidden)]
pub fn variant_material(dom: &crate::dom::Dom, names: &VariantNames, variant: InstanceId) -> crate::reflection::EnumItemId {
    dom.raw_get(variant, names.base_material).and_then(Value::as_enum).unwrap_or(names.plastic)
}

/// Studio 0.751.0.7511605, Play (docs/engine.md, HumanoidDescription): the six body ids and colours are views of the first
/// matching BodyPartDescription. A script write creates it even for zero or black. A place file may carry the old fields alone.
#[doc(hidden)]
pub struct DescriptionParts {
    #[doc(hidden)]
    pub parent: ClassId,
    #[doc(hidden)]
    pub child: ClassId,
    #[doc(hidden)]
    pub kind: NameId,
    #[doc(hidden)]
    pub fields: [NameId; 2],
    #[doc(hidden)]
    pub parts: Vec<(crate::reflection::EnumItemId, [NameId; 2])>,
}

impl DescriptionParts {
    #[doc(hidden)]
    pub fn field(&self, class: ClassId, name: NameId) -> Option<(crate::reflection::EnumItemId, NameId)> {
        if class != self.parent { return None; }
        self.parts.iter().find_map(|&(kind, names)| {
            names.iter().position(|&n| n == name).map(|i| (kind, self.fields[i]))
        })
    }

    #[doc(hidden)]
    pub fn find(&self, state: &State, id: InstanceId, kind: crate::reflection::EnumItemId) -> Option<InstanceId> {
        state.dom.at(id).children.slice().iter().copied().find(|&x| {
            state.dom.at(x).class == self.child && state.dom.raw_get(x, self.kind).and_then(Value::as_enum) == Some(kind)
        })
    }

    #[doc(hidden)]
    pub fn asset<'a>(&self, state: &'a State, id: InstanceId, name: NameId) -> Option<&'a Value> {
        let &(kind, _) = self.parts.iter().find(|(_, fields)| fields[0] == name)?;
        state.dom.raw_get(self.find(state, id, kind)?, self.fields[0])
    }

    // The child fires before its parent's properties. Attachment reports non-default fields before ChildAdded;
    // removal reports both properties after ChildRemoved, even if the value was zero or black.
    #[doc(hidden)]
    pub fn notify(&self, state: &mut State, r: &Reflection, id: InstanceId, parent: InstanceId, field: Option<NameId>, removed: bool) {
        if state.dom.at(parent).class != self.parent { return; }
        let Some(kind) = state.dom.raw_get(id, self.kind).and_then(Value::as_enum) else { return };
        let Some(&(_, names)) = self.parts.iter().find(|(item, _)| *item == kind) else { return };
        for (name, source) in names.into_iter().zip(self.fields) {
            // Once a child replaces a legacy value, removing it must not expose the saved value again.
            if field.is_none() { state.dom.at_mut(parent).unstore(name); }
            let changed = match field {
                Some(prop) => prop == source || prop == self.kind,
                None => removed || !state.dom.raw_get(id, source).zip(state.dom.defaults.get(self.child, source)).is_some_and(|(a, b)| a.same(b)),
            };
            if changed { core::fire_computed_changed(state, r, parent, name); }
        }
    }
}

/// A rigid property is a view of AccessoryDescription children. Keeping a second copy of the ids would make a
/// non-archivable accessory survive Clone and Instance.fromExisting (Studio 0.751.0.7511605, docs/engine.md, #218).
#[doc(hidden)]
pub struct AccessoryFields {
    #[doc(hidden)]
    pub parent: ClassId,
    #[doc(hidden)]
    pub child: ClassId,
    #[doc(hidden)]
    pub kind: NameId,
    #[doc(hidden)]
    pub layered: NameId,
    #[doc(hidden)]
    pub fields: Vec<(crate::reflection::EnumItemId, NameId)>,
}

impl AccessoryFields {
    #[doc(hidden)]
    pub fn owns(&self, class: ClassId, name: NameId) -> bool {
        class == self.parent && self.fields.iter().any(|&(_, field)| field == name)
    }

    #[doc(hidden)]
    pub fn field(&self, state: &State, id: InstanceId) -> Option<NameId> {
        if state.dom.at(id).class != self.child || state.dom.raw_get(id, self.layered).and_then(Value::as_bool) == Some(true) { return None; }
        self.type_field(state, id)
    }

    fn type_field(&self, state: &State, id: InstanceId) -> Option<NameId> {
        let kind = state.dom.raw_get(id, self.kind)?.as_enum()?;
        self.fields.iter().find_map(|&(item, name)| (item == kind).then_some(name))
    }

    #[doc(hidden)]
    pub fn notify(&self, state: &mut State, r: &Reflection, id: InstanceId, owner: InstanceId) {
        if state.dom.at(owner).class != self.parent { return; }
        // IsLayered and Order can change before AccessoryType. Studio still signals the old rigid type then.
        if let Some(name) = self.type_field(state, id) {
            // A rigid child takes over from the older, saved string even when later removed. A layered one is in no string.
            if self.field(state, id).is_some() {
                state.dom.at_mut(owner).unstore(name);
            }
            core::fire_computed_changed(state, r, owner, name);
        }
    }
}

#[doc(hidden)]
pub type DeriveFn<'a> = dyn FnMut(&mut DerivedViews, &str, &str, &str, ViewEvents, ReadFn, WriteFn) + 'a;

#[doc(hidden)]
pub struct DeriveWrapper<'a, 'b> {
    #[doc(hidden)]
    pub views: &'a mut DerivedViews,
    #[doc(hidden)]
    pub derive: &'a mut DeriveFn<'b>,
}

#[doc(hidden)]
pub fn derive_wrapper<'a, 'b>(views: &'a mut DerivedViews, derive: &'a mut DeriveFn<'b>) -> DeriveWrapper<'a, 'b> {
    DeriveWrapper { views, derive }
}

/// NotifyChanged's view pass: which views of `source` fire (those someone listens to whose value
/// changed, or that fire whatever they read), split into those before and after the source's own events. A view a part's companion events list
/// (`companions`) fires there instead, whatever its value.
pub fn changed_views(
    state: &State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    source: NameId,
    old: Option<&Value>,
    companions: Option<&Companions>,
) -> (Vec<NameId>, Vec<NameId>) {
    if hooks.derived.is_empty() || !hooks.derived.has_source(source) {
        return (Vec::new(), Vec::new());
    }
    let instance = state.dom.at(id);
    let views = hooks.derived.views_for(reflection, instance.class, source);
    if views.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let signals = instance.cold().signals.as_deref();
    // Only signals with handlers can observe a view's event (firing one without handlers does
    // nothing), so views nobody listens to are not read (a BrickColor view is a palette search)
    let handled = |signal: Option<super::signal::SignalId>| signal.is_some_and(|signal| state.signals.has_handlers(signal));
    let changed_signal = handled(signals.and_then(|s| s.event(super::K::Changed as NameId)));
    let new = state.dom.raw_get(id, source);
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for view in views.iter() {
        if companions.is_some_and(|companions| companions.lists(view.name)) {
            continue;
        }
        let listening = view.events != ViewEvents::None
            && (changed_signal || handled(signals.and_then(|s| s.property(view.name))));
        let mut fires = listening;
        let every = matches!(view.events, ViewEvents::EveryBefore | ViewEvents::EveryAfter);
        if listening && !every && let Some(old) = old {
            let (a, b) = ((view.read)(Some(old).filter(|v| !v.is_nil())), (view.read)(new));
            fires = !a.same(&b);
        }
        if fires {
            match view.events {
                ViewEvents::Before | ViewEvents::EveryBefore => before.push(view.name),
                ViewEvents::After | ViewEvents::EveryAfter => after.push(view.name),
                ViewEvents::None => {}
            }
        }
    }
    (before, after)
}
