-- AvatarCreationService's three ValidateUGC methods called on a client: what a call answers in the end, which arguments it looks at
-- before the limit the three share, and how long that limit holds.
P.sync()
local Service = game:GetService("AvatarCreationService")
local Player = game:GetService("Players").LocalPlayer
-- (r-engine's own player has the id 1, as other numbers in an answer are: a short id stays)
local Id = tostring(Player.UserId)
local function Hide(Said)
	Said = string.gsub(Said, Player.Name, "<player>")
	return if #Id > 4 then (string.gsub(Said, Id, "<id>")) else Said
end
local function Text(Value)
	local Kind = typeof(Value)
	if Kind == "table" then
		local Parts = {}
		for Key, Entry in Value do
			table.insert(Parts, `{Key}={Text(Entry)}`)
		end
		table.sort(Parts)
		return `\{{table.concat(Parts, ", ")}}`
	elseif Kind == "Instance" then
		return `{Value.ClassName}`
	end
	return `{Kind} {Hide(tostring(Value))}`
end
local function Say(Name, Method, ...)
	local Args = table.pack(...)
	local Started, Done = os.clock(), nil
	task.spawn(function()
		local Answer = table.pack(pcall(Service[Method], Service, table.unpack(Args, 1, Args.n)))
		local Parts = {}
		for Index = 1, Answer.n do
			Parts[Index] = Text(Answer[Index])
		end
		Done = table.concat(Parts, " | ")
	end)
	if Done then
		print(Name, "at once", Done)
		return
	end
	while not Done and os.clock() - Started < 12 do
		task.wait()
	end
	print(Name, if Done then `after a wait {Done}` else "still waiting after 12 s")
end
local Folder, Description, Model, Part = Instance.new("Folder"), Instance.new("HumanoidDescription"), Instance.new("Model"), Instance.new("MeshPart")
Part.Parent = Model
local Accessory = Instance.new("Accessory")
task.wait(2.5)
Say("body part, a Folder", "ValidateUGCBodyPartAsync", Player, Folder, Enum.BodyPart.Head)
Say("accessory right after it", "ValidateUGCAccessoryAsync", Player, Accessory, Enum.AccessoryType.Hat)
Say("full body right after it", "ValidateUGCFullBodyAsync", Player, Description)
task.wait(2.5)
Say("accessory, a Folder", "ValidateUGCAccessoryAsync", Player, Folder, Enum.AccessoryType.Hat)
task.wait(2.5)
Say("accessory, an empty Accessory", "ValidateUGCAccessoryAsync", Player, Accessory, Enum.AccessoryType.Hat)
task.wait(2.5)
Say("body part, a Model", "ValidateUGCBodyPartAsync", Player, Model, Enum.BodyPart.Head)
task.wait(2.5)
Say("full body, an empty description", "ValidateUGCFullBodyAsync", Player, Description)
task.wait(2.5)
Say("full body, no description", "ValidateUGCFullBodyAsync", Player, nil)
Say("body part after it", "ValidateUGCBodyPartAsync", Player, Folder, Enum.BodyPart.Head)
task.wait(1)
Say("body part a second later", "ValidateUGCBodyPartAsync", Player, Folder, Enum.BodyPart.Head)
