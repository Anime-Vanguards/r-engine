//! What the crate `kinds` has of `lua::arguments`, which itself is in `luacore`

use crate::lua::bindable::in_kinds::Key;
use crate::lua::bindable::in_kinds::Sent;

/// What a client's copy of a table argument costs (cost.rs ARGUMENT_TABLE)
#[doc(hidden)]
pub fn copy_price(sent: &Sent) -> f64 {
    let entries = match sent {
        Sent::Table(entries) => entries,
        // (one at a time, as bindable.rs `copy_price` adds them)
        Sent::Numbers(numbers) => return numbers.iter().fold(crate::cost::ARGUMENT_TABLE, |price, _| price + crate::cost::ARGUMENT_ITEM),
        _ => return 0.0,
    };
    entries.iter().fold(crate::cost::ARGUMENT_TABLE, |price, (key, item)| {
        price + if matches!(key, Key::Index(_)) { crate::cost::ARGUMENT_ITEM } else { crate::cost::ARGUMENT_ENTRY } + copy_price(item)
    })
}
