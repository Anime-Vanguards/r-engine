//! What the crate `engine` has of `gui`, which itself is in `gui`

use super::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use std::rc::Weak;

#[doc(hidden)]
pub type LaidOutHandler = Cell<Option<fn(&Engine, InstanceId)>>;

#[doc(hidden)]
pub type ImageCopies = Box<dyn Fn(&crate::State, &[(InstanceId, InstanceId)])>;

/// The GUI's state in an engine (`Engine::gui`).
pub struct Gui {
    /// The layout's state (records, invalidation stamps, caches): None until [`install`]
    pub layout: RefCell<Option<layout::Layout>>,
    /// The LayerCollectors' order among equal DisplayOrders
    pub layer_order: RefCell<layers::LayerOrder>,
    /// Where the parents of Path2Ds were at the last frame's layout
    pub path_frames: RefCell<path2d_layout::Frames>,
    /// What GetGuiObjectsAtPosition reads: the ScreenGuis' draw order, and what the last frame drew
    pub hits: hit::Hits,
    /// Who lays text out for the layout: [`text::StudioText`] unless a host gave its own
    #[doc(hidden)]
    pub text: RefCell<Rc<dyn text::TextLayouter>>,
    /// A host's handler of a script's read of an object's AbsolutePosition, AbsoluteSize or AbsoluteRotation
    #[doc(hidden)]
    pub laid_out: LaidOutHandler,
    /// Clone copies Image but starts without the original's render state.
    #[doc(hidden)]
    pub image_copies: RefCell<Option<ImageCopies>>,
    /// A server's layout before the first read or observed StarterGui signal: the engine it starts in then ([`wake`])
    #[doc(hidden)]
    pub asleep: RefCell<Option<Weak<Engine>>>,
    /// Whether `asleep` holds an engine (one load on every read)
    #[doc(hidden)]
    pub sleeping: Cell<bool>,
}

impl Default for Gui {
    fn default() -> Self {
        Gui {
            layout: RefCell::new(None),
            layer_order: RefCell::default(),
            path_frames: RefCell::default(),
            hits: hit::Hits::default(),
            text: RefCell::new(Rc::new(text::StudioText)),
            laid_out: Cell::new(None),
            image_copies: RefCell::new(None),
            asleep: RefCell::new(None),
            sleeping: Cell::new(false),
        }
    }
}

impl Gui {
    /// Drops what refers back to the engine or holds its instances (Engine::teardown)
    pub(crate) fn teardown(&self) {
        drop(self.layout.borrow_mut().take());
        drop(std::mem::take(&mut *self.layer_order.borrow_mut()));
        drop(std::mem::take(&mut *self.path_frames.borrow_mut()));
        self.hits.teardown();
        let r_engine: Rc<dyn text::TextLayouter> = Rc::new(text::StudioText);
        drop(std::mem::replace(&mut *self.text.borrow_mut(), r_engine));
        self.laid_out.set(None);
        drop(self.image_copies.borrow_mut().take());
        self.sleeping.set(false);
        drop(self.asleep.borrow_mut().take());
    }

    /// Who lays text out for the layout now
    pub fn text_layouter(&self) -> Rc<dyn text::TextLayouter> {
        self.text.borrow().clone()
    }
}
