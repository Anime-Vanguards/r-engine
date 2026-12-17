-- LocalizationTable as Roblox's reference states it (expected/docs_localization_table.txt names the page): SourceLocaleId's
-- default, SetEntries replacing the contents and GetEntries' fields, an entry's Key or Source being required and a Key
-- being unique, the entry methods' lookup (a non-empty Key alone identifies an entry, otherwise Source and Context), the
-- entries they create when none matches, their conflict errors and no-ops, SetEntryValue's empty text and case-insensitive
-- locale, RemoveEntryValue and RemoveTargetLocale keeping the entries, and GetTranslator's locale and its search through
-- this table, then its ancestor tables
-- members: LocalizationTable.SourceLocaleId, LocalizationTable:GetEntries, LocalizationTable:SetEntries, LocalizationTable:GetTranslator
-- members: LocalizationTable:RemoveEntry, LocalizationTable:RemoveEntryValue, LocalizationTable:RemoveTargetLocale
-- members: LocalizationTable:SetEntryContext, LocalizationTable:SetEntryExample, LocalizationTable:SetEntryKey
-- members: LocalizationTable:SetEntrySource, LocalizationTable:SetEntryValue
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
-- "Defaults to "en-us"."
print("source-locale-default " .. T.SourceLocaleId)
T.SourceLocaleId = "fr-fr"
print("source-locale-set " .. T.SourceLocaleId)
print("entries-new " .. Count(T))

-- SetEntries takes "an array of dictionaries in the same format as the one returned from GetEntries"
T:SetEntries({
	{ Key = "Greeting", Source = "Hello", Context = "", Example = "Hello there", Values = { ["es-es"] = "Hola", ["fr-fr"] = "Bonjour" } },
	{ Key = "", Source = "Screen", Context = "Workspace.Monitor", Example = "", Values = { ["es-es"] = "Pantalla" } },
})
print("set-entries-count " .. Count(T))
print("entry-greeting " .. Show(Find(T, "Greeting", "", "")))
print("entry-screen " .. Show(Find(T, "", "Screen", "Workspace.Monitor")))
-- "Sets the contents of the LocalizationTable": the earlier entries are gone
T:SetEntries({ { Key = "Only", Source = "One", Context = "", Example = "", Values = { ["de-de"] = "Eins" } } })
print("set-entries-replace " .. Count(T) .. " " .. Show(Find(T, "Only", "", "")) .. " " .. Show(Find(T, "Greeting", "", "")))
T:SetEntries({})
print("set-entries-empty " .. Count(T))
-- "at least either Key or Source must be non-empty"; a non-empty Key "must be unique in the table"
print("set-entries-no-key-no-source " .. Ok(function()
	T:SetEntries({ { Key = "", Source = "", Context = "Somewhere", Example = "", Values = {} } })
end))
print("set-entries-duplicate-key " .. Ok(function()
	T:SetEntries({
		{ Key = "Same", Source = "A", Context = "", Example = "", Values = {} },
		{ Key = "Same", Source = "B", Context = "", Example = "", Values = {} },
	})
end))

-- SetEntryValue: "If no matching entry exists, a new entry is created with the provided key, source, and context"
T = Instance.new("LocalizationTable")
T:SetEntryValue("K1", "", "", "de-de", "Hallo")
print("value-create " .. Count(T) .. " " .. Show(Find(T, "K1", "", "")))
-- "If key is non-empty it alone identifies the entry"
T:SetEntryValue("K1", "Other", "Other.Context", "it-it", "Ciao")
print("value-by-key " .. Count(T) .. " " .. Show(Find(T, "K1", "", "")))
-- "The localeId is case-insensitive (it is canonicalized internally)": DE-DE replaces de-de
T:SetEntryValue("K1", "", "", "DE-DE", "Guten Tag")
local Entry = Find(T, "K1", "", "")
local Locales = 0
for _ in Entry.Values do
	Locales += 1
