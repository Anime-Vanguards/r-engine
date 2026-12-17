-- SecurityCapabilities as Roblox's reference states it: new from zero or more capabilities, Contains needing every
-- item (or every item of another set), Add and Remove returning new sets (duplicates not added twice, absent items
-- ignored, the original unchanged), both taking a set too, and fromCurrent returning a set. Each line runs on its
-- own, printing "error" if its calls raise one.
-- members: SecurityCapabilities.new, SecurityCapabilities:Contains
-- members: SecurityCapabilities:Add, SecurityCapabilities:Remove
-- not counted (only type, existence, no-error or a read-back): SecurityCapabilities.fromCurrent
local Cap = Enum.SecurityCapability
local function Line(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error"))
end

-- the page's example: Players, Animation, Basic
local Set = SecurityCapabilities.new(Cap.Players, Cap.Animation, Cap.Basic)
Line("new-type", function()
	return typeof(Set)
end)
-- "The set must contain all provided items to return true"
Line("contains-one", function()
	return Set:Contains(Cap.Players)
end)
Line("contains-all", function()
	return Set:Contains(Cap.Players, Cap.Animation, Cap.Basic)
end)
Line("contains-missing", function()
	return Set:Contains(Cap.Network)
end)
Line("contains-some-missing", function()
	return Set:Contains(Cap.Players, Cap.Network)
end)
Line("new-empty-contains", function()
	return SecurityCapabilities.new():Contains(Cap.Basic)
end)
-- Add: a new set; the original keeps its items
Line("add-type", function()
	return typeof(Set:Add(Cap.Network))
end)
Line("add-contains", function()
	return Set:Add(Cap.Network):Contains(Cap.Network, Cap.Players, Cap.Animation, Cap.Basic)
end)
Line("add-original-unchanged", function()
	Set:Add(Cap.Network)
	return Set:Contains(Cap.Network)
end)
-- "If you add SecurityCapability items that are already present, they are not duplicated": removing it once removes it
Line("add-duplicate-remove-once", function()
	return Set:Add(Cap.Players):Remove(Cap.Players):Contains(Cap.Players)
end)
-- Add with a set: the union of both sets
Line("add-set", function()
	return Set:Add(SecurityCapabilities.new(Cap.Network, Cap.UI)):Contains(Cap.Network, Cap.UI, Cap.Players, Cap.Animation, Cap.Basic)
end)
-- Remove: a new set; items not present are ignored
Line("remove", function()
	local Removed = Set:Remove(Cap.Players)
	return tostring(Removed:Contains(Cap.Players)) .. " " .. tostring(Removed:Contains(Cap.Animation, Cap.Basic))
end)
Line("remove-original-unchanged", function()
	Set:Remove(Cap.Players)
	return Set:Contains(Cap.Players)
end)
Line("remove-absent", function()
	return Set:Remove(Cap.Network):Contains(Cap.Players, Cap.Animation, Cap.Basic)
end)
Line("remove-set", function()
	local Without = Set:Remove(SecurityCapabilities.new(Cap.Players, Cap.Basic, Cap.Network))
	return tostring(Without:Contains(Cap.Players)) .. " " .. tostring(Without:Contains(Cap.Basic)) .. " " .. tostring(Without:Contains(Cap.Animation))
end)
-- Contains with a set: every item of the provided set
Line("contains-set", function()
	return SecurityCapabilities.new(Cap.Players, Cap.Animation, Cap.Basic, Cap.Network):Contains(Set)
end)
Line("contains-set-missing", function()
	return Set:Contains(SecurityCapabilities.new(Cap.Players, Cap.Network))
end)
Line("contains-empty-set", function()
	return Set:Contains(SecurityCapabilities.new())
end)
-- "Returns a new set of capabilities from the capabilities of the calling function"
Line("from-current-type", function()
	return typeof(SecurityCapabilities.fromCurrent())
end)
