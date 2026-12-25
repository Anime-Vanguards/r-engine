-- parity: capture=hand
-- What a script gives an instance through a method, once Luau has collected every reference a script had to it: a CustomEvent's value
-- and receivers, a HapticEffect's waveform, a HumanoidDescription's layered accessories, a Camera's pivot and the
-- sounds' listener. Then what a clone has of them, and the order a CustomEvent fires its receivers in.
-- (The parity page's list of documented members has no CustomEvent, CustomEventReceiver or HapticEffect.)
-- members: HumanoidDescription:GetAccessories, HumanoidDescription:SetAccessories, SoundService:GetListener, SoundService:SetListener
local BACK = false
local SoundService = game:GetService("SoundService")
local Linear = Enum.KeyInterpolationMode.Linear
local Folder = Instance.new("Folder")
Folder.Name = "KeptValues"
Folder.Parent = game:GetService("ReplicatedStorage")
local Alive = setmetatable({}, { __mode = "v" })
local Heard = {}

local function Add(Class, Name, Parent)
	local New = Instance.new(Class)
	New.Name = Name
	New.Parent = Parent or Folder
	table.insert(Alive, New)
	return New
end
local function Attach(Event, Name, Parent)
	local Receiver = Add("CustomEventReceiver", Name, Parent)
	Receiver.Source = Event
	Receiver.SourceValueChanged:Connect(function(Value)
		table.insert(Heard, `{Name}={Value}`)
	end)
	return Receiver
end
local function HeardNow()
	task.wait()
	local Text = table.concat(Heard, " ")
	table.clear(Heard)
	return Text
end
local function Names(List)
	local Out = {}
	for Index, Item in List do
		Out[Index] = Item.Name
	end
	return table.concat(Out, " ")
end
local function Keys(Effect)
	local Out = {}
	for Index, Key in Effect:GetWaveformKeys() do
		Out[Index] = `{Key.Time}={Key.Value}`
	end
	return table.concat(Out, " ")
end
local function Worn(Description)
	local Out = {}
	for Index, Entry in Description:GetAccessories(true) do
		Out[Index] = `{Entry.AccessoryType.Name} {Entry.AssetId} order={Entry.Order} puffiness={Entry.Puffiness}`
	end
	return table.concat(Out, ", ")
end
local function Children(Parent)
	local Out = {}
	for Index, Child in Parent:GetChildren() do
		Out[Index] = `{Child.ClassName}:{Child.Name}`
	end
	return table.concat(Out, " ")
end
local function At(Frame)
	return if typeof(Frame) == "CFrame" then tostring(Frame.Position) else tostring(Frame)
end

-- Each case: what is made, and what is read once nothing refers to it (a table of lines)
local Cases = {
	{ "event", function()
		local Event = Add("CustomEvent", "Event")
		for _, Name in { "B", "A", "C" } do
			Attach(Event, Name)
		end
		Event:SetValue(0.25)
	end, function()
		local Event = Folder.Event
		local Lines = { `value {Folder.A:GetCurrentValue()} {Folder.B:GetCurrentValue()}`, `receivers {Names(Event:GetAttachedReceivers())}` }
		HeardNow()
		Event:SetValue(0.5)
		table.insert(Lines, `heard {HeardNow()}`)
		Folder.A:Destroy()
		table.insert(Lines, `receivers, one destroyed {Names(Event:GetAttachedReceivers())}`)
		return Lines
	end },
	{ "event clone", function()
		local Pair = Add("Folder", "Pair")
		local Event = Add("CustomEvent", "Event", Pair)
		Attach(Event, "Receiver", Pair)
		Event:SetValue(0.75)
	end, function()
		HeardNow()
		local Pair = Folder.Pair
		local Lines = {}
		local Lone = Pair.Receiver:Clone()
		Lone.Name = "Lone"
		Lone.Parent = Folder
		table.insert(Lines, `a receiver's clone: source {Lone.Source and Lone.Source:GetFullName()} value {Lone:GetCurrentValue()} receivers {Names(Pair.Event:GetAttachedReceivers())}`)
		Lone.SourceValueChanged:Connect(function(Value)
			table.insert(Heard, `Lone={Value}`)
		end)
		Pair.Event:SetValue(0.5)
		table.insert(Lines, `heard {HeardNow()}`)
		local Copy = Pair.Event:Clone()
		local Other = Instance.new("CustomEventReceiver")
		Other.Source = Copy
		table.insert(Lines, `an event's clone: value {Other:GetCurrentValue()} receivers {#Copy:GetAttachedReceivers()}`)
		local Both = Pair:Clone()
		table.insert(Lines, `a clone of both: own source {Both.Receiver.Source == Both.Event} value {Both.Receiver:GetCurrentValue()} receivers {Names(Both.Event:GetAttachedReceivers())}`)
		return Lines
	end },
	{ "haptic", function()
		local Effect = Add("HapticEffect", "Haptic")
		Effect.Type = Enum.HapticEffectType.Custom
		Effect:SetWaveformKeys({ FloatCurveKey.new(0.5, 1, Linear), FloatCurveKey.new(0, 0.25, Linear) })
	end, function()
		return { `waveform {Keys(Folder.Haptic)}`, `clone {Keys(Folder.Haptic:Clone())}` }
	end },
	{ "description", function()
		Add("HumanoidDescription", "Look"):SetAccessories({
			{ AccessoryType = Enum.AccessoryType.Jacket, AssetId = 7, Order = 2, IsLayered = true, Puffiness = 0.5 },
			{ AccessoryType = Enum.AccessoryType.Hat, AssetId = 8, IsLayered = false },
		}, true)
	end, function()
		return { `accessories {Worn(Folder.Look)}`, `children {Children(Folder.Look)}`, `clone {Worn(Folder.Look:Clone())}` }
	end },
	{ "camera", function()
		local Camera = Add("Camera", "View")
		Camera.CFrame = CFrame.new(4, 5, 6)
		Camera:PivotTo(CFrame.new(1, 2, 3))
	end, function()
		return { `pivot {At(Folder.View:GetPivot())} cframe {At(Folder.View.CFrame)}`, `clone pivot {At(Folder.View:Clone():GetPivot())}` }
	end },
	{ "listener", function()
		local Ear = Instance.new("Part") -- (not among those waited for: the listener may hold it)
		Ear.Name = "Ear"
		Ear.Parent = Folder
		SoundService:SetListener(Enum.ListenerType.ObjectCFrame, Ear)
	end, function()
		local Type, Value = SoundService:GetListener()
		local Lines = { `{Type} {Value}` }
		SoundService:SetListener(Enum.ListenerType.CFrame, CFrame.new(1, 2, 3))
		Type, Value = SoundService:GetListener()
		table.insert(Lines, `{Type} {At(Value)}`)
		return Lines
	end },
}
local First, Last, Step = 1, #Cases, 1
if BACK then
	First, Last, Step = #Cases, 1, -1
end
local Made = {}
for Index = First, Last, Step do
	local Done, Reason = pcall(Cases[Index][2])
	Made[Index] = if Done then nil else tostring(Reason)
end
-- (garbage makes the collector run: up to 10 s)
for _ = 1, 200 do
	for _ = 1, 5e4 do
		local _ = table.create(64, 0)
	end
	task.wait(0.05)
	if not next(Alive) then
		break
	end
end
local Left = {}
for _, Item in Alive do
	table.insert(Left, Item.Name)
end
table.sort(Left)
local Lines = {}
for Index = First, Last, Step do
	local Done, Read = pcall(Cases[Index][3])
	Lines[Index] = if Done then Read else { `error {Read}` }
end
print("references left", table.concat(Left, " "))
for Index, Case in Cases do
	if Made[Index] then
		print(Case[1], "not made", Made[Index])
	end
	for _, Line in Lines[Index] do
		print(Case[1], Line)
	end
end
Folder:Destroy()
