//! What the crate `lualib` has of `cost`, which itself is in `base`

use super::{ANCESTOR_STEP, CALL, ColdKind};

/// IsA through NAMECALL replaces one host call with a cheaper C call. A playing Studio 0.751
/// client saved about 5 ns less than the clock predicted. A captured IsA already paid the host call.
pub const ISA_NAMECALL: f64 = 5.0e-9;

/// Studio 0.751.0.7511587, three playing clients. A direct IsDescendantOf with an Instance
/// argument was cheaper by 4.18 and 2.98 ns at depth 1, 7.15 and 7.28 at depth 64 (hit, miss).
/// Use the mean of the four median differences and keep the walk's measured slope.
pub const IS_DESCENDANT_OF_NAMECALL_SAVING: f64 = 5.397786458333333e-9;

/// Recursive FindFirstChildWhichIsA (Studio 0.751, repeated searches on a playing client). A hit ends
/// the walk without descending. A miss scans the siblings and schedules their subtrees. Beyond the
/// receiver, each nonempty list exhausted also costs a setup, even for the same total number of nodes.
pub fn find_class(before_match: usize, exhausted: usize, extra_lists: usize) -> f64 {
    before_match as f64 * 0.4844530279204987e-9 + exhausted as f64 * 1.704854861583339e-9 + extra_lists as f64 * 23.82359958785166e-9
}

/// A playing client's IsAncestorOf or IsDescendantOf with an Instance argument, beyond
/// method dispatch. Studio 0.751 took about 52 ns through eight parents, 69 at 32 and
/// 145 at 128 after subtracting the empty loop. Keep the long-chain rate above that.
pub fn relationship(steps: usize) -> f64 {
    26e-9 + steps.min(128).saturating_sub(10) as f64 * 0.8e-9 + steps.saturating_sub(128) as f64 * ANCESTOR_STEP
}

/// Work beyond the class search's call price. A 16-byte class cost about 40 ns more than a 15-byte
/// one even on a leaf without a parent. Short walks grew more slowly than long ones. Keep the
/// measured long-chain rate beyond 128 ancestors (Studio 0.751, walk670 and bound676b).
pub fn ancestor_class(bytes: usize, steps: usize, found: bool, namecall: bool) -> f64 {
    let argument = bytes as f64 * 1e-9 + if bytes >= 16 { 40e-9 } else { 0.0 };
    let walk = steps.min(16) as f64 * 0.25e-9
        + steps.saturating_sub(16).min(112) as f64 * 0.83e-9
        + steps.saturating_sub(128) as f64 * ANCESTOR_STEP;
    argument + walk + if found { 19e-9 } else { 0.0 } + if namecall { 4e-9 } else { 0.0 }
}

/// What GetStyled costs a client beyond [`CALL`] on an instance a StyleLink reaches: a styled property's 0.20-0.23 us in all, another
/// property's 0.10-0.11 (two headless 0.747 client sessions, 2,000 calls a sample less an empty loop: styling/probes/reference
/// cost-1.txt, cost-2.txt). An instance no link reaches keeps [`CALL`] (the sessions' 0.18-0.27 there are not charged: a run without
/// styles costs what it did).
pub const GET_STYLED_REACHED: f64 = 0.20e-6 - CALL;
pub const GET_STYLED_UNSTYLED_NAME: f64 = 0.105e-6 - CALL;
/// GetStyled(name, selector) on an instance with active styles, beyond [`CALL`]: blank text (the instance's own) 1.43 times a styled
/// GetStyled, a pseudo-instance's `::Class` 3.4 times (four headless 0.747 client sessions, 25 interleaved rounds of 10,000 calls a
/// case, medians of each session's ratio: blank 1.41-1.65, `::UICorner` 2.99-4.06; the sessions ran on a loaded PC, 0.36-0.48 us
/// for a styled GetStyled against ST0's 0.20, so the ratios price it on ST0's 0.20)
pub const GET_STYLED_BLANK: f64 = 0.29e-6 - CALL;
pub const GET_STYLED_PSEUDO: f64 = 0.68e-6 - CALL;
/// AddTag or RemoveTag of an instance a StyleLink reaches, beyond the call: an add and a remove 2.49-2.51 us there against 1.49-1.83 on
/// an instance no link reaches (the same sessions), half each
pub const TAG_STYLED: f64 = 0.4e-6;

/// Extra work when setting a text control's font in a 0.751 Studio client.
/// Alternating the same two fonts separates the cost of the setter from the
/// additional work on a change. FontFace values were made before timing.
#[doc(hidden)]
pub fn font_setter(face: bool, changed: bool) -> f64 {
    let setter = if face { 0.27e-6 } else { 0.22e-6 };
    setter + if changed { 0.35e-6 } else { 0.0 }
}

/// Studio 0.751 clients pay a step at 16 incoming UTF-8 bytes. Alternating the
/// old and new lengths isolated the input cost, including on equal writes.
#[doc(hidden)]
pub fn text_input(bytes: usize, changed: bool) -> f64 {
    if bytes < 16 { 0.0 } else if changed { 0.35e-6 } else { 0.13e-6 }
}

