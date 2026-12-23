//! Interned class ids, property names and enum item names the layout reads, resolved once per
//! engine. Enum comparisons in the Luau reference are by item *name* (`EnumName(Value) == "X"`), so
//! every enum item gets a small name code (`E::*`) from a table indexed by its id: no string
//! compares on the hot path, and the same result as the name comparison for any enum type.

use std::cell::RefCell;
use std::sync::Arc;

use crate::{
    ClassId, NameId, Reflection,
    reflection::EnumItemId,
    value::Value,
};

/// What kinds of children an object has (`Pass::child_flags`): one bit per class the layout looks for among an
/// object's children, so an object without, say, a UIPadding answers `first_child_of(UIPadding)` without walking
/// its children. A class's bits are in [`Ids::class_flags`].
#[allow(non_snake_case)]
pub mod F {
    /// A GuiObject (any class that is one)
    pub const GUI_OBJECT: u32 = 1 << 0;
    /// A Folder itself (GuiChildren looks through Folders)
    pub const FOLDER: u32 = 1 << 1;
    /// A UIScale itself (OwnScale compares the class, not its descendants)
    pub const UI_SCALE: u32 = 1 << 2;
    pub const UI_PADDING: u32 = 1 << 3;
    pub const UI_ASPECT: u32 = 1 << 4;
    pub const UI_SIZE_CONSTRAINT: u32 = 1 << 5;
    pub const UI_FLEX_ITEM: u32 = 1 << 6;
    pub const UI_TEXT_SIZE_CONSTRAINT: u32 = 1 << 7;
    /// A UIGridStyleLayout (UIListLayout, UIGridLayout, UIPageLayout, UITableLayout)
    pub const UI_LAYOUT: u32 = 1 << 8;
    pub const UI_CORNER: u32 = 1 << 9;
    pub const UI_STROKE: u32 = 1 << 10;
    pub const UI_SHADOW: u32 = 1 << 11;
    pub const UI_GRADIENT: u32 = 1 << 12;
    pub const UI_LIST_LAYOUT: u32 = 1 << 13;
    pub const UI_GRID_LAYOUT: u32 = 1 << 14;
    pub const UI_PAGE_LAYOUT: u32 = 1 << 15;
    pub const UI_TABLE_LAYOUT: u32 = 1 << 16;
    pub const STYLE_QUERY: u32 = 1 << 17;
    pub const PATH_2D: u32 = 1 << 18;

    /// Any concrete layout class that export / hit-testing checks for grid/list layout presence
    pub const GRID_LAYOUTS: u32 = UI_LIST_LAYOUT | UI_GRID_LAYOUT | UI_PAGE_LAYOUT | UI_TABLE_LAYOUT;
    /// Any drawing decoration (`export::decorations`)
    pub const DECORATION: u32 = UI_CORNER | UI_STROKE | UI_SHADOW | UI_GRADIENT;
    /// Decorations that can extend paint margins (`export::paint_margins`)
    pub const MARGIN_DECORATION: u32 = UI_STROKE | UI_SHADOW;
}

type Kept<T> = RefCell<Option<(Arc<Reflection>, T)>>;

/// A value worked out from a Reflection alone, kept by the thread for the Reflection it last asked about (a batch
/// runner's jobs share one: every engine of a thread then takes a copy instead of resolving the names again). The
/// kept `Arc` holds that Reflection, so its address names no other while the entry is there.
pub fn per_reflection<T: Clone + 'static>(
    kept: &'static std::thread::LocalKey<Kept<T>>,
    reflection: &Arc<Reflection>,
    make: impl FnOnce(&Reflection) -> T,
) -> T {
    kept.with(|kept| {
        let mut kept = kept.borrow_mut();
        match kept.as_ref() {
            Some((of, value)) if Arc::ptr_eq(of, reflection) => value.clone(),
            _ => {
                let value = make(reflection);
                *kept = Some((reflection.clone(), value.clone()));
                value
            }
        }
    })
}