end
print("value-case-insensitive " .. Locales .. " " .. tostring(Entry.Values["de-de"]) .. " " .. tostring(Entry.Values["it-it"]))
-- "If text is an empty string the translation for localeId is removed from the entry"
T:SetEntryValue("K1", "", "", "it-it", "")
print("value-empty-removes " .. Count(T) .. " " .. Show(Find(T, "K1", "", "")))
-- "this throws an error if both key and source are empty"
print("value-no-key-no-source " .. Ok(function()
	T:SetEntryValue("", "", "", "fr-fr", "Salut")
end) .. " " .. Count(T))
-- "parameters like {1:translate} must be well-formed or the call throws"
local Spare = Instance.new("LocalizationTable")
print("value-malformed-format " .. Ok(function()
	Spare:SetEntryValue("K1", "", "", "fr-fr", "Salut {1:translate")
end))
-- with an empty key the entry is matched by the (source, context) pair
T:SetEntryValue("", "Bye", "Ctx.A", "fr-fr", "Au revoir")
T:SetEntryValue("", "Bye", "Ctx.A", "es-es", "Adios")
print("value-by-source-context " .. Count(T) .. " " .. Show(Find(T, "", "Bye", "Ctx.A")))
T:SetEntryValue("", "Bye", "Ctx.B", "es-es", "Chao")
print("value-other-context " .. Count(T) .. " " .. Show(Find(T, "", "Bye", "Ctx.B")))

-- RemoveEntryValue: only that locale's translation goes, the entry stays; locale case-insensitive; misses are silent
T:SetEntryValue("K1", "", "", "it-it", "Ciao")
T:RemoveEntryValue("K1", "", "", "DE-DE")
print("remove-value " .. Count(T) .. " " .. Show(Find(T, "K1", "", "")))
print("remove-value-missing-locale " .. Ok(function()
	T:RemoveEntryValue("K1", "", "", "pt-br")
end) .. " " .. Show(Find(T, "K1", "", "")))
print("remove-value-missing-entry " .. Ok(function()
	T:RemoveEntryValue("Nobody", "", "", "it-it")
end) .. " " .. Count(T))
T:RemoveEntryValue("K1", "", "", "it-it")
print("remove-value-last " .. Count(T) .. " " .. Show(Find(T, "K1", "", "")))

-- RemoveTargetLocale: "Entries themselves are not removed even if they have no remaining translations"
T:RemoveTargetLocale("es-es")
print("remove-locale " .. Count(T) .. " " .. Show(Find(T, "", "Bye", "Ctx.A")) .. " " .. Show(Find(T, "", "Bye", "Ctx.B")))

-- RemoveEntry: by (source, context) with an empty key, by key alone otherwise; "a silent no-op" when nothing matches
T:RemoveEntry("", "Bye", "Ctx.B")
print("remove-entry-source-context " .. Count(T) .. " " .. Show(Find(T, "", "Bye", "Ctx.B")))
T:RemoveEntry("K1", "Unrelated", "Unrelated.Context")
print("remove-entry-key " .. Count(T) .. " " .. Show(Find(T, "K1", "", "")))
print("remove-entry-missing " .. Ok(function()
	T:RemoveEntry("Missing", "", "")
end) .. " " .. Count(T))

-- each method below gets a table of its own, made with SetEntries, so one method's miss leaves the others' lines alone
local function Make(Entries)
	local Made = Instance.new("LocalizationTable")
	for _, Each in Entries do
		Each.Key = Each.Key or ""
		Each.Context = Each.Context or ""
		Each.Example = Each.Example or ""
		Each.Values = Each.Values or {}
	end
	Made:SetEntries(Entries)
	return Made
end

-- SetEntryExample: "The new example value always overwrites any existing example text"; a miss creates the entry
T = Make({ { Source = "Bye", Context = "Ctx.A", Values = { ["fr-fr"] = "Au revoir" } } })
T:SetEntryExample("", "Bye", "Ctx.A", "first example")
print("example-set " .. Show(Find(T, "", "Bye", "Ctx.A")))
T:SetEntryExample("", "Bye", "Ctx.A", "second example")
print("example-overwrite " .. Show(Find(T, "", "Bye", "Ctx.A")))
T:SetEntryExample("K2", "Src2", "", "made by example")
print("example-create " .. Count(T) .. " " .. Show(Find(T, "K2", "", "")))