/// Studio 0.751 clients setting Name, alternating two prepared strings or reusing one.
/// The extra cost starts at 16 bytes even on the second pass over the same names.
#[doc(hidden)]
pub fn name_input(bytes: usize, changed: bool) -> f64 {
    if bytes < 16 { 0.0 } else if changed { 0.21e-6 } else { 0.17e-6 }
}

/// GetPropertyChangedSignal beyond the call (0.42 us in all).
pub const PROPERTY_SIGNAL: f64 = 0.34e-6;

/// What a method or a child lookup reads beyond an instance touched alone in the frame: its attributes, its list of children, the
/// children themselves, each a miss of its own where the instance was made apart from the last one ([`super::COLD_TOUCH_ALONE`]; made
/// together, castprobe read none of it: GetAttribute and FindFirstChild 0.10 and 0.11 us in all). Client 0.751, three to four sessions
/// at the speed of cold data in each, less the lone first touch: GetAttribute of an attribute a folder has 0.41 us (0.55 to 0.59 in
/// all; one it lacks 0.2 with another there and nothing with none: neither priced); FindFirstChild over 1, 3 and 10 children 0.25 to
/// 0.63, the first of ten 0.39 (none for a folder without children), GetChildren
/// of 1, 5 and 20 0.29, 0.64 and 1.4; GetDescendants of 5 and 20 children 0.47 and 1.2. IsA, IsDescendantOf, Name and Parent
/// read nothing more. FindFirstChildOfClass and FindFirstChildWhichIsA walk the same children and are priced as FindFirstChild, not measured.
pub const ATTRIBUTE_ALONE: f64 = 0.41e-6;
/// GetAttribute of an attribute the instance lacks while it has others (the same sessions): in a game only ([`super::EngineUses::apart`])
pub const ATTRIBUTE_LACKING: f64 = 0.35e-6;
pub const FIND_ALONE: f64 = 0.33e-6;

/// An attribute set to another value, beyond the call: SetAttribute of a string 0.43 us, a new key and its removal 0.43 a call, in
/// the parity bench (a Studio playtest read 0.77-0.83: its Properties window listens); to the value it holds 0.077
/// in all ([`ATTRIBUTE_SAME`] beyond the call)
pub const ATTRIBUTE_CHANGED: f64 = 0.38e-6;
/// What [`ATTRIBUTE_CHANGED`] (a DataModel's) costs less out of the DataModel, on a client and a server alike: a Folder's SetAttribute
/// 0.27-0.285 us in a Folder of ReplicatedStorage, ServerStorage or the Workspace against 0.195-0.235 with no parent or in a parentless
/// Folder (Roblox 0.747, two sessions of each side, the least of 15 samples, as `DATA_MODEL_WRITE`)
pub const ATTRIBUTE_OUT_OF_DATA_MODEL: f64 = 0.063e-6;
pub const ATTRIBUTE_SAME: f64 = 0.032e-6;
/// One attribute GetAttributes lists (the same bench: five 0.205 us beyond the luau)
pub const ATTRIBUTE_LISTED: f64 = 0.032e-6;

/// Listing children on first use and the cost per child (see the measurements at [`ATTRIBUTE_ALONE`]).
pub const LIST_ALONE: f64 = 0.28e-6;
pub const LISTED_ALONE: f64 = 0.06e-6;
/// Studio 0.751 play client, 16 to 64 retained children. The median of three slopes was 8.789 ns per result.
pub const CHILD_LIST_ITEM: f64 = 8.79e-9;
/// Studio 0.751 play client, probe_luau_calls_fields, cold minus retained lists at 16 and 64 children.
/// Median across three takes after dividing by new wrappers at each width and averaging the two rates.
pub const CHILD_WRAPPER: f64 = 44.23828125e-9;
/// Direct FindFirstChild misses on the same trees. Dispatch already charged the first comparison.
/// The measured intercept was 8.795 ns below that charge, then 0.594 ns per additional comparison.
pub const FIND_MISS_SAVING: f64 = 8.795e-9;
pub const FIND_MISS_CHILD: f64 = 0.594e-9;
/// GetDescendants pays more for results below the immediate children in a Studio play client (Studio 0.751,
/// lists856 and lists860, flat and nested trees with the same result counts).
pub const INDIRECT_DESCENDANT: f64 = 4.54e-9;
/// Studio 0.751, first minus retained second GetDescendants on fresh clones. About 140 ns
/// per result under load, scaled by the same flat-list ratio as the clone storage prices.
pub const DESCENDANT_WRAPPER: f64 = 80e-9;
/// The extra cost of a nested list beyond [`super::LISTED`]. Broad trees step up just after a power of two, then
/// fall back towards the cost per indirect result (Studio 0.751, lists863 and lists871). Use empty slots as
/// a measure of that step. This models the call, independently of the VM's own table allocations.
pub fn nested_list(results: usize, indirect: usize) -> f64 {
    let spare = if results > 64 && indirect > 0 {
        results.next_power_of_two().saturating_sub(results + indirect)
    } else {
        0
    };
    indirect as f64 * INDIRECT_DESCENDANT + spare as f64 * 2.24e-9
}