/// Enum item name codes (`EnumName` results the layout compares against).
#[allow(non_snake_case)]
pub mod E {
    /// `EnumName(nil)` (the property is nil / missing)
    pub const EMPTY: u8 = 0;
    /// Any name the layout does not compare against
    pub const OTHER: u8 = 1;
    pub const NONE: u8 = 2;
    pub const X: u8 = 3;
    pub const Y: u8 = 4;
    pub const XY: u8 = 5;
    pub const HORIZONTAL: u8 = 6;
    pub const VERTICAL: u8 = 7;
    pub const CENTER: u8 = 8;
    pub const BOTTOM: u8 = 9;
    pub const RIGHT: u8 = 10;
    pub const LEFT: u8 = 11;
    pub const FILL: u8 = 12;
    pub const SPACE_BETWEEN: u8 = 13;
    pub const SPACE_AROUND: u8 = 14;
    pub const SPACE_EVENLY: u8 = 15;
    pub const AUTOMATIC: u8 = 16;
    pub const STRETCH: u8 = 17;
    pub const START: u8 = 18;
    pub const END: u8 = 19;
    pub const NAME: u8 = 20;
    pub const LAYOUT_ORDER: u8 = 21;
    pub const GROW: u8 = 22;
    pub const SHRINK: u8 = 23;
    pub const CUSTOM: u8 = 24;
    pub const SCALE_WITH_PARENT_SIZE: u8 = 25;
    pub const HEIGHT: u8 = 26;
    pub const RELATIVE_XX: u8 = 27;
    pub const RELATIVE_YY: u8 = 28;
    pub const OUTLINE: u8 = 29;
    pub const INSET: u8 = 30;
    pub const TOP_RIGHT: u8 = 31;
    pub const BOTTOM_LEFT: u8 = 32;
    pub const BOTTOM_RIGHT: u8 = 33;
    pub const COLUMN_MAJOR: u8 = 34;
    pub const GLOBAL: u8 = 35;
    pub const ITALIC: u8 = 36;
    pub const AT_END: u8 = 37;
    pub const SPLIT_WORD: u8 = 38;
    pub const TOP: u8 = 39;
    pub const ALWAYS: u8 = 40;

    pub const NAMES: &[(&str, u8)] = &[
        ("None", NONE),
        ("X", X),
        ("Y", Y),
        ("XY", XY),
        ("Horizontal", HORIZONTAL),
        ("Vertical", VERTICAL),
        ("Center", CENTER),
        ("Bottom", BOTTOM),
        ("Right", RIGHT),
        ("Left", LEFT),
        ("Fill", FILL),
        ("SpaceBetween", SPACE_BETWEEN),
        ("SpaceAround", SPACE_AROUND),
        ("SpaceEvenly", SPACE_EVENLY),
        ("Automatic", AUTOMATIC),
        ("Stretch", STRETCH),
        ("Start", START),
        ("End", END),
        ("Name", NAME),
        ("LayoutOrder", LAYOUT_ORDER),
        ("Grow", GROW),
        ("Shrink", SHRINK),
        ("Custom", CUSTOM),
        ("ScaleWithParentSize", SCALE_WITH_PARENT_SIZE),
        ("Height", HEIGHT),
        ("RelativeXX", RELATIVE_XX),
        ("RelativeYY", RELATIVE_YY),
        ("Outline", OUTLINE),
        ("Inset", INSET),
        ("TopRight", TOP_RIGHT),
        ("BottomLeft", BOTTOM_LEFT),
        ("BottomRight", BOTTOM_RIGHT),
        ("ColumnMajor", COLUMN_MAJOR),
        ("Global", GLOBAL),
        ("Italic", ITALIC),
        ("AtEnd", AT_END),
        ("SplitWord", SPLIT_WORD),
        ("Top", TOP),
        ("Always", ALWAYS),
    ];
}

/// Property-name classes for the change hook (install.luau's tables).
#[allow(non_snake_case)]
pub mod P {
    pub const COMPUTED: u8 = 1;
    pub const APPEARANCE: u8 = 2;
    pub const PLACEMENT: u8 = 4;
}