-- SetEntryContext: moves the entry; a miss creates (key, source, newContext); a clash with another entry throws
T = Make({
	{ Source = "Bye", Context = "Ctx.A", Values = { ["fr-fr"] = "Au revoir" } },
	{ Source = "Bye", Context = "Ctx.D", Values = { ["fr-fr"] = "Salut" } },
})
T:SetEntryContext("", "Bye", "Ctx.A", "Ctx.C")
print("context-set " .. Count(T) .. " " .. Show(Find(T, "", "Bye", "Ctx.C")) .. " " .. Show(Find(T, "", "Bye", "Ctx.A")))
print("context-conflict " .. Ok(function()
	T:SetEntryContext("", "Bye", "Ctx.D", "Ctx.C")
end) .. " " .. Show(Find(T, "", "Bye", "Ctx.D")))
T:SetEntryContext("", "Hi", "Nowhere", "Ctx.E")
print("context-create " .. Count(T) .. " " .. Show(Find(T, "", "Hi", "Ctx.E")))

-- SetEntryKey: renames; a key already in use throws; the same key is a no-op; a miss creates (newKey, source, context)
T = Make({
	{ Key = "K2", Source = "Src2", Example = "kept" },
	{ Source = "Bye", Context = "Ctx.C", Values = { ["fr-fr"] = "Au revoir" } },
})
T:SetEntryKey("K2", "", "", "K3")
print("key-set " .. Show(Find(T, "K3", "", "")) .. " " .. Show(Find(T, "K2", "", "")))
print("key-conflict " .. Ok(function()
	T:SetEntryKey("", "Bye", "Ctx.C", "K3")
end) .. " " .. Show(Find(T, "", "Bye", "Ctx.C")))
print("key-same " .. Ok(function()
	T:SetEntryKey("K3", "", "", "K3")
end) .. " " .. Show(Find(T, "K3", "", "")))
local Before = Count(T)
T:SetEntryKey("", "New", "Ctx.F", "K4")
print("key-create " .. (Count(T) - Before) .. " " .. Show(Find(T, "K4", "", "")))

-- SetEntrySource: changes the source; a clash of (key, newSource, context) throws; a miss creates (key, newSource, context)
T = Make({
	{ Key = "K3", Source = "Src2", Example = "kept" },
	{ Source = "Bye", Context = "Ctx.C", Values = { ["fr-fr"] = "Au revoir" } },
	{ Source = "Bye2", Context = "Ctx.C", Values = { ["fr-fr"] = "Ciao" } },
})
T:SetEntrySource("K3", "", "", "Src3")
print("source-set " .. Show(Find(T, "K3", "", "")))
print("source-conflict " .. Ok(function()
	T:SetEntrySource("", "Bye2", "Ctx.C", "Bye")
end) .. " " .. Show(Find(T, "", "Bye2", "Ctx.C")))
Before = Count(T)
T:SetEntrySource("K5", "", "", "Src5")
print("source-create " .. (Count(T) - Before) .. " " .. Show(Find(T, "K5", "", "")))

-- GetTranslator: a Translator "in the specified language", which "will first search in this table and then look in
-- ancestor tables"
local Parent = Instance.new("LocalizationTable")
Parent:SetEntries({
	{ Key = "Hi", Source = "Hi", Context = "", Example = "", Values = { ["es-es"] = "Hola (parent)" } },
	{ Key = "Bye", Source = "Bye", Context = "", Example = "", Values = { ["es-es"] = "Adios (parent)" } },
})
local Child = Instance.new("LocalizationTable")
Child:SetEntries({ { Key = "Hi", Source = "Hi", Context = "", Example = "", Values = { ["es-es"] = "Hola" } } })
Child.Parent = Parent
local Translator = Child:GetTranslator("es-es")
print("translator-class " .. Translator.ClassName .. " " .. Translator.LocaleId)
print("translator-own " .. Translator:FormatByKey("Hi"))
print("translator-ancestor " .. Translator:FormatByKey("Bye"))
print("translator-parent " .. Parent:GetTranslator("es-es"):FormatByKey("Hi"))
