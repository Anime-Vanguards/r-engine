-- parity: loopback
-- A TweenInfo attribute as a client gets it: on a folder there before the player joins (the join's copy) and written on one
-- after it (as a change), with fractions, an infinite time and RepeatCount -1 (times a float keeps exactly: TweenInfo.new
-- itself keeps its times as floats); then an equal TweenInfo set again (a change or not), a new one, and a removal.
local Storage = game:GetService("ReplicatedStorage")
local function Fields(Info)
	if typeof(Info) ~= "TweenInfo" then
		return typeof(Info)
	end
	return "TweenInfo " .. P.num(Info.Time) .. " " .. Info.EasingStyle.Name .. " " .. Info.EasingDirection.Name .. " " .. P.num(Info.RepeatCount)
		.. " " .. tostring(Info.Reverses) .. " " .. P.num(Info.DelayTime)
end
local function Infos()
	return {
		{ "Plain", TweenInfo.new(0.25, Enum.EasingStyle.Quad, Enum.EasingDirection.InOut, 2, true, 0.5) },
		{ "Eighths", TweenInfo.new(0.375, Enum.EasingStyle.Linear, Enum.EasingDirection.Out, 0, false, 0.125) },
		{ "Forever", TweenInfo.new(math.huge, Enum.EasingStyle.Elastic, Enum.EasingDirection.In, -1, false, 0) },
	}
end
local function Fill(Holder)
	for _, Case in Infos() do
		Holder:SetAttribute(Case[1], Case[2])
	end
end
local function List(Holder, Label)
	for _, Case in Infos() do
		local Value = Holder:GetAttribute(Case[1])
		print(Label .. " " .. Case[1] .. " " .. Fields(Value) .. (if Value == Case[2] then " equal" else " differs"))
	end
end
local function Heard(Holder)
	local Names = {}
	Holder.AttributeChanged:Connect(function(Name)
		table.insert(Names, Name)
	end)
	return Names
end
--- server
local Joined = Instance.new("Folder")
Joined.Name = "Joined"
Fill(Joined)
Joined.Parent = Storage
local Existing = Instance.new("Folder")
Existing.Name = "Existing"
Existing.Parent = Storage
P.player()
P.meet("ready")
Fill(Existing)
P.meet("set")
P.meet("listed")
local Mine = Heard(Existing)
Existing:SetAttribute("Plain", TweenInfo.new(0.25, Enum.EasingStyle.Quad, Enum.EasingDirection.InOut, 2, true, 0.5))
Existing:SetAttribute("Eighths", TweenInfo.new(2))
Existing:SetAttribute("Forever", nil)
task.wait()
print("server rewrites heard " .. table.concat(Mine, " "))
P.meet("rewritten")
--- client
local Joined = Storage:WaitForChild("Joined", 60)
local Existing = Storage:WaitForChild("Existing", 60)
local Changes = Heard(Existing)
P.meet("ready")
P.meet("set")
for _ = 1, 30 do
	task.wait()
end
List(Joined, "joined")
List(Existing, "existing")
table.sort(Changes)
print("existing heard " .. table.concat(Changes, " "))
table.clear(Changes)
P.meet("listed")
P.meet("rewritten")
for _ = 1, 30 do
	task.wait()
end
table.sort(Changes)
print("rewrites heard " .. table.concat(Changes, " "))
for _, Name in { "Plain", "Eighths", "Forever" } do
	print("rewritten " .. Name .. " " .. Fields(Existing:GetAttribute(Name)))
end
