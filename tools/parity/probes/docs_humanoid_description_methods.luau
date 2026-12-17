-- HumanoidDescription's methods and events as Roblox's reference states them (expected/docs_humanoid_description_methods.txt
-- names the page): AddEmote (several ids under one name), GetEmotes' name -> ids dictionary, SetEmotes replacing the
-- set, RemoveEmote dropping every id of a name (no error and no EmotesChanged for an unknown name), EmotesChanged
-- firing with the new table (also when AddEmote repeats a name and id), SetEquippedEmotes from names (index = slot) or
-- from {Slot, Name} tables, GetEquippedEmotes, EquippedEmotesChanged firing with the equipped list (the page's
-- example: "We have 2 emotes equipped"), and SetAccessories/GetAccessories putting an entry with no Order in the rigid
-- property its AccessoryType names
-- members: HumanoidDescription:AddEmote, HumanoidDescription:GetEmotes, HumanoidDescription:SetEmotes
-- members: HumanoidDescription:RemoveEmote, HumanoidDescription:SetEquippedEmotes, HumanoidDescription:GetEquippedEmotes
-- members: HumanoidDescription.EmotesChanged, HumanoidDescription.EquippedEmotesChanged
-- members: HumanoidDescription:SetAccessories, HumanoidDescription:GetAccessories
local function ShowEmotes(Emotes)
	local Names = {}
	for Name in Emotes do
		table.insert(Names, Name)
	end
	table.sort(Names)
	local Parts = {}
	for _, Name in Names do
		local Ids = table.clone(Emotes[Name])
		table.sort(Ids)
		local Texts = {}
		for _, Id in Ids do
			table.insert(Texts, P.num(Id))
		end
		table.insert(Parts, Name .. "=" .. table.concat(Texts, ","))
	end
	return if #Parts == 0 then "(none)" else table.concat(Parts, " ")
end
local function ShowEquipped(Equipped)
	local Sorted = table.clone(Equipped)
	table.sort(Sorted, function(A, B)
		return A.Slot < B.Slot
	end)
	local Parts = {}
	for _, Entry in Sorted do
		table.insert(Parts, P.num(Entry.Slot) .. ":" .. Entry.Name)
	end
	return P.num(#Equipped) .. " " .. table.concat(Parts, " ")
end

local Description = Instance.new("HumanoidDescription")
local Changes = {}
Description.EmotesChanged:Connect(function(NewEmotes)
	table.insert(Changes, ShowEmotes(NewEmotes))
end)
local Equips = {}
Description.EquippedEmotesChanged:Connect(function(NewEquipped)
	table.insert(Equips, ShowEquipped(NewEquipped))
end)
local function Drain(List)
	task.wait()
	local Text = P.num(#List) .. (if #List > 0 then " " .. List[#List] else "")
	table.clear(List)
	return Text
end

-- the page's example: hd:AddEmote("Salute", 3360689775)
Description:AddEmote("Salute", 3360689775)
print("add " .. ShowEmotes(Description:GetEmotes()))
print("add-changed " .. Drain(Changes))
-- "You can add multiple emotes of the same name."
Description:AddEmote("Salute", 4849487550)
print("add-same-name " .. ShowEmotes(Description:GetEmotes()))
print("add-same-name-changed " .. Drain(Changes))
-- "If an emote with the same ID is added under the same name, EmotesChanged fires."
Description:AddEmote("Salute", 3360689775)
print("add-repeat-changed " .. string.sub(Drain(Changes), 1, 1))
print("emotes-type " .. typeof(Description:GetEmotes()))

-- "SetEmotes sets all of the emotes on this description ... It fires EmotesChanged"
Description:SetEmotes({ Salute = { 3360689775 }, Agree = { 4849487550 }, Disagree = { 4849495710 } })
print("set " .. ShowEmotes(Description:GetEmotes()))
print("set-changed " .. Drain(Changes))
-- RemoveEmote removes every emote added under the name
Description:RemoveEmote("Disagree")
print("remove " .. ShowEmotes(Description:GetEmotes()))
print("remove-changed " .. Drain(Changes))
-- "If there are no added emotes with the given name, no error is thrown and EmotesChanged does not fire."
print("remove-unknown " .. (if pcall(Description.RemoveEmote, Description, "Wave") then "ok" else "error"))
print("remove-unknown-changed " .. Drain(Changes))

-- equipped emotes: "an array of strings... (index is slot number)"
Description:SetEquippedEmotes({ "Salute", "Agree" })
print("equipped " .. ShowEquipped(Description:GetEquippedEmotes()))
print("equipped-changed " .. Drain(Equips))
-- "...or an array of tables as returned by GetEquippedEmotes (Slot and Name keys set)"
Description:SetEquippedEmotes({ { Slot = 3, Name = "Salute" }, { Slot = 1, Name = "Agree" } })
print("equipped-tables " .. ShowEquipped(Description:GetEquippedEmotes()))
print("equipped-tables-changed " .. Drain(Equips))

-- SetAccessories with includeRigidAccessories: "any table entry that does not have an Order will be considered a rigid
-- accessory and put in the appropriate property according to the AccessoryType"
Description:SetAccessories({
	{ AccessoryType = Enum.AccessoryType.Hat, AssetId = 4819740796, IsLayered = false },
	{ AccessoryType = Enum.AccessoryType.Jacket, AssetId = 6984769289, IsLayered = true, Order = 1 },
}, true)
print("set-accessories-hat " .. Description.HatAccessory)
local function Has(List, Id)
	for _, Entry in List do
		if Entry.AssetId == Id then
			return true
		end
	end
	return false
end
local All = Description:GetAccessories(true)
print("get-accessories-rigid " .. tostring(Has(All, 4819740796)) .. " " .. tostring(Has(All, 6984769289)))
-- "False means only include layered clothing accessories from the AccessoryBlob."
local Layered = Description:GetAccessories(false)
print("get-accessories-layered " .. tostring(Has(Layered, 4819740796)) .. " " .. tostring(Has(Layered, 6984769289)))
for _, Entry in All do
	if Entry.AssetId == 4819740796 then
		print("get-accessories-hat-type " .. Entry.AccessoryType.Name)
	end
end