/// What os.clock does beyond its C call: it reads the system's timer. The parity bench's `loop.os.clock`, a read a step: 25.0 ns
/// (Studio 0.744), 27.8 (0.747) and 27.0 (client 0.751, the best of four runs, whose other loops ran 1.05 times the reference), where
/// r-engine read 12.5. The public tick() call reads the same timer at a different epoch. The parity bench's loop.tick
/// takes 25.2 ns on Studio 0.744 and 28.1 ns on 0.747.
pub const OS_CLOCK: f64 = 13e-9;
/// Public time() in client play, beyond its C call. The time value itself stays fixed for the frame.
pub const FRAME_TIME_READ: f64 = 20e-9;

pub const TOGGLE_COLD: f64 = 0.7e-6;

/// What a changed write adds to the first touch of an instance in a frame beyond [`COLD_TOUCH`](super::COLD_TOUCH). A write dirties more of the
/// instance than a read touches (the property's slot, its change flags, the render or physics structure that hears of it), so a roster
/// of 100 distinct instances written once each costs more than 100 times the loop's price plus a read's miss: a cold_write probe in
/// a match place's client, the medians of its runs, per write fitted from the totals at 100 and 300 instances, less the same writes on
/// one instance: Transparency +388 ns, Color +357, CFrame +773, Name +559, SetAttribute +830,
/// against r-engine's 280 (a read's miss). This table is the rest, so the roster of a HUD or a rig lands within 1.3x of Studio's per-write
/// slope. A frame's first writes pay a fixed cost on top (a first_write probe: the first changed write of a frame 14.1 us, a property
/// written for the first time in it 4-18 us more, then 1-2 us for the next instance and 0.3 once a loop runs; it is cold code after the
/// render and physics steps): [`FIRST_WRITE`](super::FIRST_WRITE) and its kin charge a member's first use in a frame, and the first touches of instances
/// and engine paths theirs. Those charges belong to the frame's first user, not to a cut of it: each is booked as a cold charge to the
/// object it is for (the member, the instance's class, the engine path) with who paid it and whether other code touched it that frame
/// ([`Touched`](super::Touched), src/profiler/attribution.rs), so a profile's saving for a cut (`saving_ms`) counts it only when nothing else used it.
///
/// A GuiObject (`part` false; the same bench's `Frame` rows, five runs: Size +475..525, Position +600, BackgroundTransparency +380 over
/// the hot write, noisier than the Parts': Position's n100 readings span 781-1550 ns) is dearer on Size and Position and close on the
/// transparencies.
///
/// With the first touch at 120 ns ([`COLD_TOUCH`](super::COLD_TOUCH)) each extra below is the cold_write probe's total for the property less that, so the
/// totals stay what it measured; the parity bench's rosters agree where they were measured (100 parts' CFrame 731 ns over the hot write,
/// 100 frames' BackgroundTransparency 356: rows held out of the fit), but for a part's Transparency, which it reads at 143 (fitted: 23
/// beyond the touch). A lone part's CFrame write agrees among other work (client 0.751, three sessions: 0.78 us over the hot write).
/// A GUI object's first touch is [`COLD_TOUCH_GUI`](super::COLD_TOUCH_GUI)'s 270 ns, so its extras are the same totals less that: Size and Position 310, the
/// transparencies 110, and any other property 75 (the lobby grid's writes on distinct objects above: Color, Offset and
/// BackgroundColor3 329-380 ns over a hot write).
#[inline]
pub fn cold_write_extra(kind: ColdKind, property: &str) -> f64 {
    1e-9 * match (kind, property) {
        (ColdKind::Part, "CFrame" | "Position" | "Orientation" | "Rotation" | "PivotOffset" | "Size") => 660.0,
        (ColdKind::Part, "Color" | "BrickColor" | "Material") => 240.0,
        (ColdKind::Part, "Transparency" | "LocalTransparencyModifier") => 23.0,
        (ColdKind::Gui, "Size" | "Position") => 310.0,
        (ColdKind::Gui, "BackgroundTransparency" | "TextTransparency" | "ImageTransparency") => 110.0,
        (ColdKind::Gui, "Name") => 290.0,
        (ColdKind::Gui, "SetAttribute") => 560.0,
        (ColdKind::Gui, _) => 75.0,
        (_, "Name") => 440.0,
        (_, "SetAttribute") => 710.0,
        // (a joint's or bone's Transform and the properties not measured: the first touch alone, as fitted on Motor6D.Transform)
        _ => 0.0,
    }
}

/// A script's Parent write of the parent the instance has, which changes nothing (lua/raw.rs, lua/instance.rs assign), beyond the
/// Luau around it: a playing client and a server (Studio 0.747, two sessions each; os.clock around 400 writes, the median
/// of 15 less an empty loop, each sample beside a part's unchanged CastShadow write): a Part in the Workspace 0.038-0.039 us, a
/// Folder in ReplicatedStorage 0.036-0.037.
pub const PARENT_KEPT: f64 = 0.034e-6;

