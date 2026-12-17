-- What Roblox's reference states of SetEntryExample of an entry the table lacks
-- (expected/docs_localization_table_conflict.txt names the page), kept apart from docs_localization_table.luau: an
-- older measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: LocalizationTable:SetEntryExample
local function Values(Entry)
	local Keys = {}
	for Locale in Entry.Values or {} do
		table.insert(Keys, Locale)
	end
	table.sort(Keys)
	local Parts = {}
	for _, Locale in Keys do
		table.insert(Parts, Locale .. "=" .. tostring(Entry.Values[Locale]))
	end
	return "{" .. table.concat(Parts, ",") .. "}"
end
local function Show(Entry)
	if not Entry then
		return "none"
	end
	return (Entry.Key or "") .. "|" .. (Entry.Source or "") .. "|" .. (Entry.Context or "") .. "|" .. (Entry.Example or "")
		.. "|" .. Values(Entry)
end
-- the reference's lookup rule: a non-empty Key alone, otherwise Source and Context (among the entries with no Key)
local function Find(Table, Key, Source, Context)
	for _, Entry in Table:GetEntries() do
		if Key ~= "" then
			if Entry.Key == Key then
				return Entry
			end
		elseif (Entry.Key or "") == "" and (Entry.Source or "") == Source and (Entry.Context or "") == Context then
			return Entry
		end
	end
	return nil
end
local function Count(Table)
	return #Table:GetEntries()
end
local function Ok(F)
	return tostring((pcall(F)))
end

local T = Instance.new("LocalizationTable")
T:SetEntryExample("K2", "Src2", "", "made by example")
print("example-create " .. Count(T) .. " " .. Show(Find(T, "K2", "", "")))
