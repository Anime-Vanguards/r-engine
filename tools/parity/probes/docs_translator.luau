-- Translator as Roblox's reference states it (expected/docs_translator.txt names the pages): not creatable, a read-only
-- LocaleId set by the method that made it, FormatByKey's value for its locale (the Source for the table's SourceLocaleId),
-- numbered and named inserts (whose order "may change ... based on the target language"), the four errors the page lists,
-- and Translate's source lookup and its context override (the page's "Screen" example)
-- members: Translator.LocaleId, Translator:FormatByKey, Translator:Translate
local function Ok(F)
	return tostring((pcall(F)))
end

-- tags: NotCreatable
print("not-creatable " .. Ok(function()
	return Instance.new("Translator")
end))

local Table = Instance.new("LocalizationTable")
Table.SourceLocaleId = "en-us"
Table:SetEntries({
	{ Key = "Plain", Source = "Plain source", Context = "", Example = "", Values = { ["es-es"] = "Llano" } },
	{ Key = "OnlySource", Source = "Only the source", Context = "", Example = "", Values = {} },
	{ Key = "Numbered", Source = "{1} and {2}", Context = "", Example = "", Values = { ["es-es"] = "{2} y {1}" } },
	{ Key = "Named", Source = "Hi {Name}", Context = "", Example = "", Values = { ["es-es"] = "Hola {Name}" } },
	-- the page's Context Overrides table
	{ Key = "", Source = "Screen", Context = "workspace.ComputerScreen.SurfaceGui.TextLabel", Example = "", Values = { es = "Pantalla" } },
	{ Key = "", Source = "Screen", Context = "", Example = "", Values = { es = "Mosquitero" } },
})
local Spanish = Table:GetTranslator("es-es")
-- LocaleId: "The Roblox locale of the output translated strings"; tags: ReadOnly
print("locale " .. Spanish.LocaleId)
print("locale-read-only " .. Ok(function()
	Spanish.LocaleId = "fr-fr"
end) .. " " .. Spanish.LocaleId)

print("format-plain " .. Spanish:FormatByKey("Plain"))
-- "For key-based lookups the Source value can be used as a translation for SourceLocaleId if the entry doesn't have a
-- translation for that locale" (LocalizationTable)
print("format-source-locale " .. Table:GetTranslator("en-us"):FormatByKey("OnlySource"))
print("format-source-locale-inserts " .. Table:GetTranslator("en-us"):FormatByKey("Numbered", { "A", "B" }))
-- "inserts (data replacements) which may change order based on the target language"
print("format-numbered " .. Spanish:FormatByKey("Numbered", { "A", "B" }))
print("format-named " .. Spanish:FormatByKey("Named", { Name = "Ana" }))
-- "this method will throw an error in the following cases"
print("error-no-value-for-key " .. Ok(function()
	return Spanish:FormatByKey("Nope")
end))
print("error-numbered-not-array " .. Ok(function()
	return Spanish:FormatByKey("Numbered", { First = "A", Second = "B" })
end))
print("error-named-not-dictionary " .. Ok(function()
	return Spanish:FormatByKey("Named", { "Ana" })
end))
print("error-missing-insert " .. Ok(function()
	return Spanish:FormatByKey("Numbered", { "A" })
end))

-- Translate looks up by Source; "this argument can be arbitrary, for example game, if you don't require a context override"
print("translate-source " .. Spanish:Translate(game, "Plain source"))
-- the page's example: the TextLabel at workspace.ComputerScreen.SurfaceGui.TextLabel gets the entry with that Context
local Screen = Instance.new("Part")
Screen.Name = "ComputerScreen"
Screen.Anchored = true
local Gui = Instance.new("SurfaceGui")
Gui.Parent = Screen
local Label = Instance.new("TextLabel")
Label.Parent = Gui
Screen.Parent = workspace
print("translate-context-override " .. Table:GetTranslator("es"):Translate(Label, "Screen"))
Screen:Destroy()
