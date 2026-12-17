-- LocalizationService's translator of a locale as Roblox's reference states it (expected/docs_localization_translators.txt names
-- the pages): a Translator "for the specified locale", reading "the entries provided by the LocalizationTable hierarchy under
-- LocalizationService" (the player's: docs_localization_player_translator_conflict.luau)
-- members: LocalizationService:GetTranslatorForLocaleAsync
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local LocalizationService = game:GetService("LocalizationService")
local Player = game:GetService("Players").LocalPlayer
local Language = string.match(Player.LocaleId, "^%a+") or "en"
local Table = Instance.new("LocalizationTable")
Table:SetEntries({
	{ Key = "docs.hello", Source = "Hello {1}", Context = "", Example = "", Values = { es = "Hola {1}", [Language] = "Own {1}" } },
})
Table.Parent = LocalizationService
Show("for-locale", function()
	local Translator = LocalizationService:GetTranslatorForLocaleAsync("es")
	return `{Translator.ClassName} {string.sub(Translator.LocaleId, 1, 2)} {Translator:FormatByKey("docs.hello", { "Ana" })}`
end)