const COMPUTED: &[&str] = &[
    "AbsolutePosition",
    "AbsoluteSize",
    "AbsoluteRotation",
    "TextBounds",
    "TextFits",
    "AbsoluteContentSize",
    "AbsoluteCellSize",
    "AbsoluteCellCount",
    "AbsoluteCanvasSize",
    "AbsoluteWindowSize",
    "GuiState",
    "ContentText",
    "LocalizedText",
    "IsLoaded",
    "CurrentPage",
    // (a BillboardGui's distance from the camera, which the frame sets: hit/world.rs Distances)
    "CurrentDistance",
];

const APPEARANCE: &[&str] = &[
    "Active",
    "Archivable",
    "AutoButtonColor",
    "AutoLocalize",
    "BackgroundColor",
    "BackgroundColor3",
    "BackgroundTransparency",
    "BorderColor",
    "BorderColor3",
    "BottomImage",
    "ClearTextOnFocus",
    "ClipsDescendants",
    "CursorPosition",
    "ElasticBehavior",
    "GroupColor3",
    "GroupTransparency",
    "HoverImage",
    "Image",
    "ImageColor3",
    "ImageContent",
    "ImageRectOffset",
    "ImageRectSize",
    "ImageTransparency",
    "Interactable",
    "MaxVisibleGraphemes",
    "MidImage",
    "Modal",
    "NextSelectionDown",
    "NextSelectionLeft",
    "NextSelectionRight",
    "NextSelectionUp",
    "PlaceholderColor3",
    "PressedImage",
    "ResampleMode",
    "ScaleType",
    "ScrollBarImageColor3",
    "ScrollBarImageTransparency",
    "Selectable",
    "Selected",
    "SelectionGroup",
    "SelectionImageObject",
    "SelectionOrder",
    "SelectionStart",
    "ShowNativeInput",
    "SliceCenter",
    "SliceScale",
    "TextColor",
    "TextColor3",
    "TextEditable",
    "TextStrokeColor3",
    "TextStrokeTransparency",
    "TextTransparency",
    "TextXAlignment",
    "TextYAlignment",
    "TileSize",
    "TopImage",
    "ZIndex",
];

const PLACEMENT: &[&str] = &["AnchorPoint", "LayoutOrder", "Name", "Position", "Rotation", "Visible"];

/// A name id that no instance ever has (for names the reflection does not know).
const MISSING: NameId = NameId::MAX;

macro_rules! names {
    ($($field:ident),* $(,)?) => {
        /// Property / member names by interned id.
        #[allow(non_snake_case)]
        #[derive(Clone, Copy)]
        pub struct Names { $(pub $field: NameId),* }
        impl Names {
            #[doc(hidden)]
            pub fn resolve(reflection: &crate::reflection::Reflection) -> Names {
                Names { $($field: reflection.name_id(stringify!($field)).unwrap_or(MISSING)),* }
            }
        }
    };
}

names!(
    Size, Position, AnchorPoint, Rotation, Visible, ZIndex, AutomaticSize, SizeConstraint, BorderMode,
    BorderSizePixel, PaddingLeft, PaddingRight, PaddingTop, PaddingBottom, MinSize, MaxSize,
    AspectRatio, AspectType, DominantAxis, Scale, Text, PlaceholderText, RichText, FontFace,
    TextWrapped, TextScaled, TextSize, LineHeight, OpenTypeFeatures, TextTruncate, TextXAlignment, TextYAlignment,
    MinTextSize, MaxTextSize, LayoutOrder, SortOrder, FillDirection, HorizontalAlignment,
    VerticalAlignment, Padding, Wraps, HorizontalFlex, VerticalFlex, ItemLineAlignment, FlexMode,
    GrowRatio, ShrinkRatio, CellSize, CellPadding, FillDirectionMaxCells, StartCorner, CurrentPage,
    MajorAxis, FillEmptySpaceColumns, FillEmptySpaceRows, ScrollBarThickness, CanvasSize,
    ScrollingDirection, ScrollingEnabled, AutomaticCanvasSize, VerticalScrollBarInset, HorizontalScrollBarInset,
    VerticalScrollBarPosition, CanvasPosition, ScreenInsets, Enabled, DisplayOrder, ClipsDescendants,
    AbsolutePosition, AbsoluteSize, AbsoluteRotation, TextBounds, TextFits, AbsoluteContentSize,
    AbsoluteCellSize, AbsoluteCellCount, AbsoluteCanvasSize, AbsoluteWindowSize, Circular, ScrollWheelInputEnabled,
    Adornee, Face, SizingMode, PixelsPerStud, Style, AutoLocalize, TextDirection,
    ClipToDeviceSafeArea,
);

