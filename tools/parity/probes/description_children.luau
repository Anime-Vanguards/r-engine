-- The children a HumanoidDescription keeps its accessories, body parts and make-up in (AccessoryDescription, BodyPartDescription,
-- MakeupDescription): which a new one has, what a write of a property and SetAccessories make of them, whether the ones there are
-- used again, and what the description's properties and GetAccessories read once a script writes, adds, takes out or destroys one.
-- members: HumanoidDescription:GetAccessories, HumanoidDescription:SetAccessories, HumanoidDescription.HatAccessory
-- (The parity page's list of documented members has no AccessoryDescription, BodyPartDescription or MakeupDescription: their
-- AccessoryType, AssetId, IsLayered, Order, Position, Puffiness, Rotation, Scale, BodyPart and Color are read here and in no
-- `members` line.)
local BACK = false
local Type = Enum.AccessoryType
local FIELDS = {
	AccessoryDescription = { "AccessoryType", "AssetId", "IsLayered", "Order", "Puffiness", "Position", "Rotation", "Scale" },
	BodyPartDescription = { "BodyPart", "AssetId", "Color", "HeadShape" },
	MakeupDescription = { "MakeupType", "AssetId", "Order" },
}
local function Show(Value)
	if typeof(Value) == "Vector3" then
		return `({P.num(Value.X)} {P.num(Value.Y)} {P.num(Value.Z)})`
	elseif typeof(Value) == "Color3" then
		return `({P.f32s(Value.R, Value.G, Value.B)})`
	elseif typeof(Value) == "EnumItem" then
		return Value.Name
	elseif type(Value) == "number" then
		return P.num(Value)
	end
	return tostring(Value)
end
local function Fields(Child)
	local Out = {}
	for Index, Field in FIELDS[Child.ClassName] or {} do
		local Ok, Value = pcall(function() return Child[Field] end)
		Out[Index] = if Ok then Show(Value) else "?"
	end
	return `{Child.ClassName}{if Child.Name ~= Child.ClassName then ":" .. Child.Name else ""}[{table.concat(Out, " ")}]`
end
local function Children(Description)
	local Out = {}
	for Index, Child in Description:GetChildren() do
		Out[Index] = Fields(Child)
	end
	return `{#Out} {table.concat(Out, " ")}`
end
local function Worn(Description)
	local Out = {}
	for Index, Entry in Description:GetAccessories(true) do
		Out[Index] = `{Entry.AccessoryType.Name}:{Entry.AssetId}{if Entry.IsLayered then ` layered {Entry.Order}` else ""}`
	end
	return table.concat(Out, ", ")
end
local function Texts(Description)
	return `hat "{Description.HatAccessory}" hair "{Description.HairAccessory}" back "{Description.BackAccessory}"`
end
local function New()
	return Instance.new("HumanoidDescription")
end
local function Try(Function)
	local Ok, Value = pcall(Function)
	return if Ok then tostring(Value) else "error " .. P.err(Value)
end

