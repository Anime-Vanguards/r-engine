-- A CustomEvent's receivers when one is destroyed, taken out of the tree or cloned, or the event is, and a Camera's pivot: what GetPivot
-- answers after a write of CFrame and after PivotTo, what PivotTo does to Focus and to a part below the camera, and what it fires.
-- (The parity page's list of documented members has no CustomEvent or CustomEventReceiver.)
-- members: PVInstance:GetPivot, PVInstance:PivotTo, Camera.CFrame
local Lines, Heard = {}, {}
local BACK = false
local function Name(Item)
	return if typeof(Item) == "Instance" then Item.Name else tostring(Item)
end
local function Names(List)
	local Out = {}
	for Index, Item in List do
		Out[Index] = Item.Name
	end
	return table.concat(Out, " ")
end
local function Read(Label, Function)
	local Ok, Value = pcall(Function)
	return `{Label} {if Ok then tostring(Value) else "error " .. P.err(Value)}`
end
local function At(Frame)
	local X, Y, Z = Frame.Position.X, Frame.Position.Y, Frame.Position.Z
	return `{P.num(X)} {P.num(Y)} {P.num(Z)} look {P.f32s(Frame.LookVector.X, Frame.LookVector.Y, Frame.LookVector.Z)}`
end
local function Make(Parent)
	local Event = Instance.new("CustomEvent")
	Event.Name = "Event"
	Event.Parent = Parent
	local List = {}
	for _, Label in { "One", "Two", "Three" } do
		local Receiver = Instance.new("CustomEventReceiver")
		Receiver.Name = Label
		Receiver.Source = Event
		Receiver.Parent = Parent
		Receiver.SourceValueChanged:Connect(function(Value)
			table.insert(Heard, `{Label}={P.num(Value)}`)
		end)
		List[Label] = Receiver
	end
	Event:SetValue(0.25)
	return Event, List
end
local function HeardNow()
	task.wait()
	local Text = table.concat(Heard, " ")
	table.clear(Heard)
	return Text
end

local Cases = {
	{ "receiver destroyed", function(Parent, Say)
		local Event, List = Make(Parent)
		HeardNow()
		List.One:Destroy()
		Say(Read("source", function() return Name(List.One.Source) end))
		Say(Read("value", function() return List.One:GetCurrentValue() end))
		Say(`receivers {Names(Event:GetAttachedReceivers())}`)
		List.Two.Parent = nil
		Say(`taken out: receivers {Names(Event:GetAttachedReceivers())} value {List.Two:GetCurrentValue()}`)
		Event:SetValue(0.5)
		Say(`heard {HeardNow()}`)
		Say(Read("source set again", function()
			List.One.Source = Event
			return `{Name(List.One.Source)} receivers {Names(Event:GetAttachedReceivers())}`
		end))
	end },
	{ "event destroyed", function(Parent, Say)
		local Event, List = Make(Parent)
		HeardNow()
		Event:Destroy()
		Say(`heard {HeardNow()}`)
		Say(`source {Name(List.One.Source)} value {List.One:GetCurrentValue()} receivers {Names(Event:GetAttachedReceivers())}`)
		Event:SetValue(0.75)
		Say(`written: value {List.One:GetCurrentValue()} heard {HeardNow()}`)
	end },
	{ "event taken out", function(Parent, Say)
		local Event, List = Make(Parent)
		HeardNow()
		Event.Parent = nil
		Event:SetValue(0.75)
		Say(`source {Name(List.One.Source)} value {List.One:GetCurrentValue()} receivers {Names(Event:GetAttachedReceivers())} heard {HeardNow()}`)
	end },
	{ "tree destroyed", function(Parent, Say)
		local Event, List = Make(Parent)
		HeardNow()
		Parent:Destroy()
		Say(`source {Name(List.One.Source)} value {List.One:GetCurrentValue()} receivers {Names(Event:GetAttachedReceivers())}`)
	end },
	{ "clone", function(Parent, Say)
		local Event = Make(Parent)
		local Copy = Parent:Clone()
		Say(`source {Name(Copy.One.Source)} value {Copy.One:GetCurrentValue()} receivers {Names(Copy.Event:GetAttachedReceivers())}`)
		Say(`the first's receivers {Names(Event:GetAttachedReceivers())}`)
		Copy.One.Source = Copy.Event
		Say(`given its event: value {Copy.One:GetCurrentValue()}`)
		Copy:Destroy()
		HeardNow()
	end },
	{ "attached again", function(Parent, Say)
		local Event, List = Make(Parent)
		HeardNow()
		List.One.Source = Event
		Say(`the same source: receivers {Names(Event:GetAttachedReceivers())} heard {HeardNow()}`)
		List.One.Source = nil
		List.One.Source = Event
		Say(`off and on: receivers {Names(Event:GetAttachedReceivers())} heard {HeardNow()}`)
	end },
	{ "camera", function(Parent, Say)
		local Camera = Instance.new("Camera")
		Camera.Parent = Parent
		local Part = Instance.new("Part")
		Part.Anchored = true
		Part.CFrame = CFrame.new(10, 0, 0)
		Part.Parent = Camera
		Say(`new {At(Camera:GetPivot())}`)
		Camera.CFrame = CFrame.new(4, 5, 6) * CFrame.Angles(0, 0.5, 0)
		Camera.Focus = CFrame.new(4, 5, 0)
		Say(`cframe written {At(Camera:GetPivot())}`)
		local Fired = {}
		Camera.Changed:Connect(function(Property)
			table.insert(Fired, Property)
		end)
		Camera:PivotTo(CFrame.new(1, 2, 3))
		task.wait()
		Say(`pivoted: pivot {At(Camera:GetPivot())}`)
		Say(`pivoted: cframe {At(Camera.CFrame)}`)
		Say(`pivoted: focus {At(Camera.Focus)}`)
		Say(`pivoted: part {At(Part.CFrame)}`)
		table.sort(Fired)
		Say(`pivoted: fired {table.concat(Fired, " ")}`)
		Camera.CFrame = CFrame.new(7, 8, 9)
		Say(`cframe written again {At(Camera:GetPivot())}`)
	end },
}
local First, Last, Step = 1, #Cases, 1
if BACK then
	First, Last, Step = #Cases, 1, -1
end
for Index = First, Last, Step do
	local Parent = Instance.new("Folder")
	Parent.Name = "Receivers"
	Parent.Parent = game:GetService("ReplicatedStorage")
	local Out = {}
	Lines[Index] = Out
	local Ok, Reason = pcall(Cases[Index][2], Parent, function(Text)
		table.insert(Out, Text)
	end)
	if not Ok then
		table.insert(Out, `error {P.err(Reason)}`)
	end
	pcall(Parent.Destroy, Parent)
	HeardNow()
end
for Index, Case in Cases do
	for _, Line in Lines[Index] do
		print(`{Case[1]}: {Line}`)
	end
end