macro_rules! classes {
    ($($field:ident),* $(,)?) => {
        /// Class ids (`u32::MAX` when the reflection lacks the class: never matches).
        #[allow(non_snake_case)]
        #[derive(Clone, Copy)]
        pub struct Classes { $(pub $field: ClassId),* }
        impl Classes {
            #[doc(hidden)]
            pub fn resolve(reflection: &crate::reflection::Reflection) -> Classes {
                Classes { $($field: reflection.class_id(stringify!($field)).unwrap_or(ClassId::MAX)),* }
            }
        }
    };
}

classes!(
    GuiBase2d, GuiObject, LayerCollector, ScreenGui, SurfaceGui, Folder, ScrollingFrame, TextLabel,
    TextButton, TextBox, UIGridStyleLayout, UIListLayout, UIGridLayout, UIPageLayout, UITableLayout,
    UIScale, UIPadding, UISizeConstraint, UIAspectRatioConstraint, UITextSizeConstraint, UIFlexItem,
    UIComponent, UIBase, CanvasGroup, PlayerGui, CoreGui, StarterGui, PluginGui,
    PluginGuiService,
    DockWidgetPluginGui, Players, UICorner, UIDragDetector, UIGradient, UIStroke, ImageLabel,
    ImageButton, ViewportFrame, UIShadow, GuiButton, StyleQuery, Path2D,
    BillboardGui, BasePart, Frame, LocalizationTable,
);

/// The padding each FrameStyle gives a Frame, the same on all four sides: `pixels` GUI pixels in a frame whose smaller side is
/// `side` px or more, and that share of it in a smaller frame, `pixels * smaller / side` (Custom "has no padding"). Measured, not
/// the docs' 15, 5 and 8: Studio 0.751.630 and our own automation tool running its client (ui-layout/frame-style-padding, Studio
/// 2026-12-17-171310-e5d7db; ui-layout/frame-style-heights and frame-style-sizes, frames 4 to 120 px, automation
/// 2026-12-18-143520-c8662f and 2026-12-18-155039-3cc14e): ChatBlue, ChatGreen and ChatRed pad 17 px from a 60 px side on,
/// 11.333 in a frame 40 px high; RobloxSquare, RobloxRound and DropShadow 8 px from a 21 px side on. A frame 100 px wide and
/// 4 high pads its sides as much as its top. The same in GUI pixels at device scales 1, 1.5 and 2.
const FRAME_PADDINGS: [(&str, f64, f64); 6] = [
    ("ChatBlue", 17.0, 60.0),
    ("ChatGreen", 17.0, 60.0),
    ("ChatRed", 17.0, 60.0),
    ("RobloxSquare", 8.0, 21.0),
    ("RobloxRound", 8.0, 21.0),
    ("DropShadow", 8.0, 21.0),
];

