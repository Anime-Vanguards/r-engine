-- parity: loopback
-- What Player:ClearCharacterAppearance does with each item it takes out of a character, on a server and on a client of its own:
-- whether Destroying fires, whether what the item holds stays in it, and whether it can go back in (a destroyed one can't).
-- members: Player:ClearCharacterAppearance, Instance.Destroying
local Players = game:GetService("Players")
local Classes = { "Accessory", "Shirt", "Pants", "CharacterMesh", "BodyColors", "ShirtGraphic" }
local function Rig(Name, At)
	local Model = Instance.new("Model")
	Model.Name = Name
	for Part, Offset in { HumanoidRootPart = Vector3.zero, Torso = Vector3.zero, Head = Vector3.new(0, 1.5, 0) } do
		local Made = Instance.new("Part")
		Made.Name, Made.Size, Made.Position, Made.Anchored, Made.Parent = Part, Vector3.one, At + Offset, true, Model
	end
	Model.PrimaryPart = Model:FindFirstChild("HumanoidRootPart")
	Instance.new("Humanoid").Parent = Model
	Model.Parent = workspace
	return Model
end
local function Check(Player, Name, At)
	local Lines = {}
	local Model = Rig(Name, At)
	Player.Character = Model
	local Items, Gone = {}, {}
	for _, Class in Classes do
		local Item = Instance.new(Class)
		Item.Name = Class
		local Held = Instance.new(if Class == "Accessory" then "Part" else "Folder")
		Held.Name = if Class == "Accessory" then "Handle" else "Held"
		Held.Parent = Item
		Item.Destroying:Connect(function() Gone[Class] = (Gone[Class] or 0) + 1 end)
		Item.Parent = Model
		Items[Class] = Item
	end
	task.wait(0.5)
	for Round = 1, 2 do
		Player:ClearCharacterAppearance()
		local At = {}
		for _, Class in Classes do At[Class] = if Items[Class].Parent then "in " .. Items[Class].Parent.Name else "out" end
		task.wait(0.5)
		for _, Class in Classes do
			local Item = Items[Class]
			local Destroyed, Children = Gone[Class] or 0, #Item:GetChildren()
			local Ok, Error = pcall(function() Item.Parent = Model end)
			table.insert(Lines, `{Class}, clear {Round}: {At[Class]}, Destroying {Destroyed} times, {Children} children, back in {if Ok then tostring(Item.Parent == Model) else tostring(Error)}`)
		end
		task.wait(0.5)
	end
	Player.Character = nil
	Model:Destroy()
	return Lines
end
--- server
Players.CharacterAutoLoads = false
for _, Line in Check(P.player(), "ServerRig", Vector3.new(0, 300, 0)) do print(Line) end
--- client
task.wait(6)
for _, Line in Check(Players.LocalPlayer, "ClientRig", Vector3.new(0, 700, 0)) do print(Line) end