local Cases = {
	{ "new", function(Say)
		Say(Children(New()))
		for _, Class in { "AccessoryDescription", "BodyPartDescription", "MakeupDescription" } do
			Say(Fields(Instance.new(Class)))
		end
	end },
	{ "property", function(Say)
		local Description = New()
		local Added = {}
		Description.ChildAdded:Connect(function(Child) table.insert(Added, Show(Child.AssetId)) end)
		Description.HatAccessory = "10, 11"
		Say(Children(Description))
		local First, Second = Description:GetChildren()[1], Description:GetChildren()[2]
		Description.HatAccessory = "11,12"
		Say(Children(Description))
		local Now = Description:GetChildren()
		Say(`the same instances {First ~= nil and table.find(Now, First) ~= nil} {Second ~= nil and table.find(Now, Second) ~= nil}`)
		Description.BackAccessory = "13"
		Description.HatAccessory = "14"
		Say(Children(Description))
		Description.HatAccessory = ""
		Say(Children(Description))
		task.wait()
		Say(`added {table.concat(Added, " ")}`)
	end },
	{ "body", function(Say)
		local Description = New()
		Description.Head = 5
		Say(Children(Description))
		Description.HeadColor = Color3.new(1, 0, 0)
		Description.LeftArm = 7
		Say(Children(Description))
		Description.Head = 0
		Say(Children(Description))
		local Other = New()
		Other.TorsoColor = Color3.new(0, 1, 0)
		Other.Face = 6
		Other.Shirt = 8
		Other.HeightScale = 2
		Say(Children(Other))
	end },
	{ "set", function(Say)
		local Description = New()
		Description.HatAccessory = "10"
		local Hat = Description:GetChildren()[1]
		Description:SetAccessories({
			{ AccessoryType = Type.Hat, AssetId = 10 },
			{ AccessoryType = Type.Shirt, AssetId = 14, IsLayered = true, Order = 3, Puffiness = 0.5 },
			{ AccessoryType = Type.Back, AssetId = 17, Position = Vector3.new(1, 2, 3), Rotation = Vector3.new(0, 90, 0), Scale = Vector3.new(2, 2, 2) },
		}, true)
		Say(Children(Description))
		Say(`the same hat {Hat ~= nil and Hat.Parent == Description}`)
		Description:SetAccessories({ { AccessoryType = Type.Jacket, AssetId = 15, Order = 1 } }, false)
		Say(Children(Description))
		Description:SetAccessories({}, true)
		Say(Children(Description))
	end },
	{ "written", function(Say)
		local Description = New()
		Description.HatAccessory = "10,11"
		local Fired = {}
		Description.Changed:Connect(function(Property) table.insert(Fired, Property) end)
		local First, Second = Description:GetChildren()[1], Description:GetChildren()[2]
		if not Second then
			return Say("no children")
		end
		First.AssetId = 99
		Say(`asset {Texts(Description)} worn {Worn(Description)}`)
		First.AccessoryType = Type.Hair
		Say(`type {Texts(Description)} worn {Worn(Description)}`)
		Second.IsLayered = true
		Second.Order = 4
		Say(`layered {Texts(Description)} worn {Worn(Description)}`)
		task.wait()
		Say(`fired {table.concat(Fired, " ")}`)
	end },
	{ "taken out", function(Say)
		local Description = New()
		Description.HatAccessory = "10,11,12"
		local All = Description:GetChildren()
		if #All < 3 then
			return Say("no children")
		end
		All[1]:Destroy()
		Say(`destroyed {Texts(Description)} worn {Worn(Description)}`)
		All[2].Parent = nil
		Say(`parent nil {Texts(Description)} worn {Worn(Description)}`)
		Description:ClearAllChildren()
		Say(`cleared {Texts(Description)} worn {Worn(Description)}`)
	end },
	{ "added", function(Say)
		local Description = New()
		Description.HatAccessory = "10"
		local Child = Instance.new("AccessoryDescription")
		Child.AccessoryType = Type.Hat
		Child.AssetId = 77
		Child.Parent = Description
		Say(`rigid {Texts(Description)} worn {Worn(Description)}`)
		local Layered = Instance.new("AccessoryDescription")
		Layered.AccessoryType = Type.Jacket
		Layered.AssetId = 78
		Layered.IsLayered = true
		Layered.Order = 2
		Layered.Parent = Description
		Say(`layered {Texts(Description)} worn {Worn(Description)}`)
		local Body = Instance.new("BodyPartDescription")
		Say(Try(function()
			Body.BodyPart = Enum.BodyPart.Head
			Body.AssetId = 88
			Body.Color = Color3.new(0, 0, 1)
			Body.Parent = Description
			return `head {Description.Head} color {Show(Description.HeadColor)}`
		end))
		Description.HatAccessory = "10"
		Say(`written {Children(Description)}`)
	end },
	{ "clone", function(Say)
		local Description = New()
		Description.HatAccessory = "10"
		Description:SetAccessories({ { AccessoryType = Type.Jacket, AssetId = 15, Order = 1, Puffiness = 0.5 } }, false)
		Description.Head = 5
		local Copy = Description:Clone()
		Say(`{Children(Copy)} worn {Worn(Copy)} head {Copy.Head}`)
		Copy.HatAccessory = "20"
		Say(`{Texts(Description)} the copy's {Texts(Copy)}`)
		local Alone = New()
		Alone.HatAccessory = "10"
		local Child = Alone:GetChildren()[1]
		if Child then
			Child.Archivable = false
			Say(`not archivable: worn {Worn(Alone:Clone())} {Texts(Alone:Clone())}`)
		end
	end },
}
local First, Last, Step = 1, #Cases, 1
if BACK then
	First, Last, Step = #Cases, 1, -1
end
local Lines = {}
for Index = First, Last, Step do
	local Out = {}
	Lines[Index] = Out
	local Ok, Reason = pcall(Cases[Index][2], function(Text)
		table.insert(Out, Text)
	end)
	if not Ok then
		table.insert(Out, `error {P.err(Reason)}`)
	end
end
for Index, Case in Cases do
	for _, Line in Lines[Index] do
		print(`{Case[1]}: {Line}`)
	end
end
