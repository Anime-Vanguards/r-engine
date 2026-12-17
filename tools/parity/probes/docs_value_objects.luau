-- The value objects' Value and Changed as Roblox's reference states them (expected/docs_value_objects.txt names the pages): each
-- holds its value, and Changed fires when the value is changed, with the new value
-- members: ObjectValue.Value, RayValue.Value, Vector3Value.Value
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Folder = Instance.new("Folder")
local Beam = Ray.new(Vector3.new(1, 2, 3), Vector3.new(0, 4, 0))
for Class, Value in { ObjectValue = Folder, RayValue = Beam, Vector3Value = Vector3.new(1, 2, 3) } do
	local Holder = Instance.new(Class)
	local Got = {}
	Holder.Changed:Connect(function(Now)
		table.insert(Got, Now)
	end)
	Holder.Value = Value
	task.wait()
	Holder.Value = Value
	task.wait()
	_G["Docs" .. Class] = `holds it {Holder.Value == Value}, Changed {#Got} time, with it {Got[1] == Value}`
end
for _, Class in { "ObjectValue", "RayValue", "Vector3Value" } do
	Show(Class, function()
		return _G["Docs" .. Class]
	end)
end
