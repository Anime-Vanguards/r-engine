-- SharedTable as Roblox's reference states it: the page's examples for new, size, clear, isFrozen, increment and
-- update, nested Luau tables becoming SharedTables, unsupported keys and values failing construction, distinct
-- SharedTables never comparing equal, shallow clones sharing nested tables and deep clones not, clones of frozen
-- tables not frozen, cloneAndFreeze freezing (deeply when asked), and every write to a frozen table raising an error
-- members: SharedTable.new, SharedTable.size, SharedTable.clear, SharedTable.clone, SharedTable.cloneAndFreeze
-- members: SharedTable.increment, SharedTable.isFrozen, SharedTable.update
local function Fails(Function, ...)
	return tostring(not pcall(Function, ...))
end

-- new(): a new, empty SharedTable
local Empty = SharedTable.new()
print("new-empty " .. typeof(Empty) .. " " .. P.num(SharedTable.size(Empty)))
-- the page's example: t.x = 1, t.y = 2, t.z = {"a", "b", "c"}
local Source = {}
Source.x = 1
Source.y = 2
Source.z = { "a", "b", "c" }
local St = SharedTable.new(Source)
print("new-values " .. P.num(St.x) .. " " .. P.num(St.y) .. " " .. St.z[1] .. St.z[2] .. St.z[3])
-- "If the Luau table contains any table as a value, that table is converted into a new SharedTable"
print("new-nested-type " .. typeof(St.z))
print("new-size " .. P.num(SharedTable.size(St)))
-- keys: strings or nonnegative integers below 2^32; values: booleans, numbers, vectors, strings, SharedTables, data types
print("new-mixed " .. tostring(pcall(SharedTable.new, { [0] = true, [1] = 2.5, Name = "s", V = vector.create(1, 2, 3), C = Color3.new(1, 0, 0) })))
-- "If the provided Luau table contains any keys or values that cannot be stored ... construction ... fails"
print("new-bad-key-boolean " .. Fails(SharedTable.new, { [true] = 1 }))
print("new-bad-key-negative " .. Fails(SharedTable.new, { [-1] = 1 }))
print("new-bad-key-fraction " .. Fails(SharedTable.new, { [1.5] = 1 }))
print("new-bad-key-table " .. Fails(SharedTable.new, { [{}] = 1 }))
print("new-bad-value-function " .. Fails(SharedTable.new, { f = function() end }))

-- size: the page's example, 3 then 2 after st[2] = nil
local Letters = SharedTable.new({ "a", "b", "c" })
print("size " .. P.num(SharedTable.size(Letters)))
Letters[2] = nil
print("size-after-remove " .. P.num(SharedTable.size(Letters)))
-- clear: 3, then 0
local ToClear = SharedTable.new({ "a", "b", "c" })
SharedTable.clear(ToClear)
print("clear " .. P.num(SharedTable.size(ToClear)))
-- "different SharedTable objects never compare equal, even if they have contents that would compare equal"
print("distinct-not-equal " .. tostring(SharedTable.new({ 1 }) == SharedTable.new({ 1 })))

-- increment: adds delta and returns the original value
local Counter = SharedTable.new()
Counter["x"] = 1
local Old = SharedTable.increment(Counter, "x", 1)
print("increment " .. P.num(Old) .. " " .. P.num(Counter.x))
print("increment-negative " .. P.num(SharedTable.increment(Counter, "x", -5)) .. " " .. P.num(Counter.x))
-- "An element with the specified key must exist ... and it must be of type number"
local Texts = SharedTable.new({ s = "text" })
print("increment-not-number-fails " .. Fails(SharedTable.increment, Texts, "s", 1))
-- update: the function receives the current value and returns the new one
local Updated = SharedTable.new({ x = "a" })
local Seen
SharedTable.update(Updated, "x", function(Value)
	Seen = Value
	return Value .. ",x"
end)
print("update " .. tostring(Seen) .. " " .. Updated.x)
-- the page's pair: increment and update have the same effect
local Pair = SharedTable.new()
Pair["x"] = 1
SharedTable.update(Pair, "x", function(Value)
	return Value + 1
end)
print("update-number " .. P.num(Pair.x))

-- isFrozen and cloneAndFreeze: the page's example
local St1 = SharedTable.new({ "a", "b", "c" })
print("is-frozen-new " .. tostring(SharedTable.isFrozen(St1)))
local St2 = SharedTable.cloneAndFreeze(St1)
print("is-frozen-clone-and-freeze " .. tostring(SharedTable.isFrozen(St2)))
print("frozen-contents " .. St2[1] .. St2[2] .. St2[3])
-- "An attempt to modify a frozen SharedTable will raise an error"
print("frozen-write-fails " .. Fails(function()
	St2[1] = "z"
end) .. " " .. St2[1])
print("frozen-clear-fails " .. Fails(SharedTable.clear, St2) .. " " .. P.num(SharedTable.size(St2)))
local FrozenCounter = SharedTable.cloneAndFreeze(SharedTable.new({ n = 1 }))
print("frozen-increment-fails " .. Fails(SharedTable.increment, FrozenCounter, "n", 1) .. " " .. P.num(FrozenCounter.n))
print("frozen-update-fails " .. Fails(SharedTable.update, FrozenCounter, "n", function(Value)
	return Value + 1
end) .. " " .. P.num(FrozenCounter.n))
-- "Regardless, the newly created clones are not frozen"
local Thawed = SharedTable.clone(St2)
print("clone-of-frozen " .. tostring(SharedTable.isFrozen(Thawed)) .. " " .. typeof(Thawed))

-- shallow clone: "both the original SharedTable and the clone SharedTable will refer to the same SharedTable"
local Outer = SharedTable.new({ inner = { "a" }, n = 1 })
local Shallow = SharedTable.clone(Outer)
Shallow.inner[1] = "shared"
Shallow.n = 2
print("clone-shallow " .. Outer.inner[1] .. " " .. P.num(Outer.n))
local ShallowFalse = SharedTable.clone(Outer, false)
ShallowFalse.inner[1] = "shared-again"
print("clone-shallow-false " .. Outer.inner[1])
-- deep clone: "there is no state shared between the original SharedTable and the clone"
local Deep = SharedTable.clone(Outer, true)
Deep.inner[1] = "deep"
print("clone-deep " .. Outer.inner[1] .. " " .. Deep.inner[1])
-- "If a deep clone is requested, then all of the cloned SharedTable objects are frozen"
local FrozenDeep = SharedTable.cloneAndFreeze(Outer, true)
print("freeze-deep " .. tostring(SharedTable.isFrozen(FrozenDeep)) .. " " .. tostring(SharedTable.isFrozen(FrozenDeep.inner)))
local FrozenShallow = SharedTable.cloneAndFreeze(Outer)
print("freeze-shallow " .. tostring(SharedTable.isFrozen(FrozenShallow)) .. " " .. tostring(SharedTable.isFrozen(FrozenShallow.inner)))