/// IsPropertyModified, ResetPropertyToDefault and GetStyled refusing a property for a capability the script lacks, past [`RAISED`](super::RAISED): 4.17-4.27
/// us in all (measured likewise, two client and two server sessions: IsPropertyModified of RobloxLocked and Model.LevelOfDetail 1.202-1.258
/// of FindFirstChild(nil), ResetPropertyToDefault of DataCost and Chat.LoadDefaultChat 1.209-1.257, GetStyled of DataCost 1.188-1.230,
/// where their read-only refusals (IsPropertyModified of DataCost and ClassName, ResetPropertyToDefault of ClassName) cost 0.92-1.05, as
/// [`RAISED`](super::RAISED) does). GetPropertyChangedSignal's refusal of DataCost costs 1.161-1.180, a read's (`CAPABILITY_READ_REFUSED`).
pub const CAPABILITY_CALL_REFUSED: f64 = 0.8e-6;

/// The copy a RaycastParams' or OverlapParams' instance list costs a script when it is assigned or read (the prelude's
/// FilterParamsType ListCopy) or added to (AddToFilter), past the proxy's host call (LUAU_HOSTCALL, what a write of IgnoreWater
/// costs a client too). In a playing client and a server (Studio 0.747, headless; os.clock around 13 to 20,000 calls
/// in pcall, 15 samples less an empty pcall, two sessions; lists of 0, 1, 10, 100, 1,000 and 10,000 parts): assigning
/// FilterDescendantsInstances 0.14 us with an empty list, 0.22 with 10, 1.37-1.41 with 100, 13.1-13.4 with 1,000 and 137-139
/// with 10,000, either params type ([`PARAMS_LIST_WRITE`], [`PARAMS_WRITTEN`] an entry: x0.71 for the empty list, x0.90 to x1.13
/// the others); ExcludeInstances and IncludeInstances 0.09, 0.22, 1.57, 16.7-17.8 and 206-210 ([`PARAMS_FILTER_WRITTEN`] an
/// entry: a client's grows from 13 ns an entry at 10 to 20.6 at 10,000, and this is its 1,000's; x0.82 to x1.23); reading any of
/// them 0.03, 0.12-0.14, 0.9-1.1, 9.6-10.1 and 114-119 ([`PARAMS_LIST_READ`], [`PARAMS_READ`] an entry; x0.76 to x1.20);
/// AddToFilter of a list onto an empty one 0.22, 0.39, 1.58, 13.4 and 141, its write included (the write's prices for the
/// entries it adds, x0.91 to x1.08: a client appends them, and adding one costs it 0.03 to 0.6 us onto a list of 0 or 10,000
/// alike). A table given to RaycastParams.new costs nothing: a client ignores it (a 0.747 client and server read the new object's
/// defaults).
pub const PARAMS_LIST_WRITE: f64 = 0.08e-6;
pub const PARAMS_WRITTEN: f64 = 13.6e-9;
pub const PARAMS_FILTER_WRITTEN: f64 = 17e-9;
pub const PARAMS_LIST_READ: f64 = 0.02e-6;
pub const PARAMS_READ: f64 = 11e-9;

/// FindFirstChild and the other finds: a child looked at past the first (the parity bench: the 20th of 20 children 73 ns, the first 44,
/// so 1.55 ns a child), and a node a recursive find looks at (a miss over 1,110 nodes 4.2 us: 3.8 ns). A collision-group change's walk
/// of a WorldModel's descendants for its parts pays [`FIND_NODE`](super::FIND_NODE) for each other instance it looks at (services/physics.rs, the price
/// borrowed).
pub const FIND_CHILD: f64 = 1.55e-9;

/// A thread made for task.spawn / defer / delay (the parity bench: task.spawn(noop) 0.72 us,
/// task.delay 0.86 (the timer: [`DELAYED`] more); a Studio playtest client read 1.15), and a thread handed to them: a client resumes a
/// coroutine parked in a yield through task.spawn at what a new function's thread costs (notes/macro pathprobe, rendered match-place
/// clients: 1.10 us hot against a function's 0.95)
pub const THREAD: f64 = 0.72e-6;
/// task.spawn of a thread it cannot resume and leaves as it is (one that returned or was cancelled), in place of [`THREAD`]: a
/// playing client and a server (Studio 0.747, headless; os.clock around 20 calls, the median of 9 to 15 rounds, five
/// sessions) 0.37 to 0.65 us where a suspended one costs 0.47 to 1.13 in the same session, 0.6 of it
pub const THREAD_NOT_RESUMED: f64 = 0.43e-6;
/// The task library's refusals beyond the error's own price ([`RAISED`](super::RAISED)): a thread already 'deferred', 'delayed' or 'waiting', and
/// task.spawn of one it cannot resume given arguments (lua/globals.rs charge_refused), or without them of one that died on an error,
/// is running or resumes another (Studio 0.751 raises there; priced as the call with arguments, not timed apart). The same
/// sessions: `pcall(task.spawn, t, 1)` of a dead thread 4.4 to 5.1 us more than `pcall(task.spawn, t)` of a suspended one, `pcall(task.spawn, t)` and
/// `pcall(task.defer, t)` of a thread in task.wait 4.7 to 5.4
pub const TASK_REFUSED: f64 = 1.9e-6;

pub const DELAYED: f64 = 0.14e-6;