/// Everything the layout resolves once per engine.
#[derive(Clone)]
pub struct Ids {
    pub n: Names,
    pub c: Classes,
    /// Class id -> the [`F`] bits a child of that class gives its parent
    class_flags: Vec<u32>,
    /// Class id -> the single exact [`F`] bit for a pseudo-capable concrete class (0 for others),
    /// used to test whether a real child of that exact class shadows a pseudo-instance in O(1).
    exact_pseudo_bit: Vec<u32>,
    /// Enum item id -> name code
    enum_codes: Vec<u8>,
    /// Name id -> P::* flags
    name_flags: Vec<u8>,
    pub automatic_none: Option<EnumItemId>,
    /// ScreenInsets.None: the whole screen, cutouts and all
    pub no_screen_insets: Option<EnumItemId>,
    /// ScreenInsets.CoreUISafeInsets: the one ScreenGui inset that starts below the topbar
    /// (IgnoreGuiInset is a view of it, derived.rs)
    pub core_ui_safe_insets: Option<EnumItemId>,
    /// ScreenInsets.TopbarSafeInsets: laid out in the top bar's band right of Roblox's buttons (Layout::topbar_start)
    pub topbar_safe_insets: Option<EnumItemId>,
    /// SurfaceGuiSizingMode.PixelsPerStud: a SurfaceGui sized from its part's face
    pub pixels_per_stud: Option<EnumItemId>,
    /// NormalId.Left, Right, Top and Bottom (Front and Back are a part's X by its Y)
    pub turned_faces: [Option<EnumItemId>; 4],
    /// The FrameStyles with a padding on all sides, and how many pixels of it
    /// FrameStyle -> (pixels, side) of its padding ([`FRAME_PADDINGS`])
    pub frame_paddings: Vec<(EnumItemId, (f64, f64))>,
}

impl Ids {
    /// [`Ids::new`], a copy of the thread's kept one when it is this Reflection's
    pub fn of(reflection: &Arc<Reflection>) -> Ids {
        thread_local! {
            static KEPT: RefCell<Option<(Arc<Reflection>, Ids)>> = const { RefCell::new(None) };
        }
        per_reflection(&KEPT, reflection, Ids::new)
    }

    pub fn new(reflection: &Reflection) -> Ids {
        let mut enum_codes = vec![E::OTHER; reflection.enum_items.len()];
        for (index, item) in reflection.enum_items.iter().enumerate() {
            if let Some((_, code)) = E::NAMES.iter().find(|(name, _)| **name == *item.name) {
                enum_codes[index] = *code;
            }
        }
        let mut name_flags = Vec::new();
        for (list, flag) in [(COMPUTED, P::COMPUTED), (APPEARANCE, P::APPEARANCE), (PLACEMENT, P::PLACEMENT)] {
            for name in list {
                if let Some(id) = reflection.name_id(name) {
                    let index = id as usize;
                    if name_flags.len() <= index {
                        name_flags.resize(index + 1, 0);
                    }
                    name_flags[index] |= flag;
                }
            }
        }
        let c = Classes::resolve(reflection);
        let class_count = reflection.class_count() as ClassId;
        let mut exact_pseudo_bit = vec![0u32; class_count as usize];
        for (class, bit) in [
            (c.UIScale, F::UI_SCALE),
            (c.UIPadding, F::UI_PADDING),
            (c.UIAspectRatioConstraint, F::UI_ASPECT),
            (c.UISizeConstraint, F::UI_SIZE_CONSTRAINT),
            (c.UIFlexItem, F::UI_FLEX_ITEM),
            (c.UITextSizeConstraint, F::UI_TEXT_SIZE_CONSTRAINT),
            (c.UICorner, F::UI_CORNER),
            (c.UIStroke, F::UI_STROKE),
            (c.UIShadow, F::UI_SHADOW),
            (c.UIGradient, F::UI_GRADIENT),
            (c.UIListLayout, F::UI_LIST_LAYOUT),
            (c.UIGridLayout, F::UI_GRID_LAYOUT),
            (c.UIPageLayout, F::UI_PAGE_LAYOUT),
            (c.UITableLayout, F::UI_TABLE_LAYOUT),
        ] {
            if class != ClassId::MAX && (class as usize) < exact_pseudo_bit.len() {
                exact_pseudo_bit[class as usize] = bit;
            }
        }
        let class_flags = (0..class_count)
            .map(|class| {
                let info = reflection.class(class);
                let is = |ancestor: ClassId, flag: u32| if ancestor != ClassId::MAX && info.is_a(ancestor) { flag } else { 0 };
                let exactly = |other: ClassId, flag: u32| if class == other { flag } else { 0 };
                is(c.GuiObject, F::GUI_OBJECT)
                    | exactly(c.Folder, F::FOLDER)
                    | exactly(c.UIScale, F::UI_SCALE)
                    | is(c.UIPadding, F::UI_PADDING)
                    | is(c.UIAspectRatioConstraint, F::UI_ASPECT)
                    | is(c.UISizeConstraint, F::UI_SIZE_CONSTRAINT)
                    | is(c.UIFlexItem, F::UI_FLEX_ITEM)
                    | is(c.UITextSizeConstraint, F::UI_TEXT_SIZE_CONSTRAINT)
                    | is(c.UIGridStyleLayout, F::UI_LAYOUT)
                    | exactly(c.UICorner, F::UI_CORNER)
                    | exactly(c.UIStroke, F::UI_STROKE)
                    | exactly(c.UIShadow, F::UI_SHADOW)
                    | exactly(c.UIGradient, F::UI_GRADIENT)
                    | exactly(c.UIListLayout, F::UI_LIST_LAYOUT)
                    | exactly(c.UIGridLayout, F::UI_GRID_LAYOUT)
                    | exactly(c.UIPageLayout, F::UI_PAGE_LAYOUT)
                    | exactly(c.UITableLayout, F::UI_TABLE_LAYOUT)
                    | exactly(c.StyleQuery, F::STYLE_QUERY)
                    | exactly(c.Path2D, F::PATH_2D)
            })
            .collect();
        Ids {
            n: Names::resolve(reflection),
            c,
            class_flags,
            exact_pseudo_bit,
            enum_codes,
            name_flags,
            automatic_none: reflection.enum_item("AutomaticSize", "None"),
            no_screen_insets: reflection.enum_item("ScreenInsets", "None"),
            core_ui_safe_insets: reflection.enum_item("ScreenInsets", "CoreUISafeInsets"),
            topbar_safe_insets: reflection.enum_item("ScreenInsets", "TopbarSafeInsets"),
            pixels_per_stud: reflection.enum_item("SurfaceGuiSizingMode", "PixelsPerStud"),
            turned_faces: ["Left", "Right", "Top", "Bottom"].map(|face| reflection.enum_item("NormalId", face)),
            frame_paddings: FRAME_PADDINGS.iter().filter_map(|&(style, pixels, side)| Some((reflection.enum_item("FrameStyle", style)?, (pixels, side)))).collect(),
        }
    }

