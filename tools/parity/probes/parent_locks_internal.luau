-- A Parent write of InsertService and VoiceChatInternal, as parent_locks.luau makes the other services'. In a probe of its own, as a
-- Studio recording names neither.
-- the place's name differs between engines
local function Escape(Text)
	return (string.gsub(Text, "%p", "%%%0"))
end
local function Clean(Text)
	local Game = Escape(game.Name)
	Text = string.gsub(Text, "current parent: " .. Game .. ",", "current parent: <game>,")
	Text = string.gsub(Text, "of " .. Game .. " is locked", "of <game> is locked")
	Text = string.gsub(Text, "new parent " .. Game .. "$", "new parent <game>")
	return Text
end
local function Try(Function)
	return Clean(P.try(Function))
end
local Target = Instance.new("Folder")
Target.Name = "Target"

-- the parent it has, another (nil, or Target when it has none), itself; a write that went through is put back
local function Writes(Label, Object, Movable)
	local Old = Object.Parent
	local Same = Try(function()
		Object.Parent = Old
	end)
	local Other = "skipped"
	if Movable then
		local New = if Old == nil then Target else nil
		Other = Try(function()
			Object.Parent = New
		end)
		if Object.Parent ~= Old then
			Other ..= " (moved: put back " .. Try(function()
				Object.Parent = Old
			end) .. ")"
		end
	end
	local Self = Try(function()
		Object.Parent = Object
	end)
	print(Label .. " | same " .. Same .. " | other " .. Other .. " | self " .. Self)
end

for _, Name in { "InsertService", "VoiceChatInternal" } do
	local Ok, Service = pcall(game.GetService, game, Name)
	if not Ok or Service == nil then
		print(Name .. " get " .. P.try(game.GetService, game, Name))
	else
		Writes(Name, Service, true)
	end
end