/// SharedTable.increment of a key the table holds, its write included, beyond the call and its key's hash, and the nodes it copies (a
/// marked table's at every increment, as its writes: lua/shared_table.rs `node_mut`). A playing client (Studio 0.747, a
/// headless client, two sessions; os.clock around 1,000 calls, the median of 15 less an empty loop, beside a part's unchanged CastShadow
/// write): 0.080-0.083 us at 10 entries, 0.086-0.097 at 1,000 and 0.096-0.100 at 10,000; the same table held by SharedTableRegistry
/// 0.29-0.32, 0.58-0.59 and 0.77-0.83. The actor_cost probe's 0.37-0.43 was of a table it had sent to an Actor, so marked.
pub const SHARED_INCREMENT: f64 = 0.065e-6;
/// A SharedTable read by a string key (a hit or a miss) beyond the VM's call to it and its key's hash ([`SHARED_KEY_BYTE`]), in
/// seconds, and a miss by an integer key ([`SHARED_FOUND_INTEGER`] a hit): the same sessions, 2,000 reads a sample, a number read by a
/// 1- to 4-byte key 0.025-0.029 us at 10 entries, 0.033-0.037 at 100 and 0.032-0.036 at 10,000, a miss by a 1- to 4-byte key
/// 0.027-0.032; an integer key missed in an array of 10 to 100,000 0.035-0.041.
pub const SHARED_READ: f64 = 0.011e-6;
pub const SHARED_MISSED_INTEGER: f64 = 0.022e-6;
/// A string key of [`SHARED_LONG_KEY_FROM`] bytes or more, which a client handles apart from a shorter one, in seconds: a read or any
/// other call that names it ([`SHARED_LONG_KEY`]), and a write that stores at it ([`SHARED_LONG_KEY_WRITTEN`] more). The same sessions,
/// keys of 1 to 64 bytes in a table of 100: a read 0.034 us at 1 byte and 0.050 at 15, then 0.076 at 16, 0.075 at 17 and 0.119 at 64; a
/// miss by a 15-byte key 0.034 and by a 16-byte one 0.064; an overwrite 0.080 at 1 byte and 0.094 at 15, then 0.156 at 16 and 0.209 at
/// 64 (most likely the key copied into a string that holds no more than 15 bytes in place; inferred from the step, not observed).
pub const SHARED_LONG_KEY_FROM: usize = 16;
pub const SHARED_LONG_KEY: f64 = 0.028e-6;
pub const SHARED_LONG_KEY_WRITTEN: f64 = 0.035e-6;
/// SharedTable's calls by the entries they handle, beyond the call (lua/shared_table.rs), in seconds. A playing client (Studio 0.748,
/// os.clock over 10 to 10,000 entries, string and integer keys, two runs, fitted for the least relative error): SharedTable.new from a
/// table 0.32 us an entry with a string key and 0.19 with an integer key (a nested table's entries counted alike: 1,000 one-entry tables
/// took 0.71 ms; a table written to a key converts at the same price, and a conversion that fails pays for what it walked); a deep clone or cloneAndFreeze 10 and 6 ns an entry and 0.52 us a SharedTable it copies; a loop 0.4 us to start and
/// 37 and 29 ns an entry, of which the VM already charges each step's call (8 ns here), so 29 and 21 ns on top, charged at its start and at
/// each step (a loop stopped at its first entry took 0.24 to 0.29 us from 10 entries to 100,000, two runs, and 0.38 to 0.73 in another
/// probe at 3 to 200,000: Roblox walks a snapshot of its trie, not a list of its entries). A shallow clone, cloneAndFreeze, size and a
/// shallow clone's clear took 0.1 to 0.3 us at 10 entries as at 10,000 (Roblox shares the structure), so they cost only the call; a clear
/// of a table that alone holds its entries frees them ([`SHARED_CLEARED_ENTRY`]).
pub const SHARED_NEW_STRING_ENTRY: f64 = 0.32e-6;
pub const SHARED_NEW_INTEGER_ENTRY: f64 = 0.19e-6;
pub const SHARED_DEEP_STRING_ENTRY: f64 = 0.010e-6;
pub const SHARED_DEEP_INTEGER_ENTRY: f64 = 0.006e-6;
pub const SHARED_DEEP_TABLE: f64 = 0.52e-6;
pub const SHARED_LOOP: f64 = 0.4e-6;
pub const SHARED_LOOP_STRING_ENTRY: f64 = 0.029e-6;
pub const SHARED_LOOP_INTEGER_ENTRY: f64 = 0.021e-6;
/// A SharedTable write beyond the VM's call to it (lua/shared_table.rs `write_price`), in seconds, by its key's kind. A playing client (Studio
/// 0.748, os.clock over tables of 10 to 10,000 entries, two runs): an overwrite of a key the table has took 0.07-0.09 us with a string key and
/// 0.10-0.11 with an integer key; a key added took 0.31-0.45 and 0.19-0.23, one taken out (written nil) 0.23-0.39 and 0.15-0.23. Right after a
/// shallow clone a write copies the path it changes, which the clone shares: the first took 0.47 to 1.16 us with string keys and 0.55 to 1.10
/// with integer keys as the table grew from 10 entries to 10,000, the next ones as much again where their paths were still shared (a 10-entry
/// table's second write cost an overwrite). Priced as an overwrite or a key added or taken out, plus each node of r-engine's trie the write copied
/// because a copy shared it, fitted for the least relative error over the 64 measured cases of each kind (within x1.20 on average with string
/// keys, x1.25 with integer keys, whose trie copies seven small nodes where a client's cost grows with the table); the VM already charges
/// 0.02 us of each write's call.
pub const SHARED_OVERWRITE_STRING: f64 = 0.065e-6;
pub const SHARED_OVERWRITE_INTEGER: f64 = 0.10e-6;
pub const SHARED_CHANGE_STRING: f64 = 0.29e-6;
pub const SHARED_CHANGE_INTEGER: f64 = 0.17e-6;
pub const SHARED_COPIED_STRING_NODE: f64 = 0.24e-6;
pub const SHARED_COPIED_INTEGER_NODE: f64 = 0.065e-6;
/// Keys whose 64-bit hashes are equal, which a SharedTable keeps in one list past its trie's last level, newest first (lua/shared_table.rs
/// `find`), in seconds: an entry a search compared and a byte its comparison read, an entry of a list a key joined or left (rebuilt), and
/// an entry of a list a write copied because a shallow copy (or update's own copy) shared it. A playing client (Studio 0.748, real 64-bit
/// FNV-1a collisions, 208-byte keys at 256 to 8,192 a list, and 255 keys sharing a 64 KB prefix; one op on each of 20 clones): the oldest
/// key read 3.4 / 13.7 / 52.6 us at 256 / 1,024 / 4,096 keys (37.9 us at 8,192 read again and again), 557 to 892 us with the 64 KB
/// prefix; a key added 6.9 / 39.5 / 145.7 us, the oldest taken out 9.0 / 42.3 / 173.8 and the newest 7.1 / 30.3 / 126.1; the first write
/// after a clone 20 to 37 / 88 to 94 / 300 to 343 us whatever it wrote; update on its own list of 2,048 keys 290 to 306 us; Roblox's
/// search compares the keys byte by byte from the front. Fitted for the least relative error on the 41 rows (within x0.52 to 1.64; reads
/// of a list a client's cache holds come out dearer, of one it does not cheaper). A key added to a list of 8,192 so costs 0.3 ms, as a
/// client's 438 us does, and a list grows only as fast as a script can pay for it: r-engine sets no cap (a client kept 8,192 keys of one hash, the
/// most tried, so it has none up to there).
pub const SHARED_LIST_SCANNED: f64 = 5.2e-9;
pub const SHARED_COMPARED_BYTE: f64 = 0.031e-9;
pub const SHARED_LIST_REBUILT: f64 = 31e-9;
pub const SHARED_LIST_COPIED: f64 = 90e-9;
/// A string key's bytes, which a SharedTable call hashes once (a read, a write, increment, update, each string key a conversion walks, and
/// a key a slot split moves down, hashed again), and the bytes of a key a write or a conversion adds, which it copies in, in seconds a
/// byte. A playing client (Studio 0.748, os.clock, keys of 16 bytes to 4 MB, two and three sessions of each probe, the 8- or 16-byte row
/// of each call taken off): below 64 KB a read took 0.76 to 0.82 ns a byte, a hit and a miss and a key read again alike (Roblox hashes
/// the whole key on every call), an overwrite 0.78 to 0.84, a removal 0.89, increment 0.82 and update 0.81, a key added 1.14 and new(t)
/// 0.93 a key; a 3-byte key added and taken out beside a 1 MB key that shares its first slot took 793 us, beside one that does not 0.16.
/// Fitted for the least relative error on the 108 rows below 65,488 bytes, where a client's time steps (a key of 65,440 bytes read in 54
/// us, one of 65,488 in 83 to 98; within x0.79 to 1.19). From there a client takes longer, which these leave out (most likely a copy of
/// the key into a block of its own, inferred from the timings' shape, not observed): reads take x0.54 to 0.94 of it, writes x0.48 to 0.98,
/// increment x0.38 to 0.66 and update x0.26 to 0.53. An update whose callback is called again pays for its key again
/// (lua/shared_table.rs `update`).
pub const SHARED_KEY_BYTE: f64 = 0.81e-9;
pub const SHARED_KEY_ADDED_BYTE: f64 = 0.19e-9;
/// A string or buffer a SharedTable write stores (or update's result), in seconds: a byte copied below [`SHARED_LARGE_STRING`] bytes for a
/// string and [`SHARED_LARGE_BUFFER`] for a buffer, and from there a block and a byte (a client's time steps there, most likely as the
/// copy needs a block of its own, which is inferred from the timings, not observed: a string of 65,440 bytes written in 1.7 to 2.0 us, one
/// of 65,480 in 1.39 and one of 65,488 in 88 to 138; a buffer of 65,488 in 1.4 and one of 65,504 in 30 to 32; a key steps where a string
/// does, [`SHARED_KEY_BYTE`]). A playing client (Studio 0.748, os.clock, 16 bytes to 4 MB and a bisection of the step, three sessions): a
/// string 0.016 to 0.022 ns a byte below the step, 31 to 138 us at 64 KB and 322 to 781 at 1 MB; a buffer 0.011 below, 18 to 94 us at 64
/// KB and 165 to 556 at 1 MB (sessions up to 2.4x apart above the step). Fitted for the least relative error on the 156 rows (within x0.52
/// to 1.58 below the step, x0.36 to 2.93 from it).
pub const SHARED_COPIED_BYTE: f64 = 0.017e-9;
pub const SHARED_LARGE_STRING: usize = 65_488;
pub const SHARED_LARGE_BUFFER: usize = 65_504;
pub const SHARED_LARGE_COPY_BLOCK: f64 = 21.2e-6;
pub const SHARED_LARGE_COPY_BYTE: f64 = 0.44e-9;
/// A byte of a string or buffer a SharedTable conversion copies in (SharedTable.new, or a table written to a key), in seconds. A playing
/// client (Studio 0.748, new of 1 and of 16 entries of 16 bytes to 4 MB, two sessions): strings 0.17 ns a byte below 64 KB and 0.28 above,
/// buffers 0.16 and 0.12. Fitted for the least relative error on the 60 rows (within x0.31 to 3.1).
pub const SHARED_CONVERTED_BYTE: f64 = 0.25e-9;
/// A buffer a SharedTable read or a loop's step makes (a new buffer each time), in seconds: one of [`SHARED_LOADED_BUFFER_FROM`] bytes or
/// more (a block apart from Luau's pages), and a byte. A playing client (Studio 0.748, os.clock, 16 bytes to 4 MB, two and three
/// sessions): 48 ns at 16 bytes, 0.32 us at 256 and 2.4 to 3.5 at 1,024, 26 to 83 us at 64 KB and 279 to 371 at 1 MB; a loop's buffer
/// values alike. Fitted for the least relative error on the 86 rows of 1 KB and more (within x0.40 to 2.11).
pub const SHARED_LOADED_BUFFER: f64 = 2.5e-6;
pub const SHARED_LOADED_BUFFER_FROM: usize = 1024;
pub const SHARED_LOADED_BUFFER_BYTE: f64 = 0.47e-9;
/// A string a SharedTable read makes for a script (a read, update's old value) of [`SHARED_LARGE_STRING`] bytes or more, where a client's
/// reads step as its writes do, in seconds: a block and a byte. Below it the string is priced as the VM prices its own
/// ([`LUAU_STRING_BYTE`](super::LUAU_STRING_BYTE): a client's reads 0.13 to 0.18 ns a byte) plus [`SHARED_MADE_STRING`], and a loop's keys and values at any size
/// as the VM prices them alone (a client's 0.13 ns a byte, with no step). A playing client (Studio 0.748, os.clock, 16 bytes to 4 MB and a
/// bisection of the step, two and three sessions): 65,440 bytes read in 11.5 us, 65,488 in 71 to 104, 128 KB in 50, 1 MB in 294 to 357.
/// Fitted for the least relative error on the 38 rows from the step (within x0.42 to 1.85; the 40 rows from 1 KB below it come within
/// x0.76 to 1.29 of the VM's price).
pub const SHARED_LOADED_STRING: f64 = 26.1e-6;
pub const SHARED_LOADED_STRING_BYTE: f64 = 0.27e-9;
/// A string a SharedTable read makes for a script below [`SHARED_LARGE_STRING`] bytes (a read, update's old value; not a loop's step), on
/// top of the VM's price a byte, in seconds. A playing client (Studio 0.748, os.clock, 100,000-read batches, two runs): a 16-byte string
/// read by the short string key "k5" took 0.063-0.069 us at 10 entries and 0.076-0.081 at 100,000, by the integer key 5 0.088-0.099 and
/// 0.088-0.091, 0.038 to 0.048 us more than the same reads of a number; a 1 KB string 0.20-0.21 us (r-engine 0.19 before this price, 0.23 with
/// it).
pub const SHARED_MADE_STRING: f64 = 0.04e-6;
/// The object a SharedTable read or update's old value makes for a script (a loop's step: [`SHARED_LOOP_MADE_VALUE`]), in seconds: a value type's userdata (CFrame,
/// Color3, UDim2, EnumItem, BrickColor, Faces, Axes, Ray, the keypoints, the int16 types, ...), one of the wider value types (TweenInfo,
/// Region3, PhysicalProperties and Path2DControlPoint, lua/shared_table.rs `WIDE`), and a nested SharedTable's new handle; a number, a
/// boolean and a native vector make none. A playing client (Studio 0.748, os.clock, medians of 7 batches of 50,000 reads of the key "v" of
/// a two-entry table, two runs, us a read): a number 0.0234-0.0239, a Vector3 0.0242-0.0247; BrickColor 0.031-0.036, Faces 0.031-0.037,
/// Axes 0.037, Ray 0.038-0.043, CFrame 0.038-0.053, Color3 0.039-0.040, EnumItem 0.039, NumberSequenceKeypoint 0.039-0.040, UDim2
/// 0.041-0.043; PhysicalProperties 0.045-0.046, TweenInfo 0.047-0.053, Path2DControlPoint 0.046-0.053, Region3 0.056-0.059; a SharedTable
/// 0.057 (0.047 in an earlier probe). Part of each median is a client's collector (the batches' minimums are 0.027-0.032 for the userdata
/// types), which these include.
pub const SHARED_MADE_VALUE: f64 = 0.017e-6;
pub const SHARED_MADE_WIDE_VALUE: f64 = 0.03e-6;
pub const SHARED_MADE_HANDLE: f64 = 0.03e-6;
/// The object a SharedTable loop's step makes for a script, whatever its kind (a value type's userdata, a pooled value's copy, a
/// SharedTable's new handle), in seconds: a client's steps have no dearer kinds, as its reads do. A playing client (Studio 0.748,
/// os.clock, loops over 1,000 and 10,000 string-keyed entries, 20 to 200 a batch, two runs, us an entry beyond a loop over numbers,
/// 0.033 and 0.049): CFrame 0.024-0.026 at 1,000 and 0.023-0.026 at 10,000, Ray 0.019-0.020 and 0.011-0.020, TweenInfo
/// 0.022-0.023 and 0.020-0.023, Path2DControlPoint 0.020-0.022 and 0.018-0.025, a SharedTable 0.022 and 0.019-0.029.
pub const SHARED_LOOP_MADE_VALUE: f64 = 0.022e-6;
/// A SharedTable read by an integer key that finds a value, beyond a string key's, in seconds (update's old value too). A playing client
/// (Studio 0.748, os.clock, 100,000- and 50,000-read batches, two runs): a number or a boolean read by the key 5 took 0.049-0.052 us at 10
/// entries and at 100,000 alike, the key 500 of a 1,000-entry array 0.050-0.051, by the short string key "k5" 0.0245-0.0258 at 10 entries;
/// a missing key costs what a string key's miss does (0.019-0.029).
pub const SHARED_FOUND_INTEGER: f64 = 0.03e-6;
/// An empty array slot or hash node of a table a SharedTable conversion walks, in seconds. A playing client (Studio 0.748, os.clock, two
/// runs): SharedTable.new of `table.create(n)` holding one entry took 19.9-20.0 us at n = 100,000 and 196-213 at 1,000,000 (0.20 to
/// 0.21 ns a slot), of `{x = 1}` 0.33-0.37. Fitted up to 1,000,000 slots. From there a client's time a slot grows (the table's slots
/// pass a core's caches: 16 MB at 1,000,000): each slot of a conversion past [`SHARED_NEAR_SLOTS`] costs [`SHARED_FAR_SLOT`] more. A
/// playing client (Studio 0.747, a headless client, two sessions, 9 conversions of one table each, beside 2,000 to 20,000
/// unchanged part writes in the same sample): 23-38 us at 100,000 slots, 264-281 at 1,000,000, 951-1,291 at 2,000,000, 1,716-2,355 at
/// 3,000,000 and 2,847-5,197 at 4,000,000 (an earlier session's `table.create(4000000)` 4,634); r-engine charges
/// 20, 200, 1,100, 2,000 and 2,900 (x0.94 to x1.15 of the three sessions' geometric means). Only an array was measured, and an empty hash node is priced as an array slot.
pub const SHARED_EMPTY_SLOT: f64 = 0.2e-9;
pub const SHARED_NEAR_SLOTS: usize = 1_000_000;
pub const SHARED_FAR_SLOT: f64 = 0.7e-9;
/// An entry SharedTable.clear frees, the table alone holding it, in seconds. A playing client (Studio 0.748, os.clock, two runs each,
/// tables of `k<i>` keys): at 1,000 entries 37-41 us, cleared right after new, a frame after it or built by writes (60 tables), and
/// 25-26 in a sub-millisecond batch (20 tables); at 10,000 205-218 us (3 tables), 260-279 (3 tables) and 262-268 (5 tables) in
/// sub-millisecond batches, 355-361 (10 tables) and 453-478 made 10 frames before (5 tables); a shallow clone's 0.02 to 0.77 us at any
/// size. 40 ns sits at the top of the warm rows and the bottom of the cold ones: r-engine's 40 and 400 us are 1.44 to 1.95x a client's in
/// the sub-millisecond batches, 0.98 to 1.13x in the 37-41 and 355-361 us rows, 0.84 to 0.88x in the 453-478 us one, and 0.48 to
/// 0.72x of an earlier session's 554-596 us at 10,000 and 7,676-8,397 at 100,000, most likely a colder state (10 entries took 0.25
/// and 0.27 us, 1.6x under it).
pub const SHARED_CLEARED_ENTRY: f64 = 40e-9;

pub const REPLICATED_ATTRIBUTE: f64 = 0.28e-6;

/// What a GUI object's replicated write under a layer collector costs a server, as a share of its price out of one: a ScreenGui in
/// ReplicatedStorage or StarterGui against one in ServerStorage cost 0.12-0.13 us more for a Frame's BackgroundTransparency and
/// Size, 0.16-0.20 for its colours, 0.19-0.21 for a Text and 0.20-0.23 for an Image (three sessions with a client), where a Folder
/// in ReplicatedStorage against ServerStorage cost 0.17, 0.25-0.27, 0.31-0.34 and 0.29.
pub const REPLICATED_UNDER_LAYER: f64 = 0.7;

/// `Vector3:FuzzyEq` is still a Luau function of the engine (a host call, src/lua/vector3.luau), charged on top of what it counts, in
/// seconds as the other `R.Charge` figures: what Studio's rig frame read over the counts then (the bridge_ops probe, a match place's
/// client, three runs, six readings each: 35.9 ns against 19.3; no bench row)
pub const VECTOR_FUZZY_EQ: f64 = 16.5e-9;