    /// `EnumName(Value)` as a code.
    #[inline]
    pub fn code(&self, value: Option<&Value>) -> u8 {
        match value {
            None => E::EMPTY,
            Some(Value::EnumItem(item)) => self.enum_codes.get(*item as usize).copied().unwrap_or(E::OTHER),
            Some(_) => E::OTHER,
        }
    }

    #[inline]
    pub fn name_flags(&self, name: NameId) -> u8 {
        self.name_flags.get(name as usize).copied().unwrap_or(0)
    }

    /// The [`F`] bits a child of `class` gives its parent
    #[inline]
    pub fn class_flags(&self, class: ClassId) -> u32 {
        self.class_flags.get(class as usize).copied().unwrap_or(0)
    }

    /// The single exact [`F`] bit for a concrete pseudo-capable class (0 for others)
    #[inline]
    pub fn exact_pseudo_bit(&self, class: ClassId) -> u32 {
        self.exact_pseudo_bit.get(class as usize).copied().unwrap_or(0)
    }

    /// The [`F`] bit that says whether an object has a child that is a `class` (one of the classes `first_child_of`
    /// is asked for), 0 for a class without a bit: its children are walked.
    #[inline]
    pub fn child_bit(&self, class: ClassId) -> u32 {
        let c = &self.c;
        if class == c.UIPadding {
            F::UI_PADDING
        } else if class == c.UIAspectRatioConstraint {
            F::UI_ASPECT
        } else if class == c.UIFlexItem {
            F::UI_FLEX_ITEM
        } else if class == c.UIGridStyleLayout {
            F::UI_LAYOUT
        } else if class == c.UITextSizeConstraint {
            F::UI_TEXT_SIZE_CONSTRAINT
        } else if class == c.UISizeConstraint {
            F::UI_SIZE_CONSTRAINT
        } else {
            0
        }
    }
}
