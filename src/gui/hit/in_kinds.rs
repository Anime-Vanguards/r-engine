//! What the crate `kinds` has of `gui::hit`, which itself is in `gui`

use super::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

/// A CanvasGroup an entry is drawn in: its rect, and whether it is culled. A turned one cuts nothing off its descendants (None).
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Group {
    #[doc(hidden)]
    pub rect: Option<[f64; 4]>,
    #[doc(hidden)]
    pub culled: bool,
}

/// One GuiObject of the draw order
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Entry {
    #[doc(hidden)]
    pub id: InstanceId,
    /// The record's X, Y, W, H (a negative size the other way round)
    #[doc(hidden)]
    pub rect: [f64; 4],
    /// The same at its AbsolutePosition, unturned
    #[doc(hidden)]
    pub flat: [f64; 4],
    /// A ScrollingFrame: its shape is within its unturned rect too
    #[doc(hidden)]
    pub scroller: bool,
    /// None = identity
    #[doc(hidden)]
    pub matrix: Option<Transform>,
    #[doc(hidden)]
    pub clip: Option<[f64; 4]>,
    #[doc(hidden)]
    pub culled: bool,
    #[doc(hidden)]
    pub groups: Option<Rc<Vec<Group>>>,
    /// The LayerCollector it is drawn in
    #[doc(hidden)]
    pub root: InstanceId,
    /// Its instance's serial when the order was made
    #[doc(hidden)]
    pub serial: u32,
}

/// The classes and names hit-testing reads
#[allow(non_snake_case)]
#[doc(hidden)]
pub struct Ids {
    #[doc(hidden)]
    pub GuiObject: ClassId,
    #[doc(hidden)]
    pub LayerCollector: ClassId,
    #[doc(hidden)]
    pub ScreenGui: ClassId,
    #[doc(hidden)]
    pub BillboardGui: Option<ClassId>,
    #[doc(hidden)]
    pub Folder: Option<ClassId>,
    #[doc(hidden)]
    pub PlayerGui: Option<ClassId>,
    #[doc(hidden)]
    pub CoreGui: Option<ClassId>,
    #[doc(hidden)]
    pub StarterGui: Option<ClassId>,
    #[doc(hidden)]
    pub Players: Option<ClassId>,
    #[doc(hidden)]
    pub ScrollingFrame: Option<ClassId>,
    #[doc(hidden)]
    pub CanvasGroup: Option<ClassId>,
    #[doc(hidden)]
    pub UICorner: Option<ClassId>,
    #[doc(hidden)]
    pub texts: [Option<ClassId>; 3],
    #[doc(hidden)]
    pub ZIndex: NameId,
    #[doc(hidden)]
    pub Rotation: NameId,
    #[doc(hidden)]
    pub ClipsDescendants: NameId,
    #[doc(hidden)]
    pub CanvasPosition: NameId,
    #[doc(hidden)]
    pub AutomaticSize: NameId,
    #[doc(hidden)]
    pub Enabled: NameId,
    #[doc(hidden)]
    pub DisplayOrder: NameId,
    #[doc(hidden)]
    pub ZIndexBehavior: NameId,
    #[doc(hidden)]
    pub radii: Option<[NameId; 4]>,
    #[doc(hidden)]
    pub global: Option<u32>,
    #[doc(hidden)]
    pub auto_none: Option<u32>,
    #[doc(hidden)]
    pub world: Option<world::Ids>,
}

impl Ids {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Option<Ids> {
        let class = |name: &str| reflection.class_id(name);
        let name = |name: &str| reflection.name_id(name);
        Some(Ids {
            GuiObject: class("GuiObject")?,
            LayerCollector: class("LayerCollector")?,
            ScreenGui: class("ScreenGui")?,
            BillboardGui: class("BillboardGui"),
            Folder: class("Folder"),
            PlayerGui: class("PlayerGui"),
            CoreGui: class("CoreGui"),
            StarterGui: class("StarterGui"),
            Players: class("Players"),
            ScrollingFrame: class("ScrollingFrame"),
            CanvasGroup: class("CanvasGroup"),
            UICorner: class("UICorner"),
            texts: [class("TextLabel"), class("TextButton"), class("TextBox")],
            ZIndex: name("ZIndex")?,
            Rotation: name("Rotation")?,
            ClipsDescendants: name("ClipsDescendants")?,
            CanvasPosition: name("CanvasPosition")?,
            AutomaticSize: name("AutomaticSize")?,
            Enabled: name("Enabled")?,
            DisplayOrder: name("DisplayOrder")?,
            ZIndexBehavior: name("ZIndexBehavior")?,
            radii: (|| Some([name("TopLeftRadius")?, name("TopRightRadius")?, name("BottomRightRadius")?, name("BottomLeftRadius")?]))(),
            global: reflection.enum_item("ZIndexBehavior", "Global"),
            auto_none: reflection.enum_item("AutomaticSize", "None"),
            world: world::Ids::new(reflection),
        })
    }

    #[doc(hidden)]
    pub fn is(&self, reflection: &Reflection, class: ClassId, of: ClassId) -> bool {
        reflection.class(class).is_a(of)
    }
}

/// A draw order and the layout's geometry version, the tree's structure version and the GUI property changes it was made at
#[doc(hidden)]
pub type LiveOrder = (u64, u64, u64, Rc<Vec<Entry>>);

/// The hit-testing state of an engine (`Engine::gui`)
#[derive(Default)]
pub struct Hits {
    #[doc(hidden)]
    pub ids: RefCell<Option<Rc<Ids>>>,
    /// How many instances had been made at the last frame's draw (`Dom::created`): those made since are not listed
    #[doc(hidden)]
    pub made: Cell<u32>,
    /// The ScreenGuis' draw order as it is now, and the layout's geometry version, the tree's structure version and the
    /// changes of the GUI properties it reads that it was made at
    #[doc(hidden)]
    pub live: RefCell<Option<LiveOrder>>,
    /// Changes of the GUI properties the order reads (other than the layout's geometry)
    #[doc(hidden)]
    pub changes: Cell<u64>,
}

impl Hits {
    #[doc(hidden)]
    pub fn teardown(&self) {
        drop(self.ids.borrow_mut().take());
        drop(self.live.borrow_mut().take());
    }
}
