-- LocalizationService as Roblox's reference states it (expected/docs_localization_service.txt names the pages): its two
-- read-only locale strings, GetCorescriptLocalizations' LocalizationTables, and GetTableEntries' order: the nearest
-- GuiBase2d's RootLocalizationTable and its LocalizationTable ancestors first (AutoLocalize or not), then the service's
-- tables from the lowest descendant up, nothing for the first step when the instance is nil or has no such GuiBase2d
-- (a place with no cloud table)
-- members: LocalizationService.RobloxLocaleId, LocalizationService.SystemLocaleId
-- members: LocalizationService:GetTableEntries
-- not counted (only type, existence, no-error or a read-back): LocalizationService:GetCorescriptLocalizations
local LocalizationService = game:GetService("LocalizationService")
local function Ok(F)
	return tostring((pcall(F)))
end

-- "Returns a string ..."; tags: ReadOnly
print("roblox-locale " .. typeof(LocalizationService.RobloxLocaleId) .. " " .. Ok(function()
	LocalizationService.RobloxLocaleId = "fr-fr"
end))
print("system-locale " .. typeof(LocalizationService.SystemLocaleId) .. " " .. Ok(function()
	LocalizationService.SystemLocaleId = "fr-fr"
end))
-- "Returns a list of LocalizationTable objects"
local Core = LocalizationService:GetCorescriptLocalizations()
local AllTables = true
for _, Each in Core do
	if typeof(Each) ~= "Instance" or not Each:IsA("LocalizationTable") then
		AllTables = false
	end
end
print("corescript-localizations " .. typeof(Core) .. " " .. tostring(AllTables))

-- each table holds one entry whose Key names it, so each array GetTableEntries returns reads as that name
local function Named(Name, Parent)
	local Table = Instance.new("LocalizationTable")
	Table.Name = Name
	Table:SetEntries({ { Key = Name, Source = "Source " .. Name, Context = "", Example = "", Values = { ["es-es"] = Name } } })
	Table.Parent = Parent
	return Table
end
local function Order(Instance_)
	local Arrays = LocalizationService:GetTableEntries(Instance_)
	local Names = {}
	for _, Entries in Arrays do
		-- (the cloud table, last when there is one, depends on the place: an empty array is left out)
		local First = Entries[1]
		if First then
			table.insert(Names, tostring(First.Key))
		end
	end
	return table.concat(Names, " ")
end

-- one child of the service (the children's own order is not given), with a table inside it
local Top = Named("Top", nil)
Named("Inner", Top)
Top.Parent = LocalizationService
-- "If instance is nil, no tables append in this step"; the service's tables go "up from the lowest descendant
-- LocalizationTable ... all the way up to the children of the service"
print("entries-nil " .. Order(nil))
print("entries-entry-format " .. tostring(LocalizationService:GetTableEntries(nil)[1][1].Source))

-- a RootLocalizationTable anywhere in the DataModel, with a LocalizationTable parent
local Holder = Instance.new("Folder")
Holder.Parent = workspace
local RootParent = Named("RootParent", Holder)
local Root = Named("Root", RootParent)
local Own = Named("Own", Holder)
local Frame = Instance.new("Frame")
Frame.RootLocalizationTable = Root
local Label = Instance.new("TextLabel")
Label.Parent = Frame
-- "the earliest GuiBase2d ancestor of the object (including the provided object) that has a RootLocalizationTable", then
-- "going up through the LocalizationTable ancestors of that RootLocalizationTable"
print("entries-gui-ancestor " .. Order(Label))
print("entries-gui-self " .. Order(Frame))
Label.RootLocalizationTable = Own
print("entries-nearest-gui " .. Order(Label))
-- "This function returns entries regardless of whether the object is a GuiBase2d with AutoLocalize enabled"
Label.RootLocalizationTable = nil
Frame.AutoLocalize = false
Label.AutoLocalize = false
print("entries-auto-localize-off " .. Order(Label))
-- "If no such RootLocalizationTable is found, no tables append in this step"
print("entries-no-root " .. Order(Instance.new("TextLabel")))
print("entries-not-gui " .. Order(Instance.new("Folder")))

Top:Destroy()
Holder:Destroy()
