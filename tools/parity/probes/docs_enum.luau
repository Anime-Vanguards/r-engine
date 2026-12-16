-- Enum, EnumItem and Enums as Roblox's reference states them (expected/docs_enum.txt names the pages): GetEnumItems lists
-- every item of an enum (the items and values the enum pages list), each item's Name, Value and EnumType, FromName and
-- FromValue returning the matching item or nil, and GetEnums listing the enums reachable through the Enum global
-- members: Enum:GetEnumItems, Enum:FromName, Enum:FromValue, EnumItem.Name, EnumItem.Value, EnumItem.EnumType, Enums:GetEnums
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
-- an enum's items as "value=name", sorted by value (the page does not fix the array's order)
local function Items(EnumType)
	local List = EnumType:GetEnumItems()
	table.sort(List, function(A, B)
		return A.Value < B.Value
	end)
	local Parts = { tostring(#List) }
	for _, Item in List do
		table.insert(Parts, P.num(Item.Value) .. "=" .. Item.Name)
	end
	return table.concat(Parts, " ")
end

-- the items each enum page lists, with their values
Line("items-normalid", function()
	return Items(Enum.NormalId)
end)
Line("items-axis", function()
	return Items(Enum.Axis)
end)
Line("items-rotationorder", function()
	return Items(Enum.RotationOrder)
end)
Line("items-fontstyle", function()
	return Items(Enum.FontStyle)
end)
Line("items-typeof", function()
	local Kinds = {}
	for _, Item in Enum.NormalId:GetEnumItems() do
		Kinds[typeof(Item)] = true
	end
	local Names = {}
	for Kind in Kinds do
		table.insert(Names, Kind)
	end
	table.sort(Names)
	return table.concat(Names, ",")
end)
Line("items-enumtype", function()
	for _, Item in Enum.RotationOrder:GetEnumItems() do
		if Item.EnumType ~= Enum.RotationOrder then
			return "false " .. Item.Name
		end
	end
	return "true"
end)
-- Name, Value and EnumType of single items
Line("item-top", function()
	local Item = Enum.NormalId.Top
	return Item.Name .. " " .. P.num(Item.Value) .. " " .. tostring(Item.EnumType == Enum.NormalId)
end)
Line("item-front", function()
	local Item = Enum.NormalId.Front
	return Item.Name .. " " .. P.num(Item.Value) .. " " .. tostring(Item.EnumType == Enum.NormalId)
end)
Line("item-axis-z", function()
	local Item = Enum.Axis.Z
	return Item.Name .. " " .. P.num(Item.Value) .. " " .. tostring(Item.EnumType == Enum.Axis)
end)
Line("item-zyx", function()
	local Item = Enum.RotationOrder.ZYX
	return Item.Name .. " " .. P.num(Item.Value) .. " " .. tostring(Item.EnumType == Enum.RotationOrder)
end)
Line("item-italic", function()
	local Item = Enum.FontStyle.Italic
	return Item.Name .. " " .. P.num(Item.Value) .. " " .. tostring(Item.EnumType == Enum.FontStyle)
end)
Line("item-name-typeof", function()
	return type(Enum.NormalId.Top.Name) .. " " .. type(Enum.NormalId.Top.Value) .. " " .. typeof(Enum.NormalId.Top.EnumType)
end)
Line("item-enumtype-other", function()
	return tostring(Enum.NormalId.Top.EnumType == Enum.Axis)
end)
-- "The EnumItem whose Name matches the given string, or nil if no match exists"
Line("from-name", function()
	return tostring(Enum.NormalId:FromName("Top") == Enum.NormalId.Top)
end)
Line("from-name-zyx", function()
	return tostring(Enum.RotationOrder:FromName("ZYX") == Enum.RotationOrder.ZYX)
end)
Line("from-name-missing", function()
	return tostring(Enum.NormalId:FromName("Sideways"))
end)
-- (Enum.Axis:FromName("Top") is left to studio_enum_names: r-engine resolves it to an item, a legacy alias the pages don't list)
Line("from-name-other-enum", function()
	return tostring(Enum.RotationOrder:FromName("Top"))
end)
-- "The EnumItem whose integer value matches the given number, or nil if no match exists"
Line("from-value", function()
	return tostring(Enum.NormalId:FromValue(5) == Enum.NormalId.Front)
end)
Line("from-value-zero", function()
	return tostring(Enum.Axis:FromValue(0) == Enum.Axis.X)
end)
Line("from-value-three", function()
	return tostring(Enum.RotationOrder:FromValue(3) == Enum.RotationOrder.YXZ)
end)
Line("from-value-missing", function()
	return tostring(Enum.NormalId:FromValue(6))
end)
Line("from-value-negative", function()
	return tostring(Enum.Axis:FromValue(-1))
end)
-- "Returns an array containing all available Enums on Roblox"
Line("get-enums-kinds", function()
	local Kinds = {}
	for _, Item in Enum:GetEnums() do
		Kinds[typeof(Item)] = true
	end
	local Names = {}
	for Kind in Kinds do
		table.insert(Names, Kind)
	end
	table.sort(Names)
	return table.concat(Names, ",")
end)
Line("get-enums-has", function()
	local Wanted = { NormalId = false, Axis = false, RotationOrder = false, FontStyle = false }
	for _, Item in Enum:GetEnums() do
		if Item == Enum.NormalId then
			Wanted.NormalId = true
		elseif Item == Enum.Axis then
			Wanted.Axis = true
		elseif Item == Enum.RotationOrder then
			Wanted.RotationOrder = true
		elseif Item == Enum.FontStyle then
			Wanted.FontStyle = true
		end
	end
	return string.format("normalid=%s axis=%s rotationorder=%s fontstyle=%s", tostring(Wanted.NormalId), tostring(Wanted.Axis), tostring(Wanted.RotationOrder), tostring(Wanted.FontStyle))
end)
Line("get-enums-unique", function()
	local Seen = {}
	for _, Item in Enum:GetEnums() do
		if Seen[Item] then
			return "false"
		end
		Seen[Item] = true
	end
	return "true"
end)
Line("typeof", function()
	return typeof(Enum) .. " " .. typeof(Enum.NormalId) .. " " .. typeof(Enum.NormalId.Top)
end)
