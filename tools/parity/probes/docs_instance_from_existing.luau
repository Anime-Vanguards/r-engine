-- Instance.fromExisting as Roblox's reference states it (expected/docs_instance_from_existing.txt names the page): "a new
-- object with the same type and property values as an existing object", without the existing object's descendants, and a
-- new object "even if the existing object had Archivable set to false"
-- members: Instance.fromExisting
local function Check(Label, Existing)
	local Copy = Instance.fromExisting(Existing)
	print(Label .. "-returned " .. tostring(Copy ~= nil) .. " " .. tostring(Copy ~= Existing))
	if Copy == nil then
		return
	end
	print(Label .. "-class " .. Copy.ClassName)
	print(Label .. "-name " .. Copy.Name)
	print(Label .. "-value " .. P.num(Copy.Value))
	-- "This constructor will not copy any of the descendant Instances parented to the existing object"
	print(Label .. "-children " .. #Copy:GetChildren() .. " " .. #Existing:GetChildren())
end

local function Make(Archivable)
	local Existing = Instance.new("IntValue")
	Existing.Name = "Orig"
	Existing.Value = 7
	local Kid = Instance.new("Folder")
	Kid.Parent = Existing
	Existing.Archivable = Archivable
	return Existing
end

Check("archivable", Make(true))
Check("not-archivable", Make(false))
