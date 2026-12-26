-- parity: loopback physics=on
-- An R15's scale values under Model:ScaleTo, seen from both sides (src/lua/services.luau R.ScaleMembers): a server script
-- scales an R15 with an Accessory in the Workspace to 2 and back to 1, once with its parts' OriginalSizes and once made without them. Each
-- side prints which of the four scale values' Changed and Value signals fired and how often, then the values, the parts' sizes,
-- the OriginalSizes and HipHeight.
-- members: Model:ScaleTo, NumberValue.Value, Humanoid.HipHeight
local Names = { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale", "BodyTypeScale" }
local function G(Value)
	return string.format("%.5g", Value)
end
local function S(Value)
	return `{G(Value.X)},{G(Value.Y)},{G(Value.Z)}`
end
local Order = {}
local function Watch(Rig)
	local Humanoid = Rig:WaitForChild("Humanoid", 10)
	for _, Name in Names do
		local Value = Humanoid:WaitForChild(Name, 10)
		Value.Changed:Connect(function(New)
			table.insert(Order, `{Name}.Changed {G(New)}`)
		end)
		Value:GetPropertyChangedSignal("Value"):Connect(function()
			table.insert(Order, `{Name}.Value`)
		end)
	end
	Rig:WaitForChild("UpperTorso", 10):GetPropertyChangedSignal("Size"):Connect(function()
		table.insert(Order, "UpperTorso.Size")
	end)
	Humanoid:GetPropertyChangedSignal("HipHeight"):Connect(function()
		table.insert(Order, "HipHeight")
	end)
end
local function See(Rig, Case)
	table.sort(Order)
	print(`{Case} heard: {if #Order == 0 then "nothing" else table.concat(Order, ", ")}`)
	table.clear(Order)
	local Values = {}
	for _, Name in Names do
		table.insert(Values, G(Rig.Humanoid[Name].Value))
	end
	local Original = Rig.UpperTorso:FindFirstChild("OriginalSize")
	local Handle = Rig.Hat.Handle
	print(`{Case} values {table.concat(Values, " ")}, UpperTorso {S(Rig.UpperTorso.Size)} of {if Original then S(Original.Value) else "none"}, Handle {S(Handle.Size)}, HipHeight {G(Rig.Humanoid.HipHeight)}`)
end
local Cases = { "originals", "no originals" }
--- server
local function Make(Originals)
	local Rig = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	local Accessory, Handle, Attachment = Instance.new("Accessory"), Instance.new("Part"), Instance.new("Attachment")
	Accessory.Name, Handle.Name, Handle.Size, Attachment.Name = "Hat", "Handle", Vector3.new(1, 0.5, 1), "HatAttachment"
	Attachment.Parent, Handle.Parent, Accessory.Parent = Handle, Accessory, Rig
	for _, X in Rig:GetDescendants() do
		if X:IsA("BasePart") then
			X.Anchored = true
		elseif X:IsA("Vector3Value") and not Originals then
			X:Destroy()
		end
	end
	Rig.Name = if Originals then "Rig1" else "Rig2"
	Rig:PivotTo(CFrame.new(if Originals then 60 else 80, 20, 40))
	Rig.Parent = workspace
	return Rig
end
local Rigs = { Make(true), Make(false) }
P.player()
P.meet("there")
for Index, Case in Cases do
	Watch(Rigs[Index])
	P.meet(`{Case} watched`)
	See(Rigs[Index], `{Case}, before,`)
	for _, Scale in { 2, 1 } do
		P.meet(`{Case} {Scale}`)
		Rigs[Index]:ScaleTo(Scale)
		task.wait()
		task.wait()
		See(Rigs[Index], `{Case}, ScaleTo({Scale}),`)
		P.meet(`{Case} {Scale} done`)
		task.wait(0.5)
		P.meet(`{Case} {Scale} read`)
	end
end
--- client
P.meet("there")
for Index, Case in Cases do
	local Rig = workspace:WaitForChild(`Rig{Index}`, 10)
	Rig:WaitForChild("Hat", 10):WaitForChild("Handle", 10)
	Watch(Rig)
	P.meet(`{Case} watched`)
	See(Rig, `{Case}, before,`)
	for _, Scale in { 2, 1 } do
		P.meet(`{Case} {Scale}`)
		P.meet(`{Case} {Scale} done`)
		task.wait(0.4)
		See(Rig, `{Case}, ScaleTo({Scale}),`)
		P.meet(`{Case} {Scale} read`)
	end
end
