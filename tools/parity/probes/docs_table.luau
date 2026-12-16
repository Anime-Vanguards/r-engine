-- The table library as Roblox's reference states it (expected/docs_table.txt names the page): clear emptying a table it
-- keeps, clone's unfrozen shallow copy, concat's defaults and range, create's fill, find's init and nil, freeze's
-- shallow read-only table and isfrozen, both insert forms, maxn ignoring gaps, move's default destination, overlap and
-- return, pack's n field, remove's default position, shift and out-of-bounds nothing, sort with and without a
-- comparison and its invalid-order error, and unpack's defaults
-- members: table.clear, table.clone, table.concat, table.create, table.find, table.freeze, table.insert, table.isfrozen
-- members: table.maxn, table.move, table.pack, table.remove, table.sort, table.unpack
local function List(T, Count)
	local Out = {}
	for Index = 1, Count or #T do
		Out[Index] = if T[Index] == nil then "nil" else tostring(T[Index])
	end
	return table.concat(Out, " ")
end
local function Count(...)
	return select("#", ...)
end
local function Errors(Function, ...)
	return tostring(not pcall(Function, ...))
end

-- clear: every key set to nil, # returns 0, the same table kept
local Cleared = { 1, 2, 3, Key = "value" }
local Before = Cleared
table.clear(Cleared)
print("clear " .. P.num(#Cleared) .. " " .. tostring(next(Cleared) == nil) .. " " .. tostring(Cleared == Before))
Cleared[1] = "again"
print("clear-reuse " .. P.num(#Cleared) .. " " .. Cleared[1])
-- clone: "an unfrozen shallow copy"
local Inner = { "inner" }
local Source = { 1, 2, Name = "n", Inner = Inner }
local Copy = table.clone(Source)
print("clone " .. tostring(Copy ~= Source) .. " " .. List(Copy) .. " " .. Copy.Name .. " " .. tostring(Copy.Inner == Inner))
Copy[1] = 100
print("clone-independent " .. P.num(Source[1]))
print("clone-unfrozen " .. tostring(table.isfrozen(table.clone(table.freeze({ 1, 2 })))))
-- concat: sep defaults to "", i to 1, j to #t; i greater than j gives ""
local Letters = { "a", "b", "c", "d" }
print("concat [" .. table.concat(Letters) .. "] [" .. table.concat(Letters, ", ") .. "]")
print("concat-range [" .. table.concat(Letters, "-", 2, 3) .. "] [" .. table.concat(Letters, "-", 3) .. "] [" .. table.concat(Letters, "-", 3, 2) .. "]")
print("concat-numbers [" .. table.concat({ 1, 2, 3 }, "+") .. "] [" .. table.concat({ "x", 10, "y" }) .. "]")
print("concat-empty [" .. table.concat({}) .. "] [" .. table.concat({}, ",") .. "]")
-- create: count elements, filled with value when given, nil otherwise
local Filled = table.create(3, "x")
print("create-filled " .. P.num(#Filled) .. " " .. List(Filled))
local Empty = table.create(5)
print("create-empty " .. tostring(Empty[1] == nil and Empty[5] == nil and next(Empty) == nil))
print("create-zero " .. tostring(next(table.create(0, "x")) == nil))
-- find: the first occurrence from init (1 by default), nil when not found
local Haystack = { "a", "b", "c", "b" }
print("find " .. P.nums(table.find(Haystack, "b"), table.find(Haystack, "a"), table.find(Haystack, "b", 3), table.find(Haystack, "b", 2)))
print("find-none " .. P.nums(table.find(Haystack, "z"), table.find(Haystack, "a", 2), table.find({}, 1)))
-- freeze: returns the table, read-only; writing throws; the freeze is shallow
local Frozen = { 1, 2, Inner = { 1 } }
local Returned = table.freeze(Frozen)
print("freeze-returns " .. tostring(Returned == Frozen) .. " " .. tostring(table.isfrozen(Frozen)))
print("freeze-write " .. Errors(function()
	Frozen.New = 1
end) .. " " .. Errors(function()
	Frozen[1] = 5
end) .. " " .. Errors(function()
	Frozen.Inner = nil
end))
print("freeze-insert " .. Errors(table.insert, Frozen, 3) .. " " .. Errors(table.remove, Frozen) .. " " .. Errors(table.clear, Frozen))
print("freeze-unchanged " .. List(Frozen) .. " " .. P.num(#Frozen))
Frozen.Inner[1] = "changed"
print("freeze-shallow " .. Frozen.Inner[1] .. " " .. tostring(table.isfrozen(Frozen.Inner)))
print("isfrozen " .. tostring(table.isfrozen({})) .. " " .. tostring(table.isfrozen(table.freeze({}))))
-- insert at pos shifts t[pos]..t[#t] up; insert without pos appends at #t + 1
local Inserted = { 1, 2, 3 }
table.insert(Inserted, 2, "x")
print("insert-pos " .. List(Inserted))
table.insert(Inserted, 1, "first")
print("insert-first " .. List(Inserted))
table.insert(Inserted, "last")
print("insert-append " .. List(Inserted) .. " " .. P.num(#Inserted))
local Appended = {}
table.insert(Appended, "a")
table.insert(Appended, "b")
print("insert-empty " .. List(Appended))
-- maxn: the maximum numeric key, 0 with none; gaps ignored
print("maxn " .. P.nums(table.maxn({ 1, 2, 3 }), table.maxn({ [1] = 1, [10] = 2 }), table.maxn({}), table.maxn({ Key = 1 })))
print("maxn-sparse " .. P.nums(table.maxn({ [3] = true, [100] = true, [7] = true }), table.maxn({ [2.5] = true, [1] = true })))
-- move: dst[t], ..., dst[t + (b - a)] = src[a], ..., src[b]; dst defaults to src; may overlap; returns dst
local Moved = { 1, 2, 3, 4, 5 }
local MovedReturn = table.move(Moved, 2, 4, 1)
print("move-same " .. List(Moved) .. " " .. tostring(MovedReturn == Moved))
local Overlap = { 1, 2, 3, 4, 5 }
table.move(Overlap, 1, 3, 2)
print("move-overlap-up " .. List(Overlap))
local Destination = { "a" }
local DestinationReturn = table.move({ 1, 2, 3 }, 1, 3, 2, Destination)
print("move-other " .. List(Destination) .. " " .. tostring(DestinationReturn == Destination))
print("move-part " .. List(table.move({ 10, 20, 30, 40 }, 3, 4, 1, {})))
-- pack: keys 1, 2, ... and n, the number of arguments
local Packed = table.pack(1, nil, 3)
print("pack " .. P.num(Packed.n) .. " " .. List(Packed, 3))
print("pack-empty " .. P.num(table.pack().n) .. " " .. P.num(table.pack(nil).n) .. " " .. P.num(table.pack(nil, nil, nil).n))
-- remove: returns the removed value; shifts down; pos defaults to #t; nothing when pos is out of bounds
local Removed = { "a", "b", "c", "d" }
print("remove-last " .. table.remove(Removed) .. " " .. List(Removed))
print("remove-first " .. table.remove(Removed, 1) .. " " .. List(Removed))
print("remove-middle " .. table.remove({ 1, 2, 3 }, 2))
local Bounds = { 1, 2, 3 }
print("remove-out-of-bounds " .. P.num(Count(table.remove(Bounds, 10))) .. " " .. List(Bounds))
print("remove-empty " .. P.num(Count(table.remove({}))))
-- sort: by < without comp; comp(a, b) true when a must come first
local Numbers = { 5, 3, 8, 1, 9, 2 }
table.sort(Numbers)
print("sort " .. List(Numbers))
local Words = { "pear", "apple", "fig" }
table.sort(Words)
print("sort-strings " .. List(Words))
local Descending = { 5, 3, 8, 1, 9, 2 }
table.sort(Descending, function(A, B)
	return A > B
end)
print("sort-comp " .. List(Descending))
local ByField = { { N = 3 }, { N = 1 }, { N = 2 } }
table.sort(ByField, function(A, B)
	return A.N < B.N
end)
print("sort-field " .. ByField[1].N .. " " .. ByField[2].N .. " " .. ByField[3].N)
-- "The error invalid order function for sorting is thrown if both comp(a, b) and comp(b, a) return true"
local Bad = {}
for Index = 1, 64 do
	Bad[Index] = Index
end
local Ok, Message = pcall(table.sort, Bad, function()
	return true
end)
print("sort-invalid-order " .. tostring(not Ok and string.find(tostring(Message), "invalid order function for sorting", 1, true) ~= nil))
-- unpack: i defaults to 1, j to #list; returns list[i] .. list[j]
local Unpacked = { "a", "b", "c" }
print("unpack " .. P.num(Count(table.unpack(Unpacked))) .. " " .. table.concat({ table.unpack(Unpacked) }, " "))
print("unpack-i " .. table.concat({ table.unpack(Unpacked, 2) }, " "))
print("unpack-ij " .. table.concat({ table.unpack(Unpacked, 1, 2) }, " ") .. " / " .. table.concat({ table.unpack(Unpacked, 2, 2) }, " "))
local Padded = table.pack(table.unpack(Unpacked, 2, 5))
print("unpack-past-end " .. P.num(Padded.n) .. " " .. List(Padded, Padded.n))
