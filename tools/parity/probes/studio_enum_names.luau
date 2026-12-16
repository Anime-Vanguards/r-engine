-- Enum lookups Roblox's reference leaves open, for a Studio recording: FromName with a name that is no listed item of the
-- enum but names a face (Enum.Axis "Top", which r-engine resolves to an item), with different case and with an empty
-- string; FromValue with a fraction, a string and nil; indexing an enum by a name it does not list; and the text of an
-- EnumItem, an Enum and the Enum global. Each line is the call's outcome (P.try) or a string.
-- members: Enum:FromName, Enum:FromValue, EnumItem.Name, EnumItem.Value, EnumItem.EnumType
local function Show(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		Parts[Index] = tostring(Parts[Index])
	end
	return table.concat(Parts, " ", 1, Parts.n)
end
print("from-name-axis-top " .. P.try(function()
	return Show(Enum.Axis:FromName("Top"))
end))
print("from-name-axis-front " .. P.try(function()
	return Show(Enum.Axis:FromName("Front"))
end))
print("from-name-lower " .. P.try(function()
	return Show(Enum.NormalId:FromName("top"))
end))
print("from-name-empty " .. P.try(function()
	return Show(Enum.NormalId:FromName(""))
end))
print("from-name-number " .. P.try(function()
	return Show(Enum.NormalId:FromName(1))
end))
print("from-value-fraction " .. P.try(function()
	return Show(Enum.NormalId:FromValue(1.5))
end))
print("from-value-string " .. P.try(function()
	return Show(Enum.NormalId:FromValue("1"))
end))
print("from-value-nil " .. P.try(function()
	return Show(Enum.NormalId:FromValue(nil))
end))
print("index-axis-top " .. P.try(function()
	return Show(Enum.Axis.Top)
end))
print("index-missing " .. P.try(function()
	return Show(Enum.NormalId.Sideways)
end))
print("index-missing-enum " .. P.try(function()
	return Show(Enum.NotAnEnum)
end))
print("tostring-item " .. tostring(Enum.NormalId.Top))
print("tostring-enum " .. tostring(Enum.NormalId))
print("tostring-enums " .. tostring(Enum))
print("item-set-name " .. P.try(function()
	(Enum.NormalId.Top :: any).Name = "Up"
	return "set"
end))
