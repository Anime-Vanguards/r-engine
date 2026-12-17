-- A player's translator as Roblox's reference states it (expected/docs_localization_player_translator_conflict.txt names the
-- pages): a Translator of the player's locale, kept apart because r-engine keeps an older measurement that disagrees, until
-- Studio is recorded
-- members: LocalizationService:GetTranslatorForPlayerAsync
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
Show("for-player", function()
	local Translator = LocalizationService:GetTranslatorForPlayerAsync(Player)
	return `{Translator.ClassName} player's locale {Translator.LocaleId == Player.LocaleId} {Translator:FormatByKey("docs.hello", { "Ana" })}`
end)
