-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	BoolValue = "Value",
	BrickColorValue = "Value",
	CFrameValue = "Value",
	Color3Value = "Value",
	DoubleConstrainedValue = "MaxValue MinValue Value",
	IntConstrainedValue = "MaxValue MinValue Value",
	IntValue = "Value",
	NumberValue = "Value",
	ObjectValue = "Value",
	RayValue = "Value",
	StringValue = "Value",
	Vector3Value = "Value",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "BoolValue", "BoolValue" },
	{ "BrickColorValue", "BrickColorValue" },
	{ "CFrameValue", "CFrameValue" },
	{ "Color3Value", "Color3Value" },
	{ "DoubleConstrainedValue", "DoubleConstrainedValue" },
	{ "IntConstrainedValue", "IntConstrainedValue" },
	{ "IntValue", "IntValue" },
	{ "NumberValue", "NumberValue" },
	{ "ObjectValue", "ObjectValue" },
	{ "RayValue", "RayValue" },
	{ "StringValue", "StringValue" },
	{ "Vector3Value", "Vector3Value" },
}
local function Show(Value)
	local Type = typeof(Value)
	if Type == "number" then
		return string.format("%.6g", Value)
	elseif Type == "string" then
		return string.format("%q", Value)
	elseif Type == "Instance" then
		return Value.ClassName
	elseif Type == "Content" then
		return "Content " .. Value.SourceType.Name .. " " .. tostring(Value.Uri)
	elseif Type == "table" then
		return "table of " .. #Value
	end
	return Type .. " " .. tostring(Value)
end
for _, Class in Classes do
	local Made, Object = pcall(Instance.new, Class[1])
	if not Made then
		print(Class[1] .. " not creatable")
		continue
	end
	for Declaring in string.gmatch(Class[2], "%S+") do
		for Property in string.gmatch(Properties[Declaring], "%S+") do
			local Read, Value = pcall(function()
				return (Object :: any)[Property]
			end)
			print(Class[1] .. "." .. Property .. " " .. (if Read then Show(Value) else "not readable"))
		end
	end
	Object:Destroy()
end
