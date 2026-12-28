//! What the crate `kinds` has of `gui::hit::world`, which itself is in `gui`

use super::*;

/// The classes and names a BillboardGui's place reads
#[allow(non_snake_case)]
#[doc(hidden)]
pub struct Ids {
    #[doc(hidden)]
    pub BasePart: ClassId,
    #[doc(hidden)]
    pub Attachment: ClassId,
    #[doc(hidden)]
    pub Model: ClassId,
    #[doc(hidden)]
    pub Workspace: Option<ClassId>,
    #[doc(hidden)]
    pub Adornee: NameId,
    #[doc(hidden)]
    pub Size: NameId,
    #[doc(hidden)]
    pub SizeOffset: NameId,
    #[doc(hidden)]
    pub StudsOffset: NameId,
    #[doc(hidden)]
    pub StudsOffsetWorldSpace: NameId,
    #[doc(hidden)]
    pub ExtentsOffset: NameId,
    #[doc(hidden)]
    pub ExtentsOffsetWorldSpace: NameId,
    #[doc(hidden)]
    pub MaxDistance: NameId,
    #[doc(hidden)]
    pub AlwaysOnTop: NameId,
    #[doc(hidden)]
    pub FieldOfView: NameId,
    #[doc(hidden)]
    pub CFrame: NameId,
    #[doc(hidden)]
    pub PrimaryPart: NameId,
    #[doc(hidden)]
    pub PivotOffset: NameId,
    /// The pivot a model stores of its own (WorldPivot reads another where it has none)
    #[doc(hidden)]
    pub WorldPivotData: NameId,
}

impl Ids {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Option<Ids> {
        let class = |name: &str| reflection.class_id(name);
        let name = |name: &str| reflection.name_id(name);
        Some(Ids {
            BasePart: class("BasePart")?,
            Attachment: class("Attachment")?,
            Model: class("Model")?,
            Workspace: class("Workspace"),
            Adornee: name("Adornee")?,
            Size: name("Size")?,
            SizeOffset: name("SizeOffset")?,
            StudsOffset: name("StudsOffset")?,
            StudsOffsetWorldSpace: name("StudsOffsetWorldSpace")?,
            ExtentsOffset: name("ExtentsOffset")?,
            ExtentsOffsetWorldSpace: name("ExtentsOffsetWorldSpace")?,
            MaxDistance: name("MaxDistance")?,
            AlwaysOnTop: name("AlwaysOnTop")?,
            FieldOfView: name("FieldOfView")?,
            CFrame: name("CFrame")?,
            PrimaryPart: name("PrimaryPart")?,
            PivotOffset: name("PivotOffset")?,
            WorldPivotData: name("WorldPivotData")?,
        })
    }
}
