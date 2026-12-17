-- An attribute holding a TweenInfo (the styling guide keeps transition timings as TweenInfo attributes of a token StyleSheet):
-- whether SetAttribute takes one on a StyleSheet and on any other instance, and what GetAttribute, GetAttributes, the
-- attribute signals and Clone give back (the same object or a copy, an equal TweenInfo counted as a change or not).
local function Show(Value)
	if Value == nil then
		return "nil"
	elseif typeof(Value) == "TweenInfo" then
		return "TweenInfo(" .. tostring(Value) .. ")"
	end
	return typeof(Value) .. "(" .. tostring(Value) .. ")"
end
local function Fields(Info)
	return P.num(Info.Time) .. " " .. tostring(Info.EasingStyle) .. " " .. tostring(Info.EasingDirection) .. " " .. P.num(Info.RepeatCount)
		.. " " .. tostring(Info.Reverses) .. " " .. P.num(Info.DelayTime)
end
P.sync()

for _, ClassName in { "StyleSheet", "Folder" } do
	local Holder = Instance.new(ClassName)
	local Info = TweenInfo.new(0.25, Enum.EasingStyle.Quad, Enum.EasingDirection.InOut, 2, true, 0.5)
	local Fired, Named = {}, 0
	Holder.AttributeChanged:Connect(function(Name)
		table.insert(Fired, Name)
	end)
	Holder:GetAttributeChangedSignal("Tween"):Connect(function()
		Named += 1
	end)
	print(ClassName, "set", P.try(function()
		Holder:SetAttribute("Tween", Info)
	end))
	local Read = Holder:GetAttribute("Tween")
	print(ClassName, "get", typeof(Read), Show(Read))
	print(ClassName, "fields", Fields(Read))
	print(ClassName, "given back", rawequal(Read, Info), Read == Info, "two reads", rawequal(Holder:GetAttribute("Tween"), Holder:GetAttribute("Tween")))
	local All = Holder:GetAttributes()
	print(ClassName, "list", typeof(All.Tween), Show(All.Tween), rawequal(All.Tween, Info), All.Tween == Info)
	task.wait()
	print(ClassName, "fired", table.concat(Fired, ","), Named)
	-- an equal TweenInfo, a new object
	Holder:SetAttribute("Tween", TweenInfo.new(0.25, Enum.EasingStyle.Quad, Enum.EasingDirection.InOut, 2, true, 0.5))
	task.wait()
	print(ClassName, "equal again", #Fired, Named)
	-- the same object again
	Holder:SetAttribute("Tween", Info)
	task.wait()
	print(ClassName, "same again", #Fired, Named)
	Holder:SetAttribute("Tween", TweenInfo.new(1))
	task.wait()
	print(ClassName, "changed", #Fired, Named, Show(Holder:GetAttribute("Tween")))
	local Copy = Holder:Clone()
	print(ClassName, "clone", Show(Copy:GetAttribute("Tween")), rawequal(Copy:GetAttribute("Tween"), Holder:GetAttribute("Tween")),
		Copy:GetAttribute("Tween") == Holder:GetAttribute("Tween"))
	Holder:SetAttribute("Tween", nil)
	task.wait()
	print(ClassName, "removed", Show(Holder:GetAttribute("Tween")), #Fired, Named)
end

-- other values a TweenInfo may hold (ones a float keeps exactly: TweenInfo.new itself keeps its times as floats)
local Part = Instance.new("Part")
for _, Case in {
	{ "eighths", TweenInfo.new(0.375, Enum.EasingStyle.Linear, Enum.EasingDirection.Out, 0, false, 0.125) },
	{ "forever", TweenInfo.new(math.huge, Enum.EasingStyle.Elastic, Enum.EasingDirection.In, -1, true, 0) },
	{ "default", TweenInfo.new() },
} do
	print("value", Case[1], P.try(function()
		Part:SetAttribute("V", Case[2])
	end), Fields(Part:GetAttribute("V")), Part:GetAttribute("V") == Case[2])
end
-- a TweenInfo beside other attributes, listed by name
Part:SetAttribute("A", 1)
Part:SetAttribute("B", TweenInfo.new(2))
local Names = {}
for Name, Value in Part:GetAttributes() do
	table.insert(Names, Name .. "=" .. typeof(Value))
end
table.sort(Names)
print("listed", table.concat(Names, " "))
-- the attribute name is still checked first, and other kinds are still refused
print("bad name", P.try(function()
	Part:SetAttribute("has space", TweenInfo.new())
end))
print("tween table", P.try(function()
	Part:SetAttribute("T", { TweenInfo.new() })
end))
